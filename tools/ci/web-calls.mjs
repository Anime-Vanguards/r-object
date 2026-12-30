#!/usr/bin/env node
// tools/ci/web-calls.mjs: finds the calls that compile for a browser and then panic in the page. WebAssembly's std has no clock and no
// threads: Instant::now, SystemTime::now, thread::spawn, a scope's threads and thread::sleep build there and end the module when they
// run. (thread::Builder gives an error instead, which its caller sees.)
// It reads the source of the crates that crates/r-object-web is built from and fails on such a call that EXCEPTIONS does not have.
// What to write instead: web_time::Instant, which is std's own on a desktop, and crate::par::apart for work on a thread of its own.
// Code under #[cfg(test)] or #[cfg(not(target_arch = "wasm32"))] is not read. test.mjs runs it.
// `--files` prints what the browser build is made from instead, as JSON: { crates, files }, `crates` the folders its files are in.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

/** @type {Record<string, [number, string]>} How many such calls a file may have, and why no page gets to them. */
export const EXCEPTIONS = {
	"crates/r-object-assets/src/cache.rs": [2, "the disk cache's writes, after a folder is made, which a page cannot"],
	"crates/r-object-assets/src/http.rs": [2, "downloads: the module makes none"],
	"crates/r-object-assets/src/lib.rs": [3, "downloads: the module makes none"],
	"crates/r-object-assets/src/store.rs": [1, "marks a file on disk used, once it is open"],
	"crates/r-object-assets/src/warm.rs": [3, "downloads ahead: the module makes none"],
	"crates/r-object-image/src/encode.rs": [1, "on two threads or more: a browser does not say how many it has, which is taken as one"],
	"crates/r-object/src/budget.rs": [1, "on the thread that watches a job's memory, which does not start there"],
	"crates/r-object/src/clean.rs": [2, "cleans folders on disk"],
	"crates/r-object/src/in_base.rs": [1, "waits for free memory, which a browser does not say: it is taken as enough"],
	"crates/r-object/src/output.rs": [2, "marks a file on disk used, once it is open"],
	"crates/r-object/src/par.rs": [1, "`apart` itself, which runs the work in place there"],
	"crates/r-object/src/render/gpu.rs": [1, "marks a file on disk used, once it is open"],
	"crates/r-object/src/render/guis.rs": [1, "marks a file on disk used, once it is open"],
	"crates/r-object/src/render/guis/in_render.rs": [1, "draws with r-interface, which a page has none of"],
	"crates/r-object/src/render/lightgrid.rs": [1, "its layers are done in place with one thread, which is all a browser has"],
	"crates/r-object/src/render/mod.rs": [2, "pipelines ahead on two threads or more; and a frame's GUIs, whose thread is refused with an error there"],
	"crates/r-object/src/render/pipelines.rs": [1, "on two threads or more: a browser has one"],
	"crates/r-object/src/render/r_interface.rs": [4, "runs r-interface, a program of its own"],
	"crates/r-object/src/render/streaming.rs": [1, "on the thread that holds what was read ahead, which does not start there"],
	"crates/r-object/src/render/texture_files.rs": [1, "marks a file on disk used, once it is open"],
	"crates/r-object/src/service/http.rs": [1, "talks to the render service over a socket"],
	"crates/r-object/src/testing.rs": [1, "`until`, which unit tests alone call"],
};

const CALLS = /\bthread::(?:spawn|scope|sleep)\b|\bSystemTime::now\b|\bstd::time::Instant\b|\buse std::time::\{[^}]*\bInstant\b/g;
const LEFT_OUT = /^\s*#\[cfg\((?:test|not\(target_arch = "wasm32"\)|all\(test, .*\))\)\]\s*$/;
const read = (file) => fs.readFileSync(file, "utf8").replace(/\r\n/g, "\n");

