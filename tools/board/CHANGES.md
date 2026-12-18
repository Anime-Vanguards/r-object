# Scene board changes

Changes to how the scene board is recorded and judged, newest first. Each entry gives the scores before and after.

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
