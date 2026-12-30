// Tests of the CI tools (the runner that shares r-object's library tests over the CI jobs) and of what the workflow must
// keep: node --test tools/ci/test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawnSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { depsCrate, depsManifest } from "./deps-crate.mjs";
import { hostLock, lockedPackages, otherVersions } from "./host-lock.mjs";
import { refresh, testSeconds } from "./refresh-weights.mjs";
import { RUN_MS, chunks, parseTestList, readWeights, run, shares, unmeasured } from "./test-shard.mjs";
import { builtLines, calls, cratesOf, webCalls } from "./web-calls.mjs";

const WORKFLOW = fs.readFileSync(new URL("../../.github/workflows/ci.yml", import.meta.url), "utf8").replace(/\r\n/g, "\n");
const binary = path.resolve("target/release/deps/r-object-0123abcd.exe");

// A fake spawn: `--list` answers with `listing`, every other call with `code`; records the arguments
function fakeSpawn(listing, code = 0) {
	const calls = [];
	const spawn = (file, args) => {
		calls.push(args);
		return args[0] === "--list" ? { status: 0, stdout: listing } : { status: code, stdout: null };
	};
	return { calls, spawn };
}

test("normal workspace dependencies stay within five crates and the drawing and analysis passes build in parallel", () => {
	const meta = spawnSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], {
		cwd: fileURLToPath(new URL("../../", import.meta.url)), encoding: "utf8", maxBuffer: 8 * 1024 * 1024,
	});
	assert.equal(meta.status, 0, meta.stderr);
	const graph = new Map(JSON.parse(meta.stdout).packages.map(({ name, dependencies }) =>
		[name, dependencies.filter((dep) => dep.kind === null).map((dep) => dep.name)]));
	const drawing = ["draw", "light", "effects", "gui"].map((name) => `r-object-${name}`);
	const analysis = ["cost", "compare", "video", "service"].map((name) => `r-object-${name}`);
	for (const root of [...drawing, ...analysis]) assert.ok(graph.has(root), root);

	// Visit every normal path, including inherited and target-specific dependencies. Outside
	// libraries do not count towards workspace depth, but reaching wgpu is a failure for analysis.
	function visit(path) {
		assert.ok(path.length <= 5, path.join(" -> "));
		const root = path[0];
		for (const to of graph.get(path.at(-1))) {
			const through = [...path, to];
			if (drawing.includes(root)) assert.ok(!drawing.includes(to), through.join(" -> "));
			if (analysis.includes(root)) assert.ok(!analysis.includes(to) && to !== "wgpu" && to !== "r-object-render", through.join(" -> "));
			if (graph.has(to)) visit(through);
		}
	}
	for (const [name, deps] of graph) {
		if (name.startsWith("r-object-tests-")) assert.deepEqual(deps, [], name);
		visit([name]);
	}
});

test("the shares hold every listed test exactly once, for any number of jobs", () => {
	const names = parseTestList("a::first: test\r\na::first_extended: test\r\nz: test\r\nnew_test: test\r\nslow::one: test\r\n");
	const weights = new Map([["slow::one", 90000], ["a::first", 30000], ["gone::test", 50000]]);
	for (const count of [1, 2, 3, 6, 9]) {
		const all = shares(names, weights, count).flatMap((share) => share.names);
		assert.deepEqual(all.sort(), names);
		assert.equal(new Set(all).size, names.length);
	}
});

test("the slow tests are spread longest first, each to the job with the least time so far", () => {
	const names = parseTestList(["s1", "s2", "s3", "s4", "f1", "f2"].map((name) => `${name}: test`).join("\n"));
	const weights = new Map([["s1", 100000], ["s2", 60000], ["s3", 50000], ["s4", 40000], ["f1", 25], ["f2", 25]]);
	const [first, second] = shares(names, weights, 2);
	// 100 alone; 60 + 50 next to it; 40 goes to the first job (100 < 110), the two fast tests to the second (110 + 25 + 25 < 140)
	assert.deepEqual(first.names, ["s1", "s4"]);
	assert.deepEqual(second.names, ["f1", "f2", "s2", "s3"]);
	assert.equal(first.ms, 140000);
	assert.equal(second.ms, 110000 + 2 * 25);
});

