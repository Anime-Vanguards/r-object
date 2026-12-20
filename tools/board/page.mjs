// The scene board's part of the parity page (tools/board/README.md): board.json as the Scenes category of parity.json
// and its cases' results, for tools/parity-page/collect.mjs. Each scene's results are the checks of the board's rule:
// r-object draws a frame of the client's size, and in every tile it has no more pixels past the client's noise floor than
// the client's own differences allow there and is no further from the client's takes than they are from each other;
// a scene where the client varies has a fourth, its windows' fit. Its frames are the page's pictures of it.

const SHARE_DIGITS = 2;
// board.py's rule (TILE, COUNT_K, COUNT_C, DIST_K, DIST_A, and for scenes where the client varies FIT_K, FIT_A,
// FIT_FAILING, FIT_MEDIAN there)
const TILE = 64;
const COUNT_K = 3;
const COUNT_C = 16;
const DIST_K = 1.5;
const DIST_A = 2;
const FIT_K = 3;
const FIT_A = 2;
const FIT_FAILING = 0.1;
const FIT_MEDIAN = 1.2;

// A share as a percentage with two significant digits (or `digits`): 0.001636 is "0.16 %"
export function percent(share, digits = SHARE_DIGITS) {
	return share === 0 ? '0 %' : `${Number((share * 100).toPrecision(digits))} %`;
}

// The case's results: the client's three lines, and r-object's in place of the ones it fails
export function caseResults(c) {
	const [w, h] = c.size ?? [c.frames?.[0]?.width, c.frames?.[0]?.height];
	const lines = [
		`Draws a ${w}x${h} frame`,
		`Pixels past the client's noise floor, in every ${TILE} px tile: at most ${COUNT_K} for each pixel whose takes differ around it, plus ${COUNT_C}`,
		`Mean distance to the nearest take, in every ${TILE} px tile: at most ${DIST_K}x the client's own, plus ${DIST_A}/255`,
	];
	const differ = [];
	const fit = c.fit;
	if (fit) {
		// (a scene where the client varies, its windows fitted at any shift: README.md "When the client varies")
		lines.push(`Where the client varies, r-object fits its takes at some shift as well as they fit each other: at most ${percent(FIT_FAILING)} of ${fit.windows} windows past ${FIT_K}x their fit + ${FIT_A}/255, median at most ${FIT_MEDIAN}x`);
	}
	if (c.reason) {
		differ.push(...lines.map((_, i) => [i, i === 0 ? c.reason : null]));
	} else {
		const t = c.tiles;
		if (t.crowded) differ.push([1, `${t.crowded} of ${t.count} tiles hold more: up to ${t.mostPast[0]} pixels past the floor where the client allows ${Math.floor(t.mostPast[1])}`]);
		if (t.far) differ.push([2, `${t.far} of ${t.count} tiles are further: up to ${t.furthest[0]}/255 where the client allows ${t.furthest[1]}/255`]);
		if (fit && (fit.failing > FIT_FAILING * fit.windows || fit.median > FIT_MEDIAN)) differ.push([3, `Where the client varies: ${fit.failing} of ${fit.windows} windows past their limit, median ${fit.median}x the client's own fit`]);
	}
	if ((c.status === 'matches') !== (differ.length === 0)) {
		throw new Error(`board: ${c.group}/${c.name} is scored ${c.status}, but its checks say otherwise: run the board again`);
	}
	return { lines, differ, ...(c.frames?.length ? { frames: c.frames } : {}) };
}

// Why a scene is not scored, by its status: the reason on its row (where board.json gives none of its own), and how the
// category's line counts such scenes (README.md "Not scored")
const UNSCORED = {
	varies: ['the client\'s own takes differ too widely for pixels to decide it', 'where the client\'s own takes differ too widely for pixels to decide them'],
	unsettled: ['the client was still changing when its frames were taken', 'where the client was still changing when its frames were taken'],
	uncaptured: ['fewer than two client takes of it yet', 'with fewer than two client takes yet'],
	excluded: ['set apart for the reason on its row', 'set apart, each with its reason'],
};
// A scene that draws a downloaded texture and has no two takes whose own log shows it loaded: a case not run, so it counts
// as not matching in every share and can never raise one (README.md "Checked textures")
const UNCHECKED = 'unchecked';
const UNCHECKED_REASON = 'not recorded with checked textures';
const SCORED = new Set(['matches', 'differs']);
// A scene that was changed after it was recorded: a miss with its reason, and no pictures (README.md)
const STALE = 'stale';

