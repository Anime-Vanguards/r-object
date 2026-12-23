"""The stars of a night sky (README.md "Night skies"). The client places them anew in every session, so no pixel can say
whether r-object's are right: a scene whose takes show them is held to its ordinary pixels with the stars left out
(board.py), and to its stars by nine figures of the whole sky here. A scene has one verdict, and both must pass."""
import numpy as np
from PIL import Image, ImageFilter

# A star is the largest value (of its largest channel) in its 5 x 5 px, ABOVE levels or more over the sky around it (the
# median of its 9 x 9), where that sky is dark (at most DARK) and smooth: the ring around it, its 9 x 9 without its 5 x 5,
# within SMOOTH of the sky but for the ring's RING_FREE brightest pixels, where another star may sit.
ABOVE = 12
DARK = 48
SMOOTH = 6
RING_FREE = 4
RING_LEAST = 30  # (of its 56 px, at the frame's edge)
# A point every take has at the same pixel, its height within this of the first take's, is part of the scene and no star.
FIXED_LEVELS = 3
# A scene is a night sky when each of its takes holds this many stars.
NIGHT = 10
# Its stars can be judged when the takes hold this many on average, and when none of the wrong skies (wrong_skies) passes.
ENOUGH = 30
BANDS = (12, 25, 50, 100, 256)
# The nine checks (distance) and the most each may be. The limits were set on 2026-12-23 from 216 of the client's own takes,
# each held to the scene's other takes from the same half of the recording sessions: the 99 % point of each check, times
# one factor for all nine, the smallest with which 98 % of the takes pass every check. Of 175 takes from the other half,
# held out until the limits were fixed, 168 pass (96.0 %). r-object's own frames set none of them.
LIMITS = {
	"how many there are": 3.4249124086392975,
	"how many are faint": 3.8340110462668227,
	"how many are dim": 2.6819135986192237,
	"how many are bright": 3.8811762433809918,
	"how many are very bright": 2.6206387381651632,
	"how many lie to the left": 3.2874516424543656,
	"how many lie at the top": 3.354901116340227,
	"how they are spread over the sky": 48.657398511525734,
	"how large they are": 5.5423184825871985,
}
TOO_FEW = "too few stars in view to tell a wrong sky from chance"


def largest(a, r):
	"""Each value the largest within r px of it (a square, cut at the edges)."""
	for axis in (0, 1):
		pad = [(0, 0), (0, 0)]
		pad[axis] = (r, r)
		a = np.lib.stride_tricks.sliding_window_view(np.pad(a, pad, mode="edge"), 2 * r + 1, axis=axis).max(axis=-1)
	return a


def around(a, r, ys, xs, **pad):
	"""The (2r + 1) x (2r + 1) px around each point of `a`, a row of values each."""
	return np.lib.stride_tricks.sliding_window_view(np.pad(a, r, **pad), (2 * r + 1, 2 * r + 1))[ys, xs].reshape(len(ys), (2 * r + 1) ** 2)


def sky_at(light, ys, xs):
	"""The median of the 9 x 9 px around each point (the frame mirrored at its edges)."""
	return np.partition(around(light, 4, ys, xs, mode="symmetric"), 40, axis=1)[:, 40]


def sky_of(img):
	"""sky_at of every pixel, each channel for itself."""
	planes = [np.asarray(Image.fromarray(np.pad(p, 4, mode="symmetric")).filter(ImageFilter.MedianFilter(9)))[4:-4, 4:-4]
		for p in np.moveaxis(np.atleast_3d(img).astype(np.uint8), 2, 0)]
	return np.stack(planes, axis=2).reshape(img.shape).astype(np.int16)