test("a test without a measured time counts as the mean of the measured ones, so new tests spread over the jobs", () => {
	const fresh = Array.from({ length: 12 }, (_, i) => `new::test_${String(i).padStart(2, "0")}`);
	const names = parseTestList([...fresh, "old::a", "old::b", "old::c", "old::d", "old::slow"].map((name) => `${name}: test`).join("\n"));
	// a measured time for a test that is gone counts for nothing
	const weights = new Map([["old::a", 1000], ["old::b", 1000], ["old::c", 1000], ["old::d", 1000], ["old::slow", 60000], ["gone::test", 900000]]);
	assert.equal(unmeasured(names, weights), 12800);
	const all = shares(names, weights, 3);
	// counted as fast tests, all twelve went to one job; at 12.8 s each they go round the jobs
	assert.deepEqual(all.map((share) => share.names.filter((name) => name.startsWith("new::")).length), [1, 6, 5]);
	assert.deepEqual(all.map((share) => share.ms), [72800, 76800, 68000]);
	assert.equal(unmeasured(names, new Map()), RUN_MS);
});

test("the weights' refresh reads each test's time from a job's log and takes the median over runs", () => {
	// a job's log as the API gives it, and as `gh run view --log` does (job and step before each line)
	const log = [
		"2026-11-27T05:30:05.6265409Z running 3 tests",
		"2026-11-27T05:30:06.1265409Z test a::fast ... ok",
		"2026-11-27T05:31:06.1265409Z test a::slow ... FAILED",
		"2026-11-27T05:31:16.1265409Z some output a test printed",
		"2026-11-27T05:31:21.1265409Z test a::needs_studio ... ignored, needs a Studio install",
		"2026-11-27T05:31:21.2Z test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 9 filtered out; finished in 75.6s",
		"2026-11-27T05:40:00.0Z some line between the runs",
		"Test r-object's library, part 1 of 6\tTest r-object's library (this job's share)\t2026-11-27T05:41:00.0Z running 1 test",
		"Test r-object's library, part 1 of 6\tTest r-object's library (this job's share)\t2026-11-27T05:41:02.5Z test b::other ... ok",
		// a test cancelled before it ended has no line of its own
		"2026-11-27T05:42:00.0Z test b::unfinished ... ",
	].join("\r\n");
	const times = testSeconds(log);
	assert.deepEqual([...times], [["a::fast", 0.5], ["a::slow", 60], ["a::needs_studio", 15], ["b::other", 2.5]]);
	const old = { "a::fast": 9, "b::unfinished": 40, "c::gone": 3 };
	const second = new Map([["a::slow", 50], ["a::fast", 0.7]]);
	const third = new Map([["a::slow", 70.04]]);
	assert.deepEqual(refresh(old, [times, second, third]), { "a::fast": 0.6, "a::needs_studio": 15, "a::slow": 60, "b::other": 2.5, "b::unfinished": 40, "c::gone": 3 });
	assert.deepEqual(Object.keys(refresh(old, [times], { prune: true })), ["a::fast", "a::needs_studio", "a::slow", "b::other"]);
});

test("the measured times are read as milliseconds, and a time that is not a number of seconds fails", (t) => {
	const weights = readWeights();
	assert.ok(weights.size >= 10, "the slow tests have times");
	for (const ms of weights.values()) assert.ok(Number.isInteger(ms) && ms >= 0);
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "r-object-ci-test-"));
	t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
	const bad = path.join(dir, "weights.json");
	fs.writeFileSync(bad, JSON.stringify({ seconds: { "a::b": "slow" } }));
	assert.throws(() => readWeights(bad), /a::b/);
});

test("a list that is empty, repeats a name or does not read as libtest's fails, and so does a bad share", () => {
	for (const text of ["", "a: test\na: test", "a: test\nunknown", "--skip: test"]) assert.throws(() => parseTestList(text));
	for (const count of [0, -1, 0.5, NaN]) assert.throws(() => shares(["a"], new Map(), count));
	assert.throws(() => run(["6", "6", binary], { spawn: fakeSpawn("a: test").spawn, log: () => {}, weights: new Map() }));
	assert.throws(() => run(["0", "6"], { spawn: fakeSpawn("a: test").spawn, log: () => {}, weights: new Map() }), /missing test binary/);
});

