//! The crate r-object-video, a part of r-object's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).

pub use r_object_base::apng;
pub mod audio;
pub use r_object_base::budget;
pub use r_object_base::clean;
pub use r_object_base::in_base;
pub mod lint;
pub use r_object_scene::lod;
pub use r_object_base::mixer_rules;
pub use r_object_base::mp4;
pub use r_object_base::nvenc;
pub use r_object_scene::output;
pub use r_object_base::par;
pub use r_object_scene::quality;
pub use r_object_scene::render;
pub mod scene {
    pub use r_object_scene::scene::*;
    pub mod chrome {
        pub use r_object_scene::scene::chrome::*;
        pub use r_object_playback::scene::chrome::in_playback;
        pub use r_object_playback::scene::chrome::in_playback::read;
    }
    #[cfg(test)]
    pub use r_object_extract::scene::extract;
    pub mod playback {
        pub use r_object_playback::scene::playback::*;
    }
    pub mod terrain {
        pub use r_object_scene::scene::terrain::*;
        pub use r_object_playback::scene::terrain::live;
    }
    pub use r_object_playback::scene::playback::Playback;
}
pub use r_object_base::script;
pub use r_object_base::testing;
pub mod video {
    mod in_video;
    pub use in_video::*;
}
#[cfg(r_object_x264)]
pub use r_object_base::x264;
#[allow(unused_imports)]
pub(crate) use r_object_base::in_base::{available_memory, process_commit, release_free_memory, say};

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
