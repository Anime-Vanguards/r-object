#!/usr/bin/env node
// tools/ci/host-lock.mjs: writes tests/host/Cargo.lock, so that the program there gets every crate at this workspace's version.
//
// The workspace's Cargo.lock says nothing of where the crates in vendor/ come from, as a [patch] supplies them. Copied as it is, cargo
// finds no such crate for the program, which has no [patch], and takes the newest release of each; when one of them then needs a newer
// one of another (rbx_binary 3.1.0 needs rbx_dom_weak 4.3.0), it can't be put back alone. So the copy names crates.io as their source:
// cargo keeps those versions and never looks at a later one. It reads the checksums from crates.io itself.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index";

// The packages of a lock file: [{ name, version, source }], source null for one of the workspace's own or of vendor/
export function lockedPackages(lock) {
	return lock.replace(/\r\n/g, "\n").split(/^\[\[package\]\]$/m).slice(1).map((block) => {
		const field = (key) => new RegExp(`^${key} = "([^"]*)"$`, "m").exec(block)?.[1] ?? null;
		return { name: field("name"), version: field("version"), source: field("source") };
	});
}

// The lock with crates.io as the source of the packages without one that `vendored(name)` is true for
export function hostLock(lock, vendored) {
	return lock.replace(/\r\n/g, "\n").replace(/^name = "([^"]*)"\nversion = "[^"]*"\n(?!source = )/gm, (entry, name) => (vendored(name) ? `${entry}source = "${CRATES_IO}"\n` : entry));
}

// What the program would get at another version than the workspace has, as sentences; `own` are the packages of the program itself
export function otherVersions(workspace, host, own) {
	const known = new Set(lockedPackages(workspace).map(({ name, version }) => `${name} ${version}`));
	return lockedPackages(host).filter(({ name, version }) => !own.includes(name) && !known.has(`${name} ${version}`)).map(({ name, version }) => `${name} ${version} is not a version of the workspace's Cargo.lock`);
}

function main() {
	const root = fileURLToPath(new URL("../..", import.meta.url));
	const at = (...parts) => path.join(root, ...parts);
	const lock = fs.readFileSync(at("Cargo.lock"), "utf8");
	const vendored = (name) => fs.existsSync(at("vendor", name, "Cargo.toml"));
	fs.writeFileSync(at("tests/host/Cargo.lock"), hostLock(lock, vendored));
	// cargo drops what the program doesn't use, adds the program, and fills in the checksums
	execFileSync("cargo", ["metadata", "--manifest-path", at("tests/host/Cargo.toml"), "--format-version", "1"], { stdio: ["ignore", "ignore", "inherit"], windowsHide: true });
	const host = fs.readFileSync(at("tests/host/Cargo.lock"), "utf8");
	const others = otherVersions(lock, host, ["r-object-test-host"]);
	for (const line of others) console.error(line);
	if (others.length) process.exit(1);
	console.log(`tests/host/Cargo.lock has the workspace's versions, from crates.io: ${lockedPackages(host).filter(({ name }) => vendored(name)).map(({ name, version }) => `${name} ${version}`).join(", ")}`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
