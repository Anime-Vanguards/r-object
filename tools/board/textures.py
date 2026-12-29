"""The rule for scenes whose texture the client places anew every time a part is made (README.md "Textures that move").

No two pictures of such a scene agree pixel by pixel, so their textured parts are not compared with a picture. They are compared with the images
Roblox's Materials page lists for the material, and with how much the client's own pictures of the scene differ from each other:

  a side of a part is laid out flat, in studs, and the listed images are slid over it at their documented size and direction;
  one placement has to explain every side of the part, window by window, and at least as much of the pattern as it does in the client's pictures;
  how strongly the colour, the relief and the roughness show, the contrast at three sizes of detail, and the mean colour of the part and of every
  32 px tile have to lie as close to the client's mean as the client's own pictures do.

Numbers only: board.py decides what is done with them. Needs numpy and Pillow.

  python tools/board/textures.py <spreads.json> --cases <cases.json> --pictures <pattern> [--pictures <pattern> ...] --images <images.json> [--procs 4]

measures the client's own pictures of the scenes in cases.json, a JSON list of cases, and writes what `board.py score --texture-spreads` reads.
A pattern is a path with {key} for the scene's key and * in the file's name; every picture shows the scene built anew. images.json is {asset id: file}; it and the pictures stay out of the repository."""
import argparse
import json
import re
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image

W, H = 640, 360
LUMA = np.array((.299, .587, .114), np.float32)

# Per side of a part, in NormalId order (Right, Top, Back, Left, Bottom, Front): where it faces, and where a material's texture runs to the
# right and down on it, seen from outside. It counts from the side's top left corner.
FACES = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0], [0, 0, -1]], float)
RIGHT = np.array([[0, 0, -1], [-1, 0, 0], [1, 0, 0], [0, 0, 1], [-1, 0, 0], [-1, 0, 0]], float)
DOWN = np.array([[0, -1, 0], [0, 0, -1], [0, -1, 0], [0, -1, 0], [0, 0, 1], [0, -1, 0]], float)
# A Ball is a cube whose sides are 6 x 6 squares, a Cylinder a box whose round sides are 6 strips, with their corners pushed out onto the round
# shape: the texture is stretched evenly over each flat piece.
FACETS = 6

# Studs a tile. 8 in a place with the 2022 materials; these without them.
STUDS_2022 = 8
STUDS_OLD = {"Wood": 5, "WoodPlanks": 8, "Marble": 10, "Slate": 10, "Concrete": 20 / 3, "Granite": 10, "Brick": 8, "Pebble": 10, "Cobblestone": 400 / 27,
	"CorrodedMetal": 10, "DiamondPlate": 5, "Foil": 10, "Metal": 5, "Grass": 400 / 39, "Sand": 10, "Fabric": 20 / 3, "Ice": 10}
# How a material shows its texture on top of the part's one placement:
#   plain    one copy of it;
#   blended  two copies next to each other in a row of eight, copy i sin(3 i), sin(7 i) tiles on, the pair changing over the side;
#   pair     always copies 4 and 5 of that row, with no placement of its own;
#   cells    an atlas of 4 x 4 cells, each quarter tile of the side showing one of them.
BLENDED = {"Wood", "Basalt", "Slate", "Concrete", "Limestone", "Rock", "Sandstone", "CorrodedMetal", "Grass", "LeafyGrass", "Sand", "Snow", "Mud",
	"Ground", "Asphalt", "Ice", "Glacier"}
PAIR = {"Leather", "Plaster"}
CELLS_OLD = {"WoodPlanks", "Marble", "Brick", "Cobblestone", "Grass"}
# ... and the materials that always sit at the side's corner (as PAIR does; of the atlases, the cells' edges do)
STILL = {"WoodPlanks", "Brick", "CeramicTiles", "ClayRoofTiles", "RoofShingles", "Rubber", "Cardboard", "Carpet"}
ROW = np.stack([np.sin(3. * np.arange(9)), np.sin(7. * np.arange(9))], -1)

SOFT = 10.      # samples, the width of the brightness that is divided out of a side before its pattern is looked at
WIN = 24        # samples, a window's side
LEAST = .4      # the share of a window that has to show
CHUNK = 48      # samples: a round side is searched in pieces of this size, as its relief is lit differently over it
BLUR = .45      # px, the width of a pixel's own footprint
MIN_SIDE = 28   # samples a side has to show in both directions, and its square in all
TILE = 32       # px, the tiles brightness is judged in
BANDS = (.8, 2., 6.)     # px, between which widths the three sizes of detail lie


# The Materials page's two tables of ids, as the crate's own tests quote them (colour, relief, metalness, roughness).
LISTED = Path(__file__).resolve().parents[2] / "crates/r-object/src/render/docs_material_tests.rs"
SEE_THROUGH = {"Glass"}      # (what lies behind shows through its pattern)


