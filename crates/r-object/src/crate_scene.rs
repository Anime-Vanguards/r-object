//! The crate r-object-scene, a part of r-object's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).
#![allow(unexpected_cfgs)]

pub use r_object_base::apng;
pub use r_object_base::budget;
pub use r_object_base::clean;
pub mod cost {
    pub mod cull;
    #[doc(hidden)]
    pub mod in_draw;
    pub mod in_scene;
    pub mod meshes;
    #[allow(unused_imports)]
    pub(crate) use crate::render::camera::Camera;
    #[allow(unused_imports)]
    pub(crate) use crate::cost::cull::{Culler, world_box};
    #[allow(unused_imports)]
    pub(crate) use crate::cost::in_scene::FORCEFIELD;
    #[allow(unused_imports)]
    pub(crate) use crate::scene::{Geometry, Part};
    #[allow(unused_imports)]
    pub(crate) use crate::cost::meshes::Meshes;
    #[allow(unused_imports)]
    pub(crate) use crate::scene::extract::mesh_type;
}
pub use r_object_base::in_base;
pub mod job {
    #[doc(hidden)]
    pub mod in_scene;
    #[allow(unused_imports)]
    pub(crate) use crate::render::in_scene::{Background, ViewRequest};
    #[allow(unused_imports)]
    pub(crate) use crate::render::camera::CameraSpec;
    #[allow(unused_imports)]
    pub(crate) use anyhow::bail;
}
pub mod lod;
pub use r_object_base::mixer_rules;
pub use r_object_base::mp4;
pub use r_object_base::nvenc;
pub mod output {
    pub use r_object_base::output::*;
    mod in_scene;
    pub use in_scene::*;
}
pub use r_object_base::par;
pub mod quality;
pub mod render {
    pub mod camera;
    pub mod inputs;
    pub mod culling;
    pub mod content;
    use content::{content_key_checked, names_local_file};
    pub mod composite {
        use crate::scene::character::Composite;
        pub mod in_draw;
    }
    pub mod r_interface {
        mod in_scene;
        pub use in_scene::*;
    }
    #[doc(hidden)]
    pub mod analysis;
    pub use in_base::distance_lod;
    pub mod clouds;
    use scene_scale::WHITE_RADIANCE as SKY_RADIANCE;
    pub mod texels {
        mod in_scene;
        pub use in_scene::*;
    }
    pub mod post {
        mod in_scene;
        pub use in_scene::*;
    }
    mod head;
    pub use head::classic_head_material;
    mod layers;
    pub use layers::Layers;
    mod lod_view;
    pub use lod_view::LodView;
    pub mod beams {
        mod in_scene;
        pub use in_scene::*;
    }
    pub mod trails {
        mod in_scene;
        pub use in_scene::*;
    }
    #[doc(hidden)]
    pub mod wang_index;
    #[doc(hidden)]
    pub mod surface_atlas;
    #[doc(hidden)]
    pub mod plastic_grain;
    #[doc(hidden)]
    pub mod own_sky;
    #[doc(hidden)]
    pub mod own_art;
    #[doc(hidden)]
    pub mod organic_noise;
    pub mod environment {
        pub use in_scene::*;
        #[doc(hidden)]
        pub mod in_scene;
    }
    pub use r_object_base::render::in_base;
    #[doc(hidden)]
    pub mod in_scene;
    pub mod lightgrid {
        #[doc(hidden)]
        pub mod in_scene;
        #[allow(unused_imports)]
        pub(crate) use crate::scene::{Geometry, Part};
        #[allow(unused_imports)]
        pub(crate) use crate::scene::extract::mesh_type;
    }
    pub mod live_gpu {
        #[doc(hidden)]
        pub mod in_scene;
        #[allow(unused_imports)]
        pub(crate) use crate::scene::Part;
    }
    pub mod materials;
    pub mod scene_scale;
    pub mod particles {
        mod simulation;
        pub use simulation::*;
        #[doc(hidden)]
        pub mod in_scene;
        #[allow(unused_imports)]
        pub(crate) use crate::render::particles::in_scene::{NORMALS, emission_normal};
    }
    pub mod skinning {
        #[doc(hidden)]
        pub mod in_scene;
    }
    #[allow(unused_imports)]
    pub(crate) use crate::render::camera::CameraSpec;
    #[allow(unused_imports)]
    pub(crate) use crate::render::in_scene::SUN_SHADOWS;
}
pub mod scene;
pub use r_object_base::script;
pub mod service {
    #[doc(hidden)]
    pub use r_object_base::service::in_draw;
    pub use r_object_base::service::http;
    pub use r_object_base::service::in_base;
    pub use r_object_base::service::token;
}
pub use r_object_base::testing;
#[cfg(r_object_x264)]
pub use r_object_base::x264;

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
