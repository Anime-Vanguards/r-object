//! Live updates combine playback and extraction without either depending on the other.

mod render {
    pub use r_object_scene::render::camera;
    #[cfg(test)]
    pub use r_object_effects::render::{beams, particles};
    #[cfg(test)]
    pub use r_object_scene::render::materials;
}
pub mod scene {
    pub use r_object_scene::scene::*;
    pub use r_object_extract::scene::{extract, guis, legacy};
    pub mod live;
    pub use r_object_extract::scene::made;
    pub mod playback {
        pub use r_object_playback::scene::playback::*;
        #[cfg(test)]
        mod in_tests_scene;
        #[cfg(test)]
        pub(crate) use in_tests_scene::drawn_scene;
        pub(crate) use r_object_playback::scene::playback::live::{Changes, FileOverlay, FileReads, LiveState};
    }
    pub mod terrain {
        pub use r_object_scene::scene::terrain::*;
        pub use r_object_playback::scene::terrain::live;
        pub(crate) use r_object_playback::scene::terrain::live::LiveTerrain;
        #[cfg(test)]
        pub(super) mod tests;
    }
    pub mod typed_delta;
    pub use r_object_playback::scene::playback::Playback;
}
// The terrain tests use the capture client's encoder to write playback actions.
#[cfg(test)]
mod studio {
    pub(crate) mod mcp {
        mod base64;
        pub(crate) use base64::base64_encode;
    }
}

#[cfg(test)]
use r_object_base::testing;
mod video {
    pub use r_object_playback::video::in_playback::{CameraKey, default_camera_cframe, track_camera};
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