test("a job lists the binary, runs its share by exact name with the given options and exits with the tests' code", () => {
	const listing = "a: test\nb: test\nc: test\n";
	const weights = new Map([["b", 5000], ["a", 25], ["c", 25]]);
	const { calls, spawn } = fakeSpawn(listing, 101);
	const code = run(["1", "2", binary, "--test-threads=1"], { spawn, log: () => {}, weights });
	assert.equal(code, 101);
	assert.deepEqual(calls[0], ["--list", "--format", "terse"]);
	// b (5 s) goes to the first job; a and c to the second
	assert.deepEqual(calls[1], ["--exact", "--test-threads=1", "a", "c"]);
	assert.equal(calls.length, 2);
});

test("a long share runs in several commands, all of them even after a failure, and a failed listing fails the job", () => {
	const names = Array.from({ length: 3000 }, (_, i) => `module::a_test_with_a_fairly_long_name_${String(i).padStart(4, "0")}`);
	assert.ok(chunks(names).length > 1);
	assert.deepEqual(chunks(names).flat(), names);
	for (const chunk of chunks(names)) assert.ok(chunk.reduce((sum, name) => sum + name.length + 3, 0) <= 24000);
	const calls = [];
	let n = 0;
	const spawn = (file, args) => {
		calls.push(args);
		if (args[0] === "--list") return { status: 0, stdout: names.map((name) => `${name}: test`).join("\n") };
		n++;
		return { status: n === 1 ? 1 : 0 };
	};
	assert.equal(run(["0", "1", binary], { spawn, log: () => {}, weights: new Map() }), 1);
	assert.equal(calls.length, 1 + chunks(names).length);
	assert.equal(run(["0", "1", binary], { spawn: () => ({ status: 3, stdout: "" }), log: () => {}, weights: new Map() }), 3);
	assert.throws(() => run(["0", "1", binary], { spawn: () => ({ error: new Error("spawn failed") }), log: () => {}, weights: new Map() }), /spawn failed/);
});

test("with R_OBJECT_TEST_LOG_DIR set, each command writes its results to a log of its own there", () => {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "r-object-test-logs-"));
	try {
		const { calls, spawn } = fakeSpawn("a: test\nb: test\n");
		assert.equal(run(["0", "1", binary, "--test-threads=1"], { spawn, log: () => {}, weights: new Map(), env: { R_OBJECT_TEST_LOG_DIR: dir } }), 0);
		assert.deepEqual(calls[1], ["--exact", "--test-threads=1", "--logfile", `${dir}/r-object-0-0.log`, "a", "b"]);
		const { calls: plain, spawn: plainSpawn } = fakeSpawn("a: test\n");
		run(["0", "1", binary], { spawn: plainSpawn, log: () => {}, weights: new Map(), env: {} });
		assert.ok(!plain[1].includes("--logfile"));
	} finally {
		fs.rmSync(dir, { recursive: true, force: true });
	}
});

test("a job whose share is empty runs nothing", () => {
	const { calls, spawn } = fakeSpawn("a: test\n");
	assert.equal(run(["1", "2", binary], { spawn, log: () => {}, weights: new Map() }), 0);
	assert.equal(calls.length, 1);
});

// The entry runs as cargo starts it, as a separate process. node stands in for the test binary: it rejects the listing's
// --list option with its exit code 9, which the entry must pass on, and a bad command line must exit 1, never 0.
test("the entry starts the test binary and exits with the runner's code, never 0 after a failure", () => {
	const entry = fileURLToPath(new URL("./test-entry.mjs", import.meta.url));
	const listed = spawnSync(process.execPath, [entry, "0", "1", process.execPath], { encoding: "utf8", windowsHide: true });
	assert.ifError(listed.error);
	assert.equal(listed.status, 9, listed.stderr);
	const bad = spawnSync(process.execPath, [entry, "1", "1", process.execPath], { encoding: "utf8", windowsHide: true });
	assert.equal(bad.status, 1);
	assert.match(bad.stderr, /shard index/);
});

