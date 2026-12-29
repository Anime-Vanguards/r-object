"""chance.py: scenes Roblox draws differently every time: fires, smoke, sparkles and explosions, whose particles are random, and clothes on an R15 body
built from Parts, which Roblox lays another way on every such body it builds.

No two pictures of such a scene agree pixel by pixel, so many pictures of each side are compared. Every picture gives the same 54 numbers
(NAMES), and r-object's average of each has to lie as near Roblox's average as another set of Roblox's own pictures would:
  mass    the mean of the picture, of R-G and of B-G: how much of the effect there is, and its colour
  place   the mean of 9 rows and 16 columns of 40 px, and the moments |x-xc|, (x-xc)^2, y and y^2: where it is, how wide and how high
  tone    the share of the pixels that vary in each of 8 soft bands of brightness, and of R-B: few strong particles against many faint
  detail  the mean step between neighbours 1, 2, 4 and 8 px apart: how large and how sharp the particles are
  spread  the mean and mean square distance from Roblox's average picture: how much one picture strays from another
z is a number's difference over what chance gives for this many pictures. Three figures have a limit each (LIMITS): the largest |z|, the root mean
square of z, and the same with the numbers' own correlation taken out. What never moves in Roblox's pictures is held to the board's pixel rule (still).

The limits were fixed on Roblox's pictures alone, before any of r-object's was looked at (README.md "Random scenes"). What a scene can tell is
tried on Roblox's own pictures of it: they must pass, and the same pictures made wrong on purpose must not.

  python tools/board/chance.py draw --r-object <exe> --out <folder> <group/name>...            r-object's pictures, 24 a scene
  python tools/board/chance.py judge --drawn <folder> --out <chance.json> <session folder>...  the verdicts, for board.py score --chance
A session folder holds the pictures of one Roblox session, <name>.webp beside a <name>.json with `times` and `view`: {scene, step, settle}, step "true"
for the scene itself and "behind" for the scene without its effect. Pictures of any other step are left out.
"""
import argparse
import concurrent.futures as futures
import json
import re
import sys
import time
from pathlib import Path

import numpy as np

H, W = 360, 640
NAMES = ["mass", "r-g", "b-g"] + [f"row{i}" for i in range(9)] + [f"col{i}" for i in range(16)] + ["|x|", "x2", "y", "y2"] + [f"tone{i}" for i in range(8)] + \
	[f"warm{i}" for i in range(8)] + ["step1", "step2", "step4", "step8", "stray", "stray2"]
FAMILIES = [(3, 12), (12, 28), (32, 40), (40, 48)]  # rows, columns, tone, warm
# (a row, column or band the effect seldom reaches has no spread to measure by, a few pictures decide it: its sd is at least this share of its family's largest)
FAMILY_SD = 0.3
LIMITS = np.array([4.35, 1.86, 0.86])  # the 99th percentile of Roblox's own pictures against each other (2026-12-24, six scenes, five sessions)
# The share of a number's variance that lies between sessions. An explosion is one burst, and one session's are alike; a fire is a steady stream.
RHO = {"steady": 0.0, "burst": 0.153}
FEWEST, SESSIONS = 24, 4  # pictures on each side and Roblox sessions, below which nothing is decided
# Roblox's pictures made wrong on purpose: what the effect adds to the scene behind it, times this (red, green, blue).
FINE = {"a tenth less red and green": (.9, .9, 1), "15 % weaker": (.85, .85, .85), "half as strong": (.5, .5, .5)}
COARSE = {"a fifth less red and green": (.8, .8, 1), "30 % weaker": (.7, .7, .7)}
EFFECTS = {"Fire", "Smoke", "Sparkles", "ForceField", "Explosion", "ParticleEmitter"}


def kind(scene):
	return "burst" if scene.startswith("explosions/") or scene == "effects/explosion-visual" else "steady"


def on_time(times, settle):
	"""Particles follow the real clock: a picture counts when its clock was within half a frame, or 1 %, of the wait its scene asks for,
	and (a recorder that counts them) when Roblox drew that many frames in it: smoke with half its frames is darker."""
	late = max(0.5, settle / 100)
	return abs(times["seconds"] * 60 - settle) <= late and times.get("frames", settle) >= settle - late


def soft(v, lo, hi, n):
	"""Shares of v, in per cent, in n soft bands between lo and hi (each value split over the two nearest band centres)."""
	p = np.clip((v - lo) / (hi - lo) * (n - 1), 0, n - 1)
	i = np.minimum(p.astype(np.int32), n - 2)
	f = p - i
	return (np.bincount(i, 1 - f, n) + np.bincount(i + 1, f, n)) / max(1, v.size) * 100


