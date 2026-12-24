// What r-object's cases that need a Roblox install are made of and run through (installed.mjs): the sources whose change makes a
// PC's recorded run out of date. collect.mjs (the page) and check-installed.mjs (the command that writes the record) both read
// them here, so the two can't disagree.
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

// A group's record id: its area of documented.json, or a measured rule's test module
export const groupId = (area) => `documented-${area}`;
export const ruleGroupId = (module) => `measured-${module.replaceAll('_', '-')}`;

// Every group's sources: the renderer and the scene code a recorded case runs through, its shaders, the crates that fetch and
// decode what it draws, the recorded scenes with Studio's numbers, and the scenes' own list. Wide on purpose: a record that is out
// of date too often costs a run, one that stays current after the code changed would be wrong. A group's own test file is in the
// renderer's folder.
export const SOURCES = [
	{ path: 'crates/r-object/src' },
	{ path: 'crates/r-object/shaders' },
	{ path: 'crates/r-object/build.rs' },
	{ path: 'crates/r-object-assets/src' },
	{ path: 'crates/r-object-image/src' },
	{ path: 'crates/r-object-mesh/src' },
	{ path: 'fixtures/recorded' },
	{ path: 'tools/board/places' },
	{ path: 'tools/parity-page/probes.json' },
];

// The sources by record id, of whatever group asks (installed.mjs `loadInstalled`)
export const sourcesOf = () => new Proxy({}, { get: (_, id) => (typeof id === 'string' && /^(documented|measured)-/.test(id) ? SOURCES : undefined) });

// The bytes this repository publishes of a file, where they differ from the checkout's (installed.mjs `publicText`); null: every file
// is published as it is
export const exportedText = async () => null;
