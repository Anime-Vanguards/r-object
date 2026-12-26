//! What a scene names is listed without a copy for each part that names it: a file has a MaterialVariant's names once, and
//! thousands of parts of it. (A program of its own, as it counts all that is allocated.)

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use r_object::render::{name_bytes, texture_packs, view_downloads};
use r_object::scene::build::{ModelBuilder, PartSpec};
use r_object::scene::extract::extract;
use rbx_dom_weak::InstanceBuilder;
use rbx_dom_weak::types::{Content, Enum};

struct Counted;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call is the system allocator's own.
unsafe impl GlobalAlloc for Counted {
	unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
		ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
		unsafe { System.alloc(layout) }
	}

	unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
		unsafe { System.dealloc(pointer, layout) }
	}
}

#[global_allocator]
static COUNTED: Counted = Counted;

const LONG: usize = 10_000;
const PARTS: usize = 200;

#[test]
fn a_name_on_many_parts_is_copied_once() {
	let uri = |id: usize| Content::from_uri(format!("rbxassetid://{id}?name={}", "n".repeat(LONG)));
	let mut model = ModelBuilder::new("Names");
	let maps = ["ColorMapContent", "NormalMapContent", "MetalnessMapContent", "RoughnessMapContent"];
	let variant = maps.into_iter().zip(1..).fold(InstanceBuilder::new("MaterialVariant").with_name("Mine"), |variant, (map, id)| variant.with_property(map, uri(id)));
	model.child(model.model, variant.with_property("BaseMaterial", Enum::from_u32(256)));
	for _ in 0..PARTS {
		let part = model.part(&PartSpec { material: 256, ..Default::default() });
		model.set(part, "MaterialVariantSerialized", "Mine");
		model.child(part, InstanceBuilder::new("Decal").with_property("TextureContent", uri(5)));
		model.child(part, InstanceBuilder::new("Decal").with_property("TexturePackContent", uri(6)));
	}
	let scene = extract(&model.into_document());
	let names = name_bytes(&scene);
	assert!(names as usize >= PARTS * 6 * LONG, "{names} bytes of names");
	let before = ALLOCATED.load(Ordering::Relaxed);
	let long = view_downloads(&scene).iter().filter(|r_object_assets::Download::Asset(uri)| uri.len() > LONG).count();
	let allocated = ALLOCATED.load(Ordering::Relaxed) - before;
	assert_eq!(long, 6);
	assert!(allocated < 30 * LONG, "{allocated} bytes allocated for six names of {LONG}");
	assert_eq!(texture_packs(&scene).into_values().collect::<Vec<_>>(), [PARTS as u64]);
}
