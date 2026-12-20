// Tests of the scene board's page data (page.mjs) and its place in r-object's parity data: node --test tools/board/test.mjs
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { collect, docTests, measuredModules, quoted, quotes, readLogs, sourceTests } from '../parity-page/collect.mjs';
import { notRun, renderSite, renderSummarySvg, validate, validateResults } from '../parity-page/render.mjs';
import { ALLOWED_SOURCES, boardCategory, caseResults, percent } from './page.mjs';

const frame = (group, name, side) => ({ src: `${group}/${name}.${side}.webp`, caption: side, width: 640, height: 360 });

function scene(group, name, scores) {
	return {
		group, name, key: `${group}-${name}`, takes: 2, size: [640, 360], quality: 21,
		clientShare: 0, clientMax: 0, pastShare: 0, pastPixels: 0, maxDiff: 1, maxPast: 0, tiles: { size: 64, count: 66, crowded: 0, far: 0 },
		status: 'matches', frames: [frame(group, name, 'client')], ...scores,
	};
}

// tiles that fail the count test, the distance test or both
const crowded = { size: 64, count: 66, crowded: 3, far: 0, mostPast: [212, 37.5] };
const far = { size: 64, count: 66, crowded: 0, far: 2, furthest: [6.4, 3.1] };
const both = { size: 64, count: 66, crowded: 1, far: 5, mostPast: [40, 16], furthest: [9.25, 2] };

function board(cases) {
	return {
		schema: 1, r_object: '0123456789abcdef0123456789abcdef01234567', measured: '2026-12-08T12:00:00Z',
		client: { build: '0.747.0.7471481', studio: 'Roblox Studio 0.747.0.7471481', source: ALLOWED_SOURCES[0] }, rule: 'The rule.',
		groups: [{ id: 'shapes', title: 'Part shapes' }, { id: 'mesh-parts', title: 'Mesh parts' }],
		cases,
	};
}

test('a share reads as a percentage with two significant digits', () => {
	assert.equal(percent(0), '0 %');
	assert.equal(percent(0.001636), '0.16 %');
	assert.equal(percent(0.31806), '32 %');
	assert.equal(percent(0.000004), '0.0004 %');
	assert.equal(percent(1), '100 %');
});

