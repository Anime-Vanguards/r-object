# The cost optimization loop

`r-object cost` breaks every view's rendering cost down to individual Roblox instances, estimates the impact in phone frame milliseconds, suggests ranked edits, tests those edits in memory with visual diffs, and exports accepted changes as Lune scripts for your `.rbxl` place.

All JSON outputs include a schema version and use deterministic sorting and rounding so identical inputs produce byte-identical files and clean diffs.

Implementation: `crates/r-object/src/cost/` (`agent.rs`, `attribute.rs`, `pixels.rs`, `findings.rs`, `edits.rs`, `prices.rs`, `ids.rs`).

## End-to-end workflow

```sh
# 1. Measure all views for a phone target
r-object cost Map.rbxl --cameras cameras.json --preset phone --no-images --out out/map
# Writes: out/map/analysis.txt (start here), analysis.json, tree.json

# 2. Inspect a specific expensive instance across every view
r-object cost Map.rbxl --cameras cameras.json --preset phone --no-images --out out/map \
  --explain "Workspace.Map.Backdrop"

# 3. Test candidate edits in memory and check visual impact
r-object cost Map.rbxl --cameras cameras.json --preset phone --no-images --out out/map \
  --edits trials.json --look
# Writes: out/map/whatif.txt, whatif.json, look/<trial>/<view>.crop1.png ...

# 4. Export accepted edits and apply them to a copy of the place
r-object cost Map.rbxl --cameras cameras.json --preset phone --no-images --out out/map \
  --edits keep.json --export out/map/kit
lune run out/map/kit/edits/apply.luau Map.rbxl Map-cut.rbxl out/map/kit/edits/changes.json

# 5. Verify the patched place against a budget
r-object cost Map-cut.rbxl --cameras cameras.json --preset phone --no-images --out out/map-cut \
  --budget phone --fail-over-budget
```

Runs go through the warm render service, which renders each view at 1/3 phone resolution for pixel attribution. Evaluating 16 views of a large map takes a few seconds, each what-if trial takes roughly the same time, and `--look` adds two full-resolution renders per view.

## Choosing cameras

Always evaluate a representative set of player viewpoints rather than a single angle; the report tracks both the mean across views and the worst view.

| Option | Behavior |
|---|---|
| `--cameras FILE` | JSON array of named cameras: `[{"name", "eye": [x,y,z], "target": [x,y,z], "fov"}]` (or `"cframe"`). Best for walkable places where you know player vantage points. |
| `--paths N` | Gameplay cameras along `N` points of a map's enemy paths (near and far, 4 directions). |
| `--sweep N` | Eye-height cameras at the `N` densest spots (4 directions). |
| `--camera-from DIR` | Reuse the exact cameras from an earlier run. |

Note: `--grid STUDS` only generates top-down maps ([cost.md](cost.md)) and does not run the attribution loop.

## Target presets

- `--preset phone`: 2532 x 1170 px (844 x 390 pt at 3x) at graphics quality **2** (parts drawn to 800 studs; pass `--quality 4` for 1,600 studs with shadows and bloom still off). The phone GPU price was set while quality 2 left out parts past 300 studs, so GPU ms reads high where much stands between 300 and 800 studs (`unmodeled` says so).
- `--preset phone --size 960x540@1.25 --quality 5 --saved-quality 3` uses a 960 × 540 device screen and 768 × 432 GUI bounds for stills and timelines. A plain size without `@SCALE` keeps the phone's fixed screen. Studio sets the viewport for `--check`, so that option rejects an explicit scale.
- `--preset desktop` defaults to 1920 x 1080 px at graphics quality **21**. Match the player's window with `--size`, for example `--preset desktop --size 1280x720`. The camera and pixel counts use that window for both still views and timelines.
- Without `--preset`, `r-object` uses `--size` and `--quality` (or `--client-quality <1-10>`) and prices the frame with the calibrated phone model so baselines and the ranking of GPU-led findings change only when `--preset desktop` is requested. `analysis.json` records `quality.scale` (`"edit"` or `"client"`), `quality.clientLevel` (when client-scale), and `quality.viewDistance`.

For a phone screen with an explicit scale, `preset.mobile.dpiScale` gives device pixels per GUI pixel. Divide `preset.width` and `preset.height` by it to get the logical bounds. `--pixel-scale N` changes the sampling divisor (`preset.analysisScale`) alone. The optional `--saved-quality 0-10` records the saved setting in `preset.mobile.savedQuality` (0 means automatic) and requires an independent `--quality 1-21` for the actual render level. For example, use `1280x720@1.5` with saved 0 and render 8, or `1920x1080@2` with saved 10 and render 15. To estimate the render level from a slider bar instead, use `--client-quality` alone.

These screens include `work.screenDraws` where present, including in timeline frames. The model still uses phone prices for generic draws and triangles, with no separate charge for screen changes or rebuilds. No new phone timings were fitted. Mobile texture estimates count full mip chains at upload size, using ETC2, RGBA8 for eligible uncompressed images and twice RGBA8 for GUI images. The GUI rule comes from desktop measurements.

With `--no-pixels` or incomplete layer data, phone-priced reports set `fidelity.status` to `partial`, `gpuBasis` to `uncalibrated` and `gpuCalibrated` to false. The numeric fields keep their existing format. Missing GPU work and waits can lower the frame estimate.

At client quality levels, a beam or emitter can be too small to draw even inside the view distance. The model tests the diagonal of its box at the depth of its centre, as it does for a part. A stream or burst can still contribute triangles to the shared particle pass after its separate transparent draw disappears. Use the same field of view, camera position and quality level for both measurements.

When continuous emitters compete for room, each keeps at least two particles per second or its full rate if lower. This applies to still views and playback. A short-lived stream can be empty between births, so compare several cycles using recorded frame times. Bursts keep the requested count.

What Roblox renders at each graphics quality level under `Future` lighting (measured in Studio):

| Quality | Sun shadows | Local lights | Bloom |
|---|---|---|---|
| 1–5 | None | Voxel light grid (soft, no shadows, no per-pixel cost) | None |
| 6–8 | None | Voxel light grid | Faint |
| 10 | Short reach only | Voxel light grid | Faint |
| 12–14 | Soft | Voxel light grid | Full |
| 16–21 | Full | Per-pixel with shadows | Full |

The cost model enables sun shadows at quality 12+, per-pixel local lights at 16+, and bloom at 6+. It also leaves out the parts that are too far or too small at the quality level (800 studs at quality 2; [cost.md](cost.md)), and caps phone particle emission at an estimated 100 particles/s per emitter.