def find(img):
	"""The stars of a frame, a row each: its row and column, its height over the sky, and its size, the pixels of its 5 x 5
	at half its height or more."""
	light = np.asarray(img).astype(np.int16).max(axis=2)
	low = -largest(-light, 4)
	ys, xs = np.nonzero((light - low >= ABOVE) & (low <= DARK) & (light == largest(light, 2)))
	sky = sky_at(light, ys, xs)
	on = (light[ys, xs] - sky >= ABOVE) & (sky <= DARK)
	ys, xs, sky = ys[on], xs[on], sky[on]
	ring = around(light.astype(float), 4, ys, xs, constant_values=np.nan).reshape(-1, 9, 9)
	ring[:, 2:7, 2:7] = np.nan
	off = np.sort(np.abs(ring.reshape(-1, 81) - sky[:, None]), axis=1)  # (the empty places last)
	seen = (~np.isnan(off)).sum(axis=1)
	on = (seen >= RING_LEAST) & (off[np.arange(len(ys)), np.maximum(seen - RING_FREE - 1, 0)] <= SMOOTH)
	ys, xs, sky = ys[on], xs[on], sky[on]
	height, size = light[ys, xs] - sky, np.zeros(len(ys), int)
	for dy in range(-2, 3):
		for dx in range(-2, 3):
			y, x = ys + dy, xs + dx
			i = np.nonzero((y >= 0) & (x >= 0) & (y < light.shape[0]) & (x < light.shape[1]))[0]
			size[i] += light[y[i], x[i]] - sky_at(light, y[i], x[i]) >= height[i] / 2
	return np.stack([ys, xs, height, size], axis=1).astype(int)


def places(found):
	return [(int(y), int(x)) for y, x in found[:, :2]]


def fixed_points(founds):
	"""The points every take has at the same pixel, equally high: part of the scene."""
	heights = [dict(zip(places(f), f[:, 2].tolist())) for f in founds]
	return {at for at, h in heights[0].items() if all(at in o and abs(o[at] - h) <= FIXED_LEVELS for o in heights[1:])}


def without(found, fixed):
	return found[[at not in fixed for at in places(found)]] if len(found) else found


def spots(found, shape):
	"""The pixels stars cover: the 3 x 3 around each."""
	m = np.zeros(shape, bool)
	m[found[:, 0], found[:, 1]] = True
	return largest(m, 1)


def cuts(takes):
	"""Where the takes' stars cut the sky: into three columns of three parts with an equal share of them each, and at the
	middle star's column and row."""
	at = np.concatenate(takes)[:, :2].astype(float)
	across = np.quantile(at[:, 1], [1 / 3, 2 / 3])
	column = np.searchsorted(across, at[:, 1], side="right")
	down = [np.quantile(at[column == i, 0], [1 / 3, 2 / 3]) if (column == i).any() else np.zeros(2) for i in range(3)]
	return across, down, np.median(at[:, 1]), np.median(at[:, 0])


def figures(found, cut):
	across, down, left, top = cut
	parts = np.zeros(9)
	for y, x in places(found):
		column = int(np.searchsorted(across, x, side="right"))
		parts[3 * column + int(np.searchsorted(down[column], y, side="right"))] += 1
	return {"counts": np.array([len(found), *np.histogram(found[:, 2], bins=BANDS)[0]]), "parts": parts, "size": int(found[:, 3].sum()),
		"left": int((found[:, 1] <= left).sum()), "top": int((found[:, 0] <= top).sum())}


