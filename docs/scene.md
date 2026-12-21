# Edit and render a scene offline

Run `r-object scene` in a directory with your model files. It starts with an empty model. Send one UTF-8 JSON object per line on stdin. Each line gets one flushed JSON object on stdout, in order. Closing stdin ends the process and discards unsaved edits.

For example, send these lines in a fresh session to draw a red block and identify it at the centre pixel.

```jsonl
{"op":"create","class":"Part","name":"Block"}
{"op":"set","id":1,"property":"Color","value":[1,0,0]}
{"op":"render","file":"block.png","width":256,"height":256,"view":"front"}
{"op":"pick","x":128,"y":128}
{"op":"save","file":"block.rbxm"}
```

The replies arrive as each operation completes.

```jsonl
{"ok":{"id":1}}
{"ok":null}
{"ok":null}
{"ok":{"id":1}}
{"ok":null}
```

Check for the **presence** of `ok`. An error has only `error`, a diagnostic string whose wording may change. A bad line, invalid edit or failed load leaves the current document and last successful pick image intact. The next line is a new request.

## Operations

Use the exact field and class names below. Unknown operations and extra fields are errors. IDs are positive integers assigned in order, starting at 1. They survive name changes and saves. A successful load replaces the document and assigns fresh IDs in tree order. Never reuse IDs across loads or processes.

| `op` | Other request fields | Value of `ok` |
| --- | --- | --- |
| `create` | `class`, optional `name` (defaults to class), optional `parent` ID (defaults to the model root or a place’s Workspace) | `{"id":1}` |
| `set` | `id`, `property`, `value` | `null` |
| `get` | `id`, `property` | `{"value":…}` including the class default for an unset property |
| `find` | `name`, exact and case sensitive, throughout the document | `{"ids":[1,3]}` in ID order, or `{"ids":[]}` |
| `load` | `file` | `{"count":2}` with the number of instances |
| `save` | `file` | `null` |
| `render` | `file`, integer `width` and `height` in 1–2048, optional `view` | `null` |
| `pick` | integer `x` and `y`, zero-based from the top left | `{"id":1}` for the frontmost part or `{"id":null}` for no part |

A render writes a PNG with the usual sky and [camera preset](render.md#cameras-and-views). Choose `default` (the default), `iso`, `front`, `back`, `left`, `right`, `top` or `bottom`. The process keeps one renderer, including its device, pipelines and asset caches, across edits. Picking reads the last render’s [part IDs](render.md#output-files-and-pixel-ids) in memory. A successful create, set or load requires a fresh render before picking. Out-of-bounds pixels are errors.

## Classes and values

Create a `Folder`, `Model`, `Part`, `WedgePart`, `CornerWedgePart`, `PointLight`, `SpotLight` or `SurfaceLight`. A light needs a suitable parent to appear. Loaded files can contain other classes. The editable subset uses [playback values](playback.md).

- All instances have `Name` (up to 256 UTF-8 bytes without control characters when writing), and read-only `ClassName` and `Parent` (ID or `null` at the root).
- Parts have `Position` as `[x,y,z]` in studs, preserving rotation, and `CFrame` as the position followed by the nine rotation entries in row order, all in one array. Coordinates are within ±1,000,000. `Size` is three dimensions in 0.001–2048 studs.
- `Material` and a Part’s `Shape` take numeric Material and PartType enum values. `Transparency` and `Reflectance` are numbers in 0–1. `Anchored` and `CastShadow` are booleans.
- Parts and lights have `Color` as three sRGB numbers in 0–1. Part colours are stored at byte precision. Lights also have `Brightness` (0–1000), `Range` (0–120), `Enabled` and `Shadows` (booleans).

## Files and limits

Use a plain file name in the launch directory, with a lowercase extension. Model and place files use `.rbxm` or `.rbxl` for binary and `.rbxmx` or `.rbxlx` for XML. Images use `.png`. Writes replace the destination atomically. Save to a new name to preserve the original. Saving re-encodes the loaded document and can omit data the reader does not understand.

The process accepts up to 64 KiB per request including its newline, 32 MiB per model or place file, 16,384 instances and 64 levels of nesting. Use trusted local files as for an ordinary offline render. The renderer can read local assets and cached content. It starts no service, makes no downloads and runs no scripts. Rendering a scene that needs the external GUI renderer is unsupported.
