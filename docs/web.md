# r-object in a web page

`crates/r-object-web` is r-object's renderer compiled to WebAssembly. It draws a Roblox model on a `<canvas>` with the
visitor's own GPU through WebGPU, frame after frame. The server only hands out files: the page, the module, the models and
their assets.

It is an early port. What works and what does not is [below](#limits).

## Building

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129 --locked
cd crates/r-object-web
cargo build --lib --release --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir www/pkg target/wasm32-unknown-unknown/release/r_object_web.wasm
```

`wasm-bindgen`'s version has to be the crate's exactly. `--profile iter` in place of `--release` builds faster and draws
slower (the module is then in `target/wasm32-unknown-unknown/iter`). No C compiler is needed: `zstd/` stands in for the
`zstd` crate with [ruzstd](https://github.com/KillingSpark/zstd-rs), in this build alone.

The crate is a workspace of its own, so that its dependency patch and profiles never reach r-object's native builds.

## The demo page

Serve `crates/r-object-web/www` with any static file server and open it over `https://` or on `localhost`; browsers give
WebGPU to no other page. Models it can open by name go in `www/models/`, and their assets in `www/assets/`, a file per asset
ID without an extension. Choose a file of your own, or name one in the address:

| Parameter | Meaning |
|---|---|
| `model=<path>` | the `.rbxm`, `.rbxmx`, `.rbxl` or `.rbxlx` to show, inside `models/` |
| `assets=<path>` | the folder its assets are in, inside `assets/` (`assets/` itself by default) |
| `quality=<1-21>` | the Roblox graphics quality level; without it, everything at full detail |
| `scale=<number>` | canvas pixels per CSS pixel, above 0 and 8 at most (the display's by default); lower is faster |
| `spin` | turns the camera |

Drag turns the camera, Shift or the right button moves it, the wheel zooms.

The address decides nothing else about where the page's requests go: a path that leaves its folder is refused before
anything is sent, requests carry no credentials and follow no redirect, and the assets of a file of your own always come from
`assets/`. A later choice of model stops the loading of the one before.

## In a page of your own

```js
import init, { Viewer, asset_id } from "./pkg/r_object_web.js";
import { Loader } from "./page.js";

await init();
const viewer = await Viewer.create(canvas);
const loader = new Loader(viewer, asset_id, { models: new URL("models/", import.meta.url), assets: new URL("assets/", import.meta.url) });
const missing = await loader.openNamed("model.rbxm");

const frame = () => { if (loader.whole) viewer.draw(); requestAnimationFrame(frame); };
frame();
```

`page.js` is the demo page's loading, a plain module of one file. `openNamed` and `openFile` resolve to a `Map` of the assets the
model goes without and why, or to `null` where a later choice took its place. A page that brings its files another way calls the
viewer itself: `load(bytes)`; then `wanted()`, which gives the content URIs the model needs, and `provide(uri, bytes)` for each,
again until `wanted()` is empty, as a texture pack names more; then `await viewer.ready`. `wanted()` gives an asset once, by one
of its names where the model has several. Such a page has to keep what comes for an earlier model from a later one, and to limit
what it downloads.

`draw` returns false while the model's meshes and textures are still on their way to the GPU: a browser says what the GPU has
finished only between a page's tasks, so past 256 MB of them the rest waits for the next call. Nothing new is shown until it
returns true.

`ready` resolves once the browser is through with compiling shaders ahead, which it starts as the viewer is made, side by side and
without holding the page up: make the viewer first and fetch the model meanwhile. It is a best effort. It resolves too where a
shader did not compile, and what every model needs is started on before the page has chosen a quality level, so `draw` may still
need one that is not there. `draw` does not wait for `ready`: it has the browser compile whatever is missing, one after another,
and holds the page up meanwhile.

`turn`, `zoom` and `pan` move the camera, `resize` follows the canvas and `set_quality` sets the quality level. `stats` is the last
frame's `RenderStats` as JSON, and `warnings` what of the model is not drawn as in Roblox, a line each.

## Assets

The module downloads nothing, reads no files and has no credentials. It says what a model needs (`wanted`) and the page
gives it (`provide`), so where assets come from is the page's to decide: normally files put beside it beforehand. An asset
given after a frame was drawn without it is in the next. `load` lets go of the model before and of its assets, and the next
one's are all asked for again. A part whose asset is missing draws without it, and `stats` names it under `missing`. Files of a
Roblox install (`rbxasset://`) are never there; r-object's own stand-ins draw in their place.

The demo page has one file for an asset ID, and `asset_id(uri)` gives that ID. It gives none for an asset pinned to a version
(`rbxassetid://42&version=1`) or for a thumbnail (`rbxthumb://`): those are other files than the asset's own, so the demo page
lists them as missing rather than draw the wrong picture. The module takes them like any other asset, each version as its own,
from a page that has files for them.

### How much a model may bring in

A small file can unpack to a large one, so what the module takes is measured by the sizes a file declares, before it is
unpacked. `load` throws for a model file past its limit and keeps the model before; `provide` throws for an asset past one, and
the model is drawn without it.

| | Downloaded (`page.js`, `LIMITS`) | Unpacked and decoded (the module) |
|---|---|---|
| The model's file | 256 MB | 512 MB |
| One asset | 64 MB | 128 MB |
| All of a model's assets | 512 MB | 1 GB |

**The model.** The four formats above are read, told by their bytes and not by the file's name; a Roblox archive (`.rbx`) is
refused, whatever it is called. A model has 200,000 instances at most and, as XML, 200 levels of them in one another. It is drawn
as 200,000 parts, lights and effects at most, which can be more than it has instances: an `Explosion` is five effects, a spring's
coil a hundred parts or more. The paths of those take 64 MB at most, each written out from the top of the file, so a long name
counts again for all that is under it, and for an effect the paths of all that holds it. The terrain of a recording is left out, and
`warnings` says so. These are checked before the scene is made. The names of the images and meshes its parts are drawn with take
64 MB at most too, a name counted again for every part it is on; `provide` counts those a texture pack names, and refuses the pack
that goes past it. None of this is proof against a file made to break the parser: one that does ends the module, and the page has
to be opened again.

**Images.** An image counts as RGBA8 with every level down to 1 x 1, whatever its file has, since that is what a GPU without its
format is given: 4096 x 4096 is 85 MB. Cube maps, arrays, volumes and sides past 8192 are refused before anything of them is decoded. A sky
whose six images would take more than 256 MB once they are of one size gives way to the default sky, and `stats` says so under
`missing`.

**Files that are two things.** A file can pass for an image and for a mesh. It counts as whichever takes more.

**Unions.** A union counts as 56 bytes a vertex and 4 an index, a plain solid mesh as if each of its corners were a vertex of its
own. One that comes in a model of its own, as Roblox delivers them, counts what that model's chunks unpack to as well. A union
whose mesh is in the model's file is held to the same: `load` throws where one takes more than 128 MB, or all of them more than
1 GB.

**Requests.** `page.js` has 6 under way at most and gives each a minute. A model may name 20,000 assets and ask for 5,000 files,
those that are not there and those a texture pack names included. A file is fetched once, whatever the model calls it, and all
that comes counts towards the 512 MB, also of a file that turns out too large.

**The GPU.** Uploads it has not finished stay within 256 MB: textures, meshes and all that r-object makes itself. What finds no
room is loaded by a later call of `draw`. A browser does not say how much memory the GPU has, so what it holds is counted too and
stays within 1.5 GB: every texture and mesh, with what is made of them, such as a union smoothed at another angle, a skinned mesh in
another pose or a truss of another length. What does not fit is left out of the frame, a skinned mesh drawn without its pose, and
`stats` says so under `missing`. What a frame is drawn into, and the lists of what it draws, are not in this: they go by the size of
the canvas and by the number of parts, which have limits of their own.

**The canvas.** A view is drawn at 8192 pixels a side at most, or what the GPU has if that is less, and at no more pixels than
4096 x 4096. A larger one, in `Viewer.create` or `resize`, is made smaller in its own shape.

**`zstd`.** A frame has 256 MB of output at most, and a window of no more than 8 MB or the room given for its output, whichever is
larger. An asset that arrives packed (gzip or zstd) is read up to
the limit for one asset, its window 8 MB at most, and is refused if what comes out is packed again.

## How it compares

`fixtures/shapes.rbxmx` in Chrome and in `r-object render`, from one camera at 1264 x 625, neither with a Roblox install or
downloaded textures: 99.99 % of the pixels within 2/255 of each other, the largest difference 4/255 (2026-12-24).

Frames a second in Chrome with its limit on them taken off, 1280 x 720 window, NVIDIA RTX 3060 Ti, the camera turning around
parts of random shape, colour and material (2026-12-25):

| Parts | Triangles | Frames a second | Script a frame |
|---|---|---|---|
| 1,000 | 140,972 | 336-382 | 2.4-2.7 ms |
| 5,000 | 698,768 | 97-99 | 10 ms |
| 20,000 | 2,796,580 | 20-24, by where the camera is | 41-49 ms |

The page's thread is what limits them, not the GPU. Such a scene is the slow case: neighbouring parts that share a mesh and a
material are drawn together, and here none do. The module is 16.9 MB, 2.2 MB as Brotli sends it. On a first visit, with
nothing in the browser's cache, the first picture of `shapes.rbxmx` comes 2.9-3.0 s after the page opens and that of the 1,000
parts 3.0-3.3 s, most of it the browser compiling shaders (16-thread processor; files served from the same machine).

## Limits

- **Textures per shader.** A surface's pipeline binds 22 textures. WebGPU promises 16 and browsers give more on GPUs that
  have them; on one that does not, `Viewer.create` fails and says so.
- **One thread.** Everything a desktop spreads over its cores runs on the page's one. A frame's time goes by the number of
  draws, and loading a model holds the page up while it is prepared.
- **GUIs** (`BillboardGui`, `SurfaceGui`) are not drawn: r-interface is a program of its own.
- **Nothing is kept** between visits but what the browser caches of the files.
- Animation and particles have not been tried in a browser yet.

## Licence

A page that serves the module distributes it: r-object's licence ([LICENSE](../LICENSE), GPL-2.0-or-later; binaries
GPL-3.0-or-later) asks for its source to be offered with it.
