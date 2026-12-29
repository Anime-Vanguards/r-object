# rbx_binary

This is rbx_binary 3.0.1 from crates.io (MIT) with one change, and without its tests and its text format. The counts and
lengths inside a chunk are the file's own claims, and the crate reserves memory for them before it reads: one damaged byte
in a small place could ask for gigabytes, or end the program. Here no more is reserved than what is left of the chunk can
fill; what is read, and what is refused, stays the same. The changes are in `src/core.rs` (`RbxChunkReadExt`) and
`src/deserializer/state.rs`. The rest of this file is the crate's own.

r-object also builds with the crate from crates.io, as every program that depends on r-object does: Cargo takes a `[patch]`
only from the workspace it builds.

[![rbx_binary on crates.io](https://img.shields.io/crates/v/rbx_binary.svg)](https://crates.io/crates/rbx_binary)
[![rbx_binary docs](https://img.shields.io/badge/docs-docs.rs-orange.svg)](https://docs.rs/rbx_binary)

More details about this crate are available on [the rbx-dom GitHub](https://github.com/rojo-rbx/rbx-dom#readme).

Implementation of Roblox's binary model formats, rbxm and rbxl, for the rbx-dom ecosystem.

## Coverage

rbx_binary supports all property types from [`rbx_types`](https://crates.io/crates/rbx_types). It currently embeds a reflection database which contains a list of classes, properties, their types, and other information. In the event that this database is outdated, some issues may come up.

These are mostly harmless, but they may include:
	- Properties being serialized under the wrong name
	- Properties having the incorrect default

Additionally, data types newer than the current release of rbx_binary cannot be (de)serialized.

In all of these cases, an update is needed for this crate.