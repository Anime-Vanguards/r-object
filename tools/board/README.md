# The scene board

Scenes built in code and drawn by r-object. They are written to break r-object: odd sizes and angles, every material and
lighting setting, the edges of what r-object draws, and a seeded fuzz set per group.

`board.json` and `frames/` are the comparison with a Roblox client that the parity page (`tools/parity-page/`) showed last,
made on 2026-12-09 on the r-object commit `board.json` names. It isn't updated any more, and the board has no commands to
capture or score: it draws its scenes with r-object alone.

A scene changed since then no longer matches its pictures. `board.json` marks it `"status": "stale"` with the reason and
without pictures or scores, and it counts as a miss until it is recorded again.

## Running it

```
python tools/board/board.py list                                          # the groups and how many scenes each has
python tools/board/board.py render --r-object <r-object.exe> --run <name> # draw them all, into BOARD_RUNS/<name>
python tools/board/board.py check                                         # the frames board.json names are there (CI runs it)
```

Draw the scenes with two builds and compare the folders (`r-object diff`) to see what a change does to them. `render`
waits while an exclusive session of the session queue runs, before it starts and between cases, for at most 20 minutes a
session; `BOARD_WAIT_EXCLUSIVE=0` draws at once.

A case that shows GUI (a ScreenGui, BillboardGui or SurfaceGui, or a Humanoid whose name shows: `kit.shows_gui`, or
`case(gui=True)`) is drawn with r-interface (`BOARD_CACHE/machine.json`: `rInterface`, an r-interface checkout, and
`rInterfaceBin`, its built engine). One not marked so whose GUI r-object skips for want of r-interface fails its render and
names itself.

Before every scene `board.reset` (in `scenes/_board.luau`) empties the Workspace, Lighting and MaterialService and puts
back every Lighting property a case may set. A case that sets one the reset does not put back is refused.

## Writing cases

A group is a module in `groups/` with `TITLE`, `ORDER` and `cases()`; `kit.py` has the helpers (`case`, `part`,
`floor`, `inst`, `lighting`, `camera`, typed values). Most cases use the generic scene (`scenes/world.luau`): Lighting
pairs, then instance specs, then calls. A scene with its own builder lives in `scenes/`. Scenes are synthetic or use
public catalog assets by id. A case's name is its file name: letters, digits, `.`, `_` and `-`.