Only `--preset desktop` applies desktop pricing: its CPU ms is the time a desktop client's render CPU takes for the frame, from prices measured and fitted with Roblox's own `Stats.RenderCPUFrameTime` over 77 views of five maps and twelve recordings, played and held still, on one PC (3.2 % off a view and 3.1 % off half a second of a recording at the median, 4.1 % and 4.8 % where the map or recording is left out of the fit; `prices`, `fidelity.cpuFit`): about 1.04 ms whatever is drawn, 0.1 more under a sun or a moon with shadows, and more for each emitter and its particles, each beam and trail and each group of like parts in the view, whether a wall hides them or not, for each emitter that runs beside the view, for what occlusion culling tests (0.15 ms times the root of its millions of pixels), for each part in the place and each draw (0.9 us), and nothing for the world's triangles. In a timeline every part that moves takes 2.3 us, in the view or not, and every `Decal` or `Texture` on it 2 more. It holds the file's screen GUIs too, where it has a PlayerGui: 0.03 ms once any draws, 0.5 us a draw as any but 0.08 us one that looks like one of the two before it (the same picture, letters, corners of the same size), and 0.05 to 0.13 us a triangle by what it shows (a glyph has two); 8 % off at the median over 35 screens of a game, 3 % over grids of one kind; their draws and triangles stay out of a view's totals, as Roblox counts them apart. A `BillboardGui` or `SurfaceGui` in the view takes 0.7 us beside its draws and 0.09 us a triangle. So a wall in front of emitters and beams saves their draws, not their CPU time.

Desktop `gpuMs` estimates `Stats.RenderGPUFrameTime` at full clock on one fast card. The window costs 0.035 ms plus 0.090 ms per million pixels. `gpuSolidPass` adds 0.007 ms when solids draw and `gpuShadingPass` adds 0.0035 ms once per active kind of shading, shared across the view. The original map fit averaged 4.7 % error over 78 views at 1280 x 720, 5.3 % with one map left out and 6.9 % over 48 views at 1920 x 1080. With pricing recorded at `8cff11d8d8`, median error over ten recorded scenes was 7.7 % per frame (8,341 of 23,700 within 5 %) and 6.3 % per half second pooled across takes (139 of 335). A card with little to do can slow its clock and take several times as long. It stands beside `ms`, which holds CPU time alone (how much of the GPU a desktop frame waits for is not known: `gpuToFrame` `value: null`), and is `null` with `--no-pixels`. The preset also reports shader and overdraw work in `gpuUnits`, and ranks findings by combined CPU + `gpuUnits` share so GPU findings are not hidden behind smaller CPU savings. `analysis.json` includes `fidelity` and `unmodeled` sections on every preset so callers know which costs are calibrated versus unmodeled and what measurement settles each gap.

### Desktop estimates with earlier measurements

`python -I tools/cost_forecast.py request.json control.json` reports both the original
estimate and an optional estimate under measured conditions. Timings use
`rawMs` and `forecastMs` in milliseconds. Scene counts use `rawCounts` and
`forecastCounts`. Both arrays follow the input order.
The control must have been available **before** the requested start. Use the same
clock or frame sequence for both markers and leave time for processing. The caller
supplies those markers and identifies the session, machine and settings. Give each
launch a unique session ID and change the profile when the desktop setup changes.
JSON `null` in the control file leaves the estimate unchanged, with a reason.

For **render CPU**, use only incremental UI costs, such as a stationary panel minus
an empty screen, or a rebuilt panel minus the stationary one. Group related screens
under one family. An example request for two estimates

```json
{"metric":"uiCpu","profile":"desktop-1","session":"b","start":20,
 "family":"inventory","rawMs":[0.2,0.7]}
```

Use the latest completed session of the same benchmark, even if its viewport
size differed. Keep the hardware, graphics quality and benchmark protocol fixed.
Give one empty-frame reading per screen and round with the family that was
measured beside it. Some screens in the historical check also informed the
original prices. Test on independent screens before relying on the adjustment.

```json
{"profile":"desktop-1","session":"a","available":19,
 "blanks":[{"family":"hud","ms":1.90},{"family":"dialog","ms":1.92}]}
```

The earlier empty-screen median, excluding the target family, is 1.91 ms.
This is twice the 0.955 ms desktop reference used to price screens, so the
forecast is 0.4 and 1.4 ms. This assumes similar load across sessions.
Keep whole-frame costs, GPU estimates and waits out of this calculation.

For **GPU time with a fixed overlay**, supply the desktop game-only frame
estimates and the simulated cost of the overlay above a blank frame.

```json
{"metric":"overlayGpu","profile":"desktop-1","session":"b","start":80,
 "overlay":"sheet","gameMs":[0.25,1.0],"overlayMs":3.0}
```

Collect a separate opening control in this launch. Keep the camera still and
the overlay, resolution and quality identical. Use the same overlay ID only
when the drawn content and layout match. An abbreviated control

```json
{"profile":"desktop-1","session":"b","available":75,"overlay":"sheet",
 "onMs":[6,8,24],"offMs":[0.5,1.5]}
```

The measured premium is the difference of the two medians, 7 ms. The resulting
estimates are 7.25 and 8 ms. The game component stays unchanged. In the desktop
test the overlay covered the viewport 2,000 times. It ran for 30 sampled frames,
followed by five settling frames and 25 frames without the overlay. GPU clock
changes and interactions with the scene can still cause large errors. A zero
in either overlay window or in the selected CPU blanks keeps the raw estimate.
The historical tests establish the order of the measurements. They do not
establish that a running game could receive them in time.

For **GPU time at a measured graphics clock**, use the desktop full-clock
estimate of a whole frame. The following two estimates are alternatives for
the same instant on the reference card.

```json
{"metric":"clockGpu","profile":"desktop-1","session":"b","start":1000,
 "rawMs":[0.1,0.2]}
```

```json
{"profile":"desktop-1","session":"b","sampled":900,"available":910,
 "graphicsMHz":1890}
```

Use milliseconds on a common time axis for all three markers. Choose the most
recent positive graphics clock reading sampled more than 20 ms before the
start, in this session and profile. It must be at most 200 ms old and already
available when making the forecast. A missing, zero, late or stale reading
leaves the raw estimates in place. The interval covers a typical poll plus a
margin for aligning the host clock with the frame. It cannot guarantee that
the card keeps that frequency.

The estimates here become 0.15 and 0.30 ms. The factor is 2,835 MHz divided
by the measured clock with a minimum factor of one. Use the same hardware
as the desktop calibration. Do not combine this scaling with the measured
overlay correction or apply it directly to a difference. Predict each frame
before taking differences or medians. In two earlier blur tests this raised
the number of whole-frame medians within 5% from 62 to 69 of 93 and from
25 to 45 of 50. The second test still matched only 24 of 48 blur increments.
The host clock alignment was reconstructed after capture. Performance on
another card, changing loads or delayed readings can differ.

