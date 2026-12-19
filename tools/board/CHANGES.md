# Scene board changes

Changes to how the scene board is recorded and judged, newest first. Each entry gives the scores before and after.

## 2026-12-19: scored on r-object 9fb7debb, with more scenes judged and two drawing fixes

Scenes: 259 of 2,799 → 305 of 3,180 (listed apart: 952 → 571). Each change below, in that order:

- **A newer r-object.** The board is drawn with r-object 9fb7debb instead of 6e60dc52: one more scene matches
  (explosions/night-age-18) and none stops matching.
- **Sun and shadow scenes scored.** 175 of the 182 sun and shadow scenes set apart while the recorder's agreement with Studio was
  unsettled are scored: on the pixels where r-object is off, Studio is within 2/255 of the recorder on 99.98 % (sun) and 99.90 %
  (shadows) of them where the recorder's own takes agree. None of the 175 matches yet. 7 stay apart, each until it is recorded
  again on Studio's current build: four with a part floating 0-1 stud over the floor, a low sun, and two dusk skies.
- **Plastic scenes scored against Studio.** The recorder draws Plastic without its texture, so 203 Plastic scenes are scored
  against two takes of Roblox Studio 0.751.0.7511587 in Edit mode instead: 48 of the 106 materials scenes match, and all 97 surfaces scenes differ. Plastic scenes lit Soft or textured keep their own reasons.
- **Moving textures scored against the recorder.** The animated-texture scenes hold their motion after a number of frames, as
  r-object counts them at 60 frames a second. The recorder steps at about 60 (its two takes are identical), Studio's Edit mode at
  about 238 (its two takes 3-30 % apart), so the 61 scenes are scored against the recorder's takes, and a take whose client did not
  step at 55-65 frames a second is refused: 8 → 5 match. Studio's takes are kept as a record.
- **Compatibility-lit scenes scored against Studio.** The recorder drew a Compatibility-lit place with a warm sun pool that neither
  Studio's Edit mode nor its play client draws, so all 32 such scenes are scored against Studio Edit's two
  takes. 3 have them so far, and differ; the rest wait for theirs.
- **Soft scenes released by technology, provisionally.** The non-shiny Legacy, ShadowMap and Voxel scenes of the technology group
  (36) count against the recorder: a sample matched Studio Edit on all of them. Each has one take so far, so they wait for their
  second.
- **GUI drawn at the recording's scale.** r-object draws each scene's GUI at its takes' device scale (1.5) instead of 1, so a GUI or
  text sized in offsets is as large on both sides; the covered logo and glyph boxes move with it. No scene's verdict changed.
- **Clouds drawn.** A Clouds is never in a recording as an instance: its values play on the Clouds of the place r-object draws on.
  Scenes that build one are now drawn on a place that has one, so the 9 cloud scenes show their clouds (their colour is still off).
- **Top bar noted.** The recordings of 330 GUI, name-tag and world-text scenes ran without the client's core scripts, so they lack
  Roblox's own top bar, which r-object draws. Their misses say so, and they are being recorded again with the core scripts.

## 2026-12-18: texture-placement column withdrawn

The "texture placement, face rule" column is withdrawn. It judged textured scenes face by face because the recorder places
2022 material textures anew in every session, so no picture of them can match pixel by pixel. It was decided on two takes of
each scene. A sample recorded on four takes showed that 9 of the 13 scenes it passed on two takes could no longer be decided:
the recorder's own takes of a textured scene differ past the rule's frozen limits. So the column overstated.

Its 182 scenes are listed apart in Scenes: each waits for a texture-placement rule whose limits come from Roblox's own
take-to-take spread, and goes back into Scenes with whatever it scores once that rule is in. The withdrawn column's results are
kept in `board.json` as `retiredColumns`, with the date and reason, and are not shown on the parity page.

Scenes: 259 of 2,855 → 259 of 2,799 (listed apart: 896 → 952). Texture placement: 13 of 54 → withdrawn.

## 2026-12-18: scenes the recorder cannot draw scored against Studio

The 119 scenes the simulator cannot record (web and cloud cases, CreateVirtualInput input, EditableMesh smoothing, moving
textures) are scored against two takes of Roblox Studio 0.751.0.7511587 in Edit mode, recorded with our own automation tool,
under the same pixel rule (`board.py score --refs-from`). 8 match, 111 differ.

Scenes: 245 of 2,708 → 259 of 2,855 (listed apart: 1,043 → 896).

## 2026-12-18: board recorded again from an accepted source

The board's Roblox frames are recorded again with our own automation tool, two takes of each scene in separate sessions,
replacing frames from a capture setup r-object no longer accepts. Scenes the board cannot judge yet are listed apart, each with
its reason. Two rulings get columns of their own beside Scenes, never merged into its count: texture placement by the face rule,
and night skies by star statistics.

Scenes: none measured (3,750 listed apart) → 245 of 2,708. Texture placement: 13 of 54. Night sky: 2 of 192.
