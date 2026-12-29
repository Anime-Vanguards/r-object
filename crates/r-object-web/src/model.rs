//! A model, its assets and the camera around it, apart from the page's canvas ([`crate::viewer`]), so that it can be tested on
//! any machine with a GPU.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use r_object_assets::{AssetConfig, Assets, ContentId, Download, unpacked_within};
use r_object_render::render::gpu::Gpu;
use r_object_render::render::{Background, ClipKept, Prefetched, RenderStats, Renderer, ViewImage, ViewRequest, name_bytes, texture_pack, texture_packs, view_downloads};
use r_object_extract::scene::{Scene, extract, load};

use crate::orbit::Orbit;
use crate::weigh::{self, MOST_ASSET, MOST_ASSETS, MOST_NAMES};

pub struct Model {
	gpu: Arc<Gpu>,
	assets: Assets,
	pub renderer: Renderer,
	/// What the renderer keeps of a frame for the next
	kept: ClipKept,
	scene: Option<Scene>,
	/// What this model asked for already ([`one_name`]), so that an asset nobody has is not asked for for ever
	asked: HashSet<String>,
	/// The bytes its assets take, decoded
	brought: u64,
	/// The texture packs it draws with ([`one_name`]), and how many surfaces each is on
	packs: HashMap<String, u64>,
	/// The bytes of the names its surfaces are drawn with, those the packs given so far name included
	names: u64,
	/// An asset came since the last frame
	given: bool,
	/// Its meshes and textures are on the GPU, or have failed
	loaded: bool,
	/// Those loaded so far, held until a frame draws them
	ahead: Option<Prefetched>,
	/// The bytes the GPU had yet to take when a turn found no room: the next is no use before it has done some
	waits_at: Option<u64>,
	pub orbit: Orbit,
	pub quality: Option<u32>,
}

impl Model {
	pub fn new(gpu: Arc<Gpu>, mut config: AssetConfig) -> Result<Self> {
		config.offline = true;
		let assets = Assets::with_provided(config);
		let renderer = Renderer::new(gpu.clone(), assets.clone())?;
		Ok(Self {
			gpu,
			assets,
			renderer,
			kept: ClipKept::new(),
			scene: None,
			asked: HashSet::new(),
			brought: 0,
			packs: HashMap::new(),
			names: 0,
			given: false,
			loaded: false,
			ahead: None,
			waits_at: None,
			orbit: Orbit::default(),
			quality: None,
		})
	}

	/// Takes the model or place in `bytes` in place of the one before, of which nothing is kept: not its assets, nor which of
	/// them were missing. One that cannot be read, or is past what a tab can hold ([`weigh`]), leaves the one before.
	pub fn load(&mut self, bytes: &[u8]) -> Result<()> {
		weigh::check_file(bytes)?;
		let mut document = load::read_bytes(bytes)?;
		weigh::check_document(&mut document)?;
		let scene = extract::extract(&document);
		weigh::check_scene(&scene, MOST_NAMES)?;
		self.kept = ClipKept::new();
		(self.ahead, self.waits_at) = (None, None);
		self.asked.clear();
		self.assets.forget_provided();
		self.renderer.forget_failures();
		self.renderer.release_assets();
		(self.brought, self.given, self.loaded, self.orbit) = (0, false, false, Orbit::default());
		self.names = name_bytes(&scene);
		self.packs.clear();
		for (uri, surfaces) in texture_packs(&scene) {
			*self.packs.entry(one_name(uri)).or_default() += surfaces;
		}
		self.scene = Some(scene);
		Ok(())
	}

	#[cfg(target_arch = "wasm32")]
	pub fn scene(&self) -> Option<&Scene> {
		self.scene.as_ref()
	}

	/// What of the model is not drawn as it is in Roblox, a line each.
	pub fn warnings(&self) -> &[String] {
		self.scene.as_ref().map_or(&[], |scene| &scene.warnings)
	}

