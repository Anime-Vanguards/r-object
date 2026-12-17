// collect.mjs's own tests (r-object's part of the page; test.mjs is the same in all three repositories)
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { FITTED_ON, coverage, decides, ignoredNote, notRendered, quoted } from './collect.mjs';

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

test('an ignored test is known to differ, or not measured while it waits for a Studio recording', () => {
	assert.equal(ignoredNote('known failing: 10 pieces'), 'known to differ: known failing: 10 pieces');
	assert.equal(ignoredNote('pending Studio recording x: y'), 'not measured: pending Studio recording x: y');
});

test('only sentences of the docs about something no renderer can show are left unscored, each with its reason', () => {
	const areas = [{ id: 'vfx', cases: [{ name: 'Jet.Rate' }, { name: 'Jet: It costs memory.', quote: 'it costs memory' }] }];
	const of = (c) => notRendered({ cases: [{ name: 'Jet: It costs memory.', kind: 'performance advice', reason: 'a cost', ...c }] }, areas);
	assert.equal(of({}).size, 1);
	assert.throws(() => of({ name: 'Jet.Rate' }), /no sentence/);
	assert.throws(() => of({ name: 'Jet: Gone.' }), /no sentence/);
	assert.throws(() => of({ kind: 'hard to measure' }), /not one of/);
	assert.throws(() => of({ reason: '' }), /no reason/);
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
