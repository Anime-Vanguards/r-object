//! The crate r-object-gui, a part of r-object's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

pub use r_object_base::apng;
pub use r_object_base::budget;
pub use r_object_base::clean;
pub mod cost {
    pub use r_object_scene::cost::in_scene;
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
    pub use r_object_scene::render::camera;
    pub mod environment {
        pub use r_object_scene::render::environment::in_scene;
        pub use in_scene::{moon_direction, sun_direction};
    }
    pub mod gpu {
        pub use r_object_base::render::in_base::own_loader_settings;
    }
    #[doc(hidden)]
    pub mod gui_files;
    #[doc(hidden)]
    pub mod gui_fit;
    #[doc(hidden)]
    pub mod gui_letters;
    pub use r_object_base::render::in_base;
    pub use r_object_scene::render::in_scene;
    pub mod lightgrid {
        pub use r_object_scene::render::lightgrid::in_scene;
    }
    pub mod live_gpu {
        pub use r_object_scene::render::live_gpu::in_scene;
    }
    pub use r_object_scene::render::materials;
    pub mod particles {
        pub use r_object_scene::render::particles::in_scene;
    }
    pub mod r_interface;
    pub mod skinning {
        pub use r_object_scene::render::skinning::in_scene;
    }
    #[allow(unused_imports)]
    pub(crate) use anyhow::anyhow;
    #[allow(unused_imports)]
    pub(crate) use r_object_base::render::in_base::run_test_read_hook;
}
pub mod scene {
    pub use r_object_scene::scene::*;
    pub mod extract {
        pub use r_object_scene::scene::extract::in_scene;
        pub use r_object_scene::scene::extract::mesh_type;
    }
    pub mod guis {
        pub use r_object_scene::scene::guis::in_scene;
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::guis::in_scene::{GuiDom, Laid, local_file_from_uri};
    }
    pub mod legacy {
        pub use r_object_scene::scene::legacy::in_scene;
    }
    pub mod playback {
        pub use r_object_scene::scene::playback::in_scene;
    }
}
pub use r_object_base::script;
pub mod service {
    pub use r_object_base::service::http;
    pub use r_object_base::service::in_base;
    pub use r_object_base::service::token;
}
pub use r_object_base::testing;
#[cfg(r_object_x264)]
pub use r_object_base::x264;
#[allow(unused_imports)]
pub(crate) use r_object_base::in_base::private_std_handles;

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
