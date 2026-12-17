"""r-object's scene board (tools/board/README.md): scenes built in code and drawn by r-object.

    python tools/board/board.py list [--groups a,b]
    python tools/board/board.py render --r-object <r-object.exe> [--groups a,b] [--run <name>]
    python tools/board/board.py check

render draws every case with r-object into BOARD_RUNS/<run>; check is that board.json, the last comparison the parity page
shows, names frames that are there.
"""

import argparse
import concurrent.futures as futures
import hashlib
import importlib.util
import json
import math
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SCENES = HERE / "scenes"
GROUPS = HERE / "groups"
CACHE = Path(os.environ.get("BOARD_CACHE", "board-cache"))
RUNS = Path(os.environ.get("BOARD_RUNS", "board-runs"))
# This machine's r-interface, r-engine and session queue (BOARD_CACHE/machine.json: rInterface, rInterfaceBin, rEngine,
# sessionQueue).
MACHINE = json.loads((CACHE / "machine.json").read_text()) if (CACHE / "machine.json").exists() else {}


def log(*parts):
	print(*parts, file=sys.stderr, flush=True)


# --- cases -----------------------------------------------------------------------------------------------------

def source(name):
	return (SCENES / f"{name}.luau").read_text(encoding="utf-8").replace("\r\n", "\n")