/** The lines of `text` that a browser build has, each with its number; comments are taken out. */
export function builtLines(text) {
	const lines = text.split("\n"), built = [];
	for (let at = 0; at < lines.length; at++) {
		if (!LEFT_OUT.test(lines[at])) {
			built.push([at + 1, lines[at].replace(/(^|\s)\/\/.*$/, "")]);
			continue;
		}
		// the item the attribute is on ends at the first line of its own indent that closes it (rustfmt sets them so)
		while (/^\s*(#\[|\/\/)/.test(lines[at])) at++;
		const indent = /^\s*/.exec(lines[at])[0];
		const ends = (line) => /[;},]\s*$/.test(line) && line.startsWith(indent) && /^\S/.test(line.slice(indent.length));
		while (at < lines.length - 1 && !ends(lines[at])) at++;
	}
	return built;
}

/** Every file of the crate whose root is `root`, through its `mod` lines. */
export function crateFiles(root) {
	const files = new Set();
	const visit = (file, folder) => {
		if (files.has(file)) return;
		files.add(file);
		const inside = [folder];
		for (const [, line] of builtLines(read(file))) {
			for (const [, inc] of line.matchAll(/\binclude!\s*\(\s*"([^"]+)"\s*\)/g)) {
				const target = path.resolve(path.dirname(file), inc);
				if (fs.existsSync(target)) visit(target, path.dirname(target));
			}
			const [, name, end] = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*([;{])/.exec(line) ?? [];
			if (end === "{" && !line.includes("}")) inside.push(path.join(inside.at(-1), name));
			else if (end === ";") {
				const beside = path.join(inside.at(-1), `${name}.rs`), within = path.join(inside.at(-1), name, "mod.rs");
				visit(fs.existsSync(beside) ? beside : within, path.join(inside.at(-1), name));
			} else if (inside.length > 1 && line === `${"    ".repeat(inside.length - 2)}}`) inside.pop();
		}
	};
	visit(root, path.dirname(root));
	return [...files];
}

/** The folders of the crates in `folder`'s build, itself included, by the paths its manifests name (not those for its tests). */
export function cratesOf(folder, found = new Set()) {
	if (found.has(folder)) return found;
	found.add(folder);
	let section = "";
	for (const line of read(path.join(folder, "Cargo.toml")).split("\n")) {
		section = /^\[(.+)\]\s*$/.exec(line)?.[1] ?? section;
		const at = section === "dependencies" && /^r-object[\w-]*\s*=.*\bpath\s*=\s*"([^"]+)"/.exec(line);
		if (at) cratesOf(path.join(folder, at[1]), found);
	}
	return found;
}

/** The calls of `text`, as `[line number, call]`. */
export const calls = (text) => builtLines(text).flatMap(([number, line]) => [...line.matchAll(CALLS)].map((call) => [number, call[0]]));

/** What is wrong in the r-object at `repo`, a line each. */
export function webCalls(repo, exceptions = EXCEPTIONS) {
	const files = new Set();
	for (const folder of cratesOf(path.join(repo, "crates/r-object-web"))) {
		const root = /^\[lib\][^[]*?^path\s*=\s*"([^"]+)"/ms.exec(read(path.join(folder, "Cargo.toml")))?.[1] ?? "src/lib.rs";
		for (const file of crateFiles(path.join(folder, root))) files.add(file);
	}
	const wrong = [], name = (file) => path.relative(repo, file).replaceAll("\\", "/");
	const known = new Set([...files].map(name));
	for (const file of files) {
		const found = calls(read(file)), [allowed] = exceptions[name(file)] ?? [0];
		if (found.length > allowed) wrong.push(`${name(file)}: ${found.length} calls that panic in a browser, ${allowed} known: ${found.map(([line, call]) => `${call} (line ${line})`).join(", ")}`);
		if (found.length < allowed) wrong.push(`${name(file)}: ${found.length} calls that panic in a browser, and its exception is for ${allowed}: lower it`);
	}
	for (const file of Object.keys(exceptions)) if (!known.has(file)) wrong.push(`${file}: has an exception and is not in the browser build`);
	const manifests = [...cratesOf(path.join(repo, "crates/r-object-web"))].map(name);
	const crates = [...new Set([...known, ...manifests].map((file) => file.split("/").slice(0, 2).join("/")))].sort();
	return { crates, files: [...known], wrong };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
	const { crates, files, wrong } = webCalls(path.resolve(fileURLToPath(import.meta.url), "../../.."));
	if (process.argv.includes("--files")) console.log(JSON.stringify({ crates, files }));
	else {
		for (const line of wrong) console.error(line);
		console.log(`${files.length} files of the browser build read, ${wrong.length} wrong`);
		process.exitCode = wrong.length ? 1 : 0;
	}
}
