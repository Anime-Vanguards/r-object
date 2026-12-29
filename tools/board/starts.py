"""Where the textures of each part start in a recorded take (README.md "Where a take's textures start").

The client starts many materials' textures at a random place on every part it makes: along each axis one of 64 numbers (textures.TABLE) times the
mean of the part's three sides. A take shows one draw of them. This finds it from the take alone, once, and keeps it beside the take as
take-<n>.start.json; the board then draws the scene with the starts of its take (board.py render --texture-starts).

  the sides of a part are laid out flat and the images the Materials page lists are slid over them, as textures.py does;
  of the 4,096 starts the client can pick, the one that leaves the least over on all sides together is the part's, if it is clearly the best:
  if the runner-up leaves more over in one small block after another, not in a few of them (CLEAR).

Each part counts for itself: one without a clear start (a texture too faint, too small or behind Glass) keeps the place r-object gives it, as every part
had before. Needs numpy and Pillow.

  python tools/board/starts.py --cases <cases.json> --takes <takes> --images <images.json> --noise <noise.dds> [--procs 2] [--into <folder>]

<takes>: a path with {key} for the scene's key and * in the file's name, or a JSON {scene key: [take paths]}. A take whose start file still holds is not
searched again. noise.dds is content/textures/noise.dds of the reader's own Roblox Studio; it, the pictures and the images stay out of the repository."""
import argparse
import hashlib
import json
import os
import time
from pathlib import Path

for _name in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS"):
	os.environ.setdefault(_name, "1")
import numpy as np
from PIL import Image

import textures as T

VERSION = 2       # (1 took its first look at whole samples only: it could drop the right start and be sure of a wrong one, half a tile off on DiamondPlate)
# How often a tile of a blended material's texture the noise that mixes its copies runs (the others .03). It starts at the texture's start, whole
# tiles and all, times this.
FREQUENCY = {"Grass": .02, "Limestone": .04, "Rock": .045, "Basalt": .05, "Ground": .05, "LeafyGrass": .05}
# Materials whose far part shows a second, larger tiling from the same start: there whole tiles of it matter too
FAR = {"Granite", "Fabric", "Salt", "Cobblestone", "Foil"}
MANY = 96         # starts that each of the two first looks proposes
ROUGH = 48        # of these, starts that a second look, at a PIECE of every side, leaves to be judged exactly
PIECE = 128       # samples
MOST = 4e6        # samples a side is laid out in at the most
CROP = 256        # samples: of a larger side the piece of this size that shows most is looked at
SIDES = 4         # sides of a part that are looked at, those that show most
STIFF = .3        # how strongly a window's mix of the maps is held to its side's
BLOCK = 8         # samples, a block's side
SAME = 1 / 3      # px: two starts closer than this draw the same picture
CLOSE = 3.        # px: closer than this a wrong start still explains some of the pattern
SMALL = 16        # px: a part that shows less can't decide a tile of the picture (board.py FLOOR)
CLEAR = 4.        # standard errors a start has to be ahead of every other (README.md)


def generation(c):
	"""Which materials a case's place shows: `old` where it switches the 2022 ones off."""
	services = (c.get("context") or {}).get("services") or []
	return "old" if any(list(s) == ["MaterialService", "Use2022Materials", False] for s in services) else "2022"


_LISTED = {}


def draws_start(gen, mat):
	"""Whether the client starts this material's texture at random."""
	if not _LISTED:
		_LISTED.update(T.listed_images())
	return mat not in T.STILL | T.PAIR and (mat in _LISTED[gen] or mat in T.SEE_THROUGH)


def elsewhere(c, gen):
	"""What else in a case shows a texture with a random start: things that aren't plain parts, whose start isn't searched for."""
	def walk(specs, top):
		for spec in specs or []:
			props = dict(q for q in spec.get("props") or [] if len(q) == 2)
			mat = props["Material"]["$e"].split(".")[-1] if isinstance(props.get("Material"), dict) else None
			if spec["class"] != "MaterialVariant" and mat and props.get("Transparency", 0) < 1 and draws_start(gen, mat) and (spec["class"] != "Part" or not top):
				yield f"{mat} on a {spec['class']}" + ("" if top else " inside another instance")
			yield from walk(spec.get("children"), False)
	return sorted(set(walk((c.get("context") or {}).get("world"), True)))


