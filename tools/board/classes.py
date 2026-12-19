"""Where a build's frames differ from the recorded ones, by cause (README.md "Classes of difference").

    python tools/board/classes.py --r-object <r-object.exe> --run <name> [--sample tools/board/classes-sample.json]
        [--parallel 2] [--top 5]

Each scene of the sample is drawn four times with the build: as the board draws it, with the sun's shadow lifted (a copy of
this checkout's shaders/shadow.wgsl whose sun_shade lets all of the sun through, by R_OBJECT_SHADER_DIR: run it from the
checkout the build was made from), without ambient occlusion (R_OBJECT_TUNE_AO strength 0) and with part ids (--ids).
GlobalShadows stays as the scene sets it, so what else it switches (the light grid's sky occlusion) stays in every drawing.
Every pixel past the board's floor (the rule in board.py, unchanged) then takes the first class that holds for it:

    sun shadow   the frame changes by more than 1 level with the sun's shadow lifted, not without AO
    AO           the frame changes by more than 1 level without AO
    open floor   a pixel of the part named Floor (or Baseplate) that neither changes
    sky          no part at the pixel
    part edges   off the floor, within one pixel of where the part in front changes (silhouettes against the sky
                 too, coverage)
    part faces   the rest: the surfaces of parts, lit and shaded

The oracle then puts the recorded take 1's own pixels into the frame for one class, or for every class but one, and judges
the frame again: how many scenes a class alone would flip, and how many it alone keeps from matching once the rest is right.
The rule is board.py's score_case, run on the frames in memory (judge(); checked against score_case on every scene's own
frame), so a varying scene is decided by its window fit as on the board; one the rule cannot decide ("varies") is left out. A scene whose recorded takes
differ from each other on STEADY_SHARE of their pixels or more (textures placed anew each session, glare, stars) is counted
apart: its pixels cannot be closed one by one, so the table gives them their own rows and the scenes with the most of a class
are ranked among the steady ones only. Prints the tables and writes BOARD_RUNS/<run>.classes.json. A tool for seeing which
cause a change moves, not a test.
"""
import argparse
import json
import os
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import board  # noqa: E402

CLASSES = ("sun shadow", "AO", "open floor", "sky", "part edges", "part faces")
FLOOR_NAMES = ("Floor", "Baseplate")
# A scene whose recorded takes differ by more than 1 level on this share of their pixels or more is not steady: its pixels past
# the floor are counted apart from the fixable ones (the board's own rule and count are unchanged).
STEADY_SHARE = 0.02
VARIANTS = {
	"noshadow": ([], None),  # (its R_OBJECT_SHADER_DIR is set by sunless_shaders)
	"noao": ([], {"R_OBJECT_TUNE_AO": "strength=0"}),
	"ids": (["--ids"], None),
}
SUN_SHADE = "fn sun_shade(position: vec3<f32>, normal: vec3<f32>) -> f32 {\n"


def sunless_shaders(folder):
	"""A shader folder for R_OBJECT_SHADER_DIR holding this checkout's shadow.wgsl with sun_shade letting all of the sun through
	(the rest of the build's shaders are its own): the drawing the sun-shadow class is read against."""
	source = Path(__file__).resolve().parents[2] / "crates" / "r-object" / "shaders" / "shadow.wgsl"
	text = source.read_bytes().decode("utf-8").replace("\n", "\n")
	if text.count(SUN_SHADE) != 1:
		raise SystemExit(f"classes: {source} has no single `{SUN_SHADE.strip()}` to lift the sun's shadow in")
	text = text.replace(SUN_SHADE, SUN_SHADE + "\treturn 1.0;\n}\n\nfn sun_shade_as_drawn(position: vec3<f32>, normal: vec3<f32>) -> f32 {\n")
	folder.mkdir(parents=True, exist_ok=True)
	(folder / "shadow.wgsl").write_bytes(text.encode("utf-8"))
	return folder


