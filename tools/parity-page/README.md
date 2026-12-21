# Parity page

A static site, built by CI from its test logs and published to GitHub Pages from main: the share of this repository's parity cases that match Roblox in
a run of its tests, one level per page. The engine's page lists its categories, a category's page its groups, a group's
page its cases, and a case with results has a page of them: a square per result, green where it matches Roblox and red
where it differs, then Roblox's line beside the engine's for each that differs. Each of the three repositories (r-engine,
r-object, r-interface) has a site of its own; the tabs at the top of every page link to the other two.

## Files

- `collect.mjs`: this repository's part. It reads what CI's parity tests wrote and writes `parity.json` (and, in r-engine,
  the probes' results; in r-interface, the Play scenarios' steps, `tools/play/README.md`). The comment at its top says which
  tests, and what a case and a match are. `collect.test.mjs` tests it.
- `render.mjs`, `build.mjs`, `page.css`, `page.js`, `test.mjs`: the site itself. They are the same in all three
  repositories, so change them in all three together.

CI runs these scripts' own tests, then `collect.mjs` and `build.mjs` on the library jobs' logs (the `parity-page` job of
`.github/workflows/ci.yml`); its `pages` job publishes the site from main. A failed publish does not fail the run: it
leaves an error at the top of the run's page, and the live page stays as it was. `.github/workflows/parity-page.yml` rebuilds
the published data with a changed page's code without waiting for the tests, and can be run by hand.

## Run it locally

```sh
node tools/parity-page/collect.mjs --records <dir> --out parity.json [--results results.json] --repo <owner>/<repo> --commit <sha>
node tools/parity-page/build.mjs --data parity.json --out site/<repo> [--results results.json] [--frames <dir>]
node --test tools/parity-page/
```

(r-object's `collect.mjs` takes `--logs <dir>` instead of `--records`: the shard runner's logs or a plain `cargo test` run's
output; only r-engine's and r-interface's write results.) Serve
`site/` over HTTP to follow the links between levels: a folder's link opens its `index.html` there. Every page reads
without scripts; `page.js` only shows a tapped result square's line on a touch screen, which shows no titles.

## r-object's categories