For **one GPU frame in a running session**, `recentGpu` uses five earlier
measurements paired with estimates of those same frames. It adds the median
of the five errors (measured minus predicted) to the current estimate and
floors the result at zero. Use the same camera stream, desktop settings and
overlay state throughout. Give each stream a new ID at a cut, seek or restart.
Use whole-frame estimates without other corrections.

An example request for frame 10

```json
{"metric":"recentGpu","profile":"desktop-1","session":"b","start":1000,
 "stream":"game","frame":10,"rawMs":[1.0]}
```

The control covers the seven preceding frames in order. The two most recent
frames establish continuity while their timings may still be pending.

```json
{"profile":"desktop-1","session":"b","available":999,"history":[
 {"frame":3,"stream":"game","rawMs":1,"measuredMs":0.97},
 {"frame":4,"stream":"game","rawMs":1,"measuredMs":1.24},
 {"frame":5,"stream":"game","rawMs":1,"measuredMs":1.06},
 {"frame":6,"stream":"game","rawMs":1,"measuredMs":1.05},
 {"frame":7,"stream":"game","rawMs":1,"measuredMs":2},
 {"frame":8,"stream":"game"},
 {"frame":9,"stream":"game"}]}
```

The forecast here is 1.06 ms. Use the time the complete control became
available to the caller. A gap, a different stream, a zero control time
or a late control leaves the original estimate in place. Use a null
control if this is a standalone estimate.

In 40 recorded desktop runs, estimates at `547919a06` without an overlay
matched 8,461 of 23,700 frames within 5%. The earlier measurements alone
matched 12,852 using their median and the same fallback. Adjusting the
current estimate matched 13,509. With a fixed overlay the adjusted
estimate matched 5,834 of 12,047, only 21 more than the earlier median.
The correction also lost 2,173 previously correct frames without the
panel and 690 with it.
Mean absolute error with the overlay was higher than with a separate
opening measurement. The GPU reading for a frame was recorded two
updates later. This replay assumed all five readings were available
by the previous frame. This leaves one update for processing. The
recordings cannot establish that the estimates arrived in time.

### When an overlay returns

Use `returningGpu` to reuse earlier readings from the same overlay state
after a switch. Keep one `sequence` for the continuous playback and one
`stream` per recurring state. Change the sequence on a seek, camera cut,
content change or restart. If you cannot establish continuity, use the
uncorrected estimate. This option leaves `recentGpu` unchanged.

Use the `recentGpu` example above with `metric` set to `returningGpu` and
the same `"sequence":"front"` added to both request and control. Supply
7 to 180 consecutive frames immediately before the requested frame.
Include the stream on every frame, even when the overlay switches off.
Include times on all but the last two frames. The whole history must
be available before the request.

The forecast uses the five most recent completed frames with the
requested stream. A zero time in any stream discards that frame and all
older observations. Keep a zero current estimate at zero. The median
error must occur at least once since the latest
switch. Otherwise the forecast keeps the raw estimate. This leaves the
first three frames after a switch uncorrected. Once seven preceding
frames share the current stream, the calculation matches `recentGpu`.

On 40 recorded desktop sequences with alternating overlay visibility,
replaying readings with a three-update delay raised matches within 5%
from 19,344 to 19,600 of 35,747 frames. There were 324 gains and 68
losses, including 28 former hits now off by more than 10%. Mean absolute
error fell from 548 to 525 microseconds. These recordings do not establish
when the readings reached a caller. Four further recordings fixed both
predictions in the client before applying each command. Matches rose
from 3,756 to 3,782 of 5,248 frames. One former hit went from 3.97% to
13.84% error. One client
could not identify the loaded scene and used the raw estimates throughout.

### Forecast scene counts

Use `recentCounts` during continuous desktop replay when you can confirm
which content loaded before playback. The four values are scene draw
calls, scene triangles, shadow draw calls and shadow triangles, in that
order. Use nonnegative integers, including real zeros. Make a separate
request for timing.

```json
{"metric":"recentCounts","profile":"desktop-1","session":"b","start":1000,
 "stream":"main","frame":10,"inventory":"full","rawCounts":[10,200,1,0]}
```

In the request, identify the asset inventory used for the simulation.
In the control, give the inventory actually confirmed before the request.
The caller must compare the loaded meshes, failed requests, late fields,
exclusions and muted targets. Use the same label only if they match.
The tool trusts the labels and the availability time. Use `null` for
an unknown control inventory or for the whole control when running
without earlier measurements.

```json
{"profile":"desktop-1","session":"b","available":999,"inventory":"full","history":[
 {"frame":3,"stream":"main","rawCounts":[10,200,8,0],"measuredCounts":[13,190,5,6]},
 {"frame":4,"stream":"main","rawCounts":[10,200,8,0],"measuredCounts":[13,190,5,6]},
 {"frame":5,"stream":"main","rawCounts":[10,200,8,0],"measuredCounts":[13,190,5,6]},
 {"frame":6,"stream":"main","rawCounts":[10,200,8,0],"measuredCounts":[13,190,5,6]},
 {"frame":7,"stream":"main","rawCounts":[10,200,8,0],"measuredCounts":[11,202,3,10]},
 {"frame":8,"stream":"main"},
 {"frame":9,"stream":"main"}]}
```

Start a new stream after a seek, restart or camera cut and whenever the
overlay state or loaded content changes. Continuous camera motion along
the prepared path stays in the same stream.
Pair each public reading with its original simulated frame, accounting
for the delay in the counter. Record when the whole history became
available. Use the same clock for `available` and `start`. Late readings,
gaps, stream changes and unknown or mismatched inventories keep the
original counts.

For each counter, take the median of the five measured minus simulated
differences. Limit that correction to the interval between zero and the
most recent difference. The example has `offsetCounts` of [1, 0, -3, 6].
Adding them and flooring at zero gives `forecastCounts` of [11, 200, 0, 6].
The response keeps `rawCounts` for comparison. An estimated shadow count
does not change how much the renderer charges for shadows.

In two desktop recordings of one camera path with a held field of view,
all four counts were within 5% on 2,177 of 2,624 frames before correction
and 2,380 afterward. There were 247 gains and 44 losses. Scene triangles
lost eight matches overall and shadow draws lost eight. These results
used counters read two updates after each command, with the estimates
fixed inside the client before applying the next command. They do not
establish that a separate process can deliver its forecasts in time.

### Keeping loaded meshes hidden

When a client deliberately keeps every MeshPart of a loaded mesh
invisible, prepare the corresponding count plan with
`cost --hold-hidden-meshes groups.json`. Use a timeline with `--times`
or `--duration`. Supply each decimal mesh ID once, paired with the number
of MeshParts using it across the whole input, including parked parts.

```json
[["123",2],["456",1]]
```

All matching parts must already have Transparency 1. The timeline holds
that property fixed through sets and tweens, including those targeting
multiple instances. Other properties and other parts still animate.
The parts keep their geometry, child objects, motion and parent changes.
Use the same timeline samples in both plans. The hold preserves the
original playback duration.

