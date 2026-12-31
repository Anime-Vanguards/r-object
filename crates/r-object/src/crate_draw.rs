//! The crate r-object-draw, a part of r-object's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).
#![allow(unexpected_cfgs)]
// (a browser has no Vulkan to ask and no RenderDoc: what does goes unused there)
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

pub use r_object_base::apng;
pub use r_object_base::budget;
pub use r_object_base::clean;
pub mod cost {
    pub use r_object_scene::cost::*;
    pub(crate) use r_object_scene::cost::in_scene::FORCEFIELD;
}
pub use r_object_base::in_base;
pub mod job {
    pub use r_object_scene::job::in_scene;
}
pub use r_object_scene::lod;
pub use r_object_base::mixer_rules;
pub use r_object_base::mp4;
pub use r_object_base::nvenc;
pub use r_object_scene::output;
pub use r_object_base::par;
pub use r_object_scene::quality;
pub mod render {
    pub use r_object_gpu::render::{geometry, gpu, gpu_lost, pipelines, profile, renderdoc, residency, resources, reuse, shader_dir, software_turns, texels};
    pub use r_object_scene::render::culling;
    use r_object_scene::render::light_box;
    use in_draw::DrawFamilies;
    pub mod prepared;
    pub mod blend_order;
    pub mod levels;
    pub mod highlights;
    pub mod skinning;
    pub mod texture_files;
    pub use r_object_scene::render::camera;
    pub mod clouds {
        pub use r_object_scene::render::clouds::*;
        mod in_draw;
        pub use in_draw::*;
    }
    pub mod composite;
    pub mod detail {
        #[doc(hidden)]
        pub mod in_draw;
        pub mod in_effects;
        pub(crate) use in_draw::DetailMaps;
        use super::materials;
    }
    #[doc(hidden)]
    pub mod downloads;
    pub mod gpu_scene;
    #[doc(hidden)]
    pub mod ids;
    pub use r_object_base::render::in_base;
    #[doc(hidden)]
    pub mod in_draw;
    pub use r_object_scene::render::in_scene;
    #[doc(hidden)]
    pub mod light_clusters;
    pub mod lightgrid {
        pub use r_object_scene::render::lightgrid::in_scene;
        pub(crate) use r_object_scene::render::lightgrid::{GridState, LocalFillers, MadeFor, Place, place_in};
    }
    pub mod live_gpu {
        pub use r_object_scene::render::live_gpu::in_scene;
    }
    pub use r_object_scene::render::materials;
    pub use r_object_scene::render::scene_scale;
    #[doc(hidden)]
    pub mod megabuffer;
    #[doc(hidden)]
    pub use r_object_scene::render::organic_noise;
    #[doc(hidden)]
    pub use r_object_scene::render::own_art;
    #[doc(hidden)]
    pub use r_object_scene::render::own_sky;
    #[cfg(all(test, windows))]
    mod surface_size_tests;
    pub use r_object_scene::render::{plastic_grain, surface_atlas};
    pub mod runs;
    use in_draw::{inner_pool, content_key, local_snapshot_for};
    use in_base::run_test_read_hook;
    pub mod texture_pack;
    #[doc(hidden)]
    pub use r_object_scene::render::wang_index;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::camera::CameraSpec;
    #[allow(unused_imports)]
    pub(crate) use crate::render::in_draw::{DrawItem, InstanceData, MaterialBinding, SKY_RADIANCE, content_key_checked, half, names_local_file, view_focus};
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::scene::{Geometry, Part};
    #[allow(unused_imports)]
    pub(crate) use crate::render::resources::{GpuMesh, GpuTexture};
    #[allow(unused_imports)]
    pub(crate) use r_object_base::render::in_base::INNER_POOL;
    #[allow(unused_imports)]
    pub(crate) use crate::render::pipelines::Key;
    #[allow(unused_imports)]
    pub(crate) use crate::render::materials::MaterialParams;
    #[allow(unused_imports)]
    pub(crate) use crate::render::texture_pack::TexturePack;
    #[allow(unused_imports)]
    pub(crate) use crate::render::texels::TextureUse;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::render::in_scene::ViewRequest;
    #[allow(unused_imports)]
    pub(crate) use anyhow::anyhow;
}
pub use r_object_scene::scene;
pub use r_object_base::script;
pub mod service {
    pub use r_object_base::service::http;
    pub use r_object_base::service::in_base;
    #[doc(hidden)]
    pub use r_object_scene::service::in_draw;
    pub use r_object_base::service::token;
    #[allow(unused_imports)]
    pub(crate) use crate::service::in_draw::{RememberedGpu, remember_discrete_gpu, remembered_gpu, write_remembered_gpu};
    #[allow(unused_imports)]
    pub(crate) use crate::output;
}
pub use r_object_base::testing;
#[cfg(r_object_x264)]
pub use r_object_base::x264;
#[allow(unused_imports)]
pub(crate) use r_object_base::in_base::worker_threads;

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
