# Parity page

A static site, published to GitHub Pages from main: which of this repository's cases match Roblox, one level per page. The first page
lists the categories, a category's page its groups, a group's page its cases, and a case with results has a page of them. r-engine,
r-object and r-interface each publish their own site; the tabs at the top of every page link to the other two.

Every case is in one of five states: Matches, Close, Differs, Not measured or Doesn't apply. [FORMAT.md](FORMAT.md) says what each means,
how they are counted, which reasons a case may give and what the data files hold. It is the same in all three repositories. This file
says how r-object collects its cases.

## Files

- `collect.mjs`: this repository's part. It reads what CI's tests wrote and the scene board's last comparison, and writes `parity.json`
  and the scenes' results. The comment at its top says which tests, and what a case and a match are.
- `documented.json`: the documented behaviour the page counts, by area. `python tools/parity-page/documented.py <creator-docs checkout>`
  writes it from Roblox's API reference.
- `not-rendered.json`: the documented sentences that don't apply to r-object, each with its reason.
- `probes.json`: the scenes to record in Studio, each with the cases it decides.
- `check-installed.mjs`, `installed.mjs`: the cases that need a Roblox install, below.
- `states.mjs`, `render.mjs`, `build.mjs`, `installed.mjs`, `page.css`, `page.js`, `test.mjs`, `FORMAT.md`: the same files in all three
  repositories (r-engine has no `installed.mjs`). `shared.json` names their contents, and `test.mjs` fails when one changes alone.

The workflow (`.github/workflows/ci.yml`) runs these scripts' own tests, then `collect.mjs` and `build.mjs` on the library jobs' logs,
and keeps the site as the `parity-page` artifact. On a push to main the `pages` job publishes it. A failed publish does not fail the
run: it leaves an error at the top of the run's page, and the live page stays as it was.

A push to main that changes this folder also starts `.github/workflows/parity-page.yml`, which rebuilds the site
from the `parity.json` and `results.json.gz` it already publishes and puts it live in a minute or two, without waiting
for the tests. When the published data has another format than the code reads, it leaves the page to CI.

## The categories