The command rejects groups with the wrong number of hosts, visible
members or conflicting exclusions. It also rejects playback that changes
a MeshPart mesh ID. Use `--excluded-meshes` for geometry the client could
not load. An intentional visibility hold needs independent confirmation
before the first frame. If only some copies are hidden, this whole-group
option does not represent that scene.

On one desktop camera path, two runs kept 742 parts from 25 loaded meshes
hidden. At a 55 degree field of view, the hold put all four counts within
5% on 2,061 of 2,624 frames, up from 935 with mesh exclusion. With earlier
readings on both plans, 2,107 rose to 2,285. Six earlier matches were
lost, four by more than 10%. The same GPU time forecast was used with both
plans. Only 1,613 frames matched all four counts and GPU time together
with earlier readings. This comparison covers one effect and one desktop
configuration.

### Choosing counts before playback

Use `loadedCounts` once for a fixed sequence when the client can identify
the loaded scene before the first command. Prepare one simulated count
sequence per inventory, in the same frame order. Put the original first.
Run `python -I tools/cost_forecast.py request.json control.json` with a
request like this one.

```json
{"metric":"loadedCounts","profile":"desktop-1","session":"b","sequence":"front","start":1000,
 "plans":[
  {"inventory":"full","frames":[[7,800,4,160],[8,960,4,160]],
   "facts":{"meshes":{"oak":200,"ash":80},"failed":[],"mutedTargets":[],
            "excludedByClass":{},"lateFields":{},"late":0,"parts":8,"tracks":4,
            "hidden":[],"hiddenParts":0,"hiddenTargets":[]}},
  {"inventory":"partial","frames":[[6,720,3,80],[7,880,3,80]],
   "facts":{"meshes":{"oak":200},"failed":["ash"],"mutedTargets":[2],
            "excludedByClass":{"MeshPart":1},"lateFields":{"MeshId":1},"late":1,
            "parts":7,"tracks":3,"hidden":[],"hiddenParts":0,"hiddenTargets":[]}}]}
```

Record the control independently. Use the same profile, session, sequence
and clock as the request. Record when the complete inventory was available.

```json
{"profile":"desktop-1","session":"b","sequence":"front","available":990,
 "facts":{"meshes":{"oak":200},"failed":["ash"],"mutedTargets":[2],
          "excludedByClass":{"MeshPart":1},"lateFields":{"MeshId":1},"late":1,
          "parts":7,"tracks":3,"hidden":[],"hiddenParts":0,"hiddenTargets":[]}}
```

Use the loaded triangle count by mesh key, failed content keys, muted
numeric target IDs before any deliberate omissions, exclusions by class,
late fields by name and their total, Workspace part count and active track
count. Omit zero entries from count maps. Check the camera path, content
and commands and use the same counting rules on every plan and control.

For deliberate omissions, record the loaded mesh keys, the number of
hidden parts and their newly muted target IDs separately. Count every
hidden host, including those outside Workspace. Confirm that every host
of each listed key is hidden. Supply null facts if only part of a group
is hidden, if you cannot verify the mask or if the same key can refer to
different geometry.

The example returns `inventory` of `partial` and the second plan's
`forecastCounts`. The first plan remains visible as `rawCounts`. Each
label and each set of facts must be unique. A null control, null facts,
unrecognized inventory, wrong context or late control keeps the original
counts and sets `inventory` to null. Skip history in this case. With a
known inventory and earlier readings, pass its label and each selected
frame as `inventory` and `rawCounts` to `recentCounts`. Discard history
when the inventory changes. Keep GPU timing separate.

If a whole group is deliberately hidden for every command, the original
plan can include that visibility setting. Verify the group before playback
independently of the rest of the inventory. Check every host, its mesh
and its transparency, including parked hosts. When the check succeeds,
put the plan that keeps those parts hidden first. An unrelated load
failure then preserves that setting even if no complete inventory matches.
Leave `inventory` null and skip history until the full inventory matches.
If the group is missing or only partly hidden, keep the ordinary first
plan and check separately for an exact match to a known failure pattern.

In a two-client test with the inventory lookup deliberately withheld,
only one client could verify all 742 hidden parts. On that client the
confirmed fallback matched all four counts on 968 of 1,312 frames, up
from zero. The other client had already failed to load all 25 mesh
groups. It kept the original fallback and matched none of 1,312 frames.
Across both clients 503 of 2,624 frames matched all four counts and raw
GPU time. This test did not establish a general fix for missing content.

Two controlled desktop recordings hid the same 742 parts before playback.
Matching all four counts within 5% improved from 4 to 882 of 2,624 frames
with the selected plan alone. For scene draws alone, 603 previous matches
missed by more than 10%. With earlier readings on both plans, four-count
matches rose from 1,715 to 2,128 with 443 gains and 30 losses. Scene draws
still lost 125 matches, including 86 errors over 10%. Of those 86, 62 came
at startup and transitions without history. Check draws separately if they
drive the decision. This test used deliberate omissions on one path. It
does not establish accuracy on a new path or during a loading failure.
The client selected the plan before playback. The command line replay
used the known list of hidden keys and the recorded host counts and target
IDs to reproduce that choice. It did not discover the omission itself.

## Cost attribution

Every unit of work in each view is billed back to the instance responsible (`attribute.rs`):

| Cost category | How it is measured | Billed to |
|---|---|---|
| Draw calls | Roblox batching rules; batch cost is split evenly across copies in the batch | Each copy |
| Triangles | Triangles drawn at each copy's active LOD | The copy |
| Parts | Every part in the place, visible or culled (culling and render queues touch all parts) | The part |
| Opaque pixels | Frontmost opaque pixels owned by the part (from an ID+depth pass), weighted by shader class (`plain`, `textured`, `Neon`, `Glass`) | The part |
| Blended pixels | Transparent part/decal fragments in front of opaque depth (GPU-counted), plus rasterized particle, beam, and trail fragments | The part or effect |
| Local light pixels | Opaque pixels inside a light's range and cone (`lightPixels`) | The light (surfaces report `litPixels` for reference without double-billing) |
| Shadow triangles | When sun shadows are active, full-detail triangles of casters as far as the quality level's shadows reach (587.5 studs at 21) | The caster |
| A desktop card's own counts | What one graphics card is charged for beside those (`work.card`): one solid pass (`solidPasses`) and the count of active clear, cutout, particle, ribbon and light passes (`shadingPasses`), copies and vertices of meshes, see-through fragments by kind, cutouts at two rates by layer count, particles, lights in view, the window under a blur, and once a frame anything that moves | The part, effect, light or post effect; setup, shadow maps drawn again and what moves to `(shared passes)` |
| Environment & post FX | Sky pixels and full-screen effects (`Sky`, `Clouds`, `Atmosphere`, post effects) | The instance under `Lighting`, `Terrain` or the current camera (or `(shared passes)` if lent via `--lighting-from`) |
| Legacy effects | Particle draws and fill from `Fire`, `Smoke`, `Sparkles`, and `Explosion` | The effect instance |