// The sources whose frames may score a scene: an unmodified Roblox Studio recorded through its public API (r-interface's
// studio-harness), or recordings maintainers made with our own automation tool (CONTRIBUTING.md "Sources"), which the page
// names as such. board.json names its client's source in `client.source`.
export const AUTOMATION = 'studio-automation';
export const AUTOMATION_TOOL = 'our own automation tool, which injects code to start and drive Studio and measures only through documented scripting APIs, ordinary input and screen captures';
export const ALLOWED_SOURCES = ['studio-public-api', AUTOMATION];
const NOT_MEASURED = 'not measured on this page: the Roblox frames it was compared with came from a capture setup r-object no longer accepts as a source; it is being recorded again from a source CONTRIBUTING.md allows';

// The Scenes category and its results, from board.json. A scene the client's frames cannot decide is listed apart with
// its reason, in no bar: the share is of the scenes that are scored. A board whose client is not an allowed source
// scores nothing: every scene is a miss, not measured, and there are no results.
export function boardCategory(board) {
	if (!ALLOWED_SOURCES.includes(board.client?.source)) return unmeasuredBoard(board);
	const odd = board.cases.filter((c) => !SCORED.has(c.status) && !UNSCORED[c.status] && c.status !== STALE && c.status !== UNCHECKED);
	if (odd.length) throw new Error(`board: ${odd[0].group}/${odd[0].name} has status ${odd[0].status}: run the board again`);
	const groups = [];
	const results = {};
	for (const { id, title } of board.groups) {
		const path = `tools/board/groups/${id.replaceAll('-', '_')}.py`;
		const cases = board.cases.filter((c) => c.group === id);
		if (!cases.length) continue;
		const failing = [];
		const passing = [];
		const unscored = [];
		const notRun = [];
		results[title] = {};
		for (const c of cases) {
			if (c.status === STALE) {
				failing.push({ name: c.name, path, note: c.reason });
				continue;
			}
			if (c.status === UNCHECKED) {
				notRun.push({ name: c.name, path, reason: c.reason ?? UNCHECKED_REASON });
				continue;
			}
			if (!SCORED.has(c.status)) {
				unscored.push({ name: c.name, path, reason: c.reason ?? UNSCORED[c.status][0] });
				continue;
			}
			const r = caseResults(c);
			results[title][c.name] = r;
			if (r.differ.length) failing.push({ name: c.name, path, match: r.lines.length - r.differ.length, total: r.lines.length });
			else passing.push({ name: c.name, path });
		}
		groups.push({ name: title, total: failing.length + passing.length, match: passing.length, failing, passing, ...(unscored.length ? { unscored } : {}), ...(notRun.length ? { notRun } : {}) });
	}
	const differs = board.cases.filter((c) => c.status === 'differs');
	const near = differs.filter((c) => c.near).length;
	// (misses whose takes did not clear their untextured floor stay in the count, the headline; the share without them beside it)
	const unsure = differs.filter((c) => c.referenceTextureLoad === 'unverified').length;
	const matched = board.cases.filter((c) => c.status === 'matches').length;
	const pending = differs.filter((c) => c.texturePending).length;
	const pendingLine = pending
		? [`${pending} of the ${differs.length} scenes that differ draw a material whose texture files the recorder does not map yet (texture pending): they stay in the count, but may not be r-object's misses.`]
		: [];
	const unsureLine = unsure
		? [`${unsure} of the ${differs.length} scenes that differ are scored against takes whose textures may not have loaded (reference texture load unverified), so they may not be real misses: without them, ${matched} of ${matched + differs.length - unsure} scenes match (${percent(matched / (matched + differs.length - unsure))}).`]
		: [];
	const waiting = board.cases.filter((c) => c.status === UNCHECKED).length;
	const stale = board.cases.filter((c) => c.status === STALE).length;
	const waitingLine = waiting
		? [`${matched} scenes match, ${differs.length + stale} differ and ${waiting} wait for checked textures: each draws a downloaded texture and has no two recordings whose own log shows it loaded, so it is listed as "${UNCHECKED_REASON}" and counts as not matching.`,
			'The share fell when this rule began, on 2026-12-20, because those scenes now wait for a texture check. r-object draws them as it did before.']
		: [];
	const quality = new Set(board.cases.map((c) => c.quality ?? 21));
	const apart = Object.keys(UNSCORED).map((status) => [status, board.cases.filter((c) => c.status === status).length]).filter(([, n]) => n);
	const notScored = apart.length
		? [`${apart.reduce((n, [, k]) => n + k, 0)} scenes are not scored and are listed apart: ${apart.map(([status, n]) => `${n} ${UNSCORED[status][1]}`).join(', ')}.`]
		: [];
	// (the rule's check, tried on the client itself: how often a fresh client session passes it, on the scenes held out
	// of the rule's calibration and on all that have that take; the most r-object could expect)
	const cc = board.clientCheck;
	const ho = cc?.heldOut;
	const tried = cc
		? [`The rule's check, on the client itself: its take ${cc.take}, scored against its other takes as r-object is, matches ${ho ? `${ho.matches} of the ${ho.scored} scenes held out of the calibration (${percent(ho.matches / ho.scored, 3)}), and ` : ''}${cc.matches} of all ${cc.scored} scenes that have one (${percent(cc.matches / cc.scored, 3)}); ${cc.near} more of them sit near the floor.`]
		: [];
	// (the page says what a match is in one plain sentence; the rule, what it is measured on and its checks are behind
	// its "How it's measured" link)
	return {
		extra: columnCategories(board),
		category: {
			id: 'scenes',
			name: 'Scenes',
			match: 'Scenes r-object draws the same as Roblox.',
			how: [
				board.rule,
				`Measured on r-object ${board.r_object.slice(0, 7)} against ${board.client.studio}, at graphics quality ${quality.size > 1 ? '21 but in the quality scenes' : [...quality][0]}.`,
				...(board.client.source === AUTOMATION ? [`Maintainers recorded the Roblox frames with ${AUTOMATION_TOOL}.`] : []),
				// (scenes the board's recorder cannot record, scored against another allowed recording instead: board.json otherClients)
				...(board.otherClients ?? []).filter((o) => ALLOWED_SOURCES.includes(o.source)).map((o) => `${o.cases} scenes that recorder cannot draw as Roblox does were scored against ${o.studio} instead.`),
				...tried,
				`${near} of the ${differs.length} scenes that differ are near the floor: under 0.1 % of their pixels past it, or none more than 3/255 past it.`,
				...unsureLine,
				...pendingLine,
				...waitingLine,
				...notScored,
			],
			groups,
		},
		results,
	};
}

