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
WebGPU to no other page. Choose a file, or name one in the address:

| Parameter | Meaning |
|---|---|
| `model=<url>` | the `.rbxm`, `.rbxmx`, `.rbxl` or `.rbxlx` to show |
| `assets=<url>` | the folder its assets are in, a file per asset ID (`assets` by default) |
| `quality=<1-21>` | the Roblox graphics quality level; without it, everything at full detail |
| `scale=<number>` | canvas pixels per CSS pixel (the display's by default); lower is faster |
| `spin` | turns the camera |

Drag turns the camera, Shift or the right button moves it, the wheel zooms.

## In a page of your own

```js
import init, { Viewer, asset_id } from "./pkg/r_object_web.js";

await init();
const viewer = await Viewer.create(canvas);
viewer.load(new Uint8Array(await (await fetch("model.rbxm")).arrayBuffer()));

// what the model draws with; again until there is nothing new, as a texture pack names more
for (let wanted = viewer.wanted(); wanted.length; wanted = viewer.wanted()) {
	await Promise.all(wanted.map(async (uri) => {
		const got = asset_id(uri) && await fetch(`assets/${asset_id(uri)}`);
		if (got?.ok) viewer.provide(uri, new Uint8Array(await got.arrayBuffer()));
	}));
}

await viewer.ready;
const frame = () => { viewer.draw(); requestAnimationFrame(frame); };
frame();
```

`ready` settles once the browser has compiled the shaders. It starts on them as the viewer is made, side by side and without
holding the page up, so make the viewer first and fetch the model meanwhile. A frame drawn before `ready` waits for all of them,
one after another. `turn`, `zoom` and `pan` move the camera, `resize` follows the canvas and `set_quality` sets the quality level. `stats`
is the last frame's `RenderStats` as JSON.

## Assets

The module downloads nothing, reads no files and has no credentials. It says what a model needs (`wanted`) and the page
gives it (`provide`), so where assets come from is the page's to decide: normally files put beside it beforehand. Give a
model's assets before it is first drawn: a texture found missing is looked for again only half a minute later. A part whose
asset is missing draws without it, and `stats` names it under `missing`. Files of a Roblox install (`rbxasset://`) are never
there; r-object's own stand-ins draw in their place.

## How it compares

`fixtures/shapes.rbxmx` in Chrome and in `r-object render`, from one camera at 1264 x 625, neither with a Roblox install or
downloaded textures: 99.99 % of the pixels within 2/255 of each other, the largest difference 4/255 (2026-12-22).

Frames a second in Chrome with its limit on them taken off, 1280 x 720 window, NVIDIA RTX 3060 Ti, the camera turning around
parts of random shape, colour and material (2026-12-22):

| Parts | Triangles | Frames a second | Script a frame |
|---|---|---|---|
| 1,000 | 140,972 | 259-278 | 3.2-3.5 ms |
| 5,000 | 698,768 | 78-81 | 12 ms |
| 20,000 | 2,796,580 | 14-26, by where the camera is | 39-73 ms |

The page's thread is what limits them, not the GPU. Such a scene is the slow case: neighbouring parts that share a mesh and a
material are drawn together, and here none do. The module is 15.8 MB, 2.5 MB as Brotli sends it. On a first visit, with
nothing in the browser's cache, the first picture of `shapes.rbxmx` comes 3.0 s after the page opens and that of the 1,000
parts 3.5 s, most of it the browser compiling shaders (16-thread processor; files served from the same machine).

## Limits

- **Textures per shader.** A surface's pipeline binds 22 textures. WebGPU promises 16 and browsers give more on GPUs that
  have them; on one that does not, `Viewer.create` fails and says so.
- **One thread.** Everything a desktop spreads over its cores runs on the page's one. A frame's time goes by the number of
  draws, and loading a model holds the page up while it is prepared.
- **GUIs** (`BillboardGui`, `SurfaceGui`) are not drawn: r-interface is a program of its own.
- **Nothing is kept** between visits but what the browser caches of the files.
- Animation, particles and beams have not been tried in a browser yet.

## Licence

A page that serves the module distributes it: r-object's licence ([LICENSE](../LICENSE), GPL-2.0-or-later; binaries
GPL-3.0-or-later) asks for its source to be offered with it.
