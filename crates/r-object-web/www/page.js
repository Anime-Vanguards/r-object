// Brings a model and its assets from the page's own folders to a viewer.
// Tests: node --test crates/r-object-web/tests/page.test.mjs

const MB = 1 << 20;

/** What the page downloads at most, and how. What it takes once unpacked and decoded is limited by the module (docs/web.md). */
export const LIMITS = {
	/** bytes of a model file, of one asset, and of all of a model's assets */
	model: 256 * MB,
	asset: 64 * MB,
	assets: 512 * MB,
	/** requests at once, and the milliseconds one may take */
	together: 6,
	wait: 60_000,
};

/** The address of `name` in `folder` (a URL that ends in "/"). Throws for a name that is anything but a path further down. */
export function inside(folder, name) {
	const steps = name.split("/");
	// (no encoded characters: a server may decode %2e%2e or %5c once more than a browser)
	if (steps.some((step) => step === "" || step === "." || step === ".." || /[\\%:?#\0-\x1f\x7f]/.test(step))) {
		throw new Error(`${JSON.stringify(name)} is not a file in ${new URL(folder).pathname}`);
	}
	const url = new URL(steps.map(encodeURIComponent).join("/"), folder);
	if (!url.href.startsWith(new URL(folder).href)) throw new Error(`${JSON.stringify(name)} is outside ${new URL(folder).pathname}`);
	return url;
}

class TooLarge extends Error {}

/** The bytes at `url`, `most` at most. `count` is told of each piece as it comes and may throw. Null where there is no such file. */
async function download(url, { signal, wait, most, count = () => {} }) {
	const response = await fetch(url, {
		credentials: "omit",
		redirect: "error",
		referrerPolicy: "no-referrer",
		signal: AbortSignal.any([signal, AbortSignal.timeout(wait)]),
	});
	const past = () => new TooLarge(`${url.pathname}: more than ${Math.floor(most / MB)} MB`);
	if (!response.ok || !response.body) {
		await response.body?.cancel();
		return null;
	}
	const reader = response.body.getReader(), pieces = [];
	let length = 0;
	try {
		if (Number(response.headers.get("content-length")) > most) throw past();
		for (let piece = await reader.read(); !piece.done; piece = await reader.read()) {
			length += piece.value.length;
			if (length > most) throw past();
			count(piece.value.length);
			pieces.push(piece.value);
		}
	} catch (error) {
		// (or the rest keeps coming)
		await reader.cancel().catch(() => {});
		throw error;
	}
	const bytes = new Uint8Array(length);
	let at = 0;
	for (const piece of pieces) {
		bytes.set(piece, at);
		at += piece.length;
	}
	return bytes;
}

/** Opens one model at a time in a viewer: a later choice takes the place of an earlier one wherever that is. */
export class Loader {
	#viewer;
	#assetId;
	#models;
	#assets;
	#limits;
	#choice = new AbortController();

	/** The model in the viewer has all it will get: it can be drawn. */
	whole = false;

	/**
	 * @param viewer the module's `Viewer`
	 * @param assetId the module's `asset_id`
	 * @param folders the URLs of the folders with the models and with a file per asset ID, each ending in "/"
	 */
	constructor(viewer, assetId, { models, assets }, limits = LIMITS) {
		[this.#viewer, this.#assetId, this.#models, this.#assets, this.#limits] = [viewer, assetId, models, assets, limits];
	}

	/** Opens a file of the visitor's own. What the page's address says has no part in it: its assets come from the assets folder. */
	openFile(file) {
		return this.#open(async () => {
			if (file.size > this.#limits.model) throw new TooLarge(`${file.name}: more than ${this.#limits.model / MB} MB`);
			return new Uint8Array(await file.arrayBuffer());
		}, () => this.#assets);
	}

	/** Opens the model `name` of the models folder, with its assets from the folder `within` the assets folder. */
	openNamed(name, within = "") {
		return this.#open(async (signal) => {
			const { model: most, wait } = this.#limits;
			const bytes = await download(inside(this.#models, name), { signal, wait, most });
			if (!bytes) throw new Error(`${name} not found`);
			return bytes;
		}, () => within ? new URL(`${inside(this.#assets, within)}/`) : this.#assets);
	}

	/** Resolves to the assets the model goes without, each with why, or to null where a later choice took its place. */
	async #open(read, from) {
		this.#choice.abort();
		const { signal } = this.#choice = new AbortController();
		try {
			const assets = from();
			const bytes = await read(signal);
			signal.throwIfAborted();
			// (throws for a file it cannot read, and then still has the model before)
			this.#viewer.load(bytes);
			this.whole = false;
			const missing = await this.#bring(assets, signal);
			await this.#viewer.ready;
			signal.throwIfAborted();
			this.whole = true;
			return missing;
		} catch (error) {
			if (signal.aborted) return null;
			// (whatever is still on its way for it)
			this.#choice.abort();
			throw error;
		}
	}

	async #bring(assets, signal) {
		const { asset: most, assets: mostTogether, together, wait } = this.#limits;
		const missing = new Map();
		let brought = 0;
		const count = (bytes) => {
			brought += bytes;
			if (brought > mostTogether) throw new TooLarge(`past the ${mostTogether / MB} MB of a model's assets`);
		};
		const one = async (uri) => {
			const id = this.#assetId(uri);
			if (!/^\d+$/.test(id ?? "")) return "not an asset ID";
			if (brought > mostTogether) return "past what a model's assets may take";
			let bytes;
			try {
				bytes = await download(inside(assets, id), { signal, wait, most, count });
			} catch (error) {
				signal.throwIfAborted();
				return error.message;
			}
			signal.throwIfAborted();
			if (!bytes) return "not found";
			try {
				this.#viewer.provide(uri, bytes);
			} catch (error) {
				return error.message;
			}
		};
		// a texture pack names more once it is there
		for (let wanted = this.#viewer.wanted(); wanted.length; wanted = this.#viewer.wanted()) {
			const queue = wanted.values();
			await Promise.all(Array.from({ length: together }, async () => {
				for (const uri of queue) {
					const why = await one(uri);
					if (why) missing.set(uri, why);
				}
			}));
			signal.throwIfAborted();
		}
		return missing;
	}
}