def listed_images():
	"""{"2022" | "old": {material: [ids]}}. A place without the 2022 materials shows theirs where it has none of its own."""
	text, out = LISTED.read_text(encoding="utf-8"), {}
	for gen, name, count in (("2022", "MAPS_2022", 39), ("old", "MAPS_PRE_2022", 18)):
		table = re.search(rf"^const {name}: .*?^\];", text, re.S | re.M).group()
		rows = {m: [i for i in re.findall(r'"(\d*)"', ids) if i] for m, ids in re.findall(r'\("(\w+)", \[(.*?)\]\)', table)}
		assert len(rows) == count and all(len(ids) >= 3 for ids in rows.values()), f"{LISTED.name}: {name} reads as {len(rows)} materials"
		out[gen] = {m: ids for m, ids in rows.items() if m not in SEE_THROUGH}
	return {"2022": out["2022"], "old": {**out["2022"], **out["old"]}}


def generation(c):
	return "old" if "legacy" in c["group"] else "2022"


def how(gen, mat):
	if mat in PAIR:
		return "pair"
	if gen == "old" and mat in STUDS_OLD:
		return "cells" if mat in CELLS_OLD else "plain"
	return "blended" if mat in BLENDED else "plain"


def studs(gen, mat):
	return STUDS_OLD.get(mat, STUDS_2022) if gen == "old" else STUDS_2022


# Pictures

@lru_cache(maxsize=64)
def _blur_matrix(n, width):
	d = np.arange(n)[:, None] - np.arange(n)[None]
	return np.exp(-.5 * (d / width) ** 2).astype(np.float32)


def blur(a, width, inside):
	"""`a` blurred over the samples `inside` alone."""
	y, x = _blur_matrix(a.shape[0], width), _blur_matrix(a.shape[1], width)
	m = inside.astype(np.float32)
	return (y @ (a * m) @ x) / (y @ m @ x + 1e-6)


def shrink(m, by=1):
	"""The samples whose neighbours up to `by` away are all in `m` too."""
	p = np.pad(m, by)
	out = np.ones_like(m)
	for y in range(2 * by + 1):
		for x in range(2 * by + 1):
			out &= p[y:y + m.shape[0], x:x + m.shape[1]]
	return out


def _cubic(t):
	"""The four weights of a cubic (Catmull-Rom) read a fraction t past a sample."""
	return np.stack([((-.5 * t + 1) * t - .5) * t, (1.5 * t - 2.5) * t * t + 1, ((-1.5 * t + 2) * t + .5) * t, (.5 * t - .5) * t * t], -1).astype(np.float32)


def sample(a, x, y):
	"""`a` (h, w, channels) read at the points x, y."""
	h, w = a.shape[:2]
	fx, fy = np.floor(x).astype(int), np.floor(y).astype(int)
	wx, wy = _cubic(x - fx), _cubic(y - fy)
	out = 0
	for j in range(4):
		row = np.clip(fy + j - 1, 0, h - 1)
		line = sum(a[row, np.clip(fx + i - 1, 0, w - 1)] * wx[..., i, None] for i in range(4))
		out = out + line * wy[..., j, None]
	return out


# The scene

def _turn(rx, ry, rz):
	"""What scenes/_board.luau turns a part by: CFrame.Angles, about X, then its own Y, then its own Z."""
	x, y, z = np.radians([rx, ry, rz])
	cx, sx, cy, sy, cz, sz = np.cos(x), np.sin(x), np.cos(y), np.sin(y), np.cos(z), np.sin(z)
	return (np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]]) @ np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
		@ np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]]))


def parts(c):
	out = []
	for s in c["context"]["world"]:
		if s["class"] != "Part":
			continue
		p = dict(q for q in s["props"] if len(q) == 2)
		at = list((p.get("CFrame") or {"$cf": [0, 0, 0]})["$cf"])
		at += [0] * (6 - len(at))
		out.append(dict(mat=p["Material"]["$e"].split(".")[-1] if "Material" in p else "Plastic",
			shape=(p.get("Shape") or {"$e": "PartType.Block"})["$e"].split(".")[-1], size=np.array(p["Size"]["$v3"], float),
			pos=np.array(at[:3], float), turn=_turn(*at[3:6]), hidden=p.get("Transparency", 0) >= 1))
	return out


class View:
	def __init__(s, cam):
		s.eye = np.array(cam["eye"], float)
		a = np.array(cam["target"], float) - s.eye
		s.ahead = a / np.linalg.norm(a)
		r = np.cross(s.ahead, [0, 1, 0])
		s.right = r / np.linalg.norm(r)
		s.up = np.cross(s.right, s.ahead)
		s.f = H / 2 / np.tan(np.radians(cam["fov"]) / 2)

	def project(s, p):
		d = p - s.eye
		z = d @ s.ahead
		z = np.where(np.abs(z) < 1e-9, 1e-9, z)
		return np.stack([W / 2 - .5 + s.f * (d @ s.right) / z, H / 2 - .5 - s.f * (d @ s.up) / z], -1), z

	def rays(s):
		ys, xs = np.mgrid[0:H, 0:W]
		return s.ahead + ((xs - W / 2 + .5) / s.f)[..., None] * s.right - ((ys - H / 2 + .5) / s.f)[..., None] * s.up


