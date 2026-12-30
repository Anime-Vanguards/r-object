//! Geometry and shaders for effects. No frame, scene preparation or GUI rasterizer is needed here.
pub use r_object_base::{in_base, par, testing};
pub use r_object_scene::{output, quality, scene};

pub mod render {
    pub use r_object_gpu::render::{pipelines, resources};
    pub use r_object_scene::render::{camera, culling, distance_lod, inputs as voxel_field};
    pub mod beams;
    pub mod gui_pass;
    pub mod particles;
    pub mod trails;

    #[cfg(test)]
    mod recorded_beam_tip_tests;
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
