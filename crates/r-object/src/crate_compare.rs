//! The crate r-object-compare, a part of r-object's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).
#![allow(unexpected_cfgs)]

pub use r_object_base::apng;
pub use r_object_base::budget;
pub use r_object_base::clean;
pub mod cost {
    pub use r_object_scene::cost::cull;
    pub use r_object_scene::cost::in_draw;
    pub use r_object_scene::cost::in_scene;
    pub use r_object_scene::cost::meshes;
}
pub use r_object_base::in_base;
pub mod job {
    pub use r_object_scene::job::in_scene;
    #[allow(unused_imports)]
    pub(crate) use r_object_scene::job::in_scene::{NamedView, preset_views};
}
pub use r_object_scene::lod;
pub use r_object_base::mixer_rules;
pub use r_object_base::mp4;
pub use r_object_base::nvenc;
pub use r_object_scene::output;
pub use r_object_base::par;
pub use r_object_scene::quality;
pub mod render {
    pub use r_object_scene::render::*;
    pub use r_object_scene::render::analysis::*;
    pub use r_object_scene::render::in_scene::{Background, ViewRequest};
}
pub mod scene {
    pub use r_object_scene::scene::*;
    pub mod chrome {
        pub use r_object_scene::scene::chrome::*;
        pub use r_object_playback::scene::chrome::in_playback;
        pub use r_object_playback::scene::chrome::in_playback::read;
    }
    pub mod extract {
        pub use r_object_extract::scene::extract::*;
    }
    pub mod guis {
        pub use r_object_extract::scene::guis::*;
    }
    pub mod legacy {
        pub use r_object_extract::scene::legacy::*;
    }
    pub use r_object_extract::scene::live;
    pub mod playback {
        pub use r_object_playback::scene::playback::*;
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::playback::in_scene::skewed;
    }
    pub mod terrain {
        pub use r_object_scene::scene::terrain::*;
        pub use r_object_playback::scene::terrain::live;
    }
    pub use r_object_extract::scene::typed_delta;
    pub use r_object_playback::scene::playback::Playback;
}
pub use r_object_base::script;
pub mod service {
    pub use r_object_base::service::http;
    pub use r_object_base::service::in_base;
    pub use r_object_base::service::token;
    #[allow(unused_imports)]
    pub(crate) use r_object_base::service::in_base::build_id;
}
pub mod studio;
pub use r_object_base::testing;
pub mod video {
    pub use r_object_playback::video::in_playback;
}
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