class Roblox:
	"""Roblox's pictures of a scene (a list, one array a session), which any other set of pictures is held to. `also`: pictures whose moving pixels
	are measured too, so that a particle counts where none of Roblox's ever was."""

	def __init__(self, sessions, scene, also=None):
		frames = np.concatenate(sessions)
		if frames.shape[1:] != (H, W, 3):
			raise ValueError(f"{scene}: pictures of {frames.shape[2]} x {frames.shape[1]}, not {W} x {H}")
		self.count, self.sessions, self.rho = len(frames), len(sessions), RHO[kind(scene)]
		reach = lambda some: (some.max(axis=0).astype(np.float64) - some.min(axis=0)).max(axis=2)
		far = reach(frames)
		self.mean = frames.mean(axis=0, dtype=np.float64).astype(np.float32)
		# (the numbers are measured where Roblox's pictures move. Every other pixel is set to their average: it is the pixel rule's)
		self.moves = far > 1 if also is None else (far > 1) | (reach(also) > 1)
		self.centre = [float((far.sum(axis=a) * np.arange(n)).sum() / max(far.sum(), 1e-6)) for a, n in ((0, W), (1, H))]
		self.median = np.median(frames, axis=0)
		self.far = far
		base = [self.read(f) for f in frames]
		self.average = np.mean([small for _, small in base], axis=0)
		k = len(frames) / (len(frames) - 1)  # (that average holds these pictures, so each is left out of it)
		self.a = np.array([n + self.strays(small, k) for n, small in base])
		self.sd = self.a.std(axis=0, ddof=1)
		for i, j in FAMILIES:
			self.sd[i:j] = np.maximum(self.sd[i:j], FAMILY_SD * self.sd[i:j].max())
		# (how far half a level on every moving pixel, the board's own rounding, can move each number)
		step = max(1, len(frames) // 8)
		plain, off = np.mean([n for n, _ in base[::step]], axis=0), []
		for d in ([.5, .5, .5], [-.5, -.5, -.5], [.5, 0, 0], [-.5, 0, 0], [0, .5, 0], [0, -.5, 0], [0, 0, .5], [0, 0, -.5]):
			off.append(np.abs(np.mean([self.numbers(self.moving(f, d)) for f in frames[::step]], axis=0) - plain))
		share, apart = self.moves.mean(), np.mean([np.abs(f - self.mean).mean() for f in frames])
		self.slack = np.concatenate([np.max(off, axis=0), [.5 * share, (apart + .25 * share) / 10]])

	def moving(self, f, add=(0, 0, 0)):
		"""Roblox's average picture with the pixels that move from `f`, `add` more of each colour."""
		out = self.mean.copy()
		out[self.moves] = f[self.moves] + np.float32(add)
		return out

	def read(self, f):
		"""One picture's numbers, and the picture at half size."""
		f = self.moving(f)
		return self.numbers(f), (f[::2, ::2] + f[1::2, ::2] + f[::2, 1::2] + f[1::2, 1::2]) / 4

	def numbers(self, f):
		"""The 52 numbers of one picture that need no average picture."""
		m, (cx, cy) = self.moves, self.centre
		y = (f[..., 0] + f[..., 1] + f[..., 2]) / 3
		xs, ys = np.abs(np.arange(W) - cx) / 100, (cy - np.arange(H)) / 100
		rows, cols = y.mean(axis=1), y.mean(axis=0)
		return [y.mean(), (f[..., 0] - f[..., 1]).mean(), (f[..., 2] - f[..., 1]).mean(), *rows.reshape(9, 40).mean(axis=1), *cols.reshape(16, 40).mean(axis=1),
			(cols * xs).mean(), (cols * xs * xs).mean(), (rows * ys).mean(), (rows * ys * ys).mean(),
			*soft(y[m], 0, 255, 8), *soft((f[..., 0] - f[..., 2])[m], -80, 200, 8),
			*(np.abs(y[:, d:] - y[:, :-d]).mean() + np.abs(y[d:] - y[:-d]).mean() for d in (1, 2, 4, 8))]

	def strays(self, small, k=1.0):
		"""The mean and mean square distance of a half-size picture from Roblox's average picture."""
		d = np.abs(small - self.average).mean(axis=2) * k
		return [d.mean(), (d * d).mean() / 10]

	def judge(self, frames):
		"""{figures: each over its limit, off: the numbers furthest off, still: the tiles of what stands still, passes} of another set of pictures."""
		a, b = self.a, np.array([n + self.strays(small) for n, small in map(self.read, frames)])
		use, d = self.sd > 1e-3, b.mean(axis=0) - a.mean(axis=0)
		d = np.sign(d) * np.maximum(0, np.abs(d) - self.slack)
		z = np.zeros(len(d))
		z[use] = d[use] / self.sd[use] / np.sqrt(1 / len(a) + 1 / len(b) + self.rho * (1 + 1 / self.sessions))
		u, v = (a - a.mean(axis=0))[:, use] / self.sd[use], z[use]
		found = np.array([np.abs(v).max(), np.sqrt((v ** 2).mean()), np.sqrt(v @ np.linalg.solve(u.T @ u / (len(a) - 1) + np.eye(len(v)), v) / len(v))]) / LIMITS
		figures = [round(float(x), 2) for x in found]
		still = still_test(self.median, np.median(frames, axis=0), self.far)
		off = [{"number": NAMES[i], "z": round(float(z[i]), 1), "roblox": round(float(a[:, i].mean()), 2), "given": round(float(b[:, i].mean()), 2)}
			for i in np.argsort(-np.abs(z))[:4]]
		return {"pictures": len(frames), "figures": figures, "still": still, "off": off, "passes": max(figures) <= 1 and not still["crowded"] and not still["far"]}


def still_test(median, given, far):
	"""The board's pixel rule (board.tile_tests) where nothing moves in Roblox's pictures, median against median: `far` is how far each pixel moves."""
	import board
	still = far <= 1
	d = np.where(still, np.ceil(np.abs(given - median).max(axis=2)), 0).astype(np.int64)
	floor = np.maximum(board.grow_max(far, board.FLOOR_REACH), 1)
	tiles, crowded, distant = board.tile_tests([median, median], [d], still & (d > floor), far)
	out = {"count": len(tiles), "crowded": len(crowded), "far": len(distant)}
	for name, found, digits in (("mostPast", crowded, 1), ("furthest", distant, 2)):
		if found:
			_, most, allowed = max(found, key=lambda t: t[1] - t[2])
			out[name] = [round(float(most), 2), round(float(allowed), digits)]
	return out


def made_wrong(frames, behind, times):
	"""The pictures with what the effect adds to the scene behind it multiplied by `times`."""
	return np.clip(np.round(behind + (frames.astype(np.float32) - behind) * np.float32(times)), 0, 255).astype(np.uint8)


def tells(own, wrong):
	"""(how much a scene can tell: "fine", "coarse" or None, why it can't) from what Roblox's own pictures of it give and what they give made wrong."""
	if not all(o["passes"] for o in own.values()):
		return None, "the client's own sessions of what is random in it lie further apart than this check allows"
	seen = {what: not w["passes"] for what, w in wrong.items()}
	if all(seen.get(what) for what in FINE):
		return "fine", None
	if seen.get("half as strong") and all(seen.get(what) for what in COARSE):
		return "coarse", None
	return None, "what is random in it shows too faintly for this check: pictures of it made wrong on purpose pass too"


def load(path):
	from PIL import Image
	return np.asarray(Image.open(path).convert("RGB"))


def tag_of(scene):
	return re.sub(r"[^A-Za-z0-9.]+", "_", scene)


def pictures_of(folders, settle, only=None, still=()):
	"""{scene: {"true": {session: [path]}, "behind": path}} of the pictures taken on time. A scene of `still` has no clock: any time from its own wait on is right."""
	found = {}
	for folder in map(Path, folders):
		for p in sorted(folder.glob("*.json")):
			m, picture = json.loads(p.read_text(encoding="utf-8")), p.with_suffix(".webp")
			scene, step = m["view"]["scene"], m["view"]["step"]
			if scene not in settle or (only and scene not in only) or not picture.exists():
				continue
			if step == "behind":
				found.setdefault(scene, {})["behind"] = picture
			# (one with another `settle` is the scene at another moment)
			elif step == "true" and (m["times"]["seconds"] * 60 >= settle[scene] - 0.5 if scene in still else
					m["view"].get("settle") in (None, settle[scene]) and on_time(m["times"], settle[scene])):
				found.setdefault(scene, {}).setdefault("true", {}).setdefault(folder.name, []).append(picture)
	return found


def judge_scene(job):
	scene, given, drawn = job
	S = {name: np.array([load(p) for p in paths]) for name, paths in given.get("true", {}).items()}
	ours, count = sorted(Path(drawn, tag_of(scene)).glob("*.webp")), sum(map(len, S.values()))
	out = {"scene": scene, "roblox": {"pictures": count, "sessions": len(S)}}
	if count < FEWEST or len(S) < SESSIONS or len(ours) < FEWEST or "behind" not in given:
		return {**out, "status": "unchecked", "reason": f"too few pictures of what is random in it yet: {count} of Roblox's from {len(S)} sessions and {len(ours)} of r-object's, "
			f"{FEWEST} and {SESSIONS} sessions are needed, and one without the effect"}
	# (Roblox's own: each session held to the others, and the last two fifths to the first three, whose pictures are then made wrong)
	names, first = list(S), max(1, round(len(S) * .6))
	own = {n: Roblox([S[m] for m in names if m != n], scene).judge(S[n]) for n in names}
	some, held, behind = Roblox([S[n] for n in names[:first]], scene), np.concatenate([S[n] for n in names[first:]]), load(given["behind"]).astype(np.float32)
	own["held"] = some.judge(held)
	wrong = {what: some.judge(made_wrong(held, behind, times)) for what, times in {**FINE, **COARSE}.items()}
	sees, why = tells(own, wrong)
	out.update({side: {n: [*r["figures"], r["still"]["crowded"] + r["still"]["far"]] for n, r in rows.items()} for side, rows in (("own", own), ("wrong", wrong))})
	if not sees:
		return {**out, "status": "varies", "reason": why}
	drawn = np.array([load(p) for p in ours])
	mine = Roblox(list(S.values()), scene).judge(drawn)
	if mine["passes"]:
		mine = Roblox(list(S.values()), scene, drawn).judge(drawn)
	return {**out, "status": "matches" if mine["passes"] else "differs", "sees": sees, "rObject": mine}


def renamed(c, i):
	"""The case with a number added to every effect's Name, which seeds r-object's particles: another independent picture of the same scene.
	(Clothes have no Name that tells anything: r-object draws a dressed body alike each time, and its pictures show that.)"""
	import board
	d, n = json.loads(json.dumps(c)), 0
	d["draw_key"] = f"{c['key']}-draw-{i}"

	def walk(specs):
		nonlocal n
		for spec in specs or []:
			if spec.get("class") in EFFECTS:
				props = spec.get("props") or []
				old = next((p[1] for p in props if p[0] == "Name"), spec["class"])
				spec["props"] = [p for p in props if p[0] != "Name"] + [["Name", f"{old}{i}"]]
				n += 1
			walk(spec.get("children"))
	walk((d.get("context") or {}).get("world"))
	if not n and not board.dressed(c):
		raise SystemExit(f"chance: {c['group']}/{c['name']} has no effect in its world to give a name")
	return d


def cmd_draw(a):
	import board
	from PIL import Image
	cases = {f"{c['group']}/{c['name']}": c for c in board.all_cases()}
	out, t = Path(a.out), time.time()
	jobs = [(tag_of(s), i, renamed(cases[s], i)) for s in a.scenes for i in range(a.count) if not (out / tag_of(s) / f"{i}.webp").exists()]

	def one(job):
		tag, i, c = job
		_, error = board.render_case(c, a.r_object, out / "work")
		if error:
			return f"{tag} {i}: {error}"
		(out / tag).mkdir(parents=True, exist_ok=True)
		Image.open(out / "work" / c["group"] / f"{c['draw_key']}.png").convert("RGB").save(out / tag / f"{i}.webp", lossless=True)

	bad = 0
	with futures.ThreadPoolExecutor(a.parallel) as pool:
		for error in pool.map(one, jobs):
			if error:
				bad += 1
				print(error, flush=True)
	print(f"chance: {len(jobs) - bad} pictures drawn, {bad} failed, {time.time() - t:.0f} s")
	raise SystemExit(bool(bad))


def cmd_judge(a):
	import board
	cases = {f"{c['group']}/{c['name']}": c for c in board.all_cases()}
	given = pictures_of(a.sessions, {k: c["settle"] for k, c in cases.items()}, set(a.scenes.split(",")) if a.scenes else None,
		{k for k, c in cases.items() if board.dressed(c)})
	with futures.ProcessPoolExecutor(a.parallel) as pool:
		rows = list(pool.map(judge_scene, [(s, x, a.drawn) for s, x in sorted(given.items())]))
	Path(a.out).write_text(json.dumps({cases[r["scene"]]["key"]: r for r in rows}, indent=1) + "\n", encoding="utf-8")
	for r in rows:
		o = r.get("rObject")
		print(f"{r['scene']:44s} {r['status']:9s}", f"{o['figures']} still {o['still']['crowded']} {o['still']['far']} | " + " ".join(f"{x['number']} {x['z']:+}" for x in o["off"]) if o else r["reason"])


def main():
	p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
	sub = p.add_subparsers(dest="cmd", required=True)
	s = sub.add_parser("draw")
	s.add_argument("scenes", nargs="+")
	s.add_argument("--r-object", required=True)
	s.add_argument("--out", required=True)
	s.add_argument("--count", type=int, default=24)
	s.add_argument("--parallel", type=int, default=2)
	s = sub.add_parser("judge")
	s.add_argument("sessions", nargs="+")
	s.add_argument("--drawn", required=True)
	s.add_argument("--out", required=True)
	s.add_argument("--scenes", help="group/name,group/name: only these")
	s.add_argument("--parallel", type=int, default=2)
	a = p.parse_args()
	{"draw": cmd_draw, "judge": cmd_judge}[a.cmd](a)


if __name__ == "__main__":
	sys.path.insert(0, str(Path(__file__).resolve().parent))
	main()