On desktop, `work.card.quads` counts particles in the emitter's own draw. Their price includes the shared particle pass.
When the emitter loses that draw, particles still in the shared pass count as `work.card.passOnly` under `(shared passes)`.
A particle outside both passes adds no GPU work.

`tree.json` rolls costs up through parent models and folders so you can drill down from the top of the hierarchy. Raw counts (draws, triangles, blended pixels) are kept alongside milliseconds so findings can be checked against Studio's counters with `r-object cost --check`.

## Pricing model

All unit prices are recorded in `analysis.json` under `prices`:

| Metric | Price | Basis |
|---|---|---|
| 1 draw call | 15.8 us phone frame | Fitted to live phone measurements adding/removing parts, draws, and triangles in a large place |
| 1 part in place | 0.26 us | Same phone fit |
| 1,000 triangles drawn | 2.2 us | Same phone fit (phones are rarely triangle-bound) |
| 1 phone GPU ms | 0.195 ms frame time | Measured fraction of GPU time that blocks the frame |
| 1 full viewport of opaque Plastic | 0.42 phone GPU ms | Anchored to GPU time dropped when hiding the map in the reference place |
| Per-pixel shader weights | Textured `1.4`, Neon `0.8`, Glass `1.2`, Sky `0.3`, Blended `1.6` (`2.0` for alpha `SurfaceAppearance`), Particle `1.3`, Local light `0.25`, Sun shadow `0.2` | Estimated relative shader cost (not measured per shader on device) |
| Shadow map redraws | 25% of caster triangles per frame | Estimated (Roblox caches shadow maps and redraws incrementally as the camera moves) |

Because GPU shader weights are estimates, treat small differences (under ~0.05 ms per view) as noise.

## Output files and schemas

### `analysis.json` (`r-object-cost-analysis/1`)