test("the workflow runs six library jobs through the entry, each building only the library's test binaries", () => {
	assert.match(WORKFLOW, /part: \[1, 2, 3, 4, 5, 6\]/);
	assert.match(WORKFLOW, /cargo test --release --locked --no-fail-fast --lib --config "target\.x86_64-pc-windows-msvc\.runner=\['node','\$entry','\$\{\{ strategy\.job-index \}\}','\$\{\{ strategy\.job-total \}\}'\]" -- --test-threads=1/);
	assert.match(WORKFLOW, /\$entry = \(Resolve-Path tools\/ci\/test-entry\.mjs\)\.Path\.Replace\('\\', '\/'\)/);
	// everything else of r-object's runs in the targets job: the binary's and the integration tests, the doc tests, the examples
	assert.match(WORKFLOW, /cargo test --release --locked --no-fail-fast -p r-object --bins --test '\*' -- --test-threads=1/);
	assert.match(WORKFLOW, /cargo test --release --locked -p r-object --doc -- --test-threads=1/);
	assert.match(WORKFLOW, /cargo build --release --locked -p r-object --examples/);
	// and the tools' own tests run
	assert.match(WORKFLOW, /node --test tools\/ci\/test\.mjs/);
});

test("the resource budgets run once, at the end of the targets job, on an r-object it builds, writing only under the runner's temp folder", () => {
	const targets = WORKFLOW.split(/^  r-object-targets:\n/m)[1].split(/^  r-object:\n/m)[0];
	const steps = targets.split(/^      - /m);
	const index = name => steps.findIndex(step => step.startsWith(`name: ${name}\n`));
	const budgets = steps[index("Resource budgets")];
	const figures = steps[index("Keep the resource figures")];
	assert.ok(budgets && figures, "the targets job has the resource budget steps");
	assert.equal(WORKFLOW.split("tools/resources/measure.mjs").length, 2, "the budgets run once");
	// the binary it measures comes from the job's first build, not only from a test that might not compile
	const build = index("Build the examples and the r-object binary");
	assert.ok(build > 0 && /cargo build --release --locked -p r-object --examples --bin r-object\n/.test(steps[build]));
	assert.match(budgets, /--r-object target\/release\/r-object\.exe /);
	// after every test step, as the job's last two steps, run after a failed step too
	const order = [build, index("Test r-object's binary and integration tests"), index("Test r-object documentation"), index("Resource budgets"), index("Keep the resource figures")];
	assert.deepEqual(order, [...order].sort((a, b) => a - b));
	assert.equal(index("Keep the resource figures"), steps.length - 1);
	for (const step of [budgets, figures]) assert.match(step, /if: \$\{\{ !cancelled\(\) \}\}/);
	// what it writes goes under runner.temp, passed through env (no context in the script itself)
	for (const line of ["FIGURES: ${{ runner.temp }}/resource-figures", "WORK: ${{ runner.temp }}/resource-budgets", "TEMP: ${{ runner.temp }}", "TMP: ${{ runner.temp }}"]) {
		assert.ok(budgets.includes(`          ${line}\n`), line);
	}
	assert.match(budgets, /--work \$env:WORK --out "\$env:FIGURES\/run\.json"/);
	assert.doesNotMatch(budgets.split(/^        run: \|/m)[1], /\$\{\{/);
	assert.doesNotMatch(budgets + figures, /actions\/cache|CARGO_|RUSTFLAGS/);
	assert.match(figures, /uses: actions\/upload-artifact@[0-9a-f]{40} /);
	assert.match(figures, /path: \$\{\{ runner\.temp \}\}\/resource-figures\n/);
});

test("cost, video and the render service can build independently of Studio comparison", () => {
	const crates = path.resolve(fileURLToPath(import.meta.url), "../../../crates");
	const compare = path.join(crates, "r-object-compare");
	for (const name of ["r-object-cost", "r-object-video", "r-object-service"]) {
		assert.ok(!cratesOf(path.join(crates, name)).has(compare), name);
	}
});

test("base can build independently of the asset store", () => {
	// cratesOf follows path dependencies. The asset store is inherited from the workspace.
	const base = fileURLToPath(new URL("../../crates/r-object-base", import.meta.url));
	for (const folder of cratesOf(base)) {
		assert.doesNotMatch(fs.readFileSync(path.join(folder, "Cargo.toml"), "utf8"), /^\s*r-object-assets(?:\.workspace)?\s*=/m, folder);
	}
});

test("crates/r-object-deps names every outside library as the workspace's manifests do now", () => {
	assert.equal(depsCrate(path.resolve(fileURLToPath(import.meta.url), "../../.."), true), undefined);
});

test("the library list takes the later version and all features of a library that two crates name, and hides what is internal", () => {
	const files = {
		"/w/Cargo.toml": '[workspace.dependencies]\nshared = { version = "1", features = ["a"] }\n',
		"/w/top/Cargo.toml": 'version.workspace = true\n[dependencies]\nshared.workspace = true\n@@INTERNAL-BEGIN\nown = { git = "https://x/own", rev = "abc", optional = true }\n@@INTERNAL-END\npng = "0.18"\n[features]\n@@INTERNAL-BEGIN\ndefault = ["fast", "ours"]\nours = ["dep:own", "low/ours"]\n@@INTERNAL-END\n@@PUBLIC: default = []\nfast = []\n',
		"/w/low/Cargo.toml": '[dependencies]\nshared = { workspace = true, features = ["b"] }\npng = "0.18.1"\n[dev-dependencies]\nonly-low-tests = "1"\n',
	};
	const outside = (name, req, more = {}) => ({ name, source: "registry+x", req, kind: null, rename: null, optional: false, uses_default_features: true, features: [], target: null, ...more });
	const meta = {
		workspace_root: "/w", workspace_default_members: ["top"],
		packages: [
			{ id: "top", name: "top", version: "1.2.3", edition: "2024", rust_version: "1.90", license: "GPL-2.0-or-later", manifest_path: "/w/top/Cargo.toml", features: { default: ["fast", "ours"], ours: ["dep:own", "low/ours"], fast: [] },
				dependencies: [outside("shared", "^1", { features: ["a"] }), outside("own", "*", { source: "git+https://x/own?rev=abc", optional: true }), outside("png", "^0.18"), { ...outside("low", "*"), source: null }, outside("wgpu", "^27", { target: "cfg(windows)", uses_default_features: false })] },
			{ id: "low", name: "low", manifest_path: "/w/low/Cargo.toml", features: {}, dependencies: [outside("shared", "^1", { features: ["a", "b"] }), outside("png", "^0.18.1"), outside("only-low-tests", "^1", { kind: "dev" })] },
		],
	};
	// @@ stands for the start of a marker of the public export, which refuses a file that spells one out
	const marks = (text) => text.replaceAll("@@", `# ${"OSS"}-`);
	const text = depsManifest(meta, (file) => marks(files[file.replaceAll("\\", "/")]));
	assert.equal(text.slice(text.indexOf("[package]")), marks(`[package]
name = "top-deps"
version.workspace = true
edition = "2024"
rust-version = "1.90"
license = "GPL-2.0-or-later"
publish = false

[lib]
path = "lib.rs"
test = false
doctest = false

[features]
@@INTERNAL-BEGIN
default = ["fast", "ours"]
ours = ["dep:own"]
@@INTERNAL-END
@@PUBLIC: default = []
fast = []

[dependencies]
@@INTERNAL-BEGIN
own = { git = "https://x/own", rev = "abc", optional = true }
@@INTERNAL-END
png = { version = "0.18.1" }
shared = { workspace = true, features = ["b"] }

[target.'cfg(windows)'.dependencies]
wgpu = { version = "27", default-features = false }
`));
});

test("the depending program's lock names crates.io for what is in vendor/, and nothing else changes", () => {
	const entry = (name, version, source) => `[[package]]\nname = "${name}"\nversion = "${version}"\n${source ? `source = "${source}"\nchecksum = "00"\n` : ""}dependencies = [\n "ahash",\n]\n`;
	const registry = "registry+https://github.com/rust-lang/crates.io-index";
	const lock = ["# by cargo\nversion = 4\n", entry("r-object", "0.1.0"), entry("rbx_binary", "3.0.1"), entry("rbx_types", "3.2.0", registry)].join("\n");
	const made = hostLock(lock.replaceAll("\n", "\r\n"), (name) => name.startsWith("rbx_"));
	assert.equal(made, lock.replace('version = "3.0.1"\n', `version = "3.0.1"\nsource = "${registry}"\n`));
	assert.deepEqual(lockedPackages(made).map(({ source }) => source), [null, registry, registry]);
	// a version that the workspace doesn't have is named, the program's own package isn't
	const host = `${made}\n${entry("host", "0.1.0")}`;
	assert.deepEqual(otherVersions(lock, host, ["host"]), []);
	assert.deepEqual(otherVersions(lock, host.replace("3.0.1", "3.1.0"), ["host"]), ["rbx_binary 3.1.0 is not a version of the workspace's Cargo.lock"]);
});

test("the program that depends on r-object is tested at the workspace's versions as its lock file has them, then with the newest", () => {
	const locked = WORKFLOW.indexOf("node tools/ci/host-lock.mjs\n          cargo test --locked --manifest-path tests/host/Cargo.toml --lib\n");
	assert.ok(locked > 0);
	assert.ok(WORKFLOW.indexOf("cargo update --manifest-path tests/host/Cargo.toml") > locked);
	// every crate of the workspace that has a folder in vendor/ is in the lock the tool reads
	const names = lockedPackages(fs.readFileSync(new URL("../../Cargo.lock", import.meta.url), "utf8")).filter(({ source }) => !source).map(({ name }) => name);
	for (const name of ["rbx_binary", "rbx_dom_weak"]) assert.ok(names.includes(name), name);
});

test("nothing the browser build is made of calls a clock or a thread that would end the page, but for the known places", () => {
	const repo = path.resolve(fileURLToPath(import.meta.url), "../../..");
	const { crates, files, wrong } = webCalls(repo);
	assert.deepEqual(wrong, []);
	// it reads what the viewer is built from: a file of each kind of crate, one inside another module, and no program's or test's
	for (const file of ["r-object/src/crate_gpu.rs", "r-object/src/render/gui_pass.rs", "r-object-assets/src/store_dirs.rs", "r-object/src/render/mod.rs", "r-object/src/render/skinning/in_render.rs", "r-object/src/scene/made.rs", "r-object-assets/src/lib.rs", "r-object-image/src/dds.rs", "r-object-web/src/viewer.rs"]) assert.ok(files.includes(`crates/${file}`), file);
	assert.deepEqual(files.filter((file) => /tests\.rs$|main\.rs$|studio\/calibrate|video\.rs$/.test(file)), []);
	assert.ok(cratesOf(path.join(repo, "crates/r-object-web")).size >= 13);
	for (const folder of ["r-object", "r-object-render", "r-object-web"]) assert.ok(crates.includes(`crates/${folder}`), folder);
	// one more call in a file, and an exception nothing needs any more
	assert.match(webCalls(repo, {}).wrong.join("\n"), /render\/pipelines\.rs: 1 calls that panic in a browser, 0 known: thread::scope \(line \d+\)/);
	assert.match(webCalls(repo, { "crates/r-object-mesh/src/lib.rs": [1, ""], "crates/gone.rs": [1, ""] }).wrong.join("\n"), /r-object-mesh\/src\/lib\.rs: 0 calls .* lower it[^]*crates\/gone\.rs: has an exception/);
});

test("a call that would end the page is told from one that would not", () => {
	const found = (text) => calls(text).map(([line, call]) => `${line} ${call}`);
	assert.deepEqual(found("let a = std::thread::spawn(run);\nthread::sleep(wait);\nstd::thread::scope(|scope| {});\nlet b = SystemTime::now();"), ["1 thread::spawn", "2 thread::sleep", "3 thread::scope", "4 SystemTime::now"]);
	assert.deepEqual(found("use std::time::Instant;\nuse std::time::{Duration, Instant};\nlet a = std::time::Instant::now();"), ["1 std::time::Instant", "2 use std::time::{Duration, Instant", "3 std::time::Instant"]);
	assert.deepEqual(found("use web_time::Instant;\nuse std::time::Duration;\nlet a = Instant::now(); // not thread::spawn\nstd::thread::Builder::new();\nstd::thread::yield_now();"), []);
	const parts = "fn a() {}\n#[cfg(test)]\nmod tests {\n\tfn b() {\n\t\tthread::spawn(run);\n\t}\n}\n#[cfg(not(target_arch = \"wasm32\"))]\n#[inline]\nfn c(\n\td: u32,\n) {\n\tthread::spawn(run);\n}\n#[cfg(test)]\nmod more;\nfn e() {\n\tthread::spawn(run);\n}";
	assert.deepEqual(found(parts), ["18 thread::spawn"]);
	assert.deepEqual(builtLines(parts).map(([line]) => line), [1, 17, 18, 19]);
});
