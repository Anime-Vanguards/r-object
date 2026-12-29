# rbx_dom_weak

This is rbx_dom_weak 4.2.0 from crates.io (MIT) with two changes, and without its tests. `WeakDom` can be cloned: the
clone has the same instances under the same referents, each shared with the original (`Arc`) until one of the two changes
it. A clip's threads each change a copy of the place, and only the changed instances take memory again. The changes are
in `src/dom.rs` and the `Clone` of `src/instance.rs`. The rest of this file is the crate's own.

An instance's `properties` are a `Properties` (`src/properties.rs`): a `UstrMap` as before, with each value behind an `Arc`.
Reading a document gives an instance the value another one has under that name when the two are the same bit for bit (the
first and the last one met of each name are looked at), and a value is an instance's own once it is handed out for writing
(`get_mut`, `iter_mut`). It has the map's methods, so programs build with either, but for `extract_if` and a `retain` whose
closure writes. `RBX_DOM_WEAK_SHARED_VALUES=off`: every instance has its own values.

r-object also builds with the crate from crates.io, as every program that depends on r-object does: Cargo takes a `[patch]`
only from the workspace it builds. A copy of a place is then a whole second one. Such a program shares instances too with
`rbx_dom_weak = { git = "<r-object's repository>", rev = "<the same>" }` in the `[patch.crates-io]` of its own workspace.

[![rbx_dom_weak on crates.io](https://img.shields.io/crates/v/rbx_dom_weak.svg)](https://crates.io/crates/rbx_dom_weak)
[![rbx_dom_weak docs](https://img.shields.io/badge/docs-docs.rs-orange.svg)](https://docs.rs/rbx_dom_weak)

More details about this crate are available on [the rbx-dom GitHub](https://github.com/rojo-rbx/rbx-dom#readme).

Weakly-typed implementation of Roblox's DOM, used for representing instances in external tools.

## Coverage
Because rbx_dom_weak is weakly-typed, it doesn't need to be updated when new instances are added to Roblox. It does, however, have to be updated when new datatypes like `Vector3int16` are added.