def distance(found, takes):
	"""The nine checks of one sky against the takes', K of them with N stars together (m their mean, n the sky's own): how
	many stars, and how many in each band of brightness (|n - m| over sqrt(m (1 + 1/K)), one star off always allowed); the
	share left of the takes' middle star and the share above it (their difference over sqrt(r (1 - r) (1/n + 1/N))); how
	many in nine parts of the sky (the sum of (n - m)^2 / (m (1 + 1/K))); and the mean size (the difference over
	sqrt(1/n + 1/N))."""
	cut = cuts(takes)
	mine, theirs = figures(found, cut), [figures(t, cut) for t in takes]
	k = 1 + 1 / len(theirs)
	mean = np.mean([t["counts"] for t in theirs], axis=0)
	off = np.abs(mine["counts"] - mean)
	out = np.where(off <= 1, 0, off / np.sqrt(np.maximum(mean, 1) * k)).tolist()
	n, total = len(found), sum(len(t) for t in takes)
	for side in ("left", "top"):
		r = sum(t[side] for t in theirs) / total
		out.append(float(abs(mine[side] / n - r) / np.sqrt(r * (1 - r) * (1 / n + 1 / total))) if n else 0.0)
	mean = np.mean([t["parts"] for t in theirs], axis=0)
	out.append(float(((mine["parts"] - mean) ** 2 / (np.maximum(mean, 1) * k)).sum()))
	out.append(float(abs(mine["size"] / n - sum(t["size"] for t in theirs) / total) / np.sqrt(1 / n + 1 / total)) if n else 0.0)
	return dict(zip(LIMITS, out))


def outside(checks):
	return [name for name, value in checks.items() if value > LIMITS[name]]


# --- wrong skies ---------------------------------------------------------------------------------------------

DOUBLE = np.array([[1, 0, 0], [.5, .5, 0], [0, 1, 0], [0, .5, .5], [0, 0, 1]])  # 3 px drawn over 5


def wrong_skies(img, takes):
	"""Eight skies the checks must refuse, made from the client's take `img`: (name, frame), the frame None when it cannot be
	made. `takes` are the stars of all its takes."""
	a = img.astype(float)
	sky, found = sky_of(img).astype(float), find(img)
	covered = spots(found, a.shape[:2])
	light = a.max(axis=2)
	dark = sky_of(light)
	free = (dark <= DARK) & (largest(np.abs(light - dark), 4) <= SMOOTH) & ~covered
	free = ~largest(np.pad(~free, 3, constant_values=True), 3)[3:-3, 3:-3]  # (a place holds a star's 3 x 3 and 2 px around it)
	inner = [(y, x) for y, x in places(found) if 0 < y < a.shape[0] - 1 and 0 < x < a.shape[1] - 1]

	def put(out, stars, spare):
		"""The stars drawn once more at places of `spare`, in an order fixed by a seed; how many found one"""
		np.random.default_rng(0).shuffle(spare)
		used, k = np.zeros(free.shape, bool), 0
		for i, (y, x) in enumerate(stars):
			while k < len(spare) and used[spare[k][0] - 3:spare[k][0] + 4, spare[k][1] - 3:spare[k][1] + 4].any():
				k += 1
			if k == len(spare):
				return i
			py, px = spare[k]
			to, of = np.s_[py - 1:py + 2, px - 1:px + 2], np.s_[y - 1:y + 2, x - 1:x + 2]
			out[to] = sky[to] + a[of] - sky[of]
			used[py - 3:py + 4, px - 3:px + 4] = True
		return len(stars)

	def none():
		return np.where(covered[:, :, None], sky, a)

	def twice():
		out = a.copy()
		put(out, inner, np.argwhere(free))
		return out if len(find(np.clip(out, 0, 255).astype(np.uint8))) >= 1.8 * len(found) else None

	def one_brightness():
		over = light - dark
		scale = np.where(over > 1, 40 / np.maximum(over, 1e-6), 1)[:, :, None]
		return np.where(covered[:, :, None], dark[:, :, None] + (a - dark[:, :, None]) * scale, a)

	own = np.concatenate(takes)[:, :2]
	near = np.zeros(free.shape, bool)
	reach = np.array([(y, x) for y in range(-24, 25) for x in range(-24, 25) if y * y + x * x <= 24 * 24])
	at = (own[:, None] + reach[None]).reshape(-1, 2)
	at = at[((at >= 0) & (at < near.shape)).all(axis=1)]
	near[at[:, 0], at[:, 1]] = True  # (where the client shows stars: not behind the scene)

	def one_side(axis, low):
		middle = np.median(own[:, axis])

		def inside(v):
			return v <= middle if low else v > middle
		spare = np.argwhere(free & near)
		away = [p for p in inner if not inside(p[axis])]
		out = a.copy()
		for y, x in away:
			out[y - 1:y + 2, x - 1:x + 2] = sky[y - 1:y + 2, x - 1:x + 2]
		done = put(out, away, spare[inside(spare[:, axis])])
		return out if done == len(away) else None

	def twice_the_size():
		wide = ((8, 8), (8, 8), (0, 0))
		out, over, under = np.pad(a, wide, mode="edge"), np.pad(np.maximum(a - sky, 0), wide), np.pad(sky, wide, mode="edge")
		for y, x in places(found + [8, 8, 0, 0]):
			to = np.s_[y - 2:y + 3, x - 2:x + 3]
			out[to] = np.maximum(out[to], under[to] + np.einsum("ai,bj,ijc->abc", DOUBLE, DOUBLE, over[y - 1:y + 2, x - 1:x + 2]))
		return out[8:-8, 8:-8]

	for name, made in (("no stars", none()), ("twice the stars", twice()), ("one brightness", one_brightness()),
			("all on the left", one_side(1, True)), ("all on the right", one_side(1, False)), ("all at the top", one_side(0, True)),
			("all at the bottom", one_side(0, False)), ("twice the size", twice_the_size())):
		yield name, None if made is None else np.clip(made, 0, 255).astype(np.uint8)


