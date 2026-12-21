// collect.mjs's own tests (r-object's part of the page; test.mjs is the same in all three repositories)
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { DOC_TESTS, FITTED_ON, MODULES, collect, coverage, coversRule, decides, docTests, drawsOwnArt, facesNote, ignoredNote, marker, measuredGroup, measuredModules, ownArtNote, markShared, notRendered, quoted, readLogs, registered, union } from './collect.mjs';

test('an enum item several properties take is covered only for the property a test names too', () => {
	const areas = [
		{ id: 'lights', cases: [{ name: 'Side.Top (Lamp.Face)' }, { name: 'Lamp.Face' }] },
		{ id: 'vfx', cases: [{ name: 'Side.Top (Jet.Direction)' }, { name: 'Mode.Loop (Jet.Mode)' }, { name: 'Rock.Moss (old ones)' }, { name: 'Jet:Stop()' }, { name: 'Jet.Rate: five a second', quote: 'five a second' }] },
	];
	const { known, covers, isCovered } = coverage(areas);
	const covered = (doc) => {
		const { names, area } = covers([...quoted(doc, known)]);
		return { area, names: areas.flatMap((a) => a.cases).filter((c) => isCovered(c, new Set(names))).map((c) => c.name) };
	};
	assert.deepEqual(covered('Side.Top as Jet.Direction'), { area: 'vfx', names: ['Side.Top (Jet.Direction)'] });
	assert.deepEqual(covered('Side.Top on Lamp.Face'), { area: 'lights', names: ['Side.Top (Lamp.Face)', 'Lamp.Face'] });
	assert.deepEqual(covered('Side.Top alone'), { area: null, names: [] });
	// one property's items, and remarks that name no property, need nothing more
	assert.deepEqual(covered('Mode.Loop'), { area: 'vfx', names: ['Mode.Loop (Jet.Mode)'] });
	assert.deepEqual(covered('Rock.Moss'), { area: 'vfx', names: ['Rock.Moss (old ones)'] });
	assert.deepEqual(covered('Jet:Stop()'), { area: 'vfx', names: ['Jet:Stop()'] });
});

