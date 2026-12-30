# Repository layout

This page maps out the crates, tools, and directories in `r-object`.

- **`crates/r-object`** — The `r-object` CLI binary and library:
  - `scene/`: model loading, scene extraction, playback timelines, GUIs, and collision geometry.
  - `render/` and `shaders/`: the wgpu renderer and WGSL shaders.
  - `cost/`: draw-call, triangle, LOD, and occlusion estimation.
  - `service/`: the background render service and its client.
  - `viewport.rs`: the `r-object viewport-worker` JSON protocol for `ViewportFrame` rendering.
  - `studio/`: the Studio parity harness and calibration experiments.
- **Library crates** — Each has a manifest under `crates/` and a root in `crates/r-object/src/crate_<name>.rs`. The library exposes their code under the same `r_object::` paths. See [moved-files.md](moved-files.md) for individual files.
  - `r-object-base` builds alongside `r-object-assets`. Base owns PNG encoding, atomic writes, script input, checkout and state paths. The two crates share the store directory rules. Scene configures the asset store. The facade locates r-engine and records scripts.
  - `-scene` and `-gpu` build side by side. Scene owns CPU descriptions, including bounds, instances and playback changes. GPU owns the device, pooled resources, vertex formats and shared pipeline layouts.
  - `-draw`, `-light`, `-effects` and `-gui` are independent. Draw prepares geometry and materials. Light builds the light grid and environment. Effects owns particles, ribbons and the GUI shaders. GUI owns layout, rasterization, uploads and r-interface. `-render` assembles the prepared frame and passes each atlas binding and cell offset to the shader pass.
  - `-playback`, `-extract` and `-calibrate-scenes` all build on scene. `-live` combines playback and extraction. `-calibrate` and `-compare` share experiment descriptions and measurements. The facade resolves experiment names and supplies the renderer.
  - `-cost`, `-compare`, `-video` and `-service` can build independently of each other and of `wgpu`. Scene owns the CPU kernels shared by costing and drawing. The renderer implements `ImageRenderer` for the views that cost and comparison need. Video owns the job data, encoding helpers and audio. Service owns the request loop and device lifetime policy.
  - The top-level crate connects jobs, the viewport worker, the native video pipeline and the service backend. On Windows it connects the cost model to the Studio session for `cost --check`.
- **`crates/r-object-test-kit`, `crates/r-object-tests-*`** — Unit tests that need several layers, and what they share.
  - The live and terrain tests run in `-live`. They share `studio/mcp/base64.rs` with the capture client to encode playback actions. Only the tests need `-effects` for beams and particles.
  - `-tests-scene` runs the playback, scene reuse and MP4 tests that need `-video`. The session tests run in `r-object` and compare pixels with an ordinary file job.
  - To run every scene test, use `cargo test --profile iter --lib -- scene:: --test-threads=1` from the workspace root. Selecting only `-p r-object-tests-scene` leaves out the tests that live with their implementations.
- **`crates/r-object/examples/tools`** — Diagnostic and probe utilities (scans, dumps, one-off renders) grouped into a single example binary so Cargo compiles and links them once instead of once per tool. Run `cargo run -p r-object --release --example tools` to list available tools, or pass `-- <tool> [args]` to run one. To add a tool, create a file with a `pub fn main()` reading `std::env::args()` and register it in `main.rs`.
- **`crates/r-object-web`** — The renderer as a WebAssembly module that draws on a page's canvas with WebGPU, with a demo page ([web.md](web.md)). It is a workspace of its own, outside the root one.
- **`crates/r-object-mesh`** — Roblox mesh decoder covering FileMesh versions 1.00–7.00 (including Draco-compressed meshes) and union mesh data.
- **`crates/r-object-image`** — Texture decoder supporting PNG, JPEG, WebP, GIF, BMP, TGA, DDS, and KTX2 (with zstd and BCn block compression).
- **`crates/r-object-assets`** — Content URI resolution (`rbxasset://`, `rbxassetid://`, asset URLs, local files), HTTP downloads, the disk cache and shared content store, Roblox install detection, and authentication ([assets.md](assets.md)).
- **`crates/r-object-archive`** — Roblox archive (`.rbx`) reader and writer: the ZIP container, the manifest, digests, and turning the scene inside into a standalone `.rbxl` or `.rbxm` ([archives.md](archives.md)). It has no DOM and depends on no Roblox library, so other tools can put it in front of the parser they already use.
- **`tools/`** — Python measurement and analysis scripts (requires `numpy`, `scipy`, `Pillow`, and `opencv-python`; `tools/perf_suite.py` also uses `psutil` and `pywin32`), cost and occlusion probes for the capture Studio, and `tools/perf-sampler` (a standalone Windows sampling profiler workspace).
- **`vendor/x264`** — Entry points and build script for the optional in-process x264 H.264 encoder ([building.md](building.md)).
- **`fixtures/`** — Small hand-built test models and scripts.
- **`docs/`** — Documentation and the rendered media in `docs/media/` shown in the README.