def hit(p, o, d):
	"""How far along the rays o + t d they enter part p (inf: never)."""
	lo, ld, h = (o - p["pos"]) @ p["turn"], d @ p["turn"], p["size"] / 2
	with np.errstate(divide="ignore", invalid="ignore"):
		if p["shape"] == "Ball":
			r = min(p["size"]) / 2
			a, b = (ld ** 2).sum(-1), (ld * lo).sum(-1)
			q = b * b - a * ((lo ** 2).sum() - r * r)
			return np.where(q > 0, (-b - np.sqrt(np.maximum(q, 0))) / a, np.inf)
		if p["shape"] == "Cylinder":
			r = min(p["size"][1:]) / 2
			a, b = (ld[..., 1:] ** 2).sum(-1), (ld[..., 1:] * lo[1:]).sum(-1)
			q = b * b - a * ((lo[1:] ** 2).sum() - r * r)
			s = np.sqrt(np.maximum(q, 0))
			u0, u1 = (-h[0] - lo[0]) / ld[..., 0], (h[0] - lo[0]) / ld[..., 0]
			n, x = np.maximum((-b - s) / a, np.minimum(u0, u1)), np.minimum((-b + s) / a, np.maximum(u0, u1))
			return np.where((q > 0) & (n < x) & (x > 0), n, np.inf)
		a, b = (-h - lo) / ld, (h - lo) / ld
		n, x = np.minimum(a, b).max(-1), np.maximum(a, b).min(-1)
		return np.where((n < x) & (x > 0), n, np.inf)


def _surface(p, f, U, V):
	"""The points of side f of part p at U studs right and V studs down of its middle, in the part's own space."""
	n, uu, vv = FACES[f], RIGHT[f], DOWN[f]
	su, sv = abs(p["size"] @ uu), abs(p["size"] @ vv)
	out = lambda c, r: c / np.linalg.norm(c, axis=-1, keepdims=True) * r
	if p["shape"] == "Ball":
		R = min(p["size"]) / 2
		a, b = (np.clip(U / su, -.5, .5) + .5) * FACETS, (np.clip(V / sv, -.5, .5) + .5) * FACETS
		i, j = np.minimum(np.floor(a), FACETS - 1), np.minimum(np.floor(b), FACETS - 1)
		a, b = (a - i)[..., None], (b - j)[..., None]
		at = lambda x, y: out(n + (x / FACETS * 2 - 1)[..., None] * uu + (y / FACETS * 2 - 1)[..., None] * vv, R)
		o, e = at(i, j), at(i + 1, j + 1)      # (each square is cut from its top left to its bottom right)
		l, r = at(i, j + 1), at(i + 1, j)
		return np.where(b >= a, o + (l - o) * b + (e - l) * a, o + (r - o) * a + (e - r) * b)
	if p["shape"] == "Cylinder" and f not in (0, 3):
		R = min(p["size"][1:]) / 2
		around, along = ((uu, vv) if abs(uu[0]) < .5 else (vv, uu))
		t, half, far = (U, su / 2, V) if abs(uu[0]) < .5 else (V, sv / 2, U)
		m = (np.clip(t / half, -1, 1) + 1) / 2 * FACETS
		i = np.minimum(np.floor(m), FACETS - 1)
		at = lambda x: out(n + (x / FACETS * 2 - 1)[..., None] * around, R)
		return at(i) * (1 - m + i)[..., None] + at(i + 1) * (m - i)[..., None] + far[..., None] * along
	return n * p["size"] / 2 + U[..., None] * uu + V[..., None] * vv