Top-level fields: `preset`, `quality` (active features), `prices`, `fidelity`, `unmodeled`, optional `memory` (included when `--memory` is passed; omitted by default so runs without `--memory` do not read or download texture packs; upper-bound asset memory estimate, deduplicated by canonical asset id/URI — two spellings of one id count once, two distinct files with identical bytes count twice: `kind`, `partial`, `deduplicatedBy`, `basis`, `unmodeled`, `missing`, `meshes` with `gpuBytes` and `spareBytes` for retained upload buffers (the five largest payloads, limited to the greater of one third of all payload bytes and twice the largest upload), `textures` including `sources` provenance by upload/local/studio, and `totalGpuBytes` for `rgba8`, `desktopBc`, and `mobileEtc2`; no ASTC figure is emitted; and `client`, an estimate of what a desktop client has loaded of the textures: `seenBytes` for these views, `worldBytes` with the world's sets at full size, which is what to plan for, and `keptLimitBytes` it may hold beside them of what has left the world), `pixelsCounted`, `views` (per view: `name`, Roblox `draws`/`triangles` excluding Shadows, `work`, `overBudget`), `mean`, `worst`, `topInstances`, and `findings`.

For `client.seenBytes` each picture counts at the smallest version (mip level) whose side is at least 1.535 times the picture's size on screen, up to the original. That size is what one whole picture spans: on a mesh by the area its UVs cover, for a `Decal` the part's face, for a `Texture` its `StudsPerTile`, for particles about a third of their square, with a flipbook's whole sheet. The distance is to the nearest point of the object's box. A larger window asks for more by its area, and a zoom for less than it enlarges. A picture keeps the largest version any view asked for. One that is hidden or out of every view counts only at its smallest, what fits in 4 KB, unless the playback's `preloaded` names it. A disabled particle emitter first needs its images when enabled or emitting, then keeps them while present. All of its images still count in the authored `textures` inventory. That inventory counts each image once, while `client` counts sets, so two sets sharing an image can together exceed its inventory bytes. The estimate assumes that each view has time to load what it asks for.

To compare with a client, record `Stats:GetMemoryUsageMbForTag(GraphicsTexture)` over the same empty view and at the end of the route. Subtract the empty reading and compare it with `client.seenBytes / 1048576`. Keep the same images available on both sides. Over eighteen runs through sixteen views of one large map, the estimates exceeded that increase by 2 to 39 percent with the available images matched. The same route at 1920 × 1080 finished at 101 to 124 MiB on the client. A tour that ends while images are still arriving can use considerably less than the estimate.

Every `work` object (in `analysis.json` and `tree.json`) contains: `draws`, `triangles`, `pixels`, `blended` (at preset resolution), `lightPixels`, `litPixels`, `shadowTriangles`, `parts`, `groups` (batches of parts per cell of the view), on `--preset desktop` `sunlit` (1 on the view itself where the sun or the moon has shadows), `testedPixels` and `occluderPositions` (what occlusion culling does for the view, on the view itself: the pixels it tests on a view 256 wide and the vertex positions of the occluders it draws first), `emitters` (in the view with particles, seen or hidden), on `--preset desktop` `idleEmitters` (in the view without one, switched off or not) and `awayEmitters` (anywhere in the place, running without a particle in the view), `particles`, `beams`, where there are any `screens` (1 on the view itself), `guis` (BillboardGuis and SurfaceGuis in the view), `viewports` (ViewportFrames that a ScreenGui draws), `names` (Humanoids whose name draws) and `guiTriangles` (the triangles of every GUI but the soft edges of turned objects and most of a UIShadow's), `gpuUnits`, `cpuMs`, `gpuMs` (one named card's on `--preset desktop`, `null` there with `--no-pixels`), on that preset with pixels `card` (below), and `ms` (`cpuMs + gpuMs share` on phone/custom; `cpuMs` on desktop).

On desktop, `screenDraws` counts what ScreenGuis cost by, each with a price of its own (`screen...`): `guis` (those that draw), `draws` (theirs of `draws`,
at `screenDraw` in place of `draw`), `first` (of those, the ones with a look that no draw before them in the frame has, `screenDrawFirst` more), `again` (the
ones that look like one of the two before them, of whatever ScreenGui, at `screenDrawAgain`: pictures go by their file, letters all look alike, rounded
corners go by their size and radius, and UIStrokes, CanvasGroups and ViewportFrames all look alike too), `triangles` (theirs of `guiTriangles`, for
which `guiTriangle` is not charged), `rounded` (draws with rounded corners), `gradients` (objects with a UIGradient),
`plainTriangles`, `pictureTriangles` (scroll bars too), `letterTriangles`, `ownTriangles` (UIStrokes, CanvasGroups, ViewportFrames, sliced
pictures with corners) and `shadows` (UIShadows). The soft edges of turned objects cost nothing. The draw and triangle totals still include them all.

On desktop, `card.interface` counts the pixels of ScreenGui layers and `card.letters` the estimated pixels of their glyphs. Overlapping objects
count separately even when they share a draw. `card.interfaceGradient` counts the pixels in those draws that begin an object with a UIGradient.
The GPU pays `gpuInterface` once if a screen draws, `gpuInterfaceDraw` and `gpuInterfaceTriangle` for its draws and triangles, `gpuInterfacePixel`
or `gpuLetterPixel` for the layer, and `gpuGradientPixel` extra for a gradient. See `prices` for units. The count clips each layer to its visible area.
For turned objects it uses the visible fraction of the bounding box. It uses a typical glyph width and counts a sliced picture once. It leaves out
scroll bars, strokes round frames, UIShadows and any layer whose size is unknown. These objects still contribute draws and triangles.

`card` counts what only the graphics card is charged for, each at a price of its own (`gpu...`): `copies` (parts drawn, sharing a draw or not) and `vertices` of what
they draw; the fragments in `blended` by kind, `clear` (see-through parts and pictures on parts), `neon`, `glass`, `cut` (parts that a SurfaceAppearance's alpha
cuts out, as leaves, no more than ten layers a pixel), `particles` and `ribbons`; `quads` (particles drawn, whatever their size); `lit` (the lights over `clear`);
`lamps` (lights whose reach is in the view), `field`, `nearField` and `rays` (the window's pixels under a DepthOfFieldEffect with a FarIntensity, under one with a NearIntensity and under a SunRaysEffect).
Each pixel counts cutouts separately. The first ten layers cost `gpuCut` per million fragments.
`cutRaw` includes every cutout layer in front of opaque depth, before testing texture alpha.
The excess over `cut` costs `gpuCutExcess` per million fragments. Only non-cutout
layers count toward the light work. Each part gets a share of its group's total in proportion to its fragments.
For see-through parts the depth of the solid surface behind them stands in for their own.
If one plain plastic block accounts for all the clear fragments, its front face gives
the depth where just one layer draws. `paneLit` counts those light evaluations, already included
in `lit`. They have their own price, `gpuPaneLight`.
`fieldHalf` is the part of `field` blurred at half width and height. The corresponding parts of `nearField` at half and quarter size are `nearFieldHalf` and `nearFieldQuarter`.
Each blur reaches half size at intensity 0.22. The near blur goes to quarter size at 0.36 if the window is taller than 540 pixels.
Price the remaining pixels at full size. Add the fixed cost of `fieldFullPasses` and `fieldSmallPasses` once per pass in the corresponding size range. The window height for choosing a level is the requested height, even when pixels are counted at a smaller size. A timeline also reports
`lampMaps`, `lampCopies`, `sunMaps`, `sunBlurred`, `sunCopied`, `sunRemade` and `mapTriangles` (the shadow maps drawn again; those of the lights' drawn over a copy; and how much of the sun's is gone over, in tiles of 64 a map: once for each draw that blurs them, by those that copy what rests, and where that copy is made again) and `moving` (1 in a frame in which anything in the view moves, or a mesh, a size or a transparency changes). Where a DepthOfFieldEffect blurs the distance, see-through objects out of focus are drawn
twice; `triangles` and these counts have both.
Without a group in shadow range there is no sun map update. When other maps have groups, an empty map clears with a single quad.
On a full update of the farthest map, the blur and copy estimates include visible tiles within the shadow range along both axes perpendicular to the light.
The estimated area on a clear still counts as one pass in `sunBlurred`.

### `tree.json` (`r-object-cost-tree/1`)

Contains `nodes` sorted by `mean.ms` descending then `id` ascending on calibrated runs (default and `--preset phone`, matching the historical order); on `--preset desktop`, whose `ms` holds no GPU time, ties on `mean.ms` break by `mean.gpuUnits` descending then `id` ascending. Every instance with non-zero cost in any view plus all its ancestors is listed. Each node holds `id`, `uid`, `class`, `name`, `parent`, `mean` (self + descendants), `worstView`, `worst`, `views`, and `leaves`. Unowned full-screen passes (particle pass, built-in bloom) appear under `(shared passes)`.

### `timeline.json` (`r-object-cost-timeline/1`)

Written by multi-frame timeline runs (`--duration SECONDS|auto`, `--start`, `--fps`, `--times`, optional `--camera-track`, optional `--all-emitters-running`). A timeline run steps one loaded document through each sampled moment. By default, `Playback.viewer` follows `--camera-track` (or the fixed camera) so emitters whose culling box is out of the camera's view give no particles, while those they have go on ageing (Roblox's client rule); pass `--all-emitters-running` for the worst case where every emitter runs regardless of view. Every run records the active rule in `offscreenEmitters`, `fidelity.offscreenEmitters`, and `analysis.txt`.

`durationSource` records where the end time came from (`actions`, `tweens`, `infinite-tween`, `motion`, `looping-emitters`, `looping-emitters-and-playback`, `fallback-empty` 2 s default, `explicit-duration`, or `explicit-times`). When continuous emitters (`ParticleEmitter` with `Rate > 0`, `Fire`, `Smoke`, `Sparkles`) stay enabled past the playback's last event, `looping` records them (`emittersStillRunning`, `emitterPaths`, `steadyStateAt`, `steadyStateReached`, `fileEnabledStartEmpty`) and splits sampled frames into `climb` (`t < steadyStateAt`) and `steadyState` (`t >= steadyStateAt`). `--duration auto` extends to `steadyStateAt + 1 s` so the run reaches the looping effects' steady state; in `analysis.txt`, the steady-state mean is the headline figure and climb is reported separately, with a note that file-enabled emitters start empty at `t=0` unless `prewarm > 0`. If an explicit `--duration` or `--times` ends before `steadyStateAt`, `analysis.txt` prints a prominent `WARNING: steady state NOT reached` line and labels the numbers `climb-only`.

Top-level fields: `schema`, `input`, `start`, `duration`, `fps`, `frameCount`, `preset`, `quality`, `technology`, `prices`, `fidelity`, `unmodeled`, `durationSource`, `offscreenEmitters`, optional `looping`, `pixelsCounted`, optional `memory` (only when `--memory` is passed, in the same `upper-bound-estimate` format; the first 20 missing texture IDs get a warning line each on stdout and in `analysis.txt`, and `missing.textureIds` lists them all; its `client.worldBytes` is of the moment with the most in the world), optional `loading` (on `--preset desktop`; textures not on disk are measured only with `--memory`, which downloads them: `returns`, the moments a map comes into the world, 200 parts or more, or textures come back and load again because more than 64 MB had left, each with `time`, `first` for a map's first showing, `away`, `parts`, `textures`, `bytes` at the sizes the views had asked for, `keptBytes`, `frameMs`, `seconds`, `cpuMs` over them, `backSeconds` until the last is back and `worstFrameMs`; a map that has 12 MB or more to load again slows every frame by `frameMs` for those seconds, one shown for the first time or with less to load by a tenth of that, which those frames' `cpuMs` and `ms` hold and `loadingMs` tells, the worst single frames aside; `held`, the `bytes` a client holds from each `time` on once all it asked for has loaded; and `firstLoads`, listed and not priced), optional `budget` (`--budget` / `--fail-over-budget` checked against both `worstFrame` and the named steady/climb/overall `mean`, exiting status `2` when `--fail-over-budget` trips), `summary` (`mean`, `peak`, `peakTime`, `peakFrame`, nearest-rank `p50`/`p95`/`p99`, `top1PctMean`, `integral` for `draws`, `triangles`, `particles`, `particleFill`, `blendedViewports`, `gpuUnits`, `cpuMs`, `gpuMs` [on desktop `null` with `--no-pixels`], `ms`), `topInstances` (capped by `--top`), and `frames` (each moment's counts and prices, its draws and triangles by render pass in `passes`; on `--preset desktop` also what it moved since the client's frame before, 1/60 s earlier whatever `--fps` is: `movers`, the parts that moved, resized, changed colour, material or transparency, came or left, `carried`, the Decals and Textures on them, `moversShown`, those of them in the view, `moving`, whether that is any or a mesh, a size or a transparency changed there, and `shadowMaps`, the `draws` and `triangles` of the shadow maps that takes, which the frame's `draws` leaves out as `Stats.SceneDrawcallCount` does, with what they cost by: `lampMaps`, the lights' maps, `lampCopies`, those drawn over a copy, `lampDraws`, their share of `draws`, `lampGroups`, the 128 x 64 x 128 cells and Humanoids' models whose box each of those meets, `lampParts`, the parts in these, `lampNear`, the parts that show and the emitters within 128 studs of the light, once a map, `lampsWaiting`, the lights with a map due beyond the eight a frame draws, `sunlit`, whether the sun or the moon has shadows, `sunMaps`, `sunBlurred`, `sunCopied`, `sunRemade` and `sunParts`, its maps, the tiles gone over in them and the parts in what they hold, and `changed`, what costs more than a part that moves: the `emitters` given a property, on a part resized or on an Attachment moved in its part, the `pictures` (Decals and Textures) and `meshes` (SpecialMeshes) changed, the parts `faded`, the `screens` (ScreenGuis) and `guis` (BillboardGuis and SurfaceGuis) with anything in them given a property, which the client makes again whole: seven HUDs of a game cost 0.6 to 1.8 ms a frame more that way, and the `viewports` (ViewportFrames) with anything of their worlds given one, each part of which the client then goes through; all are in `cpuMs` and `ms`, `null` on other presets). `--times` requires moments in non-decreasing order (out-of-order lists are refused). Timelines also honour `--explain ID` (`explain-<id>.json`, `r-object-cost-timeline-explain/1`) and `--compare DIR` (comparing two timeline output directories), and refuse single-frame / multi-view flags (`--edits`/`--look`/`--export`, `--check`/`--profile`, `--items`, `--heat`, `--grid`/`--region`, `--all-emitters`, `--paths`/`--sweep`/`--cameras`/multi-`--views`, `--duration`+`--times`).

On desktop, a frame in which anything in any ScreenGui changed costs `remakeFrame` once. Each changed ScreenGui that draws then costs `remakeScreen`,
`remakeKind` for each kind it shows and its contents, even when every quad joined another screen's draw; and each different look among the draws of all of
them costs `remakeLook` once. Objects entirely outside the view or clipped away cost a visit (`remakeOutside`), plus `remakeOutsidePicture` for an image
that would draw, once before slicing. Hidden subtrees are skipped. The price
uses the same layout and slice margins as the draws.
`remakeMixed` applies where two or more kinds of picture, text, frame stroke, gradient, corner or shadow appear together.
It leaves out backgrounds, holders past one per leaf and the visits to objects outside the view. In a plain screen it
applies to sibling frames under a Frame whose direct children all stayed unchanged. These are estimates.

On desktop, `frames[].lightGrid` gives the number of blocks the GPU makes after the camera moves (`made`) and how many distinct blocks the groups that
changed reach into (`stirred`). The first view starts with a settled grid. After a cut, `made` counts new blocks starting two updates later.
A distant view can take 64 frames to fill. Changes to existing blocks count on the current update.
The same counts appear as `gridMade` and `gridStirred` in `work.card`, where `loading` is 1 while a map coming into the world keeps this pass busy.
Zeroes in `work.card` are omitted. The largest of the following times sets the cost of the pass.

- `gpuGridMade` times `made`.
- For one, four or eight changed blocks, use `gpuGridStirred`, `gpuGridFour` or `gpuGridEight`. Interpolate between them and stop at eight. When no block is known, a frame with motion uses `gpuMoving`.
- `gpuLoading` during loading.

#### Recorded work

With `--every-frame`, `frames[].replayWork` reports two counts if the playing recording supplies the same ordered updates and its motion keys are in order. A timeline that supplies its own missing updates omits these counts.

- `tracks` counts motion tracks with different poses across a key interval that overlaps the update. Each track counts once. The first sample and repeated times report zero. A track can move several parts, or none in view. This follows the recording clock even when a camera cut shows the preceding pose.
- `worldParts` counts the extracted scene's parts plus the undrawn parts before culling. This omits invisible rig pieces excluded by extraction. Moving the view over a fixed scene leaves this count unchanged.

On desktop, when `tracks` and `made` are positive and `stirred` is zero, `work.card.gridTracked` is 1. This adds `gpuGridTracked` once to the cost of the pass, even during loading.
This estimates work during a grid build when recorded motion reaches no known changed block. Neither the number of tracks nor the world part count scales this price. Keep the lead-in to see changes before an action.

### Instance IDs

Instance IDs are dotted paths from the file root. Duplicate sibling names are 1-indexed (e.g., `Workspace.Map.Rock[3]`, `Workspace.Map["Rock.001"][2]`). IDs are deterministic across reads of the same file and stay fixed during a trial (removing an instance never renumbers siblings). `uid` holds Roblox's `UniqueId` when present.

### Findings

Each finding includes: `id`, `rank`, `kind`, `title`, `targets` (sample) and `targetCount`, `why`, `saving` (`meanMs`, `worstMs`, `worstView`, draws/triangles/blended saved, per-view `views`), `edit`, `look` (`none` = identical pixels, `unseen` = invisible in all given cameras, `changes` = visually different, check with `--look`), `basis` (`attribution` or `batches`), and `note`.

| Kind | What it detects | Suggested edit |
|---|---|---|
| `unseen` | Parts never visible in any camera at quality 21 (no opaque pixel, no blended fragment), grouped to the highest fully unseen model | `hide` |
| `seeThrough` | Transparent parts and alpha `SurfaceAppearance` meshes ranked by blended pixel overdraw | `hide` |
| `appearance` | Same geometry using multiple appearances (splitting batches) | Unify to most common appearance |
| `duplicateMesh` | Identical mesh uploaded under multiple asset IDs | Point all to most common `MeshId` |
| `levelOfDetail` | Meshes where `RenderFidelity = Performance` saves more triangles than the extra LOD batches cost | Set `RenderFidelity = Performance` |
| `merge` | Multiple meshes sharing one appearance under a single model | `merge` into one draw |
| `emitterFill` | Particle emitters ranked by blended pixel fill | Halve `Rate` (under quality cap) |
| `invisibleEffect` | Invisible beams/emitters still submitting draws | `Enabled = false` |
| `lightRange` | Per-pixel local lights ranked by lit pixels (at quality 16+) | `Enabled = false` |
| `lightReachesNothing` | Local lights that hit no visible pixel in any view | `Enabled = false` |
| `castShadow` | Small shadow casters (< 1 stud across) when sun shadows are active | `CastShadow = false` |

> [!NOTE]
> `unseen` checks visibility at quality 21 without preset distance culling so you don't delete parts that are hidden on mobile but visible on desktop. Still, make sure your camera set covers all playable areas, and test with `--edits`: hiding an occluder can reveal geometry behind it and increase draw calls.

## Testing edits (`--edits` and `--look`)

Pass a JSON file (`r-object-edits/1`) containing one or more trials:

```json
{
  "schema": "r-object-edits/1",
  "trials": [
    { "name": "fog off", "edits": [{ "op": "hide", "targets": ["mesh:1234567890"] }] },
    { "name": "lamps", "edits": [{ "op": "set", "targets": ["under:Workspace.Map.Lamps"], "classes": ["PointLight"], "properties": { "Shadows": false, "Range": 12 } }] },
    { "name": "rocks", "edits": [{ "op": "appearance", "targets": ["Workspace.Map.Rock[2]"], "from": "Workspace.Map.Rock[1]" }] }
  ]
}
```

(A file with a top-level `"edits"` array instead of `"trials"` runs as a single trial named `"edits"`.)

**Supported operations:**
- `remove`: deletes target instances and their descendants.
- `hide`: sets `Transparency = 1` and `CastShadow = false` on parts (and `Transparency = 1` on their decals) while keeping collision, joints, scripts, effects, and lights intact.
- `set`: sets properties by name (`Transparency`, `CastShadow`, `Material`, `MaterialVariant`, `Color`, `RenderFidelity`, `MeshId`, `TextureID`, `Enabled`, `Range`, `Brightness`, `Shadows`, `Rate`, etc.). Values accept numbers, booleans, strings, enum names, `[r, g, b]` (0–1), or `"#rrggbb"`. Setting `MeshId` or `TextureId` on a primitive `Part` forwards to its child `SpecialMesh`. Multiple sets to the same property collapse into one change.
- `appearance`: copies `Material`, `MaterialVariant`, `MeshPart.TextureID`, and `SurfaceAppearance` from `from` (preserving `Color`).
- `merge`: models target parts as one combined mesh per appearance for costing (actually merging geometry requires an external mesh tool).

**Target selectors:** exact instance IDs, `mesh:<asset>` (all MeshParts/FileMeshes using that asset), or `under:<id>` (all descendants). Add `"classes": [...]` to filter by class.

Edits to the place's own `Lighting` (`GlobalShadows`, `Technology`, post effects) and `Terrain.Clouds` apply during trials; environments lent via `--lighting-from` or `--materials-from` stay fixed.

### `whatif.json` (`r-object-cost-whatif/1`)

Records each trial's `edits`, `changes` count, `mean` (`before`, `after`, `delta`), `worstSaving`, `worstLook`, `changedInstances`, and per-view `before`/`after`/`delta` draws and triangles.

With `--look`, `r-object` renders before/after comparisons at **quality 21 and full mesh detail** (so any visual change visible on desktop is caught) and adds a `look` object per view:
- `changed`: fraction of pixels differing by more than 8/255 in any channel.
- `max`: maximum channel delta.
- `crops`: paths to the 3 most-changed regions (`before | after | diff in red`) in `look/<trial>/`, alongside full `before.png` and `after.png`.

## Other cost-loop flags

- **`--explain ID`:** Prints and writes `explain-<id>.json` detailing per-view work, counts of drawn/occluded/culled parts, batch membership, and the most expensive descendants under `ID`.
- **`--export DIR`:** Writes a self-contained patch kit per trial under `DIR/<trial>/`:
  - `changes.json` (`r-object-cost-changes/1`, with unique keys, ops, IDs, paths, classes, properties, before/after values, and predicted savings)
  - `changes.tsv`
  - `apply.luau` and `revert.luau` (requires Lune 0.10.5+)
  - `README.md`
  `apply.luau` validates every target path before modifying anything, moves removed instances to `ServerStorage.RObjectCostRemoved`, and tags edited instances with `RObjectCostKeys` so `revert.luau` can undo individual keys or everything. Merge ops are listed in the manifest but not auto-built.
- **`--budget SPEC` / `--fail-over-budget`:** Flags views exceeding thresholds (exits with status `2` when `--fail-over-budget` is set). Presets:
  - `phone`: 600 draws, 800,000 triangles, 10 ms frame time.
  - `desktop`: double the phone limits.
  - Custom: `draws=N,triangles=N,ms=N` (supports suffixes like `500k`).
- **`--heat`:** Writes diagnostic heatmaps over each view (for visual inspection; use `analysis.json` for automation):
  - `<view>.heat-cost.png`: GPU cost per pixel in viewport-units (log scale, green `1` to red `16`).
  - `<view>.heat-overdraw.png`: blended overdraw layers (log scale, `1` to `16+`).
  - `<view>.heat-lights.png`: overlapping local lights per pixel (`1` to `8+`).
  - `<view>.heat-density.png`: triangles per pixel (`0.001` to `1`, log scale).

## Model limits

- Local lights only incur per-pixel cost at quality 16+; voxel light-grid CPU overhead is not modeled.
- Transparent parts use fixed shading weights; local lighting on transparent surfaces is not counted.
- `merge` reduces draw calls only; triangles and pixel fill remain unchanged.
- Pixel attribution defaults to 1/3 resolution on phone (1/2 on desktop), so sub-3-pixel details may be missed. Pass `--pixel-scale 1` for full-resolution pixel attribution and heatmaps (slower).
- `r-object cost --check` validates draw and triangle counts against Studio; millisecond estimates remain model outputs.
