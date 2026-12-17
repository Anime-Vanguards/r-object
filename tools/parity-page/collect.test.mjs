// collect.mjs's own tests (r-object's part of the page; test.mjs is the same in all three repositories)
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { coverage, notRendered, quoted } from './collect.mjs';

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
