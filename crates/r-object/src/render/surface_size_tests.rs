//! The size of the surface shader as Windows' own shader compiler (FXC) writes it for the DX12 backend. The software renderer (WARP), which PCs without a
//! graphics card and the public checks draw with, compiles it on the processor: at 4,348 and at 4,797 instructions it drew right, at 6,487 it took
//! twice as long and drew nearly every surface white, grey or black. A count, not a time, because the time depends on what else the PC does. No renderer is needed.

use std::ffi::{CString, c_char, c_void};
use std::ptr::{null, null_mut};

use wgpu::naga;

/// The most instructions one of the surface's entry points may have
const MOST: u32 = 4600;

type Compile = unsafe extern "system" fn(*const c_void, usize, *const c_char, *const c_void, *const c_void, *const c_char, *const c_char, u32, u32, *mut *mut Blob, *mut *mut Blob) -> i32;

/// An ID3DBlob: IUnknown's three functions, then where its bytes start and how many there are
#[repr(C)]
struct Blob {
	functions: *const BlobFunctions,
}

#[repr(C)]
struct BlobFunctions {
	query: *const c_void,
	add: *const c_void,
	release: unsafe extern "system" fn(*mut Blob) -> u32,
	start: unsafe extern "system" fn(*mut Blob) -> *const u8,
	length: unsafe extern "system" fn(*mut Blob) -> usize,
}

/// The blob's bytes, and the blob let go
fn taken(blob: *mut Blob) -> Vec<u8> {
	if blob.is_null() {
		return Vec::new();
	}
	// SAFETY: D3DCompile gave this ID3DBlob, whose functions lie as above; its bytes are copied before it is released
	unsafe {
		let functions = &*(*blob).functions;
		let bytes = std::slice::from_raw_parts((functions.start)(blob), (functions.length)(blob)).to_vec();
		(functions.release)(blob);
		bytes
	}
}

/// The HLSL wgpu makes of an entry point, and the entry point's name there
fn hlsl(module: &naga::Module, info: &naga::valid::ModuleInfo, entry: &str) -> (String, CString) {
	use naga::back::hlsl;
	let mut options = hlsl::Options { shader_model: hlsl::ShaderModel::V5_1, fake_missing_bindings: false, ..Default::default() };
	options.special_constants_binding = Some(hlsl::BindTarget { space: 200, ..Default::default() });
	for (_, global) in module.global_variables.iter() {
		if let Some(binding) = global.binding {
			let space = u8::try_from(binding.group).unwrap();
			options.binding_map.insert(binding, hlsl::BindTarget { space, register: binding.binding, restrict_indexing: true, ..Default::default() });
			options.sampler_buffer_binding_map.insert(hlsl::SamplerIndexBufferKey { group: binding.group }, hlsl::BindTarget { space: 100, register: binding.group, ..Default::default() });
		}
	}
	let pipeline = hlsl::PipelineOptions { entry_point: Some((naga::ShaderStage::Fragment, entry.to_owned())) };
	let mut source = String::new();
	let names = hlsl::Writer::new(&mut source, &options, &pipeline).write(module, info, None).unwrap().entry_point_names;
	let name = CString::new(names[0].as_ref().unwrap().as_str()).unwrap();
	(source, name)
}

/// The instructions in compiled bytecode: the first number of its statistics (the part named STAT)
fn instructions(code: &[u8]) -> u32 {
	let number = |at: usize| u32::from_le_bytes(code[at..at + 4].try_into().unwrap());
	assert_eq!(&code[..4], b"DXBC");
	let part = (0..number(28) as usize).map(|part| number(32 + 4 * part) as usize).find(|&at| &code[at..at + 4] == b"STAT").expect("statistics");
	number(part + 8)
}

#[test]
fn the_surface_shader_stays_small_enough_for_the_software_renderer() {
	// SAFETY: Windows' own shader compiler, whose loading runs nothing of ours
	let Ok(library) = (unsafe { libloading::Library::new("d3dcompiler_47.dll") }) else {
		eprintln!("skipped: this system has no d3dcompiler_47.dll");
		return;
	};
	// SAFETY: the function's documented signature
	let compile = unsafe { library.get::<Compile>(b"D3DCompile\0") }.unwrap();
	let wgsl = super::pipelines::surface_source(true);
	let module = naga::front::wgsl::parse_str(&wgsl).unwrap_or_else(|error| panic!("{}", error.emit_to_string(&wgsl)));
	let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&module).unwrap();
	// (the decal's is the longest of all entry points, a little over the ordinary surface's; the water has two of its own)
	let sizes = ["fs_opaque", "fs_decal", "fs_water", "fs_water_opaque"].map(|entry| {
		let (source, name) = hlsl(&module, &info, entry);
		let (mut code, mut errors) = (null_mut(), null_mut());
		// SAFETY: every pointer is to something that outlives the call, or null where the function takes none
		let result = unsafe { compile(source.as_ptr().cast(), source.len(), null(), null(), null(), name.as_ptr(), c"ps_5_1".as_ptr(), 1 << 11, 0, &mut code, &mut errors) };
		let (code, errors) = (taken(code), taken(errors));
		assert!(result >= 0, "{entry}: {}", String::from_utf8_lossy(&errors));
		(entry, instructions(&code))
	});
	println!("{sizes:?}");
	let over: Vec<_> = sizes.iter().filter(|(_, size)| *size > MOST).collect();
	assert!(
		over.is_empty(),
		"{over:?}: over {MOST} instructions, too many for Windows' software renderer (R_OBJECT_BACKEND=software), which takes long over it and may draw surfaces white, \
		 grey or black. The compiler writes a function out at every call, so call a long one (told_mips, shadow_factor, point_light_shadow, voxel_light) in one \
		 place, and never read a map with smooth_mips inside a loop, which writes the loop out turn by turn. Raise MOST only once the tests pass on that renderer \
		 with the longer shader."
	);
}
