//! Device, resource pools and shader layouts shared by the independent rendering passes.
//! This layer can build alongside scene and has no access to a prepared frame.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

pub use r_object_base::{budget, in_base, output, par, testing};
use r_object_base::in_base::worker_threads;
mod scene {
    pub use r_object_base::in_base::{is_editable_image_uri, is_image_copy_uri};
}
mod service {
    pub use r_object_base::service::in_draw::{RememberedGpu, remember_discrete_gpu, remembered_gpu, write_remembered_gpu};
}
pub mod render {
    pub use r_object_base::render::in_base;
    pub mod downloads {
        mod in_gpu;
        pub use in_gpu::*;
    }
    pub mod geometry;
    pub mod gui_vertex;
    pub mod gpu;
    pub mod gpu_lost;
    pub mod ids {
        mod in_gpu;
        pub use in_gpu::*;
    }
    pub mod pipelines;
    pub mod profile;
    pub mod renderdoc;
    pub mod residency {
        pub mod in_draw;
        pub(crate) use in_draw::{give_back_id, take_id};
    }
    pub mod resources;
    pub mod reuse;
    pub mod shader_dir;
    pub mod skinning {
        pub mod in_draw;
        pub(crate) use in_draw::VertexBufferPool;
    }
    pub mod software_turns;
    pub mod texels;
    pub mod texture_files {
        pub mod in_draw;
        use super::gpu::Gpu;
        use super::texels::{HEADER, layout};
        pub(crate) use in_draw::Source;
    }
}

/// Marks a unit-test process before `main` (testing.rs)
#[cfg(test)]
mod unit_test_mark {
	extern "C" fn mark() {
		crate::testing::mark();
	}
	// SAFETY: each section is the platform's list of `extern "C" fn()` run before `main`; `mark` needs nothing `main` sets up
	#[used]
	#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
	#[cfg_attr(target_vendor = "apple", unsafe(link_section = "__DATA,__mod_init_func"))]
	#[cfg_attr(not(any(windows, target_vendor = "apple")), unsafe(link_section = ".init_array"))]
	static MARK: extern "C" fn() = mark;
}