test('a matching scene has three results and no differing ones', () => {
	const r = caseResults(scene('shapes', 'block', { clientShare: 0.0012 }));
	assert.equal(r.lines.length, 3);
	assert.deepEqual(r.differ, []);
	assert.match(r.lines[0], /640x360/);
	assert.match(r.lines[1], /in every 64 px tile: at most 3 for each pixel whose takes differ around it, plus 16/);
	assert.match(r.lines[2], /at most 1\.5x the client's own, plus 2\/255/);
	assert.equal(r.frames.length, 1);
});

test('a scene that differs shows r-object\'s figure in place of each check it fails', () => {
	const count = caseResults(scene('shapes', 'a', { status: 'differs', tiles: crowded }));
	assert.deepEqual(count.differ, [[1, '3 of 66 tiles hold more: up to 212 pixels past the floor where the client allows 37']]);
	const distance = caseResults(scene('shapes', 'b', { status: 'differs', tiles: far }));
	assert.deepEqual(distance.differ, [[2, '2 of 66 tiles are further: up to 6.4/255 where the client allows 3.1/255']]);
	assert.deepEqual(caseResults(scene('shapes', 'c', { status: 'differs', tiles: both })).differ.map((d) => d[0]), [1, 2]);
});

test('a scene where the client varies is also judged by its windows\' fit, a fourth check', () => {
	const varying = { clientShare: 0.5, pastShare: 0.6 };
	const fits = caseResults(scene('materials', 'a', { ...varying, fit: { windows: 112, failing: 5, median: 0.9, worst: 1.4, own: 4 } }));
	assert.deepEqual(fits.differ, []);
	assert.equal(fits.lines.length, 4);
	assert.match(fits.lines[3], /of 112 windows past 3x their fit \+ 2\/255/);
	const turned = caseResults(scene('materials', 'b', { ...varying, status: 'differs', fit: { windows: 112, failing: 2, median: 1.3, worst: 2, own: 4 } }));
	assert.deepEqual(turned.differ, [[3, 'Where the client varies: 2 of 112 windows past their limit, median 1.3x the client\'s own fit']]);
	const local = caseResults(scene('materials', 'c', { ...varying, status: 'differs', fit: { windows: 112, failing: 12, median: 1, worst: 3, own: 4 } }));
	assert.deepEqual(local.differ.map((d) => d[0]), [3]);
	const tiles = caseResults(scene('materials', 'e', { ...varying, status: 'differs', tiles: far, fit: { windows: 112, failing: 0, median: 1, worst: 1, own: 4 } }));
	assert.deepEqual(tiles.differ.map((d) => d[0]), [2]);
	assert.throws(() => caseResults(scene('materials', 'd', { ...varying, fit: { windows: 112, failing: 12, median: 1, worst: 3, own: 4 } })), /checks say otherwise/);
});

test('a scene r-object drew no frame for fails all three checks, with the reason', () => {
	const r = caseResults(scene('shapes', 'a', { status: 'differs', reason: 'r-object drew nothing (render failed)', pastShare: undefined }));
	assert.deepEqual(r.differ, [[0, 'r-object drew nothing (render failed)'], [1, null], [2, null]]);
});

test('a verdict its checks do not bear out is refused', () => {
	assert.throws(() => caseResults(scene('shapes', 'a', { status: 'differs', pastShare: 0.2 })), /checks say otherwise/);
	assert.throws(() => caseResults(scene('shapes', 'a', { tiles: crowded })), /checks say otherwise/);
});

test('the Scenes category counts each group and lists its scenes, and says how many sit near the floor', () => {
	const { category, results } = boardCategory(board([
		scene('shapes', 'block'),
		scene('shapes', 'wedge', { status: 'differs', pastShare: 0.0004, tiles: crowded, near: true }),
		scene('mesh-parts', 'tetra', { status: 'differs', pastShare: 0.3, tiles: both, near: false }),
	]));
	assert.equal(category.id, 'scenes');
	assert.deepEqual(category.groups.map((g) => [g.name, g.match, g.total]), [['Part shapes', 1, 2], ['Mesh parts', 0, 1]]);
	assert.deepEqual(category.groups[0].failing, [{ name: 'wedge', path: 'tools/board/groups/shapes.py', match: 2, total: 3 }]);
	assert.deepEqual(category.groups[1].failing[0].path, 'tools/board/groups/mesh_parts.py');
	assert.equal(category.match, 'Scenes r-object draws the same as Roblox.');
	assert.equal(category.roblox, undefined);
	assert.equal(category.how[0], 'The rule.');
	assert.match(category.how[1], /^Measured on r-object 0123456 against Roblox Studio 0\.747\.0\.7471481, at graphics quality 21\.$/);
	assert.match(category.how.at(-1), /^1 of the 2 scenes that differ are near the floor/);
	assert.deepEqual(Object.keys(results), ['Part shapes', 'Mesh parts']);
});

test('misses whose reference texture load is unverified stay in the count, with the share without them beside it', () => {
	const { category } = boardCategory(board([
		scene('shapes', 'block'),
		scene('shapes', 'wedge', { status: 'differs', pastShare: 0.3, tiles: both, near: false, referenceTextureLoad: 'unverified' }),
		scene('mesh-parts', 'tetra', { status: 'differs', pastShare: 0.3, tiles: both, near: false }),
	]));
	assert.deepEqual(category.groups.map((g) => [g.match, g.total]), [[1, 2], [0, 1]]);
	assert.match(category.how.at(-1), /^1 of the 2 scenes that differ are scored against takes whose textures may not have loaded .* without them, 1 of 2 scenes match \(50 %\)\.$/);
	const pending = boardCategory(board([scene('shapes', 'wedge', { status: 'differs', pastShare: 0.3, tiles: both, near: false, texturePending: ['Wood'] })])).category;
	assert.match(pending.how.at(-1), /^1 of the 1 scenes that differ draw a material whose texture files the recorder does not map yet \(texture pending\)/);
});

test('a scene without checked textures counts as not matching, as a case not run, so it never raises the share', () => {
	const scored = [scene('shapes', 'block'), scene('shapes', 'wedge', { status: 'differs', pastShare: 0.2, tiles: far })];
	const wood = { status: 'unchecked', reason: 'not recorded with checked textures', tiles: undefined, pastShare: undefined };
	const waiting = { ...board([...scored, scene('shapes', 'wood', wood), scene('mesh-parts', 'slate', wood)]) };
	waiting.columns = [{ id: 'night', name: 'Night', match: 'M.', how: ['H.'], cases: [{ group: 'shapes', name: 'block', status: 'matches' }, { group: 'shapes', name: 'wood', status: 'unchecked' }] }];
	const { category, results, extra } = boardCategory(waiting);
	assert.deepEqual(category.groups.map((g) => [g.name, g.match, g.total, g.notRun.map((c) => [c.name, c.reason])]), [
		['Part shapes', 1, 2, [['wood', 'not recorded with checked textures']]],
		['Mesh parts', 0, 0, [['slate', 'not recorded with checked textures']]],
	]);
	assert.ok(category.groups.every((g) => !g.unscored), 'not listed apart, where it would leave the share');
	assert.deepEqual(Object.keys(results['Part shapes']), ['block', 'wedge']);
	assert.match(category.how.at(-1), /^The share fell when this rule began, .* r-object draws them as it did before\.$/);
	assert.match(category.how.at(-2), /^1 scenes match, 1 differ and 2 wait for checked textures: .* counts as not matching\.$/);
	assert.deepEqual(extra[0].groups.map((g) => [g.match, g.total, g.notRun.length, g.unscored]), [[1, 1, 1, undefined]]);
	// (the page's own share: matches over the scored scenes and the waiting ones together)
	const page = (cat) => { const all = cat.groups.reduce((n, g) => n + g.total + notRun(g), 0); return cat.groups.reduce((n, g) => n + g.match, 0) / all; };
	assert.equal(page(category), 1 / 4);
	assert.ok(page(category) < page(boardCategory(board(scored)).category));
	assert.doesNotMatch(boardCategory(board(scored)).category.how.join(' '), /checked textures/);
});

test('the rule\'s check on the client itself is stated beside it, on the scenes held out of its calibration', () => {
	const tried = board([scene('shapes', 'block')]);
	tried.clientCheck = { take: 3, scored: 1037, matches: 1005, near: 9, heldOut: { scored: 512, matches: 493, near: 5 } };
	assert.equal(boardCategory(tried).category.how[2], "The rule's check, on the client itself: its take 3, scored against its other takes as r-object is, matches 493 of the 512 scenes held out of the calibration (96.3 %), and 1005 of all 1037 scenes that have one (96.9 %); 9 more of them sit near the floor.");
	delete tried.clientCheck.heldOut;
	assert.match(boardCategory(tried).category.how[2], /matches 1005 of all 1037 scenes that have one \(96\.9 %\);/);
});

test('a scene the client\'s frames cannot decide is listed apart with its reason, and the share is of the rest', () => {
	const { category, results } = boardCategory(board([
		scene('shapes', 'block'),
		scene('shapes', 'wedge', { status: 'differs', pastShare: 0.2, tiles: far }),
		scene('shapes', 'ball', { status: 'uncaptured' }),
		scene('shapes', 'spin', { status: 'unsettled' }),
		scene('mesh-parts', 'slate', { status: 'varies', reason: 'the client\'s takes do not fit each other at any shift' }),
	]));
	assert.deepEqual(category.groups.map((g) => [g.name, g.match, g.total]), [['Part shapes', 1, 2], ['Mesh parts', 0, 0]]);
	assert.deepEqual(category.groups[0].unscored, [
		{ name: 'ball', path: 'tools/board/groups/shapes.py', reason: 'fewer than two client takes of it yet' },
		{ name: 'spin', path: 'tools/board/groups/shapes.py', reason: 'the client was still changing when its frames were taken' },
	]);
	assert.deepEqual(category.groups[1].unscored.map((u) => u.reason), ['the client\'s takes do not fit each other at any shift']);
	assert.match(category.how.at(-2), /^0 of the 1 scenes that differ are near the floor/);
	assert.match(category.how.at(-1), /^3 scenes are not scored and are listed apart: 1 where the client's own takes differ too widely for pixels to decide them, 1 where the client was still changing when its frames were taken, 1 with fewer than two client takes yet\.$/);
	assert.deepEqual(Object.keys(results['Part shapes']), ['block', 'wedge']);
	assert.deepEqual(results['Mesh parts'], {});
	assert.doesNotMatch(boardCategory(board([scene('shapes', 'block')])).category.match, /not scored/);
	assert.throws(() => boardCategory(board([scene('shapes', 'block', { status: 'odd' })])), /status odd/);
});

// every test of the measured-rule and documented modules, passing
const allLogs = () => new Map([
	...measuredModules().map(([module]) => [`render::${module}::some_test`, 'ok']),
	...docTests().map(([module]) => [`${module}::some_test`, 'ok']),
]);

test('a board whose client is not an allowed source scores nothing: every scene is listed apart as not measured on this page', () => {
	const old = board([scene('shapes', 'block'), scene('shapes', 'wedge', { status: 'differs', pastShare: 0.2, tiles: far }), scene('shapes', 'spin', { status: 'unsettled' })]);
	delete old.client.source;
	const { category, results } = boardCategory(old);
	assert.deepEqual(category.groups.map((g) => [g.name, g.match, g.total]), [['Part shapes', 0, 0]]);
	assert.deepEqual(category.groups[0].failing, []);
	assert.equal(category.groups[0].unscored.length, 3);
	assert.ok(category.groups[0].unscored.every((c) => /^not measured on this page: /.test(c.reason)));
	assert.match(category.how[0], /^Not measured on this page: these 3 scenes/);
	const { data } = collect(allLogs(), { repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567', board: old });
	assert.deepEqual(validate(data), []);
	assert.deepEqual(results, {});
	old.client.source = 'some-capture-tool';
	assert.equal(boardCategory(old).category.groups[0].match, 0);
	// (our own automation tool's frames score, and the page says what recorded them)
	old.client.source = 'studio-automation';
	const tool = boardCategory(old).category;
	assert.equal(tool.groups[0].match, 1);
	assert.ok(tool.how.some((p) => p.startsWith('Maintainers recorded the Roblox frames with our own automation tool, which injects code')));
	old.client.source = 'studio-public-api';
	assert.ok(!boardCategory(old).category.how.some((p) => /automation/.test(p)));
});

test('a scene set apart for a reason of its own is listed apart with it, and other rulings\' columns are categories of their own beside Scenes', () => {
	const b = board([scene('shapes', 'block'), { group: 'shapes', name: 'lit-soft', key: 'k2', size: [640, 360], quality: 21, status: 'excluded', reason: 'lit Soft: waiting on a Studio play-test take of Soft sky light' },
		{ group: 'shapes', name: 'one-take', key: 'k3', size: [640, 360], quality: 21, takes: 1, status: 'uncaptured', reason: 'its second take is still to be recorded' }]);
	b.columns = [{ id: 'scenes-stars', name: 'Scenes: night sky, star statistics', match: 'Night scenes.', how: ['How.'], cases: [
		{ group: 'shapes', name: 'block', key: 'k1', status: 'matches' },
		{ group: 'shapes', name: 'night', key: 'k4', status: 'differs', reason: 'the takes\' stars disagree' },
		{ group: 'mesh-parts', name: 'sky', key: 'k5', status: 'excluded', reason: 'not decidable' }] }];
	// (a withdrawn ruling's column stays in board.json with its results and is no category of the page)
	b.retiredColumns = [{ id: 'scenes-faces', name: 'Scenes: texture placement, face rule', match: 'Textured scenes.', how: ['How.'], retired: { date: '2026-12-18', reason: 'It overstated.' },
		cases: [{ group: 'shapes', name: 'block', key: 'k1', status: 'matches' }] }];
	const { category, extra } = boardCategory(b);
	assert.deepEqual(category.groups.map((g) => [g.name, g.match, g.total]), [['Part shapes', 1, 1]]);
	assert.deepEqual(category.groups[0].unscored.map((u) => u.reason), ['lit Soft: waiting on a Studio play-test take of Soft sky light', 'its second take is still to be recorded']);
	assert.equal(extra.length, 1);
	assert.deepEqual(extra[0].groups.map((g) => [g.name, g.match, g.total]), [['Part shapes', 1, 2], ['Mesh parts', 0, 0]]);
	assert.equal(extra[0].groups[0].failing[0].note, 'the takes\' stars disagree');
	assert.equal(extra[0].groups[1].unscored[0].reason, 'not decidable');
	const { data, results } = collect(allLogs(), { repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567', board: b });
	assert.deepEqual(data.categories.map((c) => c.id), ['documented', 'scenes', 'scenes-stars', 'rendering']);
	assert.deepEqual(validate(data), []);
	assert.deepEqual(validateResults(data, results), []);
});

test('a scene changed after it was recorded is a miss with its reason and no pictures, whatever the board\'s client', () => {
	const changed = { group: 'shapes', name: 'wedge', size: [640, 360], quality: 21, status: 'stale', reason: 'stale: its maps were replaced' };
	const miss = { name: 'wedge', path: 'tools/board/groups/shapes.py', note: 'stale: its maps were replaced' };
	const measured = board([scene('shapes', 'block'), changed]);
	const { category } = boardCategory(measured);
	assert.deepEqual(category.groups.map((g) => [g.name, g.match, g.total]), [['Part shapes', 1, 2]]);
	assert.deepEqual(category.groups[0].failing, [miss]);
	const { data, results } = collect(allLogs(), { repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567', board: measured });
	assert.deepEqual(validate(data), []);
	assert.deepEqual(validateResults(data, results), []);
	delete measured.client.source;
	const unmeasured = boardCategory(measured).category.groups[0];
	assert.deepEqual([unmeasured.match, unmeasured.total], [0, 0]);
	assert.deepEqual(unmeasured.unscored.map((c) => c.name), ['block', 'wedge']);
	assert.ok(unmeasured.unscored.every((c) => /^not measured on this page: /.test(c.reason)));
});

test('r-object\'s parity data puts the documented behaviour first, then the scenes, and passes the page\'s own checks', () => {
	const { data, results } = collect(allLogs(), {
		repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567', measured: '2026-12-08T12:00:00Z',
		board: board([scene('shapes', 'block'), scene('shapes', 'wedge', {
			status: 'differs', pastShare: 0.2, tiles: crowded, frames: [frame('shapes', 'wedge', 'client'), frame('shapes', 'wedge', 'r-object')],
		})]),
	});
	assert.deepEqual(data.categories.map((c) => c.id), ['documented', 'scenes', 'rendering']);
	assert.deepEqual(validate(data), []);
	assert.deepEqual(validateResults(data, results), []);
	assert.equal(results.categories.scenes['Part shapes'].wedge.frames.length, 2);
});

test('a measured rule held to frames from a source that is not allowed is a miss, not measured, whatever its test says: never left out of the total', () => {
	const { data } = collect(allLogs(), { repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567' });
	const rules = data.categories.find((c) => c.id === 'rendering');
	// (each module's one test passes in these logs: it matches where the module names an accepted recording, else it is a miss)
	assert.ok(rules.groups.every((g) => g.unscored === undefined && g.total === 1 && g.match + g.failing.length === 1));
	assert.ok(rules.groups.every((g) => g.failing.every((c) => /^not measured: /.test(c.note))));
	assert.deepEqual(validate(data), []);
});

test('a category that scores nothing because its source is not allowed reads "not measured on this page" with its count, never 0%', () => {
	const old = board([scene('shapes', 'block'), scene('shapes', 'wedge')]);
	delete old.client.source;
	const { data } = collect(allLogs(), { repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567', board: old });
	const svg = renderSummarySvg(data);
	assert.match(svg, /Scenes 2 not measured on this page/);
	assert.doesNotMatch(svg, /Scenes 0%/);
	// (a measured rule without an accepted recording is a miss: its row reads as a share, never as "not measured on this page")
	assert.doesNotMatch(svg, /Measured rules \d+ not measured on this page/);
	assert.match(svg, /Measured rules \d+(\.\d+)?%/);
	const site = renderSite(data);
	const index = (Array.isArray(site) ? site : site.pages ?? []).find((p) => p.dir === '')?.html ?? '';
	assert.match(index, /2 not measured on this page/);
});

test('without a board, r-object\'s parity data is the documented behaviour and the measured rules, with no results', () => {
	const { data, results } = collect(allLogs(), { repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567' });
	assert.deepEqual(data.categories.map((c) => c.id), ['documented', 'rendering']);
	assert.deepEqual(validate(data), []);
	assert.equal(results, null);
});

test('a documented test stands for the members its doc comment quotes', () => {
	assert.deepEqual([...quoted('Atmosphere.Density: "how much" and Enum.Material.Neon, ParticleEmitter:Emit() and Trail:Clear')].sort(),
		['Atmosphere.Density', 'Material.Neon', 'ParticleEmitter:Emit()', 'Trail:Clear()']);
});

test('a test module\'s tests are read with their doc comment and the reason they are ignored', () => {
	const tests = sourceTests([
		'/// Sky.StarCount: "how many stars".',
		'#[test]',
		'fn stars_count() {}',
		'',
		'/// Beam.Segments: "pieces".',
		'#[test]',
		'#[ignore = "known failing: r-object draws 10 pieces"]',
		'fn beam_segments() {}',
	].join('\n'));
	assert.deepEqual(tests.map((t) => [t.fn, t.line, t.doc, t.ignore]), [
		['stars_count', 3, 'Sky.StarCount: "how many stars".', null],
		['beam_segments', 8, 'Beam.Segments: "pieces".', 'known failing: r-object draws 10 pieces'],
	]);
});

test('test logs are read from the shard runner\'s lines and from plain cargo test output', () => {
	const dir = mkdtempSync(join(tmpdir(), 'ror-logs-'));
	writeFileSync(join(dir, 'shard.log'), 'ok render::a::x\nfailed render::a::y\n');
	writeFileSync(join(dir, 'cargo.txt'), 'test render::b::z ... ok\ntest render::b::w ... FAILED\ntest render::b::v ... ignored, slow\n');
	assert.deepEqual([...readLogs(dir)].sort(), [['render::a::x', 'ok'], ['render::a::y', 'failed'], ['render::b::v', 'ignored'], ['render::b::w', 'failed'], ['render::b::z', 'ok']]);
});

test('a documented sentence is covered only by a test that quotes six of its words in a row', () => {
	const rule = 'sets whether the sun moon and stars will render in the skybox';
	assert.ok(quotes(' sky celestialbodiesshown sets whether the sun moon and stars will render ', rule));
	assert.ok(!quotes(' the sun moon and stars ', rule));
	assert.ok(quotes(' defaults to 21 ', 'defaults to 21'));
});