	/// The assets the model draws with that were not asked for yet, by content URI: one of its names where the model has several.
	/// A texture pack names more once it is there.
	pub fn wanted(&mut self) -> Vec<String> {
		let Some(scene) = &self.scene else { return Vec::new() };
		let mut uris: Vec<String> = view_downloads(scene).into_iter().map(|Download::Asset(uri)| uri).collect();
		let mut packs: Vec<&str> = texture_packs(scene).into_keys().filter(|uri| self.assets.is_provided(uri)).collect();
		packs.sort_unstable();
		for uri in packs {
			if let Ok(fetched) = self.assets.fetch(uri)
				&& let Ok(pack) = texture_pack::parse(&fetched.bytes)
			{
				uris.extend(pack.maps().map(str::to_string));
			}
		}
		uris.retain(|uri| self.asked.insert(one_name(uri)));
		uris
	}

	/// Takes the content of an asset this model asked for, by any of its names and once, within what one asset and all of a
	/// model's may take decoded.
	pub fn provide(&mut self, uri: &str, bytes: Vec<u8>) -> Result<()> {
		if !self.asked.contains(&one_name(uri)) {
			bail!("{uri}: not an asset this model asked for");
		}
		if self.assets.is_provided(uri) {
			bail!("{uri}: given already");
		}
		let bytes = unpacked_within(bytes, uri, MOST_ASSET as usize)?;
		let takes = weigh::asset_bytes(&bytes).with_context(|| uri.to_string())?;
		if takes > MOST_ASSET {
			bail!("{uri}: {} MB decoded, of {} at most", takes >> 20, MOST_ASSET >> 20);
		}
		if self.brought + takes > MOST_ASSETS {
			bail!("{uri}: past the {} MB all of a model's assets may take", MOST_ASSETS >> 20);
		}
		// (what a pack names is written out for every surface it is on)
		let names = match self.packs.get(&one_name(uri)) {
			Some(surfaces) => texture_pack::parse(&bytes).map_or(0, |pack| surfaces * pack.maps().map(|name| name.len() as u64).sum::<u64>()),
			None => 0,
		};
		if self.names + names > MOST_NAMES {
			bail!("{uri}: a texture pack whose names take the model's past {} MB", MOST_NAMES >> 20);
		}
		self.assets.provide(uri, bytes)?;
		self.brought += takes;
		self.names += names;
		self.given = true;
		Ok(())
	}

	/// Draws the model as it stands. `None` while its meshes and textures are still on their way to the GPU: they go in turns, a
	/// turn a call, as a browser says what the GPU has done only between a page's tasks.
	pub fn frame(&mut self, (width, height): (u32, u32), texture: bool) -> Result<Option<(ViewImage, RenderStats)>> {
		let scene = self.scene.as_ref().context("no model is loaded")?;
		if self.waits_at.is_some_and(|left| self.gpu.outstanding_uploads() >= left) {
			return Ok(None);
		}
		self.waits_at = None;
		if std::mem::take(&mut self.given) {
			// (what was drawn without it is made again)
			self.renderer.forget_failures();
			(self.kept, self.loaded) = (ClipKept::new(), false);
		}
		if !self.loaded {
			let ahead = self.renderer.prefetch_held(scene);
			self.loaded = ahead.whole;
			self.ahead = Some(ahead);
			if !self.loaded {
				self.waits_at = Some(self.gpu.outstanding_uploads());
				return Ok(None);
			}
		}
		if !self.orbit.is_framed() {
			self.orbit.frame(self.renderer.framing_bounds(scene), width, height);
		}
		let view = ViewRequest { width, height, camera: self.orbit.camera(), background: Background::Sky, texture, quality: self.quality, ..Default::default() };
		let (mut images, stats) = self.renderer.render_kept(scene, &[view], &self.kept)?;
		let image = images.pop().context("the renderer gave no image")?;
		if self.gpu.take_held_back() {
			// something a frame alone loads found no room: the next turn has it
			if let Some(texture) = image.texture {
				self.renderer.give_back(texture);
			}
			self.kept = ClipKept::new();
			self.renderer.release_idle();
			self.loaded = false;
			self.waits_at = Some(self.gpu.outstanding_uploads());
			return Ok(None);
		}
		self.ahead = None;
		Ok(Some((image, stats)))
	}
}

/// The same for every spelling of an asset's URI.
fn one_name(uri: &str) -> String {
	ContentId::parse(uri).map_or_else(|_| uri.to_string(), |id| id.canonical())
}

