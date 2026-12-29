// The demo page's loading, with a server and a viewer of its own: node --test crates/r-object-web/tests/page.test.mjs
import assert from "node:assert/strict";
import { afterEach, beforeEach, test } from "node:test";
import { CANVAS, LIMITS, Loader, canvasSize, inside } from "../www/page.js";

const MB = 1 << 20;
const FOLDERS = { models: "https://demo.example/r/models/", assets: "https://demo.example/r/assets/" };
const realFetch = globalThis.fetch;
// A connection that waits keeps Node running, and the page's own time limit (AbortSignal.timeout) doesn't. The stand-in for the network has
// no connection, so Node 22 ended a test that waits for that limit before it came. (Not for ever: a test that hangs is still told.)
let connection;
beforeEach(() => { connection = setTimeout(() => {}, 30_000); });
afterEach(() => {
	clearTimeout(connection);
	globalThis.fetch = realFetch;
});

/** Stands in for the network. `answer(path, request)` gives a Response, bytes, or null for a 404, now or later. */
function serve(answer) {
	const seen = { urls: [], options: [], now: 0, most: 0 };
	globalThis.fetch = async (url, options) => {
		seen.urls.push(String(url));
		seen.options.push(options);
		seen.most = Math.max(seen.most, ++seen.now);
		try {
			options.signal.throwIfAborted();
			const aborted = new Promise((_, failed) => options.signal.addEventListener("abort", () => failed(options.signal.reason)));
			const got = await Promise.race([answer(new URL(url).pathname, options), aborted]);
			return got instanceof Response ? got : new Response(got, { status: got ? 200 : 404 });
		} finally {
			seen.now--;
		}
	};
	return seen;
}

