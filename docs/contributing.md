# Reproducing a parity gap or measuring an optimization

Start with the [build instructions](../CONTRIBUTING.md#development-setup) and [allowed sources](../CONTRIBUTING.md#sources).
Run these commands from the repository root with a release build and Node.js 22.
The examples use `target/release/r-object`. Append `.exe` to the executable path on Windows.

## Pick a case

In [r-object deployments](https://github.com/Anime-Vanguards/r-object/deployments), open the latest successful
`github-pages` deployment. On the [parity page](../tools/parity-page/README.md), follow a group down to a case.
Save its link, the result's revision and your local `git rev-parse HEAD`.
For a case that differs, reproduce the first difference. For one that isn't measured, the page says what is missing.
If the test skips locally, check its prerequisites.
Before starting a large change, [agree on the approach in an issue](../CONTRIBUTING.md#before-you-open-a-pr).

## Compare one view

For a scene-board case, find its key in [board.json](../tools/board/board.json), then open the
[group definitions](../tools/board/groups) and [scene builders](../tools/board/scenes).
For example, `python tools/board/board.py list --groups shapes` lists the shape group.
`python tools/board/board.py check` checks the saved board's references without drawing a scene.

To try the renderer with a model in this checkout, use [shapes.rbxmx](../fixtures/shapes.rbxmx).
This needs a graphics or software adapter. Run the first command on the base build.
Keep that directory and run the next two after rebuilding. You can also run both on one build to check repeatability.

```sh
target/release/r-object render fixtures/shapes.rbxmx --size 640x360 --views iso --offline --no-service --ids --out ../shapes-before
target/release/r-object render fixtures/shapes.rbxmx --size 640x360 --camera-from ../shapes-before --offline --no-service --ids --out ../shapes-after
target/release/r-object diff ../shapes-before ../shapes-after --threshold 0
```

`--camera-from` holds the view fixed. The zero threshold shows even one-level changes, and `--ids`
helps identify which parts gained or lost pixels. Use the [source map](layout.md) to trace the change.

This measures a change between builds. To establish which is closer to Studio, [compare the same scene](parity.md)
against independent Studio captures. Match the camera, physical viewport, crop, device scale, lighting,
quality and loaded assets. Compare repeated takes first and keep a different angle or material as a control.
The [board scoring rule](../tools/board/README.md#the-rule) uses the recordings' own variation.
Its raw reference cache lives outside Git. A local render or a passing `check` alone cannot establish a board match.

For a new Studio comparison, the automated tool needs Windows, Studio and a separate bridge.
Without the bridge, include a minimal scene and repeatable steps for viewing it in Studio.
If the problem involves scripts or UI, first check whether the input to the renderer is correct.
Record the versions of [r-engine](https://github.com/Anime-Vanguards/r-engine) and
[r-interface](https://github.com/Anime-Vanguards/r-interface) if they took part.

## Measure a change

For optimizations to a model, [the scene cost guide](cost-loop.md) covers draw calls and triangles.
Those estimates describe the model. Use measured run times for a change to the renderer itself.

The CI workloads render a still and a clip, then exercise the warm service with concurrent clients.
The commands below choose the software adapter used in CI. For a hardware GPU result, omit `--adapter software`
from both commands and record the actual adapter and driver. Keep service startup separate from steady-state frames.

Run the first measurement on the base commit. Rebuild with the change, then run the second measurement
on the same machine. Use fresh output names if you already have results. To select a different release binary,
add `--r-object <path>` to both measurements with the corresponding path.

```sh
node tools/resources/measure.mjs --list
node tools/resources/measure.mjs --suite ci --adapter software --repeat 3 --compare none --out ../r-object-before.json
# Rebuild the changed revision here.
node tools/resources/measure.mjs --suite ci --adapter software --repeat 3 --compare ../r-object-before.json --out ../r-object-after.json
```

Keep the inputs, worker count and cache conditions fixed. Report cold and warm runs separately.
The tool compares medians. For a speed claim, report elapsed times and their range from the JSON runs.
If the ranges overlap, alternate the two builds for more trials. Time and CPU are informational.
Check memory, bytes written and disk space retained for regressions as well.
Keep the [CI resource budgets](../AGENTS.md#resource-budgets) in force.

## What to put in the PR

- Link the case or workload. Give the two commits, commands, OS, hardware and settings so another person can repeat it.
- Show the smallest input, the expected result, both actual results and any remaining differences.
  For a speedup, give image size, device and output diff. Label CPU and GPU timings separately.
- For new Studio evidence, use a scene you made in unmodified Studio through documented APIs. Give the version,
  settings and repeat results. Follow the [source rules](../CONTRIBUTING.md#sources), including the `Source:` line
  on each commit and in the PR. Only share material you can redistribute.
- List the [checks you ran](../CONTRIBUTING.md#pull-request-guidelines) and explain any skips.
  For a behavior fix, include a regression test that fails on the base build.
  Keep generated runs out of the commit and explain any change to expected output with independent evidence.