/// The ID of the asset `uri` names and nothing more of: not of one pinned to a version, nor of a thumbnail, which are other
/// files than the asset's own.
pub fn asset_id(uri: &str) -> Option<u64> {
	match ContentId::parse(uri) {
		Ok(ContentId::Asset { id, version: None }) => Some(id),
		_ => None,
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A model on a device of its own, and in a folder of its own that goes with it.
	struct TestModel {
		model: Model,
		_state: State,
	}

	impl std::ops::Deref for TestModel {
		type Target = Model;
		fn deref(&self) -> &Model {
			&self.model
		}
	}

	impl std::ops::DerefMut for TestModel {
		fn deref_mut(&mut self) -> &mut Model {
			&mut self.model
		}
	}

	/// A folder this test made, for this user alone: one that was there already is somebody else's and is left alone.
	struct State(std::path::PathBuf);

	impl State {
		fn new(name: &str) -> Self {
			let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
			for attempt in 0..128 {
				let path = std::env::temp_dir().join(format!("r-object-web-{name}-{}-{time}-{attempt}", std::process::id()));
				let mut builder = std::fs::DirBuilder::new();
				builder.recursive(false);
				#[cfg(unix)]
				std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
				match builder.create(&path) {
					Ok(()) => return Self(path),
					Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
					Err(error) => panic!("{}: {error}", path.display()),
				}
			}
			panic!("no folder of its own for {name}");
		}
	}

	impl Drop for State {
		fn drop(&mut self) {
			let _ = std::fs::remove_dir_all(&self.0);
		}
	}

	/// With no Roblox install.
	fn model(name: &str) -> TestModel {
		let state = State::new(name);
		let no_install = state.0.join("no-install");
		std::fs::create_dir(&no_install).unwrap();
		let config = AssetConfig { studio_content: Some(no_install), ..AssetConfig::new(&state.0) };
		TestModel { model: Model::new(Arc::new(Gpu::new().expect("a GPU (or the software adapter)")), config).unwrap(), _state: state }
	}

	#[test]
	fn a_tests_folder_is_new_and_goes_with_it() {
		let (one, other) = (State::new("folder"), State::new("folder"));
		assert_ne!(one.0, other.0);
		let path = one.0.clone();
		std::fs::write(path.join("a"), b"a").unwrap();
		drop(one);
		assert!(!path.exists() && other.0.exists());
	}

	#[test]
	fn only_a_plain_asset_has_an_id() {
		for uri in ["rbxassetid://42", "http://www.roblox.com/asset/?id=42", "42"] {
			assert_eq!(asset_id(uri), Some(42), "{uri}");
		}
		let others = ["rbxassetid://42&version=1", "rbxassetid://42?version=1", "https://www.roblox.com/asset/?id=42&version=2", "rbxthumb://type=Asset&id=42&w=420&h=420", "rbxasset://textures/face.png", "C:/42", ""];
		for uri in others {
			assert_eq!(asset_id(uri), None, "{uri}");
		}
	}

	/// Two versions of one asset are two files, and neither is the asset's own.
	#[test]
	fn two_pinned_versions_are_two_assets() {
		let mut model = model("pins");
		let decal = |face: u32, uri: &str| item("Decal", &format!("<Content name=\"Texture\"><url>{uri}</url></Content><token name=\"Face\">{face}</token>"), "");
		let decals = decal(0, "rbxassetid://42&amp;version=1") + &decal(1, "rbxassetid://42&amp;version=2") + &decal(2, "rbxassetid://42") + &decal(3, "http://www.roblox.com/asset/?id=42");
		model.load(&file(&item("Part", "", &decals))).unwrap();
		let wanted = model.wanted();
		assert_eq!(wanted.len(), 3, "one name for each file: {wanted:?}");
		assert_eq!(wanted.iter().filter_map(|uri| asset_id(uri)).collect::<Vec<_>>(), [42]);
		let plain = wanted.iter().find(|uri| asset_id(uri).is_some()).unwrap();
		model.provide(plain, png(8, [255, 0, 0])).unwrap();
		assert!(model.assets.is_provided("rbxassetid://42") && model.assets.is_provided("http://www.roblox.com/asset/?id=42"));
		assert!(!model.assets.is_provided("rbxassetid://42&version=1"));
		let brought = model.brought;
		assert!(model.provide("http://www.roblox.com/asset/?id=42", png(8, [0, 255, 0])).is_err(), "given twice");
		assert_eq!(model.brought, brought);
	}

	/// What a model may not be is refused as it is loaded, and what is taken out of it is said.
	#[test]
	fn a_model_past_a_tab_leaves_the_one_before() {
		let mut model = model("refused");
		model.load(&weigh::tests::recording()).unwrap();
		assert!(model.warnings().iter().any(|warning| warning.contains("recorded terrain is not drawn in a browser")), "{:?}", model.warnings());
		let named = |length: usize| format!("<string name=\"Name\">{}</string>", "N".repeat(length));
		let long = file(&item("Model", &named(1 << 20), &item("Part", "", "").repeat(70)));
		let deep = file(&(0..201).fold(String::new(), |inside, _| item("Model", "", &inside)));
		let variant = item("MaterialVariant", &(named(1) + &format!("<Content name=\"ColorMap\"><url>{}</url></Content><token name=\"BaseMaterial\">256</token>", "n".repeat(1 << 20))), "");
		let worn = file(&(variant + &item("Part", "<token name=\"Material\">256</token><string name=\"MaterialVariantSerialized\">N</string>", "").repeat(70)));
		for (bytes, why) in [(&b"PK\x03\x04"[..], "Roblox archive"), (&long, "written out in full"), (&worn, "written out for each"), (&deep, "nested more than 200 deep"), (b"<roblox", "")] {
			let error = model.load(bytes).unwrap_err().to_string();
			assert!(error.contains(why), "{error}");
		}
		assert!(model.warnings().iter().any(|warning| warning.contains("recorded terrain")), "the one before is gone");
	}

	/// A union of 1 MB can unpack to 200 MB: refused as an asset, and in a model's file with the model.
	#[test]
	fn a_union_that_unpacks_to_too_much_is_refused() {
		let packed = weigh::tests::packed_union(1 << 20, 200 << 20);
		let mut model = model("unions");
		model.load(&file(&item("UnionOperation", "<Content name=\"AssetId\"><url>rbxassetid://42</url></Content>", ""))).unwrap();
		assert_eq!(model.wanted(), ["rbxassetid://42"]);
		let error = model.provide("rbxassetid://42", packed.clone()).unwrap_err().to_string();
		assert!(error.contains("200 MB decoded, of 128 at most"), "{error}");
		// (nor does passing for a small image help it, or a Draco mesh)
		for two in [weigh::tests::union_and_image(1 << 20, 200 << 20), weigh::tests::draco_and_image(1_250_000)] {
			let error = model.provide("rbxassetid://42", two).unwrap_err().to_string();
			assert!(error.contains("200 MB decoded, of 128 at most"), "{error}");
		}
		for property in ["MeshData", "MeshData2", "SolidMeshHolder"] {
			let error = model.load(&weigh::tests::unions(&[(property, &packed)])).unwrap_err().to_string();
			assert!(error.contains("200 MB decoded, of 128 at most"), "{property}: {error}");
		}
		model.provide("rbxassetid://42", weigh::tests::solid_union(3000)).unwrap();
		assert_eq!(model.brought, 3000 * 60);
	}

	/// A decal of a packed texture alone: the pack first, and then what it names.
	#[test]
	fn a_decals_pack_is_asked_for_and_then_its_maps() {
		let mut model = model("decal-pack");
		model.load(&file(&item("Part", "", &item("Decal", &content("TexturePackContent", 60), "")))).unwrap();
		assert_eq!(ids(&model.wanted()), [60]);
		let pack = "version 2.00\n<texturepack_version>2</texturepack_version><color>61</color><normal>62</normal>";
		model.provide("rbxassetid://60", pack.into()).unwrap();
		assert_eq!(ids(&model.wanted()), [61, 62]);
		assert!(model.wanted().is_empty());
	}

	/// A few names in a pack are a name for every surface it is on.
	#[test]
	fn a_pack_whose_names_go_on_too_many_surfaces_is_refused() {
		let mut model = model("pack-names");
		let decals = item("Decal", &content("TexturePackContent", 60), "").repeat(900);
		model.load(&file(&(item("Part", "", &decals) + &item("Part", "", &item("Decal", &content("TexturePackContent", 63), ""))))).unwrap();
		assert_eq!(ids(&model.wanted()), [60, 63]);
		let pack = format!("version 2.00\n<texturepack_version>2</texturepack_version><color>{}</color><normal>62</normal>", "n".repeat(100_000));
		let error = model.provide("rbxassetid://60", pack.clone().into()).unwrap_err().to_string();
		assert!(error.contains("whose names take the model's past 64 MB"), "{error}");
		assert!(!model.assets.is_provided("rbxassetid://60"));
		model.provide("rbxassetid://63", pack.into()).unwrap();
		assert_eq!(model.wanted().len(), 2);
	}

	/// A mesh of a quad with two bones, Root and Child, that follows Child: `wide` studs across.
	fn skinned_mesh(wide: f32) -> Vec<u8> {
		let floats = |values: &[f32]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
		let words = |values: &[u32]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
		let shorts = |values: &[u16]| values.iter().flat_map(|value| value.to_le_bytes()).collect::<Vec<u8>>();
		let names = b"Root\0Child\0";
		let mut mesh = b"version 4.01\n".to_vec();
		// the header: its bytes, what made it; vertices, faces; levels, bones; the names' bytes; subsets, and the levels of full detail
		mesh.extend([shorts(&[24, 3]), words(&[4, 4]), shorts(&[0, 2]), words(&[names.len() as u32]), shorts(&[1]), vec![1, 0]].concat());
		for corner in [[0.0, 0.0], [wide, 0.0], [wide, 2.0], [0.0, 2.0]] {
			mesh.extend(floats(&[corner[0], corner[1], 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
			mesh.extend([254, 127, 127, 254, 255, 255, 255, 255]);
		}
		mesh.extend([0, 0, 0, 0, 255, 0, 0, 0].repeat(4));
		// both sides
		mesh.extend(words(&[0, 1, 2, 0, 2, 3, 2, 1, 0, 3, 2, 0]));
		for (name, parent, up) in [(0, u16::MAX, 0.0), (5, 0, 1.0)] {
			mesh.extend([words(&[name]), shorts(&[parent, u16::MAX]), floats(&[2.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, up, 0.0])].concat());
		}
		mesh.extend(names);
		mesh.extend(words(&[0, 4, 0, 4, 2]));
		mesh.extend(shorts(&[&[1, 0][..], &[u16::MAX; 24]].concat()));
		mesh
	}

	/// What asset 42 is in a model, the model, and two files it can be there.
	type Use = (&'static str, Vec<u8>, [Vec<u8>; 2]);

	/// Asset 42 in every place a model can have one.
	fn uses_of_42() -> Vec<Use> {
		// (turned about Z by the angle with this cosine and sine)
		let cframe = |[across, up]: [f32; 2], [x, y]: [f32; 2]| {
			let axes = [("R00", x), ("R01", -y), ("R02", 0.0), ("R10", y), ("R11", x), ("R12", 0.0), ("R20", 0.0), ("R21", 0.0), ("R22", 1.0)];
			let axes: String = axes.iter().map(|(name, value)| format!("<{name}>{value}</{name}>")).collect();
			format!("<CoordinateFrame name=\"CFrame\"><X>{across}</X><Y>{up}</Y><Z>0</Z>{axes}</CoordinateFrame>")
		};
		let name = |name: &str| format!("<string name=\"Name\">{name}</string>");
		let size = |name: &str| format!("<Vector3 name=\"{name}\"><X>4</X><Y>4</Y><Z>4</Z></Vector3>");
		let bones = item("Bone", &(name("Root") + &cframe([0.0, 0.0], [1.0, 0.0])), &item("Bone", &(name("Child") + &cframe([0.0, 1.0], [0.8, 0.6])), ""));
		let mesh_part = |bones: &str| item("MeshPart", &(content("MeshId", 42) + &size("size") + &size("InitialSize") + &format!("<bool name=\"HasSkinnedMesh\">{}</bool>", !bones.is_empty())), bones);
		let on_a_block = |child: String| item("Part", &size("size"), &child);
		let faces = |class: &str, properties: &str| (0..6).map(|face| item(class, &format!("{properties}<token name=\"Face\">{face}</token>"), "")).collect::<String>();
		let appearance = |properties: &str| item("MeshPart", &(content("MeshId", 43) + &size("size") + &size("InitialSize")), &item("SurfaceAppearance", properties, ""));
		let ends = |class: &str, properties: &str| {
			let end = |referent: &str, x: f32| format!("<Item class=\"Attachment\" referent=\"{referent}\"><Properties>{}</Properties></Item>", cframe([x, 3.0], [1.0, 0.0]));
			on_a_block(end("A", -4.0) + &end("B", 4.0) + &item(class, &format!("{properties}<Ref name=\"Attachment0\">A</Ref><Ref name=\"Attachment1\">B</Ref><float name=\"Width0\">3</float><float name=\"Width1\">3</float><bool name=\"FaceCamera\">true</bool>"), ""))
		};
		let sky: String = ["SkyboxBk", "SkyboxDn", "SkyboxFt", "SkyboxLf", "SkyboxRt", "SkyboxUp"].iter().map(|side| content(side, 42)).collect();
		let images = || [png(8, [255, 0, 0]), png(8, [0, 0, 255])];
		let pack = |color: u64| format!("version 2.00\n<texturepack_version>2</texturepack_version><color>{color}</color>").into_bytes();
		vec![
			("a skinned mesh", file(&mesh_part(&bones)), [skinned_mesh(4.0), skinned_mesh(1.5)]),
			("a mesh", file(&mesh_part("")), [skinned_mesh(4.0), skinned_mesh(1.5)]),
			("a decal", file(&on_a_block(faces("Decal", &content("Texture", 42)))), images()),
			("a pixelated decal", file(&on_a_block(faces("Decal", &(content("Texture", 42) + "<token name=\"ResampleMode\">1</token>")))), images()),
			("a texture pack", file(&on_a_block(faces("Decal", &content("TexturePackContent", 42)))), [pack(44), pack(45)]),
			("a colour map", file(&appearance(&content("ColorMap", 42))), images()),
			("an emissive mask", file(&appearance(&(content("ColorMap", 44) + &content("EmissiveMaskContent", 42) + "<float name=\"EmissiveStrength\">2</float>"))), images()),
			("a beam", file(&ends("Beam", &content("Texture", 42))), images()),
			("a sky", file(&(item("Lighting", "", &item("Sky", &sky, "")) + &on_a_block(String::new()))), images()),
		]
	}

	/// Gives `model` what it asks for, 42 as `file`, and draws it.
	fn drawn_with(model: &mut Model, file: Option<&[u8]>) -> Vec<u8> {
		loop {
			let wanted = model.wanted();
			for uri in &wanted {
				let bytes = match asset_id(uri) {
					Some(42) => file.map(<[u8]>::to_vec),
					Some(43) => Some(skinned_mesh(4.0)),
					Some(44) => Some(png(8, [250, 250, 0])),
					Some(45) => Some(png(8, [0, 250, 250])),
					_ => None,
				};
				if let Some(bytes) = bytes {
					model.provide(uri, bytes).unwrap();
				}
			}
			if wanted.is_empty() {
				break;
			}
		}
		model.frame((160, 120), false).unwrap().expect("a frame at once").0.rgba
	}

	/// A model that says 42 means the file it is given for it, whatever 42 was in the model before, and whether or not a frame
	/// was drawn without it.
	#[test]
	fn an_asset_is_the_file_this_model_was_given() {
		for (what, bytes, [one, other]) in uses_of_42() {
			let fresh = |file: Option<&[u8]>| {
				let mut model = model("fresh");
				model.load(&bytes).unwrap();
				drawn_with(&mut model, file)
			};
			let (without, expected) = (fresh(None), fresh(Some(&other)));
			let mut viewer = model("again");
			viewer.load(&bytes).unwrap();
			let first = drawn_with(&mut viewer, Some(&one));
			assert!(first != expected && first != without && expected != without, "{what}: the files draw the same");
			viewer.load(&bytes).unwrap();
			assert!(drawn_with(&mut viewer, Some(&other)) == expected, "{what}: not a fresh viewer's picture");
			// and one that comes after a frame without it
			viewer.load(&bytes).unwrap();
			assert!(drawn_with(&mut viewer, None) == without, "{what}: the model before's is still there");
			let late = viewer.asked.iter().find(|uri| asset_id(uri) == Some(42)).unwrap().clone();
			viewer.provide(&late, other).unwrap();
			// (which would look on from where it was without it)
			viewer.orbit = Orbit::default();
			assert!(drawn_with(&mut viewer, None) == expected, "{what}: not drawn once it was there");
		}
	}

	fn item(class: &str, properties: &str, children: &str) -> String {
		format!("<Item class=\"{class}\"><Properties>{properties}</Properties>{children}</Item>")
	}

	fn content(name: &str, id: u64) -> String {
		format!("<Content name=\"{name}\"><url>rbxassetid://{id}</url></Content>")
	}

	fn file(items: &str) -> Vec<u8> {
		format!("<roblox version=\"4\">{items}</roblox>").into_bytes()
	}

	/// A block with the image `id` on every side.
	fn block(id: u64) -> Vec<u8> {
		let decals: String = (0..6).map(|face| item("Decal", &format!("{}<token name=\"Face\">{face}</token>", content("Texture", id)), "")).collect();
		file(&item("Part", "<Vector3 name=\"size\"><X>4</X><Y>4</Y><Z>4</Z></Vector3>", &decals))
	}

	fn png(side: u32, [r, g, b]: [u8; 3]) -> Vec<u8> {
		r_object_render::output::encode_png(side, side, &[r, g, b, 255].repeat((side * side) as usize), true).unwrap()
	}

	fn ids(uris: &[String]) -> Vec<u64> {
		let mut ids: Vec<u64> = uris.iter().map(|uri| uri.strip_prefix("rbxassetid://").unwrap_or_else(|| panic!("{uri}")).parse().unwrap()).collect();
		ids.sort_unstable();
		ids
	}

	/// The share of a frame's pixels that are red, and what it missed.
	fn drawn(model: &mut Model) -> (f32, Vec<String>) {
		let (image, stats) = model.frame((160, 120), false).unwrap().expect("a frame at once");
		let red = image.rgba.chunks_exact(4).filter(|pixel| pixel[0] > 90 && pixel[1] < pixel[0] / 3 && pixel[2] < pixel[0] / 3).count();
		(red as f32 / (160.0 * 120.0), stats.missing)
	}

	#[test]
	fn a_model_opened_again_asks_again_for_what_it_missed_and_draws_it() {
		let mut model = model("again");
		model.load(&block(7)).unwrap();
		assert_eq!(ids(&model.wanted()), [7]);
		assert!(model.wanted().is_empty(), "asked for twice");
		let (red, missing) = drawn(&mut model);
		assert!(red == 0.0 && missing.iter().any(|reason| reason.contains("rbxassetid://7")), "{red} {missing:?}");
		// the file is there now
		model.load(&block(7)).unwrap();
		assert_eq!(ids(&model.wanted()), [7]);
		model.provide("rbxassetid://7", png(8, [255, 0, 0])).unwrap();
		let (red, missing) = drawn(&mut model);
		assert!(red > 0.05, "{red} of the frame is red");
		assert!(!missing.iter().any(|reason| reason.contains("rbxassetid://7")), "{missing:?}");
	}

	#[test]
	fn an_asset_that_comes_after_a_frame_is_drawn_by_the_next() {
		let mut model = model("late");
		model.load(&block(7)).unwrap();
		model.wanted();
		assert_eq!(drawn(&mut model).0, 0.0);
		model.provide("rbxassetid://7", png(8, [255, 0, 0])).unwrap();
		assert!(drawn(&mut model).0 > 0.05);
	}

	#[test]
	fn nothing_of_a_model_is_kept_past_the_next() {
		let mut model = model("bounded");
		let mut held = Vec::new();
		for id in 1..=6 {
			model.load(&block(id)).unwrap();
			assert_eq!(model.assets.provided_bytes(), 0, "files of the model before {id}");
			assert_eq!(model.renderer.release_assets(), 0, "textures of the model before {id}");
			assert_eq!(ids(&model.wanted()), [id]);
			// (noise, which no file packs)
			let texels: Vec<u8> = (0..256 * 256 * 4u32).map(|byte| (byte.wrapping_mul(2_654_435_761).wrapping_add(id as u32) >> 24) as u8).collect();
			model.provide(&format!("rbxassetid://{id}"), r_object_render::output::encode_png(256, 256, &texels, true).unwrap()).unwrap();
			drawn(&mut model);
			held.push((model.assets.provided_bytes(), model.asked.len(), model.brought));
		}
		assert!(held[0].0 > 0 && held.iter().all(|now| now.1 == 1 && now.2 == held[0].2 && now.0 < held[0].0 * 2), "{held:?}");
	}

	#[test]
	fn an_asset_of_another_model_is_not_taken() {
		let mut model = model("other");
		model.load(&block(7)).unwrap();
		model.wanted();
		model.load(&block(8)).unwrap();
		model.wanted();
		assert!(model.provide("rbxassetid://7", png(8, [255, 0, 0])).is_err());
		model.provide("rbxassetid://8", png(8, [255, 0, 0])).unwrap();
	}

	#[test]
	fn the_skys_images_are_asked_for_and_only_a_texture_pack_names_more() {
		let mut model = model("wanted");
		let faces = ["SkyboxBk", "SkyboxDn", "SkyboxFt", "SkyboxLf", "SkyboxRt", "SkyboxUp", "SunTextureId", "MoonTextureId"];
		let sky: String = faces.iter().zip(11..).map(|(name, id)| content(name, id)).collect();
		let appearance = item("SurfaceAppearance", &content("TexturePack", 32), "");
		let mesh = item("MeshPart", &(content("MeshId", 31) + &content("TextureID", 33)), &appearance);
		model.load(&file(&(item("Lighting", "", &item("Sky", &sky, "")) + &mesh))).unwrap();
		let asked = ids(&model.wanted());
		assert!([11, 12, 13, 14, 15, 16, 17, 18, 31, 32].iter().all(|id| asked.contains(id)), "{asked:?}");
		// every file reads as a pack that names an asset of its own, the mesh's and a sky image's too
		for id in &asked {
			let pack = format!("version 2.00\n<texturepack_version>2</texturepack_version><color>{}</color>", 1000 + id);
			model.provide(&format!("rbxassetid://{id}"), pack.into_bytes()).unwrap();
		}
		assert_eq!(ids(&model.wanted()), [1032]);
		assert!(model.wanted().is_empty());
	}

	#[test]
	fn an_asset_past_what_one_or_a_model_may_take_is_refused() {
		let mut model = model("most");
		let blocks: String = (1..=20).map(|id| String::from_utf8(block(id)).unwrap().replace("<roblox version=\"4\">", "").replace("</roblox>", "")).collect();
		model.load(&file(&blocks)).unwrap();
		assert_eq!(model.wanted().len(), 20);
		// a header alone, for 8192 x 8192 texels
		let mut vast = png(8, [255, 0, 0]);
		vast[16..24].copy_from_slice(&[0, 0, 0x20, 0, 0, 0, 0x20, 0]);
		let checksum = crc32(&vast[12..29]);
		vast[29..33].copy_from_slice(&checksum.to_be_bytes());
		let error = model.provide("rbxassetid://1", vast).unwrap_err().to_string();
		assert!(error.contains("MB decoded"), "{error}");
		assert_eq!((model.brought, model.assets.provided_bytes()), (0, 0));
		// 4096 x 4096 is taken, until a model has 1 GB of them
		let large = png(4096, [255, 0, 0]);
		let taken = (1..=20).filter(|id| model.provide(&format!("rbxassetid://{id}"), large.clone()).is_ok()).count();
		assert_eq!(taken, 12);
		assert!(model.brought <= MOST_ASSETS);
	}

	fn crc32(bytes: &[u8]) -> u32 {
		!bytes.iter().fold(!0u32, |crc, &byte| (0..8).fold(crc ^ u32::from(byte), |crc, _| if crc & 1 == 1 { crc >> 1 ^ 0xedb8_8320 } else { crc >> 1 }))
	}
}