def sides(c, listed, gen=None, most=None):
	"""The sides of the scene's textured parts that show enough, laid out flat: part, face, material, scale (samples per stud, about one for each
	pixel), at (where each sample lies in the picture), ok (whether it shows), px (d picture / d stud), corner (studs from the side's corner to the first sample's edge).
	`gen`: which materials the place shows, if not what its group says. `most`: no more samples a side than this, for floors that run on for hundreds of
	studs: what shows of a flat side is then read from the picture's own pixels first, and a side that needs more is left out."""
	v, ps, gen, out = View(c["camera"]), parts(c), gen or generation(c), []
	if most and ps:
		rays = v.rays()
		far = np.stack([np.where(p["hidden"], np.inf, hit(p, v.eye, rays)) for p in ps])
		front = np.where(np.isfinite(far.min(0)), far.argmin(0), -1)
	for i, p in enumerate(ps):
		if p["hidden"] or p["mat"] not in listed:
			continue
		tile = studs(gen, p["mat"])
		for f in range(6):
			n, uu, vv = FACES[f], RIGHT[f], DOWN[f]
			su, sv = abs(p["size"] @ uu), abs(p["size"] @ vv)
			ball = p["shape"] == "Ball"
			round_ = ball or p["shape"] == "Cylinder" and f not in (0, 3)
			if not round_ and (v.eye - (p["pos"] + p["turn"] @ (n * p["size"] / 2))) @ (p["turn"] @ n) <= 0:
				continue
			big = max(su, sv) > 20 and not round_      # (a floor is taken in bands of depth: its far part is drawn coarser)

			def grid(S, span):
				A, B = np.meshgrid(np.arange(span[0] + .5 / S[0], span[2], 1 / S[0]), np.arange(span[1] + .5 / S[1], span[3], 1 / S[1]))
				P = _surface(p, f, A, B) @ p["turn"].T + p["pos"]
				return A, B, (np.abs(A) <= su / 2) & (np.abs(B) <= sv / 2), P, *v.project(P)

			def shows(P, at, z):
				d, t = P - v.eye, np.full(z.shape, np.inf)
				for j, q in enumerate(ps):
					if j != i and not q["hidden"]:
						t = np.minimum(t, hit(q, v.eye, d))
				seen = ((z > .1) & (at[..., 0] > 2) & (at[..., 0] < W - 3) & (at[..., 1] > 2) & (at[..., 1] < H - 3)
					& (t > 1 - 1e-6) & (hit(p, v.eye, d) > 1 - (.05 if round_ else .02)))
				if round_:       # (not where a round part turns away, whose outline is flat pieces)
					m = (P - p["pos"]) @ p["turn"] * (np.ones(3) if ball else np.array([0, 1, 1]))
					w = -d @ p["turn"]
					seen &= (m * w).sum(-1) > .3 * np.linalg.norm(m, axis=-1) * np.linalg.norm(w, axis=-1)
				return seen

			def slopes(at, S):      # d(picture x), d(picture y) for a stud to the right, then for one down
				return np.stack([np.gradient(at[..., k], axis=a) * S[1 - a] for a in (1, 0) for k in (0, 1)], -1)

			whole = (-su / 2, -sv / 2, su / 2, sv / 2)
			bands = [(0., 1e9, whole)]
			if most and not round_:
				m = front == i
				z = far[i][m]
				P = (v.eye + z[:, None] * rays[m] - p["pos"]) @ p["turn"]
				m = P @ n > p["size"] @ np.abs(n) / 2 * (1 - 1e-6) - 1e-6
				z, A, B = z[m], P[m] @ uu, P[m] @ vv
				if len(z) < 16:
					continue
				bands = [(lo, hi, (A[m].min(), B[m].min(), A[m].max(), B[m].max())) for k in range(12 if big else 1)
					for lo, hi in [(z.min() * 1.5 ** k, z.min() * 1.5 ** (k + 1)) if big else (0., 1e9)] for m in [(z >= lo) & (z < hi)] if m.sum() >= 16]
			elif big:
				reach = np.hypot(su, sv) / 2
				A, B, on, P, at, z = grid((3, 3), (-reach, -reach, reach, reach))
				seen = on & (z > .1) & (at[..., 0] > 0) & (at[..., 0] < W) & (at[..., 1] > 0) & (at[..., 1] < H)
				if seen.sum() < 16:
					continue
				bands = []
				for k in range(12):
					lo, hi = z[seen].min() * 1.5 ** k, z[seen].min() * 1.5 ** (k + 1)
					m = seen & (z >= lo) & (z < hi)
					if m.sum() >= 16:
						bands.append((lo, hi, (A[m].min(), B[m].min(), A[m].max(), B[m].max())))
			for lo, hi, span in bands:
				area = (span[2] - span[0]) * (span[3] - span[1])
				first = 12 if not most else min(12, (most / 4 / max(area, 1e-9)) ** .5)      # (samples a stud, to see where it shows)
				_, _, on, P, at, z = grid((first, first), span)
				ok = on & shows(P, at, z) & (z >= lo) & (z < hi)
				if ok.sum() < 16 or min(ok.shape) < 3:
					continue
				J = slopes(at, (first, first))
				S = [min(max(float(np.median(np.hypot(J[..., 2 * k], J[..., 2 * k + 1])[ok])), 2), 220) for k in (0, 1)]
				S = [max(round(x * tile), 8) / tile for x in S]      # (a whole number of samples a tile, so that a tile can be slid round)
				if most and area * S[0] * S[1] > most:
					continue
				A, B, on, P, at, z = grid(S, span)
				ok = on & shows(P, at, z) & (z >= lo) & (z < hi)
				if min(ok.shape) < 3:
					continue
				J = slopes(at, (1, 1))
				D = np.linalg.svd(J.reshape(J.shape[:2] + (2, 2)), compute_uv=False)
				ok = shrink(ok & (D[..., 1] > .12) & (D[..., 0] < 2.5))      # (neither far finer than the picture nor far coarser)
				ys, xs = np.nonzero(ok)
				if len(xs) < MIN_SIDE ** 2 or np.ptp(xs) < MIN_SIDE or np.ptp(ys) < MIN_SIDE:
					continue
				s = np.s_[ys.min():ys.max() + 1, xs.min():xs.max() + 1]
				out.append(dict(part=i, face=f, mat=p["mat"], size=tuple(float(x) for x in p["size"]), round=round_, scale=S, band=round(float(lo)), studs=tile, start=START_OLD.get(p["mat"], 1) if gen == "old" else 1, at=at[s].astype(np.float32), ok=ok[s],
					px=[float(np.median((J * np.repeat([S[0], S[1]], 2))[..., k][ok])) for k in range(4)],
					corner=(float(A[ys.min(), xs.min()] + su / 2 - .5 / S[0]), float(B[ys.min(), xs.min()] + sv / 2 - .5 / S[1]))))
	return out


# The listed images as a side shows them

@lru_cache(maxsize=64)
def _resize_matrix(n, h):
	"""How n samples are made of h, running on at the edges: by the area each covers when there are fewer, else a cubic read."""
	out = np.zeros((n, h), np.float32)
	if n <= h:
		edge = np.arange(n + 1) * h / n
		for i in range(n):
			k = np.arange(int(edge[i]), min(int(np.ceil(edge[i + 1] - 1e-9)), h))
			out[i, k] = (np.minimum(k + 1, edge[i + 1]) - np.maximum(k, edge[i])) * n / h
		return out
	at = (np.arange(n) + .5) * h / n - .5
	k = np.floor(at).astype(int)
	for j, w in enumerate(_cubic(at - k).T):
		np.add.at(out, (np.arange(n), (k + j - 1) % h), w)
	return out


