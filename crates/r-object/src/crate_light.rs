//! Lighting, light grids, skies and post-processing take scene and device inputs directly.
pub use r_object_base::{budget, in_base, par, testing};
pub use r_object_scene::{cost, output, quality};
pub mod scene {
    pub use r_object_scene::scene::*;
    pub mod guis {
        pub use r_object_scene::scene::guis::in_scene::GuiKind;
    }
}

pub mod render {
    pub use r_object_gpu::render::{gpu, ids, pipelines, profile, resources, reuse};
    pub use r_object_scene::render::{beams, camera, culling, in_base, in_scene, materials, own_sky, scene_scale};
    use r_object_scene::render::content::{content_key, names_local_file};
    use r_object_scene::render::inputs::{LOCAL_LIGHT_FAR_START, half};
    use r_object_scene::render::in_scene::ViewRequest;
    use r_object_scene::scene::Scene;
    use scene_scale::{SCENE_CAP, WHITE_RADIANCE, WHITE_RADIANCE as SKY_RADIANCE};
    use resources::Weighed;
    use environment::CubeImage;
    use in_light::SpecularChain;
    #[cfg(test)]
    use in_light::filtered_chain;
    use in_base::run_test_read_hook;
    use r_object_scene::render::inputs::view_focus;

    pub mod bloom;
    pub mod environment;
    pub mod in_light;
    pub mod kept_skies;
    pub mod light_box;
    pub mod lightgrid;
    pub mod nv12;
    pub mod post;
    pub mod voxel_field;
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