- **Documented behaviour:** `documented.json` lists every property, enum item and method of the classes r-object draws that changes the
  picture, and the sentences that say how they look. A documented test takes its expected value from the documentation or from a Studio
  recording. It matches when it passes, and stands in for the members its comments quote (an enum item several
  properties take, as `NormalId.Right`, only for the property it names too, and one with a case for each of several
  remarks, as `Material.Brick (pre-2022 materials)`, only where it writes the case's whole name) and for the sentences
  they quote (one the pages of several members share, only for the members it names). A member no test quotes
  isn't measured ("No test yet"), and neither is a scene of `probes.json` that no test decides ("No recording yet"). Once such
  a scene is recorded, a test with the recorded value takes its case's place:
  its comment says `Decides "<case>"`, one case a test, and names the recording's folder. A recording r-object's
  constants were fitted on (`FITTED_ON`) decides nothing.
- **Scenes** and **Night skies:** the scene board's last comparison (`tools/board/README.md`). `tools/board/page.mjs` turns what the board
  says of a scene into the page's words and reasons, and a text it doesn't know stops the collect. A scene is compared only when its
  Roblox frames come from an allowed source (`client.source` in board.json, `ALLOWED_SOURCES` in `page.mjs`: `studio-public-api`, or
  `studio-automation` for recordings maintainers made with our own automation tool, which the page names as such); otherwise it
  isn't measured.
- **Rendering rules:** the tests of the measured-rule modules. A module's tests count only when its header names a Studio recording
  (studio-public-api or studio-harness, or studio-automation for our own automation tool's); otherwise none of them is measured. A module
  with a scene made by `Shot::installed` is a documented one (below), and the collect refuses it here. Comparisons with r-object's
  own earlier output are regression tests and never count.

## What a test says about its case

- A test known to differ is `#[ignore = "known failing: <what differs>"]`: the suite stays green and the page lists the case under
  Differs. "known failing: 3 of its 6 points differ: ..." shows as the share of points that match. The rest of the text is for whoever
  fixes it and stays in the source.
- Where one point of a scene is known to differ, a second test may hold it there with `shows_but_one`: it passes while every other point
  matches and that one gets no worse. It is a guard and no case. The case is the ignored test, whose text names the guard, and the page
  shows it as open.
- A test whose case isn't measured says so in its comment, `Not measured (<reason>).`, or as `#[ignore = "not measured (<reason>)"]`. The
  reason is a key of `NOT_MEASURED` in `states.mjs`, such as `no-recording` or `recordings-disagree`. A sentence that explains it to a
  reader of the page may follow: `Not measured (recording-incomplete): It doesn't say how long each frame took.` Any other text stops
  the collect. With the comment the test still runs, as a guard against regressions, and its `Decides` line stays: the case is in the
  total once, and never a match, even if the test passes.
- A documented sentence that r-object can't show by its nature goes in `not-rendered.json` with a `reason` of `NOT_APPLICABLE` in
  `states.mjs` and, where it helps, a `note` of one sentence. It is outside the total, so the list is strict: `collect.mjs` refuses a
  reason of its own, a sentence `documented.json` doesn't have, and a member unless it only decides input or is only read by scripts. A
  sentence a picture could show, however hard to pin down, isn't measured instead.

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

for a module of rendering rules, which is a file in `crates/r-object/src/render/`; `group` is its group's name on the page.
A documented module's path in the test names is its file's (`render/docs_sky_tests.rs` is `render::docs_sky_tests`); a
module declared some other way, with `#[path]` say, adds it: `module=scene::terrain::tests`.

`collect.mjs` finds the markers itself (`registered()`), and adds their modules after the rows of `DOC_TESTS` and `MODULES`.
Those lists hold the modules from before the markers: don't add rows to them. A module that is in a list and has a marker
too must say the same in both, and a marker that is misspelled, below the code or missing a field stops the run, as does
a module with no results in the test logs.

## Cases that need Roblox installed

A recorded scene lit by Roblox's default sky can only be compared on a computer with Roblox installed: r-object reads that sky from
the user's own install and holds no copy of it. The public run has none. There such a test draws its scene, so a crash still fails, and
compares nothing. A PC with Roblox Studio installed checks those cases, and the page calls it "our own PC":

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
  in the public run like any other test.
- A measured rule's module may hold such tests too. Its record is the group `measured-<module>`, and a documented area's is
  `documented-<area>`.
- `collect.mjs` counts a case from the record only where the public run did not compare it. A test that fails there keeps its failure.
- A category's "How it's measured" says how many of its cases are from that PC, and the day.
- A record is out of date once anything a case runs through has changed: the renderer's source and
  shaders, the crates that fetch and decode what it draws, the recorded scenes (`installed-sources.mjs`). Its cases aren't measured then
  ("The comparison needs a computer with Roblox Studio installed") until the command runs again: they count in the total and not as
  matches. `collect.mjs` says which groups are out of date.

## Run it locally

```sh
node tools/parity-page/collect.mjs --logs <dir> --out parity.json [--board tools/board/board.json --results results.json] --repo <owner>/<repo> --commit <sha>
node tools/parity-page/build.mjs --data parity.json --out site/<repo> [--results results.json] [--frames tools/board/frames]
node --test tools/parity-page/ tools/board/test.mjs
```

`--logs` is a folder with the shard runner's logs or a plain `cargo test` run's output.

Serve `site/` over HTTP to follow the links between levels: a folder's link opens its `index.html` there. Every page reads
without scripts; `page.js` only shows a tapped result square's line on a touch screen, which shows no titles.

`build.mjs` also writes `summary.svg` and `summary-dark.svg`, the first page's rows as a picture for a README.
