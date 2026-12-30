//! The crate r-object-service, a part of r-object's library. Its modules are the files beside this one, and the modules of the
//! crates below it stand here under the same paths, so `crate::a::b` in a file means what it always meant. A new module inside
//! one of these goes into its parent's file, a new one beside them goes here and, for other crates, into theirs (lib.rs: the package's).
#![allow(unexpected_cfgs)]

pub use r_object_base::{budget, in_base};
pub use r_object_scene::output;
#[cfg(test)]
pub use r_object::{job, render, scene, video};
#[cfg(not(test))]
pub use r_object_scene::render;
pub mod service;
pub use r_object_base::testing;
#[allow(unused_imports)]
pub(crate) use r_object_base::in_base::{CALLER_SETTINGS, Caller, available_memory, for_caller, process_commit, release_free_memory, say, worker_threads};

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
