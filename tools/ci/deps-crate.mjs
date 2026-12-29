#!/usr/bin/env node
// tools/ci/deps-crate.mjs [--check]: writes crates/r-object-deps/Cargo.toml, a crate without code that names every outside library of
// this workspace with the features the whole build turns on. Cargo picks a library's features from the packages it is asked to build, so
// `-p r-object-mesh` alone compiles its own versions of syn, zstd and a dozen more; `-p r-object-mesh -p r-object-deps` takes the ones
// the whole build has. No crate depends on it, so a program that uses r-object's crates never sees it.
// --check writes nothing and fails when the file is out of date (test.mjs runs it).
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const unix = (text) => text.replace(/\r\n/g, "\n");

// The package that the workspace is for: its root's, or the first that cargo builds by itself
const mainPackage = (meta) => meta.packages.find((p) => path.dirname(p.manifest_path) === path.normalize(meta.workspace_root)) ?? meta.packages.find((p) => p.id === meta.workspace_default_members[0]);

// A marker of the public export, put together here: the export refuses a file that still spells one out
const mark = (name) => `# OSS-${name}`;

// What cargo's metadata doesn't say of a manifest: the names in blocks marked internal (the public repository lacks them), its public
// lines among the features, the dependencies taken from the workspace's list, and that list's features
function readMarks(text) {
	const marks = { internal: new Set(), publicFeatures: [], inherited: new Set(), shared: new Map() };
	let inside = false, section = "";
	for (const line of unix(text).split("\n")) {
		if (line.startsWith(mark("INTERNAL-BEGIN"))) inside = true;
		else if (line.startsWith(mark("INTERNAL-END"))) inside = false;
		section = /^\[(.+)\]\s*$/.exec(line)?.[1] ?? section;
		if (section === "features" && line.startsWith(mark("PUBLIC: "))) marks.publicFeatures.push(line);
		const [, key, dotted, value] = /^([\w-]+)(\.workspace)?\s*=\s*(.*)$/.exec(line) ?? [];
		if (!key) continue;
		if (inside) marks.internal.add(key);
		if (section === "workspace.dependencies") marks.shared.set(key, /features\s*=\s*\[([^\]]*)\]/.exec(value)?.[1].match(/[\w/?-]+/g) ?? []);
		else if (dotted || /\bworkspace\s*=\s*true/.test(value)) marks.inherited.add(key);
	}
	return marks;
}

// The later of two version requirements
function later(a, b) {
	const [x, y] = [a, b].map((req) => (req.match(/\d+/g) ?? []).map(Number));
	for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0) ? a : b;
	return a;
}