# --- a scene -------------------------------------------------------------------------------------------------

class Night:
	"""The stars of a scene's takes: `every` take's, and `takes`, the first of each session (`sessions` names each take's)."""

	def __init__(self, frames, founds, sessions):
		self.fixed = fixed_points(founds)
		self.every = [without(f, self.fixed) for f in founds]
		by = {}
		for session, found in zip(sessions, self.every):
			by.setdefault(session, found)
		self.takes = list(by.values())
		self.first = frames[0]

	def covered(self, r):
		"""The pixels that leave the pixel rule: every star of the takes and of r-object, but no point that is part of the scene."""
		shape = self.first.shape[:2]
		m = np.any([spots(f, shape) for f in [*self.every, without(find(r), self.fixed)]], axis=0)
		return m & ~spots(np.array(sorted(self.fixed), int).reshape(-1, 2), shape)

	def left_out(self, frames, r):
		"""The takes and r-object's frame as the pixel rule sees them, each the first take where a star is, and those pixels."""
		m = self.covered(r)
		return [frames[0], *(np.where(m[:, :, None], frames[0], f) for f in frames[1:])], np.where(m[:, :, None], frames[0], r), m

	def judge(self, r):
		"""r-object's stars: the board's `stars` entry, and the status and reason they give the scene when they do not pass"""
		mine = without(find(r), self.fixed)
		out = {"stars": {"takes": [len(t) for t in self.takes], "r_object": len(mine)}}
		if len(self.takes) < 2 or np.mean(out["stars"]["takes"]) < ENOUGH:
			return {**out, "status": "excluded", "reason": TOO_FEW}
		checks = distance(mine, self.takes)
		out["stars"]["checks"] = {name: [round(value, 2), round(LIMITS[name], 2)] for name, value in checks.items()}
		passed = [name for name, wrong in wrong_skies(self.first, self.takes)
			if wrong is None or not outside(distance(without(find(wrong), self.fixed), self.takes))]
		if passed:
			out["stars"]["wrongSkiesPass"] = passed
			return {**out, "status": "excluded", "reason": TOO_FEW}
		if outside(checks):
			out["stars"]["outside"] = outside(checks)
			return {**out, "status": "differs", "reason": f"r-object's stars differ from the client's in {', '.join(out['stars']['outside'])}"}
		return out


def night(frames, sessions):
	"""The Night of a scene's takes, None when one of them holds fewer than NIGHT stars."""
	founds = []
	for f in frames:
		founds.append(find(f))
		if len(founds[-1]) < NIGHT:
			return None
	sky = Night(frames, founds, sessions)
	return sky if min(map(len, sky.every)) >= NIGHT else None