def _to(a, n, m):
	"""An image at n x m samples."""
	return _resize_matrix(n, a.shape[0]) @ a @ _resize_matrix(m, a.shape[1]).T


class Images:
	"""The images the Materials page lists: a folder of <id>.png (or an index {id: file}) and the ids of every material's maps."""

	def __init__(s, table, files):
		s.table, s.files, s.read = table, files, lru_cache(maxsize=8)(s._read)
		s.basis = lru_cache(maxsize=64)(s._basis)
		s.tiled = lru_cache(maxsize=64)(s._tiled)

	def listed(s, gen):
		return s.table[gen]

	def _read(s, gen, mat):
		out = []
		for k, i in enumerate(s.table[gen][mat]):
			a = np.asarray(Image.open(s.files[i]).convert("RGB")).astype(np.float32) / 255
			out += [a @ LUMA] if k != 1 else [a[..., 0] * 2 - 1, a[..., 1] * 2 - 1]      # (the second is the relief: its two slopes)
		return out

	def _basis(s, gen, mat, tile, S, px):
		n, m = int(round(tile * S[1])), int(round(tile * S[0]))
		ky, kx = np.meshgrid(2 * np.pi * np.fft.fftfreq(n), 2 * np.pi * np.fft.rfftfreq(m), indexing="ij")
		M = np.array([[px[0], px[2]], [px[1], px[3]]], float)               # picture = M . studs
		C = BLUR ** 2 * np.linalg.inv(M.T @ M + 1e-9 * np.eye(2)) * np.array([[S[0] ** 2, S[0] * S[1]], [S[0] * S[1], S[1] ** 2]])
		foot = np.exp(-.5 * (C[0, 0] * kx ** 2 + 2 * C[0, 1] * kx * ky + C[1, 1] * ky ** 2))      # (a pixel's footprint on the side)
		soft = 1 - np.exp(-.5 * SOFT ** 2 * (kx ** 2 + ky ** 2))
		B = []
		for k, a in enumerate(s.read(gen, mat)):
			if a.std() < 1e-4:
				continue
			t = _to(a, n, m)
			if k == 0:
				t = t / max(float(t.mean()), 1e-3)
			B.append(np.fft.irfft2(np.fft.rfft2(t) * foot * soft, (n, m)).astype(np.float32))
		B = np.stack(B)
		G = np.tensordot(B, B, ((1, 2), (1, 2))).astype(float) / B[0].size
		G += np.diag(np.diag(G)) * 1e-3
		white = np.linalg.inv(np.linalg.cholesky(G))
		FW = np.tensordot(white.astype(np.float32), np.fft.rfft2(B), 1)      # (the maps made independent of each other, for the search)
		return B, G, FW

	def _tiled(s, key, h, w):
		"""The maps of basis(*key), last axis the map, repeated so far that a side of h x w samples can be cut out at any slide."""
		return np.ascontiguousarray(np.pad(s.basis(*key)[0], ((0, 0), (1, h + 3), (1, w + 3)), mode="wrap").transpose(1, 2, 0))