def judge(frames, r, tolerance=None):
	"""The board's rule on frame `r` against the takes `frames`, as board.score_case runs it (the window fit of a varying scene
	and a case's tolerance included): "matches", "tolerated", "differs" or "varies", and the pixels past the floor. main() checks
	it against score_case on every scene's own frame."""
	import numpy as np
	h, w, _ = frames[0].shape
	spread = np.zeros((h, w), dtype=np.int16)
	for i in range(len(frames)):
		for j in range(i + 1, len(frames)):
			spread = np.maximum(spread, np.abs(frames[i] - frames[j]).max(axis=2))
	floor = np.maximum(board.grow_max(spread, board.FLOOR_REACH), 1)
	dists = [np.abs(r - f).max(axis=2) for f in frames]
	past = np.min(np.stack(dists), axis=0) > floor
	judged = np.zeros((h, w), dtype=bool)
	fit_fails = False
	client_share = float((spread > 1).sum()) / (h * w)
	if client_share > board.VARIES_SHARE:
		fits = board.fit_windows(frames, r, spread > 1)
		if not fits:
			return "varies", past
		ratio = np.array([f / max(o, 0.5) for _, _, f, o in fits])
		own = float(np.median([o for _, _, _, o in fits]))
		if own > board.FIT_OWN_MAX:
			return "varies", past
		failing = [1 for _, _, f, o in fits if f > board.FIT_K * o + board.FIT_A]
		for x, y, _, _ in fits:
			judged[y:y + board.FIT_WIN, x:x + board.FIT_WIN] = True
		fit_fails = len(failing) > board.FIT_FAILING * len(fits) or float(np.median(ratio)) > board.FIT_MEDIAN
	_, crowded, far = board.tile_tests(frames, dists, past & ~judged, spread)
	if not crowded and not far and not fit_fails:
		return "matches", past
	past_share = float(past.sum()) / (h * w)
	if tolerance and client_share <= board.VARIES_SHARE and past_share <= tolerance.get("share", 0) and \
			int(np.max(np.min(np.stack(dists), axis=0) - floor)) <= tolerance.get("levels", 255):
		return "tolerated", past
	return "differs", past


def classify(r, noshadow, noao, part_ids, floor_ids):
	"""Each pixel's class (an index into CLASSES) from the frame, its two variants and the part in front at each pixel."""
	import numpy as np
	shadow = np.abs(r - noshadow).max(axis=2) > 1
	ao = np.abs(r - noao).max(axis=2) > 1
	floor = np.isin(part_ids, list(floor_ids))
	edge = np.zeros(part_ids.shape, dtype=bool)
	for axis in (0, 1):
		change = np.diff(part_ids, axis=axis) != 0
		lead = [slice(None), slice(None)]
		lead[axis] = slice(None, -1)
		trail = [slice(None), slice(None)]
		trail[axis] = slice(1, None)
		edge[tuple(lead)] |= change
		edge[tuple(trail)] |= change
	out = np.full(part_ids.shape, 5, dtype=np.int8)
	out[part_ids == 0] = 3
	out[edge & ~floor] = 4
	out[floor] = 2
	out[ao] = 1
	out[shadow & ~ao] = 0
	return out


def oracle(frames, r, cls, past, tolerance=None):
	"""Scenes flipped: for each class, with only that class's pixels put right (`alone`), and with every class but it put right
	(`blocks`: True when the scene still differs, so that class alone keeps it from matching)."""
	alone, blocks = {}, {}
	for i, name in enumerate(CLASSES):
		mine = past & (cls == i)
		if not mine.any():
			alone[name], blocks[name] = False, False
			continue
		fixed = r.copy()
		fixed[mine] = frames[0][mine]
		alone[name] = judge(frames, fixed, tolerance)[0] in ("matches", "tolerated")
		rest = past & (cls != i)
		fixed = r.copy()
		fixed[rest] = frames[0][rest]
		blocks[name] = judge(frames, fixed, tolerance)[0] not in ("matches", "tolerated")
	return alone, blocks


def load_ids(c, view_dir):
	"""The part in front at each pixel (0: none) and the ids of the floor parts, from an --ids render's folder, cut to the
	case's frame as its picture is."""
	import numpy as np
	from PIL import Image
	ids_png = next(view_dir.glob("*.ids.png"))
	parts = json.loads((view_dir / "parts.json").read_text(encoding="utf-8"))
	rgb = np.asarray(Image.open(ids_png).convert("RGB"), dtype=np.int64)
	ids = rgb[..., 0] + 256 * rgb[..., 1] + 65536 * rgb[..., 2]
	size = board.recorded_view(c) or tuple(c["size"])
	x, y = (size[0] - c["size"][0]) // 2, (size[1] - c["size"][1]) // 2
	ids = ids[y:y + c["size"][1], x:x + c["size"][0]]
	return ids, {i + 1 for i, part in enumerate(parts) if part["path"].split(".")[-1] in FLOOR_NAMES}