/** The crate's manifest, from `cargo metadata --no-deps` and the manifests' text */
export function depsManifest(meta, read) {
	const main = mainPackage(meta), name = `${main.name}-deps`;
	const marks = readMarks(read(main.manifest_path)), { shared } = readMarks(read(path.join(meta.workspace_root, "Cargo.toml")));
	const sections = new Map(), outside = new Set();
	for (const member of meta.packages) {
		if (member.name === name) continue;
		const { inherited } = readMarks(read(member.manifest_path));
		for (const d of member.dependencies) {
			// a crate of this workspace, or what another crate's tests or build script use for themselves
			if (!d.source || (d.kind && member !== main)) continue;
			const at = `${d.target ? `target.'${d.target}'.` : ""}${d.kind ? `${d.kind}-` : ""}dependencies`, key = d.rename ?? d.name;
			if (!sections.has(at)) sections.set(at, new Map());
			const had = sections.get(at).get(key);
			sections.get(at).set(key, {
				...d,
				req: had ? later(had.req, d.req) : d.req,
				optional: d.optional && (had?.optional ?? true),
				defaults: d.uses_default_features || (had?.defaults ?? false),
				features: new Set([...(had?.features ?? []), ...d.features]),
				inherited: inherited.has(key) || (had?.inherited ?? false),
			});
			outside.add(key);
		}
	}
	const quoted = (list) => `[${list.map((x) => `"${x}"`).join(", ")}]`;
	const dependency = ([key, d]) => {
		const [, git, at, commit] = /^git\+([^?#]+)(?:\?(\w+)=([^#]+))?/.exec(d.source) ?? [], parts = [];
		if (d.inherited) parts.push("workspace = true");
		else {
			if (d.rename) parts.push(`package = "${d.name}"`);
			if (git) parts.push(`git = "${git}"`);
			if (at) parts.push(`${at} = "${commit}"`);
			if (d.req !== "*") parts.push(`version = "${d.req.replace(/^\^/, "")}"`);
			if (!d.defaults) parts.push("default-features = false");
		}
		const features = [...d.features].filter((f) => !d.inherited || !shared.get(key)?.includes(f)).sort();
		if (features.length) parts.push(`features = ${quoted(features)}`);
		if (d.optional) parts.push("optional = true");
		return [key, `${key} = { ${parts.join(", ")} }`];
	};
	// a feature of the main crate, without what it turns on in the workspace's own crates
	const feature = ([key, on]) => [key, `${key} = ${quoted(on.filter((x) => !/^dep:|\//.test(x) || outside.has(/^(?:dep:)?([\w-]+)/.exec(x)[1])))}`];
	const lines = (entries) => {
		const internal = entries.filter(([key]) => marks.internal.has(key));
		return [...(internal.length ? [mark("INTERNAL-BEGIN"), ...internal.map(([, x]) => x), mark("INTERNAL-END")] : []), ...entries.filter(([key]) => !marks.internal.has(key)).map(([, x]) => x)];
	};
	const features = Object.entries(main.features).map(feature).filter(([key, text]) => !(outside.has(key) && text === `${key} = ["dep:${key}"]`));
	const byName = ([a], [b]) => (a < b ? -1 : 1), lib = lines(features);
	const publicAt = lib.indexOf(mark("INTERNAL-END")) + 1;
	lib.splice(publicAt, 0, ...marks.publicFeatures);
	const of = { version: main.version, edition: main.edition, "rust-version": main.rust_version, license: main.license };
	return [
		"# Every outside library of this workspace with the features the whole build turns on, and no code: tools/ci/deps-crate.mjs writes it.",
		`# With \`-p ${name}\` beside another crate, a build of that crate takes the libraries the whole build has. Nothing depends on it.`,
		"[package]",
		`name = "${name}"`,
		...Object.entries(of).map(([key, value]) => (marks.inherited.has(key) ? `${key}.workspace = true` : `${key} = "${value}"`)),
		"publish = false",
		"",
		"[lib]",
		'path = "lib.rs"',
		"test = false",
		"doctest = false",
		"",
		...(lib.length ? ["[features]", ...lib, ""] : []),
		...[...sections].sort(([a], [b]) => a.startsWith("target") - b.startsWith("target") || byName([a], [b])).flatMap(([at, list]) => [`[${at}]`, ...lines([...list].sort(byName).map(dependency)), ""]),
	].join("\n");
}

/** Writes the crate, or with `check` says what is wrong with it (undefined: nothing) */
export function depsCrate(root, check) {
	const meta = JSON.parse(execFileSync("cargo", ["metadata", "--no-deps", "--format-version", "1", "--offline"], { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 }));
	const main = mainPackage(meta);
	const folder = path.join(root, "crates", `${main.name}-deps`), file = path.join(folder, "Cargo.toml"), text = depsManifest(meta, (f) => fs.readFileSync(f, "utf8"));
	if (fs.existsSync(file) && unix(fs.readFileSync(file, "utf8")) === text) return undefined;
	if (check) return `crates/${main.name}-deps/Cargo.toml doesn't match the workspace's manifests: run \`node tools/ci/deps-crate.mjs\` and commit it`;
	fs.mkdirSync(folder, { recursive: true });
	fs.writeFileSync(file, text);
	if (!fs.existsSync(path.join(folder, "lib.rs"))) fs.writeFileSync(path.join(folder, "lib.rs"), "//! No code: Cargo.toml is what this crate is for.\n");
	return undefined;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	const wrong = depsCrate(path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../.."), process.argv.includes("--check"));
	if (wrong) {
		console.error(wrong);
		process.exit(1);
	}
}