class Side:
	"""One side in one picture."""

	def __init__(s, gen, f, rgb, images):
		s.f, s.how = f, how(gen, f["mat"])
		s.still = s.how == "pair" or f["mat"] in STILL
		a, ok = sample(rgb, f["at"][..., 0], f["at"][..., 1]), f["ok"]
		mean = np.stack([blur(a[..., k], SOFT, ok) for k in range(3)], -1)
		s.g = ((a - mean) / np.maximum(mean, 4.) @ LUMA * ok).astype(np.float32)      # the pattern, relative to the brightness around it
		s.ys, s.xs = np.nonzero(shrink(ok))
		s.v = s.g[s.ys, s.xs]
		key = gen, f["mat"], f["studs"], tuple(f["scale"]), tuple(round(x, 3) for x in f["px"])
		s.B, s.G, s.FW = images.basis(*key)
		s.tiled, s.at, s.order = images.tiled(key, *ok.shape), s.ys * ok.shape[1] + s.xs, None
		s.n, s.m = s.B.shape[1:]
		s.map = None

	def explained(s):
		"""For every slide, in samples, the share of the pattern the images explain there."""
		if s.map is None:
			lab = (s.ys // CHUNK) * 1000 + s.xs // CHUNK if s.f["round"] else np.zeros(len(s.ys), int)
			out = np.zeros((s.n, s.m), np.float32)
			for l in np.unique(lab):
				m = lab == l
				if s.f["round"] and m.sum() < 400:
					continue
				G = np.bincount(s.ys[m] % s.n * s.m + s.xs[m] % s.m, s.v[m], s.n * s.m).reshape(s.n, s.m).astype(np.float32)
				FG = np.fft.rfft2(G)
				out += sum(np.fft.irfft2(FG * np.conj(w), (s.n, s.m)) ** 2 for w in s.FW) / m.sum()
			s.map = out / max(float((s.v ** 2).sum()), 1e-12)
			s.noise = float(np.median(s.map)) * 3
		return s.map

	# a placement (right, down; in tiles, from the side's corner) <-> a slide in samples
	def slide(s, o):
		return (-(o[1] + s.f["corner"][1] / s.f["studs"]) * s.n) % s.n, (-(o[0] + s.f["corner"][0] / s.f["studs"]) * s.m) % s.m

	def windows(s, o):
		h, w = s.g.shape
		if s.how != "cells":
			return s.ys // WIN * (w // WIN + 1) + s.xs // WIN
		out = []       # (the atlas cells, where this placement puts them, large ones in even pieces)
		for k, (q, n) in enumerate(((s.ys, s.n), (s.xs, s.m))):
			u = (((q + .5) / s.f["scale"][1 - k] + s.f["corner"][1 - k]) / s.f["studs"] + o[1 - k]) * 4
			a = np.floor(u).astype(int)
			cut = max(1, round(n / 4 / WIN / 1.5))
			out.append((a - a.min()) * cut + np.minimum((u % 1 * cut).astype(int), cut - 1))
		return out[0] * (out[1].max() + 1) + out[1]

	def copy(s, o, at):
		"""The maps slid to placement o, at the samples `at` (flat indices into the side)."""
		y, x = s.slide(o)
		h, w = s.g.shape
		iy, ix = int(np.ceil(y)), int(np.ceil(x))
		top, left = -iy % s.n, -ix % s.m
		t, down, right = s.tiled[top:top + h + 3, left:left + w + 3], _cubic(np.float64(iy - y)), _cubic(np.float64(ix - x))
		out = np.empty((h, w, t.shape[2]), np.float32)
		for r in range(0, h, 32):       # (a few rows at a time, which stay in the processor's cache)
			e, b = min(h, r + 32), out[r:r + 32]
			a = t[r:e] * down[0]
			for j in (1, 2, 3):
				a += t[r + j:e + j] * down[j]
			np.multiply(a[:, :w], right[0], out=b)
			for j in (1, 2, 3):
				b += a[:, j:j + w] * right[j]
		return out.reshape(h * w, -1).take(at, 0).T

	def windowed(s, o):
		"""The samples in the order of their windows at placement o: flat indices, the order, the windows' names."""
		if s.how == "cells" or s.order is None:
			lab = s.windows(o)
			order = np.argsort(lab, kind="stable")
			s.order = s.at[order], order, lab[order]
		return s.order

	def fit(s, o):
		"""Each window at placement o with its best copies and mix: samples, the pattern's power, what is left over, the mix."""
		at, order, lab = s.windowed(o)
		if s.how == "blended":
			pairs = [(i, i + 1) for i in range(8)]
			A = [s.copy(o + ROW[i], at) for i in range(9)]
		elif s.how == "pair":
			pairs, A = [(0, 1)], [s.copy(o + ROW[i], at) for i in (4, 5)]
		elif s.how == "cells":
			pairs, A = [(i,) for i in range(16)], [s.copy(o + np.array([i % 4, i // 4]) / 4, at) for i in range(16)]
		else:
			pairs, A = [(0,)], [s.copy(o, at)]
		start = np.concatenate([[0], np.nonzero(np.diff(lab))[0] + 1, [len(lab)]])
		n = np.diff(start).astype(float)
		keep = np.nonzero(n >= LEAST * (np.median(n) if s.how == "cells" else WIN * WIN))[0]
		if not len(keep):
			keep = np.array([n.argmax()])
		nb = len(s.B)
		X = np.concatenate(A + [np.stack([s.v, np.ones(len(lab)), s.ys / WIN, s.xs / WIN]).astype(np.float32)[:, order]])
		G = np.empty((len(keep), len(X), len(X)))
		for i, k in enumerate(keep):
			x = X[:, start[k]:start[k + 1]].copy()
			x[-2:] -= x[-2:].mean(1, keepdims=True)
			G[i] = x @ x.T
		# (each window's own slope of light is taken out of everything first: brightness is judged apart)
		Z = G[:, :-3, -3:]
		G = G[:, :-3, :-3] - Z @ np.linalg.solve(G[:, -3:, -3:] + np.eye(3) * 1e-3, Z.transpose(0, 2, 1))
		power = np.maximum(G[:, -1, -1], 1e-9)
		best, mix = np.full(len(keep), np.inf), np.zeros((len(keep), nb))
		for idx in pairs:
			cols = np.concatenate([np.arange(i * nb, i * nb + nb) for i in idx])
			S, r = G[:, cols[:, None], cols[None]], G[:, cols, -1]
			# (a map that hardly shows in a window gets no say there)
			q = np.linalg.solve(S + np.diag(np.tile(np.diag(s.G) * .03, len(idx)))[None] * n[keep][:, None, None], r[..., None])[..., 0]
			left = power - 2 * (q * r).sum(-1) + np.einsum("ni,nij,nj->n", q, S, q)
			m = left < best
			best[m], mix[m] = left[m], q[m].reshape(-1, len(idx), nb).sum(1)
		return n[keep], power, np.maximum(best, 0), mix


# Where the client puts a texture that it places anew for every part: along each axis, the mean of the part's three sides, in studs, times one of these
# 64 numbers, wrapped to a tile, in tiles from the side's corner. Every part made draws two of them, each number as often as any other. Read from the
# client's own pictures: README.md "Textures that move".
TABLE = np.array((
	-1.49435, -1.35436, -1.34038, -1.29156, -1.17495, -0.98345, -0.89597, -0.87717, -0.85947, -0.82371, -0.80857, -0.76411, -0.67294, -0.65724, -0.57255, -0.53538,
	-0.52682, -0.48188, -0.45811, -0.40430, -0.39742, -0.38611, -0.37487, -0.37148, -0.32473, -0.22822, -0.21605, -0.13508, -0.04540, 0.07948, 0.11137, 0.15308,
	0.20764, 0.37765, 0.38798, 0.44686, 0.54081, 0.57657, 0.59947, 0.61747, 0.62136, 0.70373, 0.72201, 0.87748, 0.88493, 0.89272, 0.91522, 0.97633,
	0.97998, 0.98196, 1.00101, 1.04139, 1.04413, 1.06416, 1.06475, 1.20508, 1.24779, 1.24875, 1.34353, 1.38338, 1.40924, 1.44639, 1.46284, 1.49125))
# (its start is counted in tiles of 20/3 studs, not in its own)
START_OLD = {"Grass": .65}
NEAR = .0015      # tiles: how far from the table a placement may settle


def settle(ss, o, row):
	"""Placement o moved to the nearest top of what the sides explain together, along each axis, by NEAR at most."""
	o = np.array(o, float)
	for axis, n in ((1, "n"), (0, "m")):
		a = b = 0
		for s in ss:
			r, size = s.explained(), getattr(s, n)
			for q in row:
				y, x = s.slide(o + q)
				at = [int(round(y)), int(round(x))]
				v = []
				for d in (-1, 0, 1):
					i = list(at)
					i[1 - axis] += d
					v.append(float(r[i[0] % s.n, i[1] % s.m]))
				w = max(v[1] - s.noise, 0) * float((s.v ** 2).sum())
				bend, lean = (v[0] + v[2]) / 2 - v[1], (v[2] - v[0]) / 2
				if w and bend < 0:       # (a parabola through the three, about the placement; a slide runs against it)
					past = at[1 - axis] - (y, x)[1 - axis]
					a += w * bend * size ** 2
					b -= w * (lean - 2 * bend * past) * size
		if a < 0:
			o[axis] += np.clip(-b / (2 * a), -NEAR, NEAR)
	return o % 1


def place(ss):
	"""The one placement that leaves the least over on all of a part's sides, among those the client uses."""
	if ss[0].still:
		return np.zeros(2)
	row = ROW if ss[0].how == "blended" else np.array([[i % 4, i // 4] for i in range(16)]) / 4 if ss[0].how == "cells" else np.zeros((1, 2))
	known = np.mean(ss[0].f["size"]) * TABLE * ss[0].f["start"] % 1
	score = 0
	for s in ss:
		r = s.explained()
		for a in (0, 1):
			r = np.max([np.roll(r, d, a) for d in (-1, 0, 1)], 0)
		r = np.maximum(r - s.noise, 0) * (s.v ** 2).sum()
		for q in row:
			y, x = s.slide((known[:, None] + q[None]).T)
			score = score + r[np.round(y).astype(int) % s.n][:, np.round(x).astype(int) % s.m]
	best = np.argsort(-score, axis=None)[:12]
	pick = [settle(ss, (known[k % len(known)], known[k // len(known)]), row) for k in best]
	return min(pick, key=lambda o: sum(s.fit(o)[2].sum() for s in ss))


class Scene:
	"""A scene's textured parts: `mask` the pixels they cover (their outline and a pixel around it included), numbers(picture) the figures."""

	def __init__(s, c, images):
		s.gen, s.images = generation(c), images
		s.sides = sides(c, images.listed(s.gen))
		v, ps = View(c["camera"]), parts(c)
		t = np.stack([np.where(p["hidden"], np.inf, hit(p, v.eye, v.rays())) for p in ps])
		who = np.where(np.isfinite(t.min(0)), t.argmin(0), -1)
		s.of = {i: shrink(who == i, 2) for i, p in enumerate(ps) if p["mat"] in images.listed(s.gen) and (who == i).any()}
		s.mask = np.zeros(who.shape, bool)
		for i in s.of:
			s.mask |= ~shrink(who != i, 1)

	def numbers(s, rgb):
		"""{name: figure}, and each part's placement. Names end in what they measure: share, left, mix0.., whole, fine, mid, coarse; or start with light or tone."""
		rgb = rgb.astype(np.float32)
		out, at = {}, {}
		for i in sorted({f["part"] for f in s.sides}):
			ss = [Side(s.gen, f, rgb, s.images) for f in s.sides if f["part"] == i]
			o = place(ss)
			at[i] = [round(float(x), 4) for x in o]
			for q in ss:
				k = f"{i}.{q.f['face']}" + (f".{q.f['band']}" if q.f["band"] else "")
				n, power, left, mix = q.fit(o)
				out[k + ".share"] = float(1 - left.sum() / max(power.sum(), 1e-9))
				out[k + ".left"] = float(np.log2(np.sqrt(left.sum() / n.sum()) + 2e-3))
				for j, x in enumerate(np.average(mix, axis=0, weights=n) @ np.linalg.cholesky(q.G)):
					out[f"{k}.mix{j}"] = float(x)
			if len(ss) > 1:      # (its sides together tell a faint texture's wrong placement where no single side does)
				out[f"{i}.whole"] = float(np.mean([x for k, x in out.items() if k.startswith(f"{i}.") and k.endswith(".share")]))
		g = rgb @ LUMA
		for i, m in s.of.items():
			if not m.any():
				continue
			b = [g] + [blur(g, w, m) for w in BANDS]
			for name, hi, lo in zip(("fine", "mid", "coarse"), b, b[1:]):
				z = np.clip(((hi - lo) / np.maximum(b[-1], 4))[m], -.5, .5)
				out[f"{i}.{name}"] = float(np.log2(np.sqrt((z ** 2).mean()) + 1e-3))
			for k, a in zip("rgb", rgb[m].mean(0)):
				out[f"light.{i}.{k}"] = float(a)
			for y in range(0, H, TILE):
				for x in range(0, W, TILE):
					w = np.s_[y:y + TILE, x:x + TILE]
					if m[w].sum() >= TILE * TILE // 8:
						for k, a in zip("rgb", rgb[w][m[w]].mean(0)):
							out[f"tone.{i}.{y // TILE}.{x // TILE}.{k}"] = float(a)
		return out, at


# What rounding a picture to whole levels alone can do to a figure: no spread is taken smaller.
LEAST_SPREAD = {"share": .004, "whole": .004, "left": .02, "mix": .001, "fine": .02, "mid": .02, "coarse": .02, "light": .25, "tone": .25}
# How many spreads a scene's worst figure of each kind may lie off the client's mean: what 99.5 % of the client's own pictures keep to when those of
# one session are judged by the other session's, over the scenes board.calibration_half puts in the first half, rounded up to a half (README.md).
LIMITS = {"share": 4.5, "whole": 3.5, "left": 4.5, "mix": 6.0, "fine": 4.5, "mid": 4.0, "coarse": 3.5, "light": 3.5, "tone": 8.5}
# Scenes (generation, name) whose texture shows so faintly that a wrong one stays within the limits: a match says nothing there, a miss does.
FAINT = {("2022", "Sand-ball-red"), ("2022", "Glacier-ball-red")}


def family(name):
	return name.split(".")[0] if name.startswith(("light", "tone")) else "mix" if ".mix" in name else name.rsplit(".", 1)[-1]


def spreads(pictures):
	"""{name: (mean, spread)} of the client's pictures' figures; the spread is that of one more picture around the mean of these. A tile's
	brightness is taken to vary at least as much as the middle tile of its part does: some tiles show the same in all but a few pictures."""
	out, tiles = {}, {}
	for k in pictures[0]:
		a = np.array([p[k] for p in pictures])
		out[k] = (float(a.mean()), max(float(a.std(ddof=1)) * (1 + 1 / len(a)) ** .5, LEAST_SPREAD[family(k)]))
		if family(k) == "tone":
			tiles.setdefault(k.split(".")[1], []).append(out[k][1])
	for k, (mean, s) in out.items():
		if family(k) == "tone":
			s = max(s, float(np.median(tiles[k.split(".")[1]])))
		out[k] = (round(mean, 5), round(s, 5))
	return out


def away(spread, figures):
	"""{family: (how many spreads its worst figure is off, that figure's name)}. A pattern explained better than usual, or with less left over, is no fault."""
	out = {}
	for k, (mean, s) in spread.items():
		f, z = family(k), (figures[k] - mean) / s
		z = -z if f in ("share", "whole") else z if f == "left" else abs(z)
		if f not in out or z > out[f][0]:
			out[f] = (float(z), k)
	return out


# Measuring the client

def picture(file):
	return np.asarray(Image.open(file).convert("RGB"))


def _measure(c, files, index):
	scene = Scene(c, Images(listed_images(), index))
	return [scene.numbers(picture(f))[0] for f in files]


def main():
	a = argparse.ArgumentParser()
	a.add_argument("out")
	a.add_argument("--cases", required=True)
	a.add_argument("--pictures", required=True, action="append")
	a.add_argument("--images", required=True)
	a.add_argument("--procs", type=int, default=4)
	a = a.parse_args()
	index = json.loads(Path(a.images).read_text(encoding="utf-8"))
	found = lambda path: sorted(path.parent.glob(path.name))
	work = [(c, [f for p in a.pictures for f in found(Path(p.replace("{key}", c["key"])))]) for c in json.loads(Path(a.cases).read_text(encoding="utf-8"))]
	work = [(c, files) for c, files in work if len(files) > 2]
	cases, files = [c for c, _ in work], [f for _, f in work]
	with ProcessPoolExecutor(a.procs) as pool:
		scenes = {c["key"]: {"pictures": len(pictures), "spread": spreads(pictures)} for c, pictures in zip(cases, pool.map(_measure, cases, files, [index] * len(work)))}
	Path(a.out).write_text(json.dumps({"scenes": scenes}), encoding="utf-8")
	print(f"{len(scenes)} scenes, {sum(len(f) for f in files)} pictures")


if __name__ == "__main__":
	main()