def read(noise, u, v):
	"""The noise, a small image that repeats, at u, v (times over): bilinear."""
	n, x, y = len(noise), u * len(noise) - .5, v * len(noise) - .5
	i, j = np.floor(x).astype(int), np.floor(y).astype(int)
	fx, fy = x - i, y - j
	at = lambda q, p: noise[q % n, p % n]
	return (at(j, i) * (1 - fx) + at(j, i + 1) * fx) * (1 - fy) + (at(j + 1, i) * (1 - fx) + at(j + 1, i + 1) * fx) * fy


class Look:
	"""One side of a part in one take, ready to be compared with the texture at any start."""

	def __init__(s, side, noise):
		s.side, s.noise, f = side, noise, side.f
		lab = side.ys // T.WIN * 100000 + side.xs // T.WIN
		names, lab, n = np.unique(lab, return_inverse=True, return_counts=True)
		enough = n >= T.LEAST * T.WIN ** 2
		if not enough.any():
			enough = n == n.max()
		order = np.argsort(np.where(enough[lab], lab, len(names)), kind="stable")[:n[enough].sum()]
		lab = lab[order]
		s.first = np.concatenate([[0], np.nonzero(np.diff(lab))[0] + 1])
		s.window = np.repeat(np.arange(len(s.first)), np.diff(np.append(s.first, len(lab))))
		ys, xs = side.ys[order], side.xs[order]
		s.at, s.v = side.at[order], side.v[order]
		s.tile = [((k + .5) / f["scale"][a] + f["corner"][a]) / f["studs"] for k, a in ((xs, 0), (ys, 1))]
		s.light = np.stack([np.ones(len(xs)), (xs % T.WIN) / T.WIN - .5, (ys % T.WIN) / T.WIN - .5]).astype(np.float32)
		s.block = np.unique(ys // BLOCK * 100000 + xs // BLOCK, return_inverse=True)[1]
		s.power = float(s.left(None).sum())

	def left(s, start):
		"""What the texture at this start (right, down; tiles, whole ones too) leaves of the pattern at every sample, squared. The side takes the maps as
		strongly as fits it best, every window nearly so, and a slope of light. None: without a texture."""
		q = s.side
		if start is None:
			X = s.light
		elif q.how == "blended":
			f = FREQUENCY.get(q.f["mat"], .03)
			l = np.minimum(read(s.noise, f * (s.tile[0] + start[0]), f * (s.tile[1] + start[1])) * 8, 7.9999)
			i = l.astype(int)
			mix, X = (l - i).astype(np.float32), 0
			for k in np.unique(np.concatenate([np.unique(i), np.unique(i) + 1])):      # (copy k and how much of it every sample shows)
				share = np.where(i == k, 1 - mix, np.where(i + 1 == k, mix, 0))
				X = X + q.copy(np.asarray(start) + T.ROW[k], s.at) * share
			X = np.concatenate([X, s.light])
		else:
			X = np.concatenate([q.copy(np.asarray(start), s.at), s.light])
		n = len(X)
		G = np.empty((len(s.first), n, n))
		for i in range(n):
			for j in range(i, n):
				G[:, i, j] = G[:, j, i] = np.add.reduceat(X[i] * X[j], s.first)
		r = np.stack([np.add.reduceat(x * s.v, s.first) for x in X], -1).astype(float)
		m = n - 3      # (the maps; the slope of light is every window's own)
		G[:, range(m, n), range(m, n)] += 1e-3
		if m:
			Z = G[:, :m, m:] @ np.linalg.inv(G[:, m:, m:])
			own, to = G[:, :m, :m] - Z @ G[:, m:, :m], r[:, :m] - (Z @ r[:, m:, None])[..., 0]
			held = own[:, range(m), range(m)] * STIFF + 1e-6
			all_ = np.linalg.solve(own.sum(0) + np.diag(own.sum(0).diagonal() * 1e-3 + 1e-6), to.sum(0))
			G[:, range(m), range(m)] += held
			r[:, :m] += held * all_
		w = np.linalg.solve(G, r[..., None])[..., 0].astype(np.float32)
		return (s.v - sum(w[s.window, k] * X[k] for k in range(n))) ** 2


def piece(f, most=CROP):
	"""A large side cut to the `most` x `most` samples of it that show most."""
	ok = f["ok"]
	if max(ok.shape) <= most:
		return f
	h, w = min(most, ok.shape[0]), min(most, ok.shape[1])
	s = np.pad(ok.astype(np.int32).cumsum(0).cumsum(1), ((1, 0), (1, 0)))
	n = s[h:, w:] - s[:-h, w:] - s[h:, :-w] + s[:-h, :-w]
	y, x = np.unravel_index(n.argmax(), n.shape)
	at = np.s_[y:y + h, x:x + w]
	return {**f, "ok": ok[at], "at": f["at"][at], "corner": (f["corner"][0] + x / f["scale"][0], f["corner"][1] + y / f["scale"][1])}


def apart(looks, a, b, whole):
	"""How far, in px, start b puts the texture from where start a does, on the side that shows it best. `whole`: whole tiles count too."""
	d = np.asarray(b) - a
	d = d if whole else (d + .5) % 1 - .5
	return max(float(np.hypot(p[0] * d[0] + p[2] * d[1], p[1] * d[0] + p[3] * d[1])) * q.side.f["studs"] for q in looks for p in [q.side.f["px"]])


def ahead(looks, left, a, b):
	"""How surely start a explains the sides better than start b: over the blocks, the mean of what b leaves over more, in its own standard errors."""
	d = np.concatenate([np.bincount(q.block, y - x) for q, x, y in zip(looks, left[a], left[b])])
	return float(d.mean() / max(d.std(ddof=1), 1e-12) * len(d) ** .5) if len(d) > 2 else 0.


def between(q, ys, xs):
	"""The share of a side's pattern its images explain at every slide (ys down, xs across): Side.explained's, but read between the samples."""
	iy, ix = np.floor(ys).astype(int), np.floor(xs).astype(int)
	wy, wx = T._cubic(ys - iy), T._cubic(xs - ix)
	G = np.bincount(q.ys % q.n * q.m + q.xs % q.m, q.v, q.n * q.m).reshape(q.n, q.m).astype(np.float32)
	FG, out = np.fft.rfft2(G), 0
	for w in q.FW:
		c = np.fft.irfft2(FG * np.conj(w), (q.n, q.m))
		rows = sum(c[(iy + j - 1) % q.n] * wy[:, j, None] for j in range(4))
		out = out + sum(rows[:, (ix + j - 1) % q.m] * wx[:, j] for j in range(4)) ** 2
	return out / len(q.v)


def part_start(ss, noise, small=None):
	"""A part's start from its sides in one take: which two of the 64 numbers, how surely, and the figures behind it. `small`: a PIECE of each side."""
	mat, blended = ss[0].f["mat"], ss[0].how == "blended"
	full = np.mean(ss[0].f["size"]) * T.TABLE * ss[0].f["start"]
	score = fine = 0
	for q in ss:       # (two first looks: at whole samples as textures.place does, which forgives a side laid out a little off, and between them)
		r = q.explained()
		for a in (0, 1):
			r = np.max([np.roll(r, d, a) for d in (-1, 0, 1)], 0)
		r = np.maximum(r - q.noise, 0) * (q.v ** 2).sum()
		for o in T.ROW if blended else np.zeros((1, 2)):
			y, x = q.slide((full[:, None] + o[None]).T)
			score = score + r[np.round(y).astype(int) % q.n][:, np.round(x).astype(int) % q.m]
			fine = fine + between(q, y, x)
	best = np.unique(np.concatenate([np.argsort(-z, axis=None)[:MANY] for z in (score, fine)]))
	looks = [Look(q, noise) for q in small or ss]
	rest = [sum(float(q.left(np.array([full[k % 64], full[k // 64]])).sum()) for q in looks) for k in best]
	best = best[np.argsort(rest, kind="stable")[:ROUGH]]
	starts = [(int(k % 64), int(k // 64)) for k in best]
	looks = [Look(q, noise) for q in ss] if small else looks
	at = [np.array([full[i], full[j]]) for i, j in starts]
	left = [[q.left(o) for q in looks] for o in at]
	total = np.array([sum(float(x.sum()) for x in l) for l in left])
	whole = blended or mat in FAR
	power = sum(q.power for q in looks)

	def lead(among):
		"""The best start of these and how surely it beats each of the next few that draw another picture."""
		among = sorted(among, key=lambda k: total[k])
		a, others = among[0], []
		for b in among[1:]:
			d = apart(looks, at[a], at[b], False)
			if d > SAME or whole and apart(looks, at[a], at[b], True) > SAME:
				others.append((ahead(looks, left, a, b), d))
			if len(others) == 5:
				break
		return a, min(others, default=(0., 0.))
	a, (sure, rival) = lead(range(len(at)))
	wrong = [k for k in range(len(at)) if apart(looks, at[a], at[k], False) > CLOSE]
	w, (chance, _) = lead(wrong) if len(wrong) > 6 else (a, (0., 0.))
	return dict(material=mat, size=list(ss[0].f["size"]), start=list(starts[a]), ahead=round(sure, 2), rival=round(rival, 2), share=round(float(1 - total[a] / power), 4),
		next=round(float(1 - total[w] / power), 4), chance=round(chance, 2), samples=int(sum(len(q.v) for q in looks)), sides=len(looks))


def take_starts(c, rgb, images, noise):
	"""{parts: [{at, material, px, start or None, why not}], elsewhere, why: why no start of the take counts, or None}. `rgb`: the take, 640 x 360."""
	gen = generation(c)
	out = {"parts": [], "elsewhere": elsewhere(c, gen), "why": None}
	if rgb.shape != (T.H, T.W, 3) or c["context"].get("actions"):
		return {**out, "why": "the scene's script changes it after it is built" if rgb.shape == (T.H, T.W, 3) else "a picture of another size"}
	v, ps = T.View(c["camera"]), T.parts(c)
	if not ps:
		return {**out, "why": "no plain part shows a texture with a random start"}
	t = np.stack([np.where(p["hidden"], np.inf, T.hit(p, v.eye, v.rays())) for p in ps])
	who = np.where(np.isfinite(t.min(0)), t.argmin(0), -1)
	varied = [bool(dict(q for q in s["props"] if len(q) == 2).get("MaterialVariant")) for s in c["context"]["world"] if s["class"] == "Part"]
	need = {i: int((who == i).sum()) for i, p in enumerate(ps) if draws_start(gen, p["mat"]) and (who == i).sum() > SMALL}
	if not need:
		return {**out, "why": "no plain part shows a texture with a random start"}
	unread = {i: "its MaterialVariant's start isn't searched for" if varied[i] else "what lies behind shows through it" if ps[i]["mat"] in T.SEE_THROUGH else "its atlas isn't searched"
		for i in need if varied[i] or ps[i]["mat"] in T.SEE_THROUGH or T.how(gen, ps[i]["mat"]) == "cells"}
	found, rgb = {}, rgb.astype(np.float32)
	for f in T.sides(c, {ps[i]["mat"]: 1 for i in need if i not in unread}, gen, MOST):
		found.setdefault(f["part"], []).append(f)
	for i in need:
		p = dict(at=[float(x) for x in ps[i]["pos"]], material=ps[i]["mat"], px=need[i], start=None, why=None)
		if i in unread or i not in found:
			p["why"] = unread.get(i, "it shows too little of a side")
		else:
			fs = sorted((piece(f) for f in found[i]), key=lambda f: -f["ok"].sum())[:SIDES]
			small = [T.Side(gen, piece(f, PIECE), rgb, images) for f in fs] if any(max(f["ok"].shape) > PIECE for f in fs) else None
			p.update(part_start([T.Side(gen, f, rgb, images) for f in fs], noise, small))
			p["why"] = None if clear(p) else "no start is clearly the best"
		if any(q["at"] == p["at"] for q in out["parts"]):
			p["why"] = "another part is at its place"
		out["parts"].append(p)
	if all(p["why"] for p in out["parts"]):
		out["why"] = "; ".join(sorted({p["why"] for p in out["parts"]}))
	return out


def clear(p):
	return p["ahead"] >= CLEAR


def noise_image(file):
	return np.load(file) if str(file).endswith(".npy") else np.asarray(Image.open(file).convert("L")).astype(np.float32) / 255


_KEPT = {}
SHORT = "not enough memory was free"


def _one(work):
	c, takes, files, noise, into = work
	if not _KEPT:
		_KEPT.update(images=T.Images(T.listed_images(), json.loads(Path(files).read_text(encoding="utf-8"))), noise=noise_image(noise))
	out = []
	for take in takes:
		t = time.time()
		sha = hashlib.sha256(Path(take).read_bytes()).hexdigest()
		file = (Path(into) / c["key"] if into else Path(take).parent) / f"{Path(take).stem}.start.json"
		if file.exists():
			got = json.loads(file.read_text(encoding="utf-8"))
			if got["version"] == VERSION and got["take_sha256"] == sha:
				out.append((c["group"], c["name"], Path(take).stem, got["why"], 0.))
				continue
		try:
			got = take_starts(c, T.picture(take), _KEPT["images"], _KEPT["noise"])
		except MemoryError:      # (says nothing about the take: another program holds the memory now)
			out.append((c["group"], c["name"], Path(take).stem, SHORT, time.time() - t))
			continue
		got = {"version": VERSION, "take_sha256": sha, **got}
		file.parent.mkdir(parents=True, exist_ok=True)
		new = file.with_suffix(f".{os.getpid()}.tmp")
		new.write_text(json.dumps(got), encoding="utf-8")
		new.replace(file)
		out.append((c["group"], c["name"], Path(take).stem, got["why"], time.time() - t))
	return out


def main():
	from concurrent.futures import ProcessPoolExecutor
	a = argparse.ArgumentParser()
	a.add_argument("--cases", required=True)
	a.add_argument("--takes", required=True)
	a.add_argument("--images", required=True)
	a.add_argument("--noise", required=True)
	a.add_argument("--procs", type=int, default=2)
	a.add_argument("--into")
	a = a.parse_args()
	work = []
	named = json.loads(Path(a.takes).read_text(encoding="utf-8")) if a.takes.endswith(".json") else None
	for c in json.loads(Path(a.cases).read_text(encoding="utf-8")):
		at = Path(a.takes.replace("{key}", c["key"]))
		found = named.get(c["key"]) if named else sorted(at.parent.glob(at.name))
		if found:
			work.append((c, [str(t) for t in found], a.images, a.noise, a.into))
	count = good = again = 0
	with ProcessPoolExecutor(a.procs) as pool:
		for rows in pool.map(_one, work):
			for group, name, take, why, s in rows:
				count, good, again = count + 1, good + (why is None), again + (why == SHORT)
				print(f"{group}/{name} {take}: {why or 'clear'} ({s:.1f} s)", flush=True)
	print(f"{count} takes of {len(work)} scenes, {good} with a clear start on a part")
	if again:
		raise SystemExit(f"{again} takes are not searched yet: not enough memory was free. Run this again")


if __name__ == "__main__":
	main()