test('a log gives every test its result, an ignored one with its reason before the name too', () => {
	const dir = mkdtempSync(join(tmpdir(), 'r-object-logs-test-'));
	try {
		writeFileSync(join(dir, '0-0.log'), [
			'ok render::post::blur_12',
			'ignored render::post::plain',
			'ignored: known failing: 9 of 9 points differ: [-20.66665, 6.2, -1.26]: [127.0, 131.0, 137.0], Studio [127.8, 147.2, 158.5] render::sky::density_0_6',
			'failed render::post::bloom',
			'failed: panicked with the wrong message render::post::panics',
			'',
		].join('\n'));
		writeFileSync(join(dir, 'run.txt'), 'test render::sky::haze ... ignored, needs a Studio install\ntest render::sky::glare ... FAILED\n');
		assert.deepEqual(Object.fromEntries(readLogs(dir)), {
			'render::post::blur_12': 'ok',
			'render::post::plain': 'ignored',
			'render::sky::density_0_6': 'ignored',
			'render::post::bloom': 'failed',
			'render::post::panics': 'failed',
			'render::sky::haze': 'ignored',
			'render::sky::glare': 'failed',
		});
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
});

test('an ignored test is known to differ, or not measured while it waits for a Studio recording', () => {
	assert.equal(ignoredNote('known failing: 10 pieces'), 'known to differ: known failing: 10 pieces');
	assert.equal(ignoredNote('pending Studio recording x: y'), 'not measured: pending Studio recording x: y');
	assert.equal(ignoredNote("undecided: Studio's own takes differ"), "not decided: Studio's own takes differ");
});

test('a measured rule ignored as known to differ, or one no allowed source can record, is a miss in its row with its reason, counted once', () => {
	const source = [
		'//! Rules against recordings maintainers made with our own automation tool (studio-automation).',
		'#[test]',
		'fn passes() {}',
		'#[ignore = "known failing: recorded 4, r-object 9"]',
		'#[test]',
		'fn differs() {}',
		'#[test]',
		'#[ignore = "known failing: recorded 2, r-object 5"]',
		'fn differs_too() {}',
		'/// Draws its own levels. Not measured: no allowed source makes a texture of chosen mip levels.',
		'#[test]',
		'fn passes_unmeasured() {}',
	].join('\n');
	// (libtest's --logfile line for an #[ignore = "..."] test puts the reason before the name: read once, as one result)
	const dir = mkdtempSync(join(tmpdir(), 'measured-'));
	writeFileSync(join(dir, 'lib.log'), ['ok render::m_tests::passes', 'ignored: known failing: recorded 4, r-object 9 render::m_tests::differs', 'ignored: known failing: recorded 2, r-object 5 render::m_tests::differs_too', 'ok render::m_tests::passes_unmeasured', 'ignored render::other::x'].join('\n'));
	const results = readLogs(dir);
	rmSync(dir, { recursive: true, force: true });
	const { automated, group } = measuredGroup('m_tests', 'M', 'src/m_tests.rs', source, results);
	assert.equal(automated, true);
	assert.deepEqual([group.total, group.match, group.unscored], [4, 1, undefined]);
	assert.deepEqual(group.failing.map((t) => [t.name, t.note]), [['differs', 'known to differ: known failing: recorded 4, r-object 9'], ['differs too', 'known to differ: known failing: recorded 2, r-object 5'], ['passes unmeasured', 'not measured: no allowed source makes a texture of chosen mip levels']]);
	// (a module whose frames are not an accepted recording counts every test as a miss, not measured: never a higher share)
	const old = measuredGroup('m_tests', 'M', 'src/m_tests.rs', source.replace('maintainers made with our own automation tool (studio-automation)', 'a Roblox 0.747 client'), results);
	assert.deepEqual([old.group.total, old.group.match, old.group.failing.length, old.group.unscored, old.automated], [4, 0, 4, undefined, false]);
	assert.ok(old.group.failing.every((t) => t.note.startsWith('not measured: ')));
});

test('the page says how many blocks are judged by their faces, how many match and how many nothing can decide', () => {
	assert.equal(facesNote([{ doc: 'Decides "a". Points: its top.', ok: true }]), null);
	const doc = 'Decides "a". Judged by its faces.';
	const note = facesNote([{ doc, ok: true }, { doc, ok: false, ignore: 'known failing: 3 darker' }, { doc, ok: false, ignore: "undecided: Studio's own takes differ" }, { doc, ok: false }, { doc: 'Decides "b".', ok: true }]);
	assert.match(note, /^Studio places many textures differently each time.*For 4 recorded blocks/);
	assert.match(note, /3 of the 4 can be decided that way, and 1 match\. The other 1 stay misses/);
});

test('an item with several cases is covered for a remark only by a test that writes the case\'s whole name', () => {
	const cases = ['Rock.Moss (old ones)', 'Rock.Moss (new ones)', 'Rock.Moss (Garden.Rock)'].map((name) => ({ name }));
	const { known, covers } = coverage([{ id: 'rocks', cases }]);
	const covered = (doc) => covers([...quoted(doc, known)], doc).names;
	assert.deepEqual(covered('Rock.Moss (new ones) is green'), ['Rock.Moss (new ones)']);
	assert.deepEqual(covered('Rock.Moss of Garden.Rock'), ['Rock.Moss (Garden.Rock)']);
	assert.deepEqual(covered('Rock.Moss'), []);
});

test('a sentence several members share is covered for the members a test names', () => {
	const sharp = 'reflections on smooth surfaces are sharp and concentrated';
	const [variant, terrain, own, guide] = markShared([
		{ member: 'MaterialVariant.RoughnessMap', quote: sharp },
		{ member: 'TerrainDetail.RoughnessMap', quote: `${sharp} while others are not` },
		{ member: 'MaterialVariant.StudsPerTile', quote: 'larger values for this property make the textures larger' },
		{ member: undefined, quote: sharp },
	]);
	assert.deepEqual([variant, terrain, own, guide].map((rule) => rule.shared), [true, true, false, false]);
	const keys = ['MaterialVariant.RoughnessMap'];
	assert.ok(coversRule(keys, ` ${sharp} `, variant));
	assert.ok(!coversRule(keys, ` ${sharp} `, terrain));
	assert.ok(coversRule([], ` ${sharp} `, guide));
	assert.ok(coversRule([], ` ${own.quote} `, own));
});

test('only sentences of the docs about something no renderer can show are left unscored, each with its reason', () => {
	const areas = [{ id: 'vfx', cases: [{ name: 'Jet.Rate' }, { name: 'Jet: It costs memory.', quote: 'it costs memory' }] }];
	const of = (c) => notRendered({ cases: [{ name: 'Jet: It costs memory.', kind: 'performance advice', reason: 'a cost', ...c }] }, areas);
	assert.equal(of({}).size, 1);
	assert.throws(() => of({ name: 'Jet.Rate' }), /no sentence/);
	assert.throws(() => of({ name: 'Jet: Gone.' }), /no sentence/);
	assert.throws(() => of({ kind: 'hard to measure' }), /not one of/);
	assert.throws(() => of({ reason: '' }), /no reason/);
	// a member only as input: what decides who gets input and changes nothing in a picture
	assert.equal(of({ name: 'Jet.Rate', kind: 'input' }).size, 1);
	assert.equal(of({ name: 'Jet.Rate', kind: 'script value' }).size, 1);
	assert.throws(() => of({ name: 'Jet.Rate', kind: 'networking' }), /only of kind input or script value/);
	// what r-interface's drawing decides alone: a sentence, never a member
	assert.equal(of({ kind: 'drawn by r-interface' }).size, 1);
	assert.throws(() => of({ name: 'Jet.Rate', kind: 'drawn by r-interface' }), /only of kind input or script value/);
	const read = (file) => JSON.parse(readFileSync(new URL(file, import.meta.url), 'utf8'));
	notRendered(read('./not-rendered.json'), read('./documented.json').areas);
});

const RECORDING = '2026-12-17-024414-f7abdd';
const probes = [
	{ probe: '3d-light/audit-light-sources', page: 'lights', cases: ['PointLight.Range 4', 'PointLight.Range 8'] },
	{ probe: '3d-light/audit-sky-*', page: 'sky', cases: ['Sky.StarCount 0'] },
];

test('a test decides the one queued case it names, from that scene\'s recording', () => {
	assert.equal(decides('PointLight.Range: "The range in studs."', probes), null);
	assert.equal(decides(`Decides "PointLight.Range 4". Recording: 3d-light/audit-light-sources/${RECORDING} (repeat 3).`, probes), 'PointLight.Range 4');
	assert.equal(decides(`Decides "Sky.StarCount 0". Recording: 3d-light/audit-sky-sky-starcount-0/${RECORDING}`, probes), 'Sky.StarCount 0');
	assert.throws(() => decides('Decides "PointLight.Range 4".', probes), /must name a recording of 3d-light\/audit-light-sources/);
	assert.throws(() => decides(`Decides "PointLight.Range 4". Recording: 3d-light/local-lights/${RECORDING}`, probes), /not of 3d-light\/local-lights/);
	assert.throws(() => decides(`Decides "PointLight.Range 5". Recording: 3d-light/audit-light-sources/${RECORDING}`, probes), /no scene of probes.json has/);
	assert.throws(() => decides(`Decides "PointLight.Range 4" and Decides "PointLight.Range 8": 3d-light/audit-light-sources/${RECORDING}`, probes), /one test decides 2 cases/);
	assert.throws(() => decides(`Decides "PointLight.Range 4". Recording: ${FITTED_ON[0]}`, probes), /constants were fitted on/);
});

test('the recording used to choose textured mesh roughness cannot decide either solid modelling case', () => {
	const scene = '3d-surface/audit-mesh-csg-uvs';
	const { probes } = JSON.parse(readFileSync(new URL('./probes.json', import.meta.url), 'utf8'));
	for (const name of ['A mesh cube minus a block', 'A mesh cube joined with a block']) {
		assert.throws(() => decides(`Decides "${name}". Recording: ${scene}/2026-12-20-124331-21e256`, probes), /constants were fitted on/);
		assert.equal(decides(`Decides "${name}". Recording: ${scene}/${RECORDING}`, probes), name);
	}
});

test('a test of something r-object draws with its own art is counted for its sentence alone, and the page says so by group', () => {
	assert.ok(drawsOwnArt(['Fire.Color']) && drawsOwnArt(['Part.Size', 'SurfaceType.Studs']) && drawsOwnArt(['CharacterMesh:GetChildren()']));
	assert.ok(!drawsOwnArt(['Part.Size', 'SurfaceType.Smooth', 'Firework.Color', 'ImageHandleAdornment.Size']));
	assert.equal(ownArtNote([{ name: 'Parts', own: 0 }]), null);
	const note = ownArtNote([{ name: 'Parts', own: 5 }, { name: 'Sky', own: 0 }, { name: 'Effects', own: 30 }]);
	assert.match(note, /^35 of the matching tests \(Parts: 5; Effects: 30\) are of things r-object draws with art of its own/);
	assert.match(note, /Roblox's own art for it is not compared there\..*it alone says whether the picture matches\.$/);
});

// A checkout of r-object's sources in a temporary folder with two test modules, a documented one and a measured-rule one. `docs`
// and `rules` are the first line of each module's file: a marker, or a blank line where a list names the module instead (so that
// its tests keep their lines either way).
function checkout({ docs = '', rules = '' } = {}) {
	const root = mkdtempSync(join(tmpdir(), 'r-object-markers-test-'));
	const write = (path, text) => {
		mkdirSync(join(root, path, '..'), { recursive: true });
		writeFileSync(join(root, path), text);
	};
	const url = 'https://create.roblox.com/docs/reference/engine/classes/Lamp';
	write('Cargo.toml', '[package]\nversion = "1.2.3"\n');
	write('tools/parity-page/documented.json', JSON.stringify({ source: { repo: 'Roblox/creator-docs', commit: '998990ac00000000', studio: '0.751' }, areas: [{ id: 'lights', name: 'Lights', cases: [{ name: 'Lamp.Face', kind: 'property', url }, { name: 'Lamp.Range', kind: 'property', url }] }] }));
	write('tools/parity-page/probes.json', JSON.stringify({ probes: [] }));
	write('tools/parity-page/not-rendered.json', JSON.stringify({ cases: [] }));
	write('crates/r-object/src/render/lamp_docs_tests.rs', `${docs}\n//! Lamps as their docs page says.\n\n/// reference/engine/classes/Lamp: Lamp.Face picks the side it shines from\n#[test]\nfn lamp_face_side() {}\n`);
	write('crates/r-object/src/render/lamp_rule_tests.rs', `${rules}\n//! Lamp brightness against a Studio recording (studio-automation).\n\n#[test]\nfn bright() {}\n`);
	write('crates/r-object/src/render/mod.rs', '// no marker here\nmod lamp_docs_tests;\n');
	return root;
}
const DOC_ROW = ['render::lamp_docs_tests', 'render/lamp_docs_tests.rs', 'lights'];
const RULE_ROW = ['lamp_rule_tests', 'Lamp rules'];
const DOC_MARK = '// parity-page: doc-tests area=lights';
const RULE_MARK = '// parity-page: measured-rules group="Lamp rules"';
const lampLogs = new Map([['render::lamp_docs_tests::lamp_face_side', 'ok'], ['render::lamp_rule_tests::bright', 'ok']]);
// parity.json as collect.mjs writes it, of a checkout `checkout` made, with `listed` as the lists
function page(root, listed = { docs: [], rules: [] }) {
	const found = registered(root);
	const tests = union(listed.docs, found.docs, 'DOC_TESTS');
	const modules = union(listed.rules, found.measured, 'MODULES');
	const { data } = collect(lampLogs, { root, repo: 'o/r-object', commit: '0123456789abcdef0123456789abcdef01234567', measured: '2026-12-19T00:00:00.000Z', tests, modules });
	return `${JSON.stringify(data, null, '\t')}\n`;
}

test('an unmeasured recording still covers its documented case exactly once, even with a passing install record', () => {
	const root = checkout({ docs: DOC_MARK, rules: RULE_MARK });
	try {
		const path = 'crates/r-object/src/render/lamp_docs_tests.rs';
		const source = readFileSync(join(root, path), 'utf8');
		const reason = 'the recording lacks frame times';
		const recording = `Recording: 3d-light/audit-light-sources/${RECORDING}. Not measured: ${reason}.`;
		writeFileSync(join(root, 'tools/parity-page/probes.json'), JSON.stringify({ probes: [probes[0]] }));
		writeFileSync(join(root, path), source + [
			'static LAMP: Shot = Shot::installed("audit-light-sources");',
			`/// Decides "PointLight.Range 4". Lamp.Range. ${recording}`,
			"/// Needs Roblox's default sky from an install.",
			'#[test]',
			'fn short_range() { LAMP.shows(&[]); }',
			`/// Decides "PointLight.Range 8". Lamp.Range. ${recording}`,
			'#[ignore = "known failing: differs by 4"]',
			'#[test]',
			'fn long_range() {}',
			`/// Not measured: ${reason}.`,
			'#[test]',
			'fn side_view() {}',
		].join('\n'));
		const results = new Map([...lampLogs, ['render::lamp_docs_tests::short_range', 'ok'], ['render::lamp_docs_tests::long_range', 'ignored'], ['render::lamp_docs_tests::side_view', 'ok']]);
		const installed = { groups: { 'documented-lights': { cases: { 'short range': { result: 'pass' } } } } };
		const { data } = collect(results, { root, installed, tests: [DOC_ROW], modules: [RULE_ROW] });
		const lights = data.categories.find((c) => c.id === 'documented').groups[0];
		assert.deepEqual([lights.match, lights.total], [1, 4]);
		assert.deepEqual(lights.passing.map((c) => c.name), ['lamp face side']);
		assert.deepEqual(lights.failing.map((c) => [c.name, c.note]), ['short range', 'long range', 'side view'].map((name) => [name, `not measured: ${reason}`]));
	} finally {
		rmSync(root, { recursive: true, force: true });
	}
});

test('a test module named only by the marker at the top of its file counts on the page', () => {
	const root = checkout({ docs: DOC_MARK, rules: RULE_MARK });
	try {
		assert.deepEqual(registered(root), { docs: [DOC_ROW], measured: [RULE_ROW] });
		const data = JSON.parse(page(root));
		const lights = data.categories.find((c) => c.id === 'documented').groups[0];
		assert.deepEqual([lights.name, lights.match, lights.total], ['Lights', 1, 2]);
		assert.deepEqual(lights.passing.map((t) => [t.name, t.path, t.line]), [['lamp face side', 'crates/r-object/src/render/lamp_docs_tests.rs', 6]]);
		assert.deepEqual(lights.failing.map((t) => t.name), ['Lamp.Range']);
		const rules = data.categories.find((c) => c.id === 'rendering').groups;
		assert.deepEqual(rules.map((g) => [g.name, g.match, g.total]), [['Lamp rules', 1, 1]]);
	} finally {
		rmSync(root, { recursive: true, force: true });
	}
});

test('parity.json reads the same byte for byte whether the lists or the markers name a module, or both alike', () => {
	const listed = { docs: [DOC_ROW], rules: [RULE_ROW] };
	const byList = checkout();
	const byMarker = checkout({ docs: DOC_MARK, rules: RULE_MARK });
	try {
		const before = page(byList, listed);
		assert.equal(page(byMarker), before);
		assert.equal(page(byMarker, listed), before);
	} finally {
		rmSync(byList, { recursive: true, force: true });
		rmSync(byMarker, { recursive: true, force: true });
	}
	// (the lists' rows keep their places, so a page from before the markers reads the same: the markers' others come after)
	assert.deepEqual(docTests().slice(0, DOC_TESTS.length), DOC_TESTS);
	assert.deepEqual(measuredModules().slice(0, MODULES.length), MODULES);
	assert.deepEqual(union([['b', 'B']], [['a', 'A'], ['b', 'B'], ['c', 'C']], 'MODULES'), [['b', 'B'], ['a', 'A'], ['c', 'C']]);
});

test('a module both a list and its marker name is one row when they agree', () => {
	assert.deepEqual(union([DOC_ROW], [DOC_ROW], 'DOC_TESTS'), [DOC_ROW]);
	assert.deepEqual(union([RULE_ROW], [RULE_ROW], 'MODULES'), [RULE_ROW]);
	assert.deepEqual(union([DOC_ROW], [DOC_ROW, ['scene::x', 'scene/x.rs', 'vfx']], 'DOC_TESTS'), [DOC_ROW, ['scene::x', 'scene/x.rs', 'vfx']]);
});

test('a module a list and its marker name differently stops the run', () => {
	assert.throws(() => union([DOC_ROW], [['render::lamp_docs_tests', 'render/lamp_docs_tests.rs', 'vfx']], 'DOC_TESTS'), /render::lamp_docs_tests is .*"lights".* in DOC_TESTS and .*"vfx".* by its marker: make them say the same/);
	assert.throws(() => union([RULE_ROW], [['lamp_rule_tests', 'Lamps']], 'MODULES'), /lamp_rule_tests is .* in MODULES and .* by its marker/);
	// (and one file read as two modules, which would count its tests twice)
	assert.throws(() => union([DOC_ROW], [['render::lamps', 'render/lamp_docs_tests.rs', 'lights']], 'DOC_TESTS'), /render\/lamp_docs_tests\.rs is both render::lamp_docs_tests and render::lamps/);
	const root = checkout({ docs: '// parity-page: doc-tests area=vfx' });
	try {
		assert.throws(() => page(root, { docs: [DOC_ROW], rules: [] }), /make them say the same/);
	} finally {
		rmSync(root, { recursive: true, force: true });
	}
});

test('a marker is read from the comments at the top of its file, and one that is wrong stops the run', () => {
	assert.deepEqual(marker('// parity-page: doc-tests area=terrain module=scene::terrain::tests\r\n//! Terrain.\r\nuse super::*;\r\n', 'f.rs'), { kind: 'doc-tests', fields: { area: 'terrain', module: 'scene::terrain::tests' } });
	assert.deepEqual(marker('//! Lights.\n//! parity-page: measured-rules group="Tone, fog and bloom"\n', 'f.rs'), { kind: 'measured-rules', fields: { group: 'Tone, fog and bloom' } });
	assert.equal(marker('//! Lights.\nfn x() {}\n', 'f.rs'), null);
	assert.throws(() => marker('use super::*;\n// parity-page: doc-tests area=lights\n', 'f.rs'), /f\.rs:2: a parity-page marker goes in the comments at the top of its file/);
	assert.throws(() => marker('// parity-page: doc-tests area=lights\n// parity-page: doc-tests area=vfx\n', 'f.rs'), /f\.rs:2: a second parity-page marker/);
	assert.throws(() => marker('// parity-page: doc-tests\n', 'f.rs'), /doc-tests needs area=/);
	assert.throws(() => marker('// parity-page: doc-tests area=lights group="x"\n', 'f.rs'), /doc-tests takes area= and module=, not "group="x""/);
	assert.throws(() => marker('// parity-page: doc-test area=lights\n', 'f.rs'), /is no parity-page marker/);
	const root = checkout();
	try {
		mkdirSync(join(root, 'crates/r-object/src/scene'));
		writeFileSync(join(root, 'crates/r-object/src/scene/lamp_rule_tests.rs'), '// parity-page: measured-rules group="Lamps"\n');
		assert.throws(() => registered(root), /scene\/lamp_rule_tests\.rs: a measured-rules module is a file in crates\/r-object\/src\/render\//);
	} finally {
		rmSync(root, { recursive: true, force: true });
	}
});
