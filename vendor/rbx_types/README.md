# rbx_types

This is rbx_types 3.2.0 from crates.io (MIT) with one change, and without its tests. The lengths inside an instance's
attributes are the file's own claims, and the crate reserves memory for them before it reads: one damaged byte in a small
place could ask for gigabytes, or end the program. Here memory grows with what is read; what is read, and what is refused,
stays the same. The change is in `src/attributes/reader.rs`. The rest of this file is the crate's own.

r-object also builds with the crate from crates.io, as every program that depends on r-object does: Cargo takes a `[patch]`
only from the workspace it builds.

[![rbx_types on crates.io](https://img.shields.io/crates/v/rbx_types.svg)](https://crates.io/crates/rbx_types)
[![rbx_types docs](https://img.shields.io/badge/docs-docs.rs-orange.svg)](https://docs.rs/rbx_types)

More details about this crate are available on [the rbx-dom GitHub](https://github.com/rojo-rbx/rbx-dom#readme).

rbx_types is a crate containing value types for interacting with Roblox.

rbx_types contains value types, which are generally evergreen and are added infrequently. These kinds of type are in scope for rbx_types:

- `Vector3`, Roblox's 3D vector type
- `NumberSequence`, a series of numbers on a timeline
- `BinaryString`, an opaque buffer of binary data
- More specialized data types representing specific `BinaryString` blobs

rbx_types will _not_ contain instance types. New instances are added to the platform all the time and have more complicated semantics.