/** A model file is JSON: the URIs its model wants, and by URI those a texture pack adds once it is there. */
class FakeViewer {
	log = [];
	model = null;
	ready = Promise.resolve();
	#asked = new Set();
	#given = new Map();
	load(bytes) {
		this.model = JSON.parse(new TextDecoder().decode(bytes));
		this.log.push(`load ${this.model.name}`);
		[this.#asked, this.#given] = [new Set(), new Map()];
	}
	wanted() {
		const uris = [...this.model.wants, ...Object.entries(this.model.packs ?? {}).flatMap(([pack, more]) => this.#given.has(pack) ? more : [])];
		return uris.filter((uri) => !this.#asked.has(uri) && this.#asked.add(uri));
	}
	provide(uri, bytes) {
		if (!this.#asked.has(uri)) throw new Error(`${uri}: not an asset this model asked for`);
		this.#given.set(uri, bytes);
		this.log.push(`${this.model.name} gets ${uri}`);
	}
}

const asset = (id) => `rbxassetid://${id}`;
const assetId = (uri) => uri.match(/^rbxassetid:\/\/(\d+)$/)?.[1];
const model = (name, ids, packs) => new TextEncoder().encode(JSON.stringify({ name, wants: ids.map(asset), packs }));
const file = (name, ids, read) => ({ name, size: 100, arrayBuffer: read ?? (async () => model(name, ids).buffer) });
const start = (limits) => {
	const viewer = new FakeViewer();
	return { viewer, loader: new Loader(viewer, assetId, FOLDERS, { ...LIMITS, ...limits }) };
};
const later = () => {
	let settle;
	const promise = new Promise((done) => { settle = done; });
	return { promise, settle };
};
const turn = () => new Promise((done) => setTimeout(done, 5));

const ELSEWHERE = [
	"/", "//evil.example/x", "https://evil.example/x", "https:evil.example", "javascript:alert(1)", "data:,x", "", ".", "..", "../secret", "a/../../secret",
	"a//b", "/etc/passwd", "\\\\evil.example\\x", "..\\secret", "%2e%2e/secret", "..%2fsecret", "%5c%5cevil.example", "a?b", "a#b", "a\nb", "a\0b", "@evil.example/", "a/",
];

test("a name stays inside its folder", () => {
	for (const name of ELSEWHERE) assert.throws(() => inside(FOLDERS.models, name), `${JSON.stringify(name)} was taken`);
	assert.equal(inside(FOLDERS.models, "shapes.rbxmx").href, "https://demo.example/r/models/shapes.rbxmx");
	assert.equal(inside(FOLDERS.models, "towers/Ice Tower (2).rbxm").href, "https://demo.example/r/models/towers/Ice%20Tower%20(2).rbxm");
	assert.equal(inside(FOLDERS.models, "@evil.example").href, "https://demo.example/r/models/%40evil.example");
});

test("a link that points elsewhere sends no request at all", async () => {
	const seen = serve(() => model("x", []));
	const { loader } = start();
	for (const name of ELSEWHERE) await assert.rejects(loader.openNamed(name), `model=${JSON.stringify(name)}`);
	// (an empty folder is none asked for: the assets folder itself)
	for (const within of ELSEWHERE.filter(Boolean)) await assert.rejects(loader.openNamed("fine.rbxm", within), `assets=${JSON.stringify(within)}`);
	assert.deepEqual(seen.urls, []);
});

test("a local file's assets come from the assets folder, whatever the link said", async () => {
	const seen = serve((path) => path.endsWith("/7") ? new Uint8Array([1]) : null);
	const { viewer, loader } = start();
	await assert.rejects(loader.openNamed("fine.rbxm", "//evil.example/"));
	await assert.rejects(loader.openNamed("https://evil.example/x.rbxm", "/"));
	const missing = await loader.openFile(file("mine", [7, 8]));
	assert.deepEqual(seen.urls, [`${FOLDERS.assets}7`, `${FOLDERS.assets}8`]);
	assert.deepEqual([...missing], [[asset(8), "not found"]]);
	assert.deepEqual(viewer.log, ["load mine", `mine gets ${asset(7)}`]);
	assert.ok(loader.whole);
});

test("the page's own URI for an asset is never an address", async () => {
	const seen = serve(() => new Uint8Array([1]));
	const { loader } = start();
	const strange = ["https://evil.example/7", "rbxasset://textures/face.png", "file:///C:/x", "../7"];
	const bytes = new TextEncoder().encode(JSON.stringify({ name: "strange", wants: strange }));
	const missing = await loader.openFile({ name: "strange", size: 1, arrayBuffer: async () => bytes.buffer });
	assert.deepEqual([...missing], strange.map((uri) => [uri, "not an asset by its ID alone"]));
	assert.deepEqual(seen.urls, []);
});

test("requests carry no credentials and follow no redirect", async () => {
	const seen = serve((path) => path.endsWith(".rbxm") ? model("named", [7]) : new Uint8Array([1]));
	const { loader } = start();
	await loader.openNamed("named.rbxm", "set/one");
	assert.deepEqual(seen.urls, [`${FOLDERS.models}named.rbxm`, `${FOLDERS.assets}set/one/7`]);
	for (const { credentials, redirect, referrerPolicy } of seen.options) {
		assert.deepEqual({ credentials, redirect, referrerPolicy }, { credentials: "omit", redirect: "error", referrerPolicy: "no-referrer" });
	}
});

test("so many requests at once and no more, and a texture pack's after it", async () => {
	const seen = serve(async () => { await turn(); return new Uint8Array([1]); });
	const { viewer, loader } = start({ together: 4 });
	const ids = Array.from({ length: 30 }, (_, i) => i + 1);
	const bytes = model("many", ids, { [asset(3)]: [asset(100), asset(101)] });
	const missing = await loader.openFile({ name: "many", size: 1, arrayBuffer: async () => bytes.buffer });
	assert.equal(missing.size, 0);
	assert.equal(seen.most, 4);
	assert.equal(viewer.log.length, 33);
	assert.deepEqual(seen.urls.slice(30), [`${FOLDERS.assets}100`, `${FOLDERS.assets}101`]);
});

test("a server that does not answer, or stops halfway, is given up on", async () => {
	serve((path, { signal }) => {
		if (path.endsWith("/1")) return new Promise(() => {});
		if (path.endsWith("/2")) return new Response(new ReadableStream({
			start(out) {
				out.enqueue(new Uint8Array(10));
				signal.addEventListener("abort", () => out.error(signal.reason));
			},
		}));
		return new Uint8Array([1]);
	});
	const { viewer, loader } = start({ wait: 50 });
	const missing = await loader.openFile(file("slow", [1, 2, 3]));
	assert.deepEqual([...missing.keys()].sort(), [asset(1), asset(2)]);
	assert.deepEqual(viewer.log, ["load slow", `slow gets ${asset(3)}`]);
	assert.ok(loader.whole, "the model is shown without them");
});

/** A body of `pieces` of 1 MB that says how many were taken. */
function long(pieces, headers) {
	const body = { taken: 0, cancelled: false };
	const stream = new ReadableStream({
		pull(out) {
			if (body.taken === pieces) return out.close();
			body.taken++;
			out.enqueue(new Uint8Array(MB));
		},
		cancel() { body.cancelled = true; },
	}, { highWaterMark: 0 });
	return Object.assign(body, { response: new Response(stream, { headers }) });
}

test("a file past the limit is stopped, by its header or as it comes", async () => {
	const [said, unsaid, fits] = [long(1000, { "content-length": String(1000 * MB) }), long(1000), long(4)];
	serve((path) => ({ 1: said, 2: unsaid, 3: fits })[path.split("/").pop()].response);
	const { viewer, loader } = start({ asset: 4 * MB });
	const missing = await loader.openFile(file("large", [1, 2, 3]));
	assert.deepEqual([...missing.keys()].sort(), [asset(1), asset(2)]);
	for (const why of missing.values()) assert.match(why, /more than 4 MB/);
	assert.deepEqual([said.taken, said.cancelled, unsaid.taken, unsaid.cancelled], [0, true, 5, true]);
	assert.deepEqual(viewer.log, ["load large", `large gets ${asset(3)}`]);
});

test("all of a model's assets together stay within theirs", async () => {
	const bodies = [];
	const seen = serve(() => { const body = long(3); bodies.push(body); return body.response; });
	const { viewer, loader } = start({ assets: 10 * MB, together: 2 });
	const missing = await loader.openFile(file("hungry", Array.from({ length: 50 }, (_, i) => i + 1)));
	assert.ok(bodies.reduce((sum, body) => sum + body.taken, 0) <= 12, "a piece of each request under way at most is past it");
	assert.ok(seen.urls.length <= 5, `${seen.urls.length} requests`);
	assert.equal(missing.size + viewer.log.length - 1, 50);
	assert.ok(viewer.log.length - 1 <= 3);
	// and the next model starts afresh
	assert.equal((await loader.openFile(file("next", [1, 2]))).size, 0);
});

test("files past their own limit count towards the model's", async () => {
	const bodies = [];
	const seen = serve(() => { const body = long(1000); bodies.push(body); return body.response; });
	const { loader } = start({ asset: 1 * MB, assets: 10 * MB, together: 1 });
	const missing = await loader.openFile(file("greedy", Array.from({ length: 50 }, (_, i) => i + 1)));
	assert.equal(missing.size, 50);
	// (two pieces of each are read before it is known to be past its limit)
	assert.equal(bodies.reduce((sum, body) => sum + body.taken, 0), 11);
	assert.equal(seen.urls.length, 6);
});

test("a run of files that are not there, or are empty, ends", async () => {
	for (const answer of [() => null, () => new Uint8Array(0)]) {
		const seen = serve(answer);
		const { viewer, loader } = start({ requests: 40 });
		viewer.provide = () => { throw new Error("empty"); };
		// (a pack's maps are of the same model, and its files count with the others)
		const wants = Array.from({ length: 1000 }, (_, i) => i + 1);
		const missing = await loader.openFile(file("bare", wants));
		assert.equal(seen.urls.length, 40);
		assert.equal(missing.size, 1000);
		assert.match(missing.get(asset(1000)), /past the 40 files/);
		assert.ok(loader.whole, "the model is shown without them");
	}
});

test("a texture pack's maps count with what the model names itself", async () => {
	const seen = serve(() => new Uint8Array([1]));
	const { loader } = start({ requests: 5 });
	const maps = Array.from({ length: 10 }, (_, i) => asset(100 + i));
	const bytes = model("packed", [1, 2, 3], { [asset(3)]: maps });
	const missing = await loader.openFile({ name: "packed", size: 1, arrayBuffer: async () => bytes.buffer });
	assert.deepEqual(seen.urls.slice(3), [`${FOLDERS.assets}100`, `${FOLDERS.assets}101`]);
	assert.deepEqual([...missing.keys()], maps.slice(2));
});

test("one file is fetched once, whatever the model calls it, and its names are counted", async () => {
	const seen = serve((path) => path.endsWith("/8") ? null : new Uint8Array([1]));
	const viewer = new FakeViewer();
	const id = (uri) => uri.match(/(\d+)$/)?.[1];
	const loader = new Loader(viewer, id, FOLDERS, { ...LIMITS, references: 100 });
	const wants = Array.from({ length: 200 }, (_, i) => `name${i}/${i % 2 ? 7 : 8}`);
	const bytes = new TextEncoder().encode(JSON.stringify({ name: "aliases", wants, packs: { "name1/7": ["map/7", "map/8"] } }));
	const missing = await loader.openFile({ name: "aliases", size: 1, arrayBuffer: async () => bytes.buffer });
	assert.deepEqual(seen.urls.sort(), [`${FOLDERS.assets}7`, `${FOLDERS.assets}8`]);
	assert.deepEqual(viewer.log, ["load aliases", "aliases gets name1/7"], "given by one of its names, which stands for all");
	assert.equal(missing.get("name0/8"), "not found");
	assert.equal(missing.get("name98/8"), "not found");
	assert.ok(!missing.has("name99/7"));
	assert.match(missing.get("name101/7"), /past the 100 assets a model may name/);
	assert.match(missing.get("map/7"), /past the 100 assets/, "a pack's maps are counted with them");
});

test("a canvas stays within what a GPU draws, whatever the address asks for", () => {
	assert.deepEqual(canvasSize(1280, 720, null, 1.5), [1920, 1080]);
	assert.deepEqual(canvasSize(1280, 720, "0.5", 2), [640, 360]);
	for (const wrong of ["", "0", "-3", "NaN", "Infinity", "-Infinity", "1e999", "wide"]) assert.deepEqual(canvasSize(1280, 720, wrong, 1), [1280, 720], wrong);
	for (const asked of ["8", "20", "1e308"]) assert.deepEqual(canvasSize(1280, 720, asked, 1), [5461, 3072], asked);
	assert.deepEqual(canvasSize(0, 0, "1", 1), [1, 1]);
	for (const [width, height] of [[9000, 10], [10, 90_000], [100_000, 100_000]]) {
		const [across, down] = canvasSize(width, height, "4", 1);
		assert.ok(across >= 1 && down >= 1 && Math.max(across, down) <= CANVAS.side && across * down <= CANVAS.pixels, `${across} x ${down}`);
	}
});

test("a model file past the limit is not read", async () => {
	const body = long(1000);
	serve(() => body.response);
	const { viewer, loader } = start({ model: 4 * MB });
	await assert.rejects(loader.openNamed("vast.rbxm"), /more than 4 MB/);
	assert.ok(body.taken <= 5 && body.cancelled);
	await assert.rejects(loader.openFile({ name: "vast", size: 5 * MB, arrayBuffer: () => assert.fail("read") }), /more than 4 MB/);
	assert.deepEqual(viewer.log, []);
});

test("an asset the viewer refuses is missing, with its reason", async () => {
	serve(() => new Uint8Array([1]));
	const { viewer, loader } = start();
	viewer.provide = (uri) => { throw new Error(`${uri}: 341 MB decoded, of 128 at most`); };
	assert.match((await loader.openFile(file("bomb", [1]))).get(asset(1)), /341 MB decoded/);
});

test("the later of two choices is the one shown, though the earlier file is read last", async () => {
	serve(() => new Uint8Array([1]));
	const { viewer, loader } = start();
	const slow = later();
	const first = loader.openFile(file("first", [1], () => slow.promise));
	const second = loader.openFile(file("second", [2]));
	assert.equal((await second).size, 0);
	slow.settle(model("first", [1]).buffer);
	assert.equal(await first, null);
	assert.deepEqual(viewer.log, ["load second", `second gets ${asset(2)}`]);
	assert.ok(loader.whole);
});

test("a later choice stops the earlier one's download", async () => {
	const seen = serve((path) => path.endsWith("/slow.rbxm") ? new Promise(() => {}) : new Uint8Array([1]));
	const { viewer, loader } = start();
	const first = loader.openNamed("slow.rbxm");
	await turn();
	await loader.openFile(file("second", [2]));
	assert.equal(await first, null);
	assert.ok(seen.options[0].signal.aborted);
	assert.deepEqual(viewer.log, ["load second", `second gets ${asset(2)}`]);
});

test("an earlier choice's assets that come last are not given to the later model", async () => {
	const slow = later();
	// (an answer that comes although it was cancelled, as one already on its way does; both models use asset 1)
	let asked = 0;
	globalThis.fetch = async (url) => {
		if (String(url).endsWith("/1") && ++asked === 1) await slow.promise;
		return new Response(new Uint8Array([asked]));
	};
	const { viewer, loader } = start();
	const first = loader.openFile(file("first", [1, 3]));
	await turn();
	const second = await loader.openFile(file("second", [1, 2]));
	assert.equal(second.size, 0);
	slow.settle();
	assert.equal(await first, null);
	await turn();
	assert.deepEqual(viewer.log, ["load first", `first gets ${asset(3)}`, "load second", `second gets ${asset(1)}`, `second gets ${asset(2)}`]);
});

test("an earlier choice whose shaders are ready last does not show the later before it is whole", async () => {
	const slow = later(), shaders = later();
	serve(async (path) => { if (path.endsWith("/2")) await slow.promise; return new Uint8Array([1]); });
	const { viewer, loader } = start();
	viewer.ready = shaders.promise;
	const first = loader.openFile(file("first", [1]));
	await turn();
	viewer.ready = Promise.resolve();
	const second = loader.openFile(file("second", [2]));
	await turn();
	shaders.settle();
	assert.equal(await first, null);
	assert.ok(!loader.whole, "the second has no assets yet");
	slow.settle();
	await second;
	assert.ok(loader.whole);
});

test("the model before is drawn until the next is read, and the next once it has its assets", async () => {
	const [read, brought] = [later(), later()];
	serve(async (path) => { if (path.endsWith("/2")) await brought.promise; return new Uint8Array([1]); });
	const { viewer, loader } = start();
	await loader.openFile(file("first", [1]));
	const second = loader.openFile(file("second", [2], () => read.promise));
	await turn();
	assert.ok(loader.whole && viewer.model.name === "first");
	read.settle(model("second", [2]).buffer);
	await turn();
	assert.ok(!loader.whole && viewer.model.name === "second");
	brought.settle();
	await second;
	assert.ok(loader.whole);
});

test("a file that cannot be read leaves the model before as it is", async () => {
	serve(() => new Uint8Array([1]));
	const { viewer, loader } = start();
	await loader.openFile(file("good", [1]));
	await assert.rejects(loader.openFile({ name: "bad", size: 3, arrayBuffer: async () => new TextEncoder().encode("bad").buffer }));
	assert.ok(loader.whole);
	assert.equal(viewer.model.name, "good");
});