def load_groups(only=None, per_group=0):
	"""Every group module in groups/ (sorted by file name), as (id, title, cases)."""
	sys.path.insert(0, str(HERE))
	out = []
	mods = []
	restorable = restored()
	for path in sorted(GROUPS.glob("*.py")):
		if path.name.startswith("_"):
			continue
		gid = path.stem.replace("_", "-")
		if only and gid not in only:
			continue
		spec = importlib.util.spec_from_file_location(f"board_group_{path.stem}", path)
		mod = importlib.util.module_from_spec(spec)
		spec.loader.exec_module(mod)
		mods.append((getattr(mod, "ORDER", 50), gid, mod))
	for _, gid, mod in sorted(mods, key=lambda m: (m[0], m[1])):
		cases = mod.cases()
		names = [c["name"] for c in cases]
		dupes = {n for n in names if names.count(n) > 1}
		if dupes:
			raise SystemExit(f"board: group {gid} names {sorted(dupes)} twice")
		for c in cases:
			c["group"] = gid
			c["key"] = case_key(c)
			check_restored(gid, c, restorable)
		if per_group:
			cases = cases[:: max(1, len(cases) // per_group)][:per_group]
		out.append((gid, mod.TITLE, cases))
	return out


def restored():
	"""The Lighting properties board.reset puts back before every case: board.LIGHTING's keys and the three it sets
	apart. A client keeps whatever a case sets into the next case, so a case may set only these."""
	text = source("_board")
	table = re.search(r"board\.LIGHTING = \{(.*?)\n\}", text, re.S).group(1)
	names = set(re.findall(r"^\t(\w+) =", table, re.M))
	return names | {"LightingStyle", "PrioritizeLightingQuality", "Technology"}


def check_restored(gid, c, restorable):
	extra = {pair[0] for pair in c["context"].get("lighting") or []} - restorable
	if extra:
		raise SystemExit(f"board: {gid}/{c['name']} sets Lighting.{', '.join(sorted(extra))}, which board.reset does not put "
			"back, so it would leak into the next case in the client: add it to board.LIGHTING in scenes/_board.luau")


def all_cases(only=None, per_group=0):
	return [c for _, _, cases in load_groups(only, per_group) for c in cases]


def code(text):
	"""Luau source without its blank lines, whole-line comments and trailing spaces: what runs, so a reworded comment
	keeps every case's references."""
	return "\n".join(line.rstrip() for line in text.splitlines() if line.strip() and not line.lstrip().startswith("--"))


def case_key(c):
	"""What decides a case's pixels: its scene's sources, Context, camera, size, quality, settle and frames."""
	body = {"prelude": code(source("_board")), "builder": code(source(c["scene"])), "context": c["context"],
		"camera": c["camera"], "size": c["size"], "quality": c["quality"], "settle": c["settle"], "frames": c["frames"]}
	if "time" in c:
		body["time"] = c["time"]
	if c.get("gui"):
		body["gui"] = True
	return hashlib.sha256(json.dumps(body, sort_keys=True, separators=(",", ":")).encode()).hexdigest()[:24]


def luau(v):
	"""A JSON-like value as a Luau literal."""
	if v is None:
		raise ValueError("board: a case's Context may not hold null")
	if v is True:
		return "true"
	if v is False:
		return "false"
	if isinstance(v, int):
		return str(v)
	if isinstance(v, float):
		if not math.isfinite(v):
			raise ValueError("board: a case's Context may not hold inf or nan")
		return repr(v)
	if isinstance(v, str):
		out = []
		for ch in v:
			if ch in "\\\"":
				out.append("\\" + ch)
			elif ch == "\n":
				out.append("\\n")
			elif 32 <= ord(ch) < 127:
				out.append(ch)
			else:
				out.append("\\u{%x}" % ord(ch))
		return '"' + "".join(out) + '"'
	if isinstance(v, (list, tuple)):
		return "{" + ", ".join(luau(x) for x in v) + "}"
	if isinstance(v, dict):
		return "{" + ", ".join(f"[{luau(k)}] = {luau(x)}" for k, x in v.items()) + "}"
	raise TypeError(f"board: cannot write {type(v)} as Luau")


# Enum values a MaterialService place needs (lune's Enum, the client's 0.747 API)
ENUM_VALUES = {
	"Material": {"Plastic": 256, "SmoothPlastic": 272, "Neon": 288, "Wood": 512, "WoodPlanks": 528, "Marble": 784,
		"Basalt": 788, "Slate": 800, "CrackedLava": 804, "Concrete": 816, "Limestone": 820, "Granite": 832, "Pavement": 836,
		"Brick": 848, "Pebble": 864, "Cobblestone": 880, "Rock": 896, "Sandstone": 912, "CorrodedMetal": 1040,
		"DiamondPlate": 1056, "Foil": 1072, "Metal": 1088, "Grass": 1280, "LeafyGrass": 1284, "Sand": 1296, "Fabric": 1312,
		"Snow": 1328, "Mud": 1344, "Ground": 1360, "Asphalt": 1376, "Salt": 1392, "Ice": 1536, "Glacier": 1552,
		"Glass": 1568, "ForceField": 1584, "Air": 1792, "Water": 2048, "Cardboard": 2304, "Carpet": 2305,
		"CeramicTiles": 2306, "ClayRoofTiles": 2307, "RoofShingles": 2308, "Leather": 2309, "Plaster": 2310, "Rubber": 2311},
	"MaterialPattern": {"Regular": 0, "Organic": 1},
}


def xml_text(v):
	return str(v).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def xml_prop(name, v):
	"""One property of a MaterialService place in Roblox's XML form."""
	if isinstance(v, bool):
		return f'<bool name="{name}">{"true" if v else "false"}</bool>'
	if isinstance(v, (int, float)):
		return f'<float name="{name}">{float(v)!r}</float>'
	if isinstance(v, str):
		if name.endswith("Map") or name in ("EmissiveMask", "TexturePack"):
			return f'<Content name="{name}"><url>{xml_text(v)}</url></Content>'
		return f'<string name="{name}">{xml_text(v)}</string>'
	if isinstance(v, dict) and "$e" in v:
		kind, item = v["$e"].split(".")
		return f'<token name="{name}">{ENUM_VALUES[kind][item]}</token>'
	if isinstance(v, dict) and "$c3" in v:
		r, g, b = v["$c3"]
		return f'<Color3 name="{name}"><R>{r}</R><G>{g}</G><B>{b}</B></Color3>'
	raise SystemExit(f"board: no place form for {name} = {v!r}")


def r_object_side(c):
	"""The Context r-object's script gets, and the MaterialService place r-object takes with --materials-from (or None).
	MaterialService's state (Use2022Materials, a MaterialVariant's BaseMaterial, the base material overrides) needs a
	capability r-object's scripts don't run with, so r-object takes it the way it takes a saved place's MaterialService. The
	client builds it from the same specs in its job (identity 8). Context.side tells the prelude which side it is on."""
	ctx = json.loads(json.dumps(c["context"]))
	ctx["side"] = "r-object"
	world = ctx.get("world") or []
	variants = [s for s in world if s.get("parent") == "MaterialService"]
	writes = [t for t in ctx.get("services") or [] if t[0] == "MaterialService"]
	if not variants and not writes:
		return ctx, None
	ctx["world"] = [s for s in world if s.get("parent") != "MaterialService"]
	ctx["services"] = [t for t in ctx.get("services") or [] if t[0] != "MaterialService"]
	props = {"Use2022Materials": True}
	props.update({name: value for _, name, value in writes})
	out = ['<roblox version="4">', '<Item class="MaterialService" referent="RBXMS"><Properties>',
		'<string name="Name">MaterialService</string>']
	for name, value in props.items():
		out.append(xml_prop("Use2022MaterialsXml" if name == "Use2022Materials" else name, value))
	out.append("</Properties>")
	for k, spec in enumerate(variants):
		if spec["class"] != "MaterialVariant" or spec.get("children"):
			raise SystemExit(f"board: {c['group']}/{c['name']}: MaterialService holds only MaterialVariants here")
		out.append(f'<Item class="MaterialVariant" referent="RBXMV{k}"><Properties>')
		out.extend(xml_prop(name, value) for name, value in spec["props"])
		out.append("</Properties></Item>")
	out.append("</Item>\n</roblox>\n")
	return ctx, "\n".join(out)


# Roblox's own GUI (README.md "GUI cases"). A script r-object runs is a recording of play, over which r-object draws that GUI (the
# top bar, the player list) when r-interface is there, as a GUI case's client does with its core scripts. Both sides turn it
# off as a game would, which leaves what a player's client leaves (notes/render.md "Roblox's own GUI").
NO_CHROME = ('\tpcall(function()\n\t\tlocal starter = game:GetService("StarterGui")\n'
	'\t\tstarter:SetCoreGuiEnabled(Enum.CoreGuiType.All, false)\n\t\tstarter:SetCore("TopbarEnabled", false)\n\tend)\n')
# Lighting properties r-object's scripts cannot write (the prelude's write is skipped there), given to r-object as playback sets
# instead, so its picture follows them as the client's does. Enum items by their number (LightingStyle Realistic 0,
# Soft 1; Technology Legacy 0 to Future 4). An r-object that ignores a set draws as before (Technology, checked on 8f7bbb41).
SET_ON_R_OBJECT = {"LightingStyle": {"LightingStyle.Realistic": 0, "LightingStyle.Soft": 1}, "PrioritizeLightingQuality": None,
	"Technology": {"Technology.Legacy": 0, "Technology.Voxel": 1, "Technology.Compatibility": 2,
		"Technology.ShadowMap": 3, "Technology.Future": 4}}


def lighting_sets(c):
	out = []
	for name, value in c["context"].get("lighting") or []:
		if name not in SET_ON_R_OBJECT:
			continue
		items = SET_ON_R_OBJECT[name]
		text = str(items[value["$e"]]) if items else ("true" if value else "false")
		out += ["--set", f"Lighting.{name}={text}"]
	return out


def r_object_script(c, ctx=None):
	"""The .luau input r-object renders for a case: the prelude, the case's Context (r-object's side of it) and its builder."""
	ctx = r_object_side(c)[0] if ctx is None else ctx
	return (f"local board = (function()\n{source('_board')}\nend)()\nlocal CONTEXT = {luau(ctx)}\n"
		f"local build = (function()\n{source(c['scene'])}\nend)()\nreturn function(_)\n{NO_CHROME}\treturn build(CONTEXT)\nend\n")


# --- r-object -------------------------------------------------------------------------------------------------------

def run_dir(name):
	return RUNS / name


def r_object_env(c):
	"""r-object's environment for a case. A GUI case is drawn with r-interface (machine.json `rInterface`, an r-interface checkout, and `rInterfaceBin`,
	its built engine, so r-interface never builds itself) through an r-object service of its own (r-object keeps one per state dir, with the
	environment of the render that started it); any other case with no r-interface at all, so r-object draws no GUI of Roblox's."""
	env = dict(os.environ)
	env.setdefault("R_OBJECT_STORE", "0")
	state = env.get("R_OBJECT_STATE_DIR") or str(RUNS.parent / "r-object-state")
	for name in ("R_OBJECT_R_INTERFACE", "R_INTERFACE_HOME", "R_INTERFACE_BIN"):
		env.pop(name, None)
	if c.get("gui"):
		if not (MACHINE.get("rInterface") and MACHINE.get("rInterfaceBin")):
			raise SystemExit(f"board: {c['group']}/{c['name']} shows GUI, which r-object draws with r-interface: name an r-interface checkout and its "
				f"built engine as `rInterface` and `rInterfaceBin` in {CACHE / 'machine.json'}")
		env.update(R_OBJECT_R_INTERFACE=MACHINE["rInterface"], R_INTERFACE_BIN=MACHINE["rInterfaceBin"], R_OBJECT_STATE_DIR=state + "-gui")
	else:
		env["R_OBJECT_STATE_DIR"] = state
	if MACHINE.get("rEngine"):
		env.setdefault("R_OBJECT_R_ENGINE", MACHINE["rEngine"])
	return env


def gui_mismatch(c, guis):
	"""Why r-object's frame of a case cannot stand, as far as GUI goes, or None: a case not marked GUI whose world has GUI
	r-object skipped for want of r-interface (kit.shows_gui missed it) or that r-object drew any GUI on; a GUI case whose GUI r-object skipped.
	(Roblox's own GUI, "CoreGui", is skipped in every case drawn without r-interface.)"""
	skipped = [s for s in guis.get("skipped") or [] if s.get("path") != "CoreGui" and "r-interface" in (s.get("reason") or "")]
	if not c.get("gui"):
		if skipped:
			return (f"shows GUI r-object skipped ({', '.join(s.get('path', '?') for s in skipped[:4])}) but is not a GUI case: "
				"kit.shows_gui missed it, so give the case gui=True")
		if guis.get("drawn"):
			return f"r-object drew GUI ({', '.join(guis['drawn'][:4])}) in a case that is not a GUI case: is r-interface set in the environment?"
		return None
	if skipped:
		return f"a GUI case whose GUI r-object skipped: {json.dumps(skipped)[:300]}"
	return None


def render_case(c, r_object, out):
	d = out / c["group"]
	d.mkdir(parents=True, exist_ok=True)
	png = d / f"{c['key']}.png"
	script = d / f"{c['key']}.luau"
	ctx, place = r_object_side(c)
	text = r_object_script(c, ctx)
	# The client sets Camera.FieldOfView, while --camera draws the value as given.
	cam = {"mode": "lookAt", **c["camera"]}
	cam["fov"] = min(max(cam["fov"], 1.0), 120.0)
	vdir = d / c["key"]
	args = ["--camera", json.dumps(cam), "--size", f"{c['size'][0]}x{c['size'][1]}@1", "--quality", str(c["quality"])]
	if c.get("time") is not None:
		args += ["--time", repr(c["time"])]
	args += lighting_sets(c)
	# r-object's side of a case is not all in its key (the script's chrome, the playback sets), so a frame is drawn again
	# when what r-object would be given now differs from what it was given then
	given = d / f"{c['key']}.given.json"
	now = {"script": text, "args": args, "place": place or ""}
	env = r_object_env(c)
	if c.get("gui"):
		now["r_interface"] = [env["R_OBJECT_R_INTERFACE"], env["R_INTERFACE_BIN"]]
	if png.exists() and given.exists() and json.loads(given.read_text(encoding="utf-8")) == now:
		return c, None
	for old in (png, given, d / f"{c['key']}.errors.json"):
		old.unlink(missing_ok=True)
	script.write_text(text, encoding="utf-8")
	cmd = [r_object, "render", str(script), *args, "--out", str(vdir), "--json"]
	if place:
		(d / f"{c['key']}.materials.rbxlx").write_text(place, encoding="utf-8")
		cmd += ["--materials-from", str(d / f"{c['key']}.materials.rbxlx")]
	p = subprocess.run(cmd, capture_output=True, text=True, encoding="utf-8", errors="replace", env=env)
	(d / f"{c['key']}.log").write_text(p.stdout + "\n" + p.stderr, encoding="utf-8")
	try:
		res = json.loads(p.stdout.strip().splitlines()[-1])
		wrong = gui_mismatch(c, res.get("guis") or {})
		if wrong:
			return c, wrong
		view = Path(res["views"][0]["file"])
		view = view if view.is_absolute() else Path(res.get("out", vdir)).parent / view
		if not view.exists():
			view = vdir / view.name
		script_errors = (res.get("script") or {}).get("errors") or []
		shutil.copyfile(view, png)
		if script_errors:
			(d / f"{c['key']}.errors.json").write_text(json.dumps(script_errors, indent=1))
		given.write_text(json.dumps(now), encoding="utf-8")
		return c, None
	except Exception as err:  # noqa: BLE001 - r-object's failure is the case's result
		return c, f"r-object failed ({p.returncode}): {(p.stderr or p.stdout)[-400:]}"


# --- exclusive sessions ----------------------------------------------------------------------------------------
# A board takes every core and the GPU for minutes, which spoils a timing another session holds the machine for. So render
# waits while the capture machine's session queue says one runs: before it starts, and between its cases.

EXCLUSIVE_EVERY_S = 5  # how old a status may be
EXCLUSIVE_CAP_S = 20 * 60  # the longest wait for one session


def session_queue():
	"""The session queue's script, from machine.json; None without one."""
	if MACHINE.get("sessionQueue"):
		return MACHINE["sessionQueue"]
	return None


def exclusive_sessions():
	"""The sessions that have a lane of the queue to themselves, each as (its process, its name); none when the queue cannot
	be read."""
	script = session_queue()
	if not script:
		return []
	try:
		status = subprocess.run(["node", script, "status", "--json"], capture_output=True, text=True, encoding="utf-8", timeout=30)
		holders = [lane.get("holder") for lane in json.loads(status.stdout)["kinds"].values()]
		return [(holder.get("pid"), holder.get("who") or "a session") for holder in holders if holder and holder.get("shared") is False]
	except (OSError, subprocess.SubprocessError, ValueError, KeyError, TypeError, AttributeError):
		return []


class ExclusiveGate:
	"""Holds every case back while an exclusive session runs. BOARD_WAIT_EXCLUSIVE=0 turns it off, and a board started inside
	a session never waits for that session: the queue names its holder to the session's command (AV_SESSION_LEASE_<KIND>,
	"<pid>:<lock file>"), and one started inside a session that names none (AV_SESSION_DRAIN alone) waits for nothing."""

	def __init__(self, read=exclusive_sessions, sleep=time.sleep, clock=time.monotonic, env=os.environ):
		self.sleep, self.clock = sleep, clock
		inside = {value.split(":", 1)[0] for key, value in env.items() if key.startswith("AV_SESSION_LEASE_")}
		self.read = lambda: next((session for session in read() if str(session[0]) not in inside), None)
		self.off = env.get("BOARD_WAIT_EXCLUSIVE") == "0" or (bool(env.get("AV_SESSION_DRAIN")) and not inside)
		self.lock = threading.Lock()
		self.looked = None
		self.outwaited = None

	def wait(self):
		if self.off:
			return
		# (the first case to find a session waits with the lock held, and the others behind it)
		with self.lock:
			if self.looked is not None and self.clock() - self.looked < EXCLUSIVE_EVERY_S:
				return
			since, session = self.clock(), self.read()
			if session and session != self.outwaited:
				log(f"board: waiting for the exclusive session '{session[1]}' to end")
			while session and session != self.outwaited:
				if self.clock() - since >= EXCLUSIVE_CAP_S:
					log(f"board: warning: '{session[1]}' still runs after {EXCLUSIVE_CAP_S // 60} min; drawing beside it")
					self.outwaited = session
					break
				self.sleep(EXCLUSIVE_EVERY_S)
				session = self.read()
			self.looked = self.clock()


def cmd_render(a):
	gate = ExclusiveGate()
	gate.wait()
	out = run_dir(a.run)
	cases = all_cases(a.groups, a.per_group)
	if a.limit:
		cases = cases[: a.limit]
	fails = {}
	t0 = time.time()
	with futures.ThreadPoolExecutor(max_workers=a.parallel) as pool:
		def draw(c):
			gate.wait()
			return render_case(c, a.r_object, out)

		for c, err in pool.map(draw, cases):
			if err:
				fails[f"{c['group']}/{c['name']}"] = err
				log(f"board: {c['group']}/{c['name']}: {err}")
	(out / "render-failures.json").write_text(json.dumps(fails, indent=1))
	log(f"board: rendered {len(cases)} cases in {time.time() - t0:.0f} s, {len(fails)} failed")


# The frame paths the parity page takes (tools/parity-page/render.mjs FRAME_SRC)
FRAME_SRC = re.compile(r"(?:[A-Za-z0-9][A-Za-z0-9_.-]*/)*[A-Za-z0-9][A-Za-z0-9_.-]*\.(?:webp|png|jpg)")


def cmd_check(a):
	"""Refuses a board.json whose frames are not here: CI runs this before it builds the page."""
	board = json.loads((HERE / "board.json").read_text(encoding="utf-8"))
	frames = HERE / "frames"
	absent = [f["src"] for r in board["cases"] for f in r.get("frames", []) if not (frames / f["src"]).is_file()]
	if absent:
		raise SystemExit(f"board: {len(absent)} frames board.json names are not in tools/board/frames: {absent[:5]}")
	bad = [f["src"] for r in board["cases"] for f in r.get("frames", []) if not FRAME_SRC.fullmatch(f["src"])]
	if bad:
		raise SystemExit(f"board: {len(bad)} frame paths the parity page refuses: {bad[:5]}")
	stale = [r for r in board["cases"] if r["status"] == "stale"]
	wrong = [f"{r['group']}/{r['name']}" for r in stale if r.get("frames") or not r.get("reason")]
	if wrong:
		raise SystemExit(f"board: {len(wrong)} stale scenes keep pictures that don't match them, or give no reason: {wrong[:5]}")
	print(f"board: board.json has {len(board['cases'])} scenes, measured {board['measured'][:10]}, {len(stale)} of them stale, and their frames")


def cmd_list(a):
	n = 0
	for gid, title, cases in load_groups(a.groups):
		log(f"{gid:24s} {len(cases):4d} cases  ({title})")
		n += len(cases)
	log(f"{'all':24s} {n:4d} cases")


def main():
	p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
	sub = p.add_subparsers(dest="cmd", required=True)
	for name in ("list", "render", "check"):
		s = sub.add_parser(name)
		s.add_argument("--groups", type=lambda v: set(v.split(",")), default=None)
		s.add_argument("--limit", type=int, default=0)
		s.add_argument("--per-group", type=int, default=0, help="only every k-th case of each group, this many")
		s.add_argument("--run", default="main")
		if name == "render":
			s.add_argument("--r-object", required=True)
			s.add_argument("--parallel", type=int, default=2)
	a = p.parse_args()
	{"list": cmd_list, "render": cmd_render, "check": cmd_check}[a.cmd](a)


if __name__ == "__main__":
	main()