// Other rulings' columns (board.json `columns`): each its own category beside Scenes, never merged into its count. A case
// that matches is passing, one that differs failing (with its reason, if it has one), any other listed apart with its reason.
function columnCategories(board) {
	const titles = new Map(board.groups.map(({ id, title }) => [id, title]));
	return (board.columns ?? []).map((col) => {
		const groups = [];
		for (const [id, title] of titles) {
			const cases = col.cases.filter((c) => c.group === id);
			if (!cases.length) continue;
			const path = `tools/board/groups/${id.replaceAll('-', '_')}.py`;
			const passing = cases.filter((c) => c.status === 'matches').map((c) => ({ name: c.name, path }));
			const failing = cases.filter((c) => c.status === 'differs').map((c) => ({ name: c.name, path, ...(c.reason ? { note: c.reason } : {}) }));
			const notRun = cases.filter((c) => c.status === UNCHECKED).map((c) => ({ name: c.name, path, reason: c.reason ?? UNCHECKED_REASON }));
			const unscored = cases.filter((c) => !SCORED.has(c.status) && c.status !== UNCHECKED).map((c) => ({ name: c.name, path, reason: c.reason ?? UNSCORED[c.status]?.[0] ?? c.status }));
			groups.push({ name: title, total: passing.length + failing.length, match: passing.length, failing, passing, ...(unscored.length ? { unscored } : {}), ...(notRun.length ? { notRun } : {}) });
		}
		return { id: col.id, name: col.name, match: col.match, how: [...col.how, `Measured on r-object ${board.r_object.slice(0, 7)} against ${board.client.studio}.`], groups };
	});
}

// A board measured against a source that is not allowed: every scene listed apart as not measured on this page, with the
// reason, and counted neither as a match nor as a miss (a 0 of every scene read as r-object drawing none of them alike)
function unmeasuredBoard(board) {
	const groups = [];
	for (const { id, title } of board.groups) {
		const path = `tools/board/groups/${id.replaceAll('-', '_')}.py`;
		const cases = board.cases.filter((c) => c.group === id);
		if (!cases.length) continue;
		groups.push({ name: title, total: 0, match: 0, failing: [], passing: [], unscored: cases.map((c) => ({ name: c.name, path, reason: NOT_MEASURED })) });
	}
	return {
		category: {
			id: 'scenes',
			name: 'Scenes',
			match: 'Scenes r-object draws the same as Roblox.',
			how: [
				`Not measured on this page: these ${board.cases.length} scenes' Roblox frames (${board.measured.slice(0, 10)}, r-object ${board.r_object.slice(0, 7)}) were taken with a capture setup r-object no longer accepts as a source. They are being recorded again from a source CONTRIBUTING.md allows; until that board is published they are listed apart, as neither matches nor misses.`,
				'The scenes themselves stay: tools/board draws them with r-object to show what a change does.',
			],
			groups,
		},
		results: {},
	};
}