- **Documented behaviour:** `documented.json`, written by `python tools/parity-page/documented.py <creator-docs checkout>`,
  lists every property, enum item and method of the classes r-object draws that changes the picture, by area, from
  Roblox's API reference. `probes.json` lists the scenes queued for recording in Studio, each with the cases it decides. A test of `DOC_TESTS` in `collect.mjs` (its expected value from the docs or a
  Studio recording; see "Adding a test module" below) matches when it passes and stands in for the members its comments quote (an enum item several
  properties take, as `NormalId.Right`, only for the property it names too, and one with a case for each of several
  remarks, as `Material.Brick (pre-2022 materials)`, only where it writes the case's whole name) and for the sentences
  they quote (one the pages of several members share, only for the members it names); a member no test quotes,
  and a scene not yet recorded, is a miss. Once a scene is recorded, a test with the recorded value takes its case's place:
  its comment says `Decides "<case>"`, one case a test, and names the recording's folder. A recording r-object's
  constants were fitted on (`FITTED_ON`) decides nothing. A test known to differ goes in as `#[ignore = "known failing: <reason>"]`:
  the suite stays green and the page lists it as a miss with that reason. One that passes only through a value no accepted
  source backs goes in as `#[ignore = "pending Studio recording <probe>: <reason>"]`, a miss listed as not measured.
  To keep a recorded regression test running while it awaits a new recording, add `Not measured: <reason>.` to
  its doc comment and keep its `Decides` line. The case stays in the total once, even if it passes on a PC with an install.
  `not-rendered.json` names the sentences no renderer can show, each with its kind (networking, physics, performance
  advice, page text, localization or Studio editor behaviour, which is what Studio's tools do when inserting: `collect.mjs` refuses any
  other) and reason: the page lists them as not scored, outside the totals. A sentence a picture could show, however hard
  to pin down, stays a miss.
- **Scenes:** the scene board's last comparison. A scene scores only when its Roblox frames come from an allowed source
  (`client.source` in board.json, `ALLOWED_SOURCES` in `tools/board/page.mjs`: `studio-public-api`, or `studio-automation` for recordings
  maintainers made with our own automation tool, which the page names as such); otherwise every scene is a miss, not
  measured.
- **Measured rules:** the tests of `MODULES` (see "Adding a test module" below). A module's tests count only when its header names a Studio recording
  (studio-harness, or studio-automation for our own automation tool's); otherwise each is a miss, not measured. Comparisons with r-object's own earlier output are
  regression tests and never count.

## Adding a test module

A new test module joins the page through one line at the top of its own file, so that modules added at the same time never
edit the same line elsewhere. Put it in the comments before any code, usually as the file's first line:

```rust
// parity-page: doc-tests area=lighting
```

for a module of documented behaviour, where `area` is an area of `documented.json` (the one its tests go to when they quote
no member that names one), and

```rust
// parity-page: measured-rules group="Sun shadows"
```

for a module of measured rules, which is a file in `crates/r-object/src/render/`; `group` is its group's name on the page.
A documented module's path in the test names is its file's (`render/docs_sky_tests.rs` is `render::docs_sky_tests`); a
module declared some other way, with `#[path]` say, adds it: `module=scene::terrain::tests`.

`collect.mjs` finds the markers itself (`registered()`), and adds their modules after the rows of `DOC_TESTS` and `MODULES`.
Those lists hold the modules from before the markers: don't add rows to them. A module that is in a list and has a marker
too must say the same in both, and a marker that is misspelled, below the code or missing a field stops the run, as does
a module with no results in the test logs.

## Cases that need Roblox installed

A recorded scene lit by Roblox's default sky can only be compared on a machine with Roblox installed: r-object reads that sky from
the user's own install and holds no copy of it. CI has none. There such a test draws its scene, so a crash still fails, and compares
nothing, and the case is "not run here": listed apart from the misses with its reason, and not matching in the share. The page counts it from
the maintainers' run instead, a run on a PC with Roblox Studio installed, while that run's record is current:

```
node tools/parity-page/check-installed.mjs --studio <version>
```

runs the groups that have no current record (`--all`: every group; `--group <id>`: one) and writes `data/parity/installed.json`, which is
committed: per group Studio's version, the date and the commit, per case the verdict and the largest difference from Studio, and the
digests of the group's sources. Results only, nothing from the install. `--list` shows what is current. `installed.mjs` has the
format; it is the same file in r-interface. r-object's merge train runs it after each batch it lands whenever a group is out of date,
on that batch's own build and logs, and lands the record with the batch, so a change that puts a record out of date brings a new one.

- A test says what its scene needs twice, and the two must agree or `collect.mjs` stops: its scene is made with `Shot::installed`
  (not `Shot::new`), and its comment says "Needs Roblox's default sky from an install." A scene with a sky of its own is compared
  in CI like any other test.
- A case counts from the record only where CI did not compare it. A test that fails in CI keeps its failure.
- A record is out of date, and its cases not run here again, once anything a case runs through has changed: the renderer's source and
  shaders, the crates that fetch and decode what it draws, the recorded scenes (`installed-sources.mjs`). So the command has to run
  again after such a change; `collect.mjs` says which groups are out of date.
- The page marks each such case "maintainers' run", gives their number apart and names the run's commit and date.

## parity.json (schema 1)

```json
{
	"schema": 1,
	"engine": "r-engine",
	"repo": "<owner>/<repo>",
	"commit": "<sha>",
	"version": "0.19.0",
	"measured": "2026-12-03T12:00:00Z",
	"categories": [{
		"id": "physics",
		"name": "Physics",
		"match": "One sentence: what counts as a match.",
		"roblox": "Roblox Studio 0.747, default solver",
		"how": ["How it is measured, a paragraph each."],
		"groups": [{
			"name": "drop",
			"total": 38,
			"match": 2,
			"failing": [{ "name": "cube", "path": "tools/physics/scenarios/drop/cube.luau", "line": 12, "note": "error" }],
			"passing": [{ "name": "ball", "path": "tools/physics/scenarios/drop/ball.luau" }]
		}]
	}]
}
```

A category's `match` is the sentence its page opens with, and `roblox`, when given, follows it. `how`, when given, is
the detail behind that sentence (the rule, what it is measured against, its checks): the page links it as "How it's
measured", a page of its own.

A category's bar is the sum of its groups. `failing` may list fewer cases than `total - match`, and `passing` (which
older data does not have) fewer than `match`; the page says how many it leaves out. A failing case may give `match`
and `total` instead of a `note`: how many of its results (or frames: `unit`) match Roblox, of how many. The page then
draws it as a small bar with its share. `path` and `line` link a case's results page to its source at `commit`.
A case with `"installed": { "studio": "...", "date": "...", "commit": "..." }`, matching or not, was checked in the maintainers' run
named (above). A group may also list `notRun`: cases the run behind the page could not check, each `{ "name": "...", "reason": "..." }`
with what it lacked ("not run here"), and `unscored`: cases it does not score, in the same form (a scene whose Roblox frames cannot
decide it, say). Neither is in `total`, but a
share counts the cases not run here as not matching (`match` of `total` plus their number), so they never raise it; only
unscored cases stay out of it; the pages count them apart, and the group's page lists them below the scored
cases with their reasons. A group that scores nothing has `total` 0: with cases not run here it is a 0% bar, with only
unscored ones it reads "N not scored" in place of a bar.
`build.mjs` refuses data that does not validate (`validate()` in `render.mjs`).

## Results (results.json)

```json
{
	"schema": 1,
	"engine": "r-engine",
	"commit": "<the same sha as parity.json's>",
	"categories": { "scripts": { "Client": { "animation_clips": {
		"lines": ["Roblox's first line", "..."],
		"differ": [[17, "r-engine's line in place of line 17"], [40, null, [{ "site": "r-object", "href": "rendering/fog/#bloom", "label": "r-object › Rendering › fog › bloom" }]]]
	} } } }
}
```

A case's `lines` are Roblox's, in order, and `differ` lists the ones the engine did not print, by index, each with
the engine's line printed in its place (`null` where it printed none), and may name what causes the difference: failing
cases on one of the three sites, each linking to a folder of that `site` (a group's page, with `#<case>` for the
case's row there). They must add up to the case's counts in `parity.json`, and a matching case has no `differ`
entries; `build.mjs` refuses results that do not (`validateResults()`), and publishes them gzipped as
`results.json.gz`. parity.json stays counts only.

A case's results may also carry `frames`: pictures of what it compares (the Roblox client's frame, the engine's,
their difference), each `{ "src": "<group>/<case>.client.webp", "width": 320, "height": 180, "caption": "Roblox client" }`
with `src` a path inside a frames folder. The case's page shows them after its lines at their own pixel size.
`build.mjs --frames <dir>` names that folder and copies into the site's `frames/` exactly the files the results show;
it refuses results whose frames it cannot find there.

## Bar colors and the README picture

A bar's color is its standing (`standing()` in `render.mjs`): green when every case matches, amber from 90%, orange
from 50% and red below. The figures beside each bar say the same in text. A result square is green or red; the rows
below the grid list the red ones. A case that matches or not as a whole, with no counts or note, shows a red square
where it differs and a full green bar where it matches. What matches in full is listed, in green, below the rest: a
group's page lists the cases that differ, worst share first, then the matching ones (and one row for those `passing`
does not name); a category's groups and the engine's categories keep their order, with the ones that match in full
moved last. Dark mode takes a softer green (`--good` in `page.css`), which also stands further from the red for
colorblind readers.

`build.mjs` also writes `summary.svg` and `summary-dark.svg`: this engine's bars as a picture for its README, in
GitHub's light and dark themes. The README embeds them in a `<picture>` whose dark `<source>` has
`media="(prefers-color-scheme: dark)"`, and links the picture to the page.
