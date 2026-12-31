//! Process setup for the suites that draw pictures.

extern "C" fn mark() {
	crate::testing::mark();
	// Leave room for setup, comparisons and small draws to overlap. The full-size pictures
	// already draw one at a time, so only one more thread needs to prepare the next one.
	let threads = match env!("CARGO_PKG_NAME") {
		"r-object-tests-recorded" => "2",
		"r-object-tests-docs" | "r-object-test-kit" => "8",
		_ => "6",
	};
	for (key, value) in [("RUST_TEST_THREADS", threads), ("R_OBJECT_MEMORY_HINTS", "small")] {
		if std::env::var_os(key).is_none() {
			// SAFETY: this runs before main, as in testing::mark, before other threads read the environment.
			unsafe { std::env::set_var(key, value) };
		}
	}
}
// SAFETY: each section is the platform's list of `extern "C" fn()` run before `main`; `mark` needs nothing `main` sets up
#[used]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
#[cfg_attr(target_vendor = "apple", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(not(any(windows, target_vendor = "apple")), unsafe(link_section = ".init_array"))]
static MARK: extern "C" fn() = mark;