def main():
	import numpy as np
	p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
	p.add_argument("--r-object", required=True)
	p.add_argument("--run", required=True)
	p.add_argument("--sample", default=str(Path(__file__).resolve().parent / "classes-sample.json"))
	p.add_argument("--parallel", type=int, default=2)
	p.add_argument("--top", type=int, default=5)
	a = p.parse_args()

	wanted = json.loads(Path(a.sample).read_text(encoding="utf-8"))["scenes"]
	by_name = {f"{c['group']}/{c['name']}": c for c in board.all_cases()}
	missing = [name for name in wanted if name not in by_name]
	cases = [by_name[name] for name in wanted if name in by_name]
	runs = {"": board.run_dir(a.run), **{v: board.run_dir(f"{a.run}+{v}") for v in VARIANTS}}
	VARIANTS["noshadow"] = ([], {"R_OBJECT_SHADER_DIR": str(sunless_shaders(runs["noshadow"] / "shaders"))})

	def draw(job):
		c, variant = job
		extra, env = VARIANTS.get(variant, ([], None))
		runs[variant].mkdir(parents=True, exist_ok=True)
		return c, variant, board.render_case(c, a.r_object, runs[variant], extra, env)[1]

	jobs = [(c, v) for c in cases for v in runs]
	with ThreadPoolExecutor(max_workers=a.parallel) as pool:
		failed = {(c["key"], v): err for c, v, err in pool.map(draw, jobs) if err}

	rows = []
	for c in cases:
		row = {"scene": f"{c['group']}/{c['name']}", "key": c["key"]}
		rows.append(row)
		errs = [f"{v or 'frame'}: {e}" for (k, v), e in failed.items() if k == c["key"]]
		takes = board.takes(c)
		if errs or len(takes) < 2:
			row["status"] = "not judged: " + ("; ".join(errs) if errs else "fewer than two takes")
			continue
		frames = [board.load_frame(c, t) for t in takes]
		png = lambda v: runs[v] / c["group"] / f"{c['key']}.png"  # noqa: E731
		r, noshadow, noao = (board.load_frame(c, png(v)) for v in ("", "noshadow", "noao"))
		ids, floor_ids = load_ids(c, runs["ids"] / c["group"] / c["key"])
		status, past = judge(frames, r, c.get("tolerance"))
		published = board.score_case(c, runs[""])["status"]
		if published != status:
			# (score_case's own statuses for takes it will not score, or a parting of the two rules: the board's word stands)
			row.update(status=published, judge=status)
			if published in board.UNSCORED:
				continue
		apart = np.zeros(past.shape, dtype=bool)
		for i in range(len(frames)):
			for j in range(i + 1, len(frames)):
				apart |= np.abs(frames[i] - frames[j]).max(axis=2) > 1
		row["takes_apart"] = round(float(apart.mean()), 4)
		cls = classify(r, noshadow, noao, ids, floor_ids)
		row.setdefault("status", status)
		row.update(past=int(past.sum()), classes={name: int((past & (cls == i)).sum()) for i, name in enumerate(CLASSES)})
		if row["status"] == "differs" and "judge" not in row:
			row["alone"], row["blocks"] = oracle(frames, r, cls, past, c.get("tolerance"))

	parted = [row for row in rows if "judge" in row]
	judged = [row for row in rows if "past" in row and "classes" in row]
	steady = [row for row in judged if row["takes_apart"] < STEADY_SHARE]
	unsteady = [row for row in judged if row["takes_apart"] >= STEADY_SHARE]
	print(f"{a.run}: {len(cases)} scenes ({len(missing)} of the sample not on the board), {len(judged)} judged: "
		f"{sum(r['status'] in ('matches', 'tolerated') for r in judged)} match, {sum(r['status'] == 'differs' for r in judged)} differ, "
		f"{sum(r['status'] == 'varies' for r in judged)} vary; {len(unsteady)} with takes {STEADY_SHARE:.0%} or more apart")

	def table(part, title):
		differ = [row for row in part if row["status"] == "differs" and "alone" in row]
		total = sum(row["past"] for row in part)
		print(f"{title}: {len(part)} scenes, {len(differ)} differ, {total} px past the floor")
		print(f"  {'class':12s} {'pixels':>9s} {'share':>6s}  {'flips alone':>11s}  {'blocks alone':>12s}")
		for name in CLASSES:
			n = sum(row["classes"][name] for row in part)
			print(f"  {name:12s} {n:9d} {n / max(total, 1) * 100:5.1f}%  {sum(r['alone'][name] for r in differ):11d}  {sum(r['blocks'][name] for r in differ):12d}")

	table(steady, f"fixable (takes under {STEADY_SHARE:.0%} apart)")
	table(unsteady, f"apart (takes {STEADY_SHARE:.0%} or more apart: their pixels wait for the board's undecided handling)")
	for name in CLASSES:
		top = sorted(steady, key=lambda row: -row["classes"][name])[:a.top]
		print(f"most {name} (fixable): " + ", ".join(f"{row['scene']} {row['classes'][name]}" for row in top if row["classes"][name]))
	print("takes apart: " + ", ".join(f"{row['scene']} {row['takes_apart']:.1%}" for row in sorted(unsteady, key=lambda r: -r["takes_apart"])))
	for row in parted:
		print(f"{row['scene']}: judge() said {row['judge']}, board.score_case {row['status']} (the board's word kept; no oracle)")
	for row in rows:
		if row.get("status", "").startswith("not judged"):
			print(f"{row['scene']}: {row['status']}")
	out = Path(os.environ.get("BOARD_RUNS", board.RUNS)) / f"{a.run}.classes.json"
	out.write_text(json.dumps({"run": a.run, "classes": CLASSES, "scenes": rows}, indent=1), encoding="utf-8")
	print(f"per scene: {out}")


if __name__ == "__main__":
	main()
