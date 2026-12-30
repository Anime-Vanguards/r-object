//! The crate r-object-tests-scene, a part of r-object's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).
#![cfg(test)]
#![allow(unexpected_cfgs)]

pub use r_object_base::output;
pub use r_object_video::{audio, job, video};

pub mod mp4 {
    pub use r_object_base::mp4::*;

    mod tests;
}

pub mod render {
    pub use r_object_render::render::{Background, Renderer, ViewRequest, test_gpu};
    pub use r_object_effects::render::{beams, guis, particles};
    pub use r_object_scene::render::{camera, materials};

    pub mod chrome {
        #[cfg(test)]
        pub use r_object_effects::render::chrome::*;
        #[cfg(test)]
        mod tests;
        #[allow(unused_imports)]
        pub(crate) use std::sync::Arc;
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::guis::in_scene::Gui;
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_effects::render::guis::{GuiKey, Members};
        #[allow(unused_imports)]
        pub(crate) use std::collections::HashSet;
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::chrome::Timing;
    }
}
pub mod scene {
    #[cfg(test)]
    pub use r_object_scene::scene::*;
    pub mod adornments {
        #[cfg(test)]
        pub use r_object_scene::scene::adornments::*;
        #[cfg(test)]
        pub use r_object_scene::scene::adornments::SELECTION_SURFACE_ADDS;
        #[cfg(test)]
        pub use r_object_scene::scene::adornments::XRAY;
        #[cfg(test)]
        mod tests;
    }
    pub mod bones {
        #[cfg(test)]
        pub use r_object_scene::scene::bones::*;
        #[cfg(test)]
        mod tests;
    }
    pub mod chrome {
        #[cfg(test)]
        pub use r_object_scene::scene::chrome::*;
        #[cfg(test)]
        pub use r_object_playback::scene::chrome::in_playback;
        #[cfg(test)]
        pub(crate) mod tests;
        pub use r_object_playback::scene::chrome::in_playback::read;
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::load::Document;
        #[allow(unused_imports)]
        pub(crate) use rbx_dom_weak::types::Variant;
        #[allow(unused_imports)]
        pub(crate) use crate::scene::props;
    }
    pub mod collision {
        #[cfg(test)]
        pub use r_object_scene::scene::collision::*;
        #[cfg(test)]
        mod tests;
        #[allow(unused_imports)]
        pub(crate) use std::sync::Arc;
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::{Geometry, Part, Scene};
        #[allow(unused_imports)]
        pub(crate) use rbx_dom_weak::types::SharedString;
        #[allow(unused_imports)]
        pub(crate) use glam::Vec3;
    }
    pub mod constraints {
        #[cfg(test)]
        pub use r_object_scene::scene::constraints::*;
        #[cfg(test)]
        mod tests;
    }
    #[cfg(test)]
    mod docs_light_tests;
    #[cfg(test)]
    mod documented_tests;
    pub mod extract {
        #[cfg(test)]
        pub use r_object_extract::scene::extract::*;
        #[cfg(test)]
        mod reuse_tests;
    }
    pub mod guis {
        #[cfg(test)]
        pub use r_object_extract::scene::guis::*;
    }
    pub mod legacy {
        #[cfg(test)]
        pub use r_object_extract::scene::legacy::*;
    }
    pub use r_object_extract::scene::live;
    pub mod load {
        #[cfg(test)]
        pub use r_object_scene::scene::load::*;
        #[cfg(test)]
        mod tests;
    }
    pub mod playback {
        #[cfg(test)]
        pub use r_object_playback::scene::playback::*;
        #[doc(hidden)]
        pub mod in_tests_scene;
        pub mod live {
            #[cfg(test)]
            pub use r_object_playback::scene::playback::live::*;
            #[cfg(test)]
            mod zoom_tests;
            #[cfg(test)]
            #[allow(unused_imports)]
            pub(crate) use r_object_scene::scene::load::Document;
            #[cfg(test)]
            #[allow(unused_imports)]
            pub(crate) use r_object_playback::scene::playback::{Paths, Playback, StateEvents};
            #[allow(unused_imports)]
            pub(crate) use rbx_dom_weak::types::Variant;
        }
        #[cfg(test)]
        mod moments;
        #[cfg(test)]
        mod tests;
        pub(crate) use crate::scene::playback::in_tests_scene::drawn_scene;
        #[cfg(test)]
        pub(crate) use anyhow::Result;
        #[allow(unused_imports)]
        pub(crate) use glam::{Affine3A, Quat, Vec3};
        #[allow(unused_imports)]
        pub(crate) use std::collections::BTreeMap;
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_playback::scene::playback::live::{Changes, LiveState};
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::load::Document;
        #[allow(unused_imports)]
        pub(crate) use rbx_dom_weak::types::{Ref, Variant};
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::Scene;
        #[cfg(test)]
        #[allow(unused_imports)]
        pub(crate) use r_object_scene::scene::trails::TrailPoint;
        #[allow(unused_imports)]
        pub(crate) use crate::scene::props;
    }
    pub mod terrain {
        #[cfg(test)]
        pub use r_object_scene::scene::terrain::*;
        #[cfg(test)]
        pub use r_object_playback::scene::terrain::live;
    }
    #[cfg(test)]
    pub use r_object_extract::scene::typed_delta;
    pub use r_object_playback::scene::playback::Playback;
}

pub use r_object_base::testing;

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
