#!/usr/bin/env python3
"""What Roblox's API reference documents about r-object's subject, as the cases of the parity page's Documented
category (tools/parity-page/collect.mjs, README.md here).

  python tools/parity-page/documented.py <creator-docs checkout> > tools/parity-page/documented.json

Reads the reference pages of github.com/Roblox/creator-docs (content/en-us/reference/engine) and lists, by area, every
property of the classes r-object draws that changes the picture, every item of the enums those properties take, and
the methods that change what is drawn. Each is a case: it matches only when a test of a documented test module (README.md "Adding a test module") quotes it
and passes, the test's expected value coming from the docs or a Studio recording. One with no such test is a miss, as
are the Studio recordings still to be made (probes.json here), each listed with its probe. Rerun this when the docs
move on, and commit the result.
"""
import html
import json
import re
import subprocess
import sys
from pathlib import Path

import yaml

URL = "https://create.roblox.com/docs/reference/engine"

# (area id, area name, [(class, properties)]): properties None takes every property the class itself documents
# (not deprecated, not inherited) but those in SKIP; a list takes those alone.
AREAS = [
	("parts", "Parts and shapes", [
		("BasePart", ["BrickColor", "CastShadow", "CFrame", "Color", "LocalTransparencyModifier", "Reflectance", "Size", "Transparency", "TopSurface", "BottomSurface", "FrontSurface", "BackSurface", "LeftSurface", "RightSurface"]),
		("Part", None), ("WedgePart", None), ("CornerWedgePart", None), ("TrussPart", None),
	]),
	("materials", "Materials", [("BasePart", ["Material", "MaterialVariant"]), ("MaterialService", None), ("MaterialVariant", None)]),
	("meshes", "Meshes and unions", [
		("MeshPart", None), ("DataModelMesh", None), ("FileMesh", None), ("SpecialMesh", None), ("BevelMesh", None),
		("BlockMesh", None), ("CylinderMesh", None), ("PartOperation", None), ("UnionOperation", None),
		("NegateOperation", None), ("IntersectOperation", None), ("CharacterMesh", None),
	]),
	("surfaces", "Decals, textures and surface appearance", [
		("FaceInstance", None), ("Decal", None), ("Texture", None), ("SurfaceAppearance", None),
	]),
	("lighting", "Lighting", [("Lighting", None)]),
	("lights", "Light sources", [("Light", None), ("PointLight", None), ("SpotLight", None), ("SurfaceLight", None)]),
	("sky", "Sky, atmosphere and clouds", [("Sky", None), ("Atmosphere", None), ("Clouds", None)]),
	("post", "Post effects", [
		("PostEffect", None), ("BloomEffect", None), ("BlurEffect", None), ("ColorCorrectionEffect", None),
		("ColorGradingEffect", None), ("DepthOfFieldEffect", None), ("SunRaysEffect", None),
	]),
	("adornments", "Highlight, selection and adornments", [
		("Highlight", None), ("GuiBase3d", None), ("PVAdornment", None), ("PartAdornment", None), ("InstanceAdornment", None),
		("SelectionBox", None), ("SelectionSphere", None), ("SurfaceSelection", None), ("HandleAdornment", None),
		("BoxHandleAdornment", None), ("ConeHandleAdornment", None), ("CylinderHandleAdornment", None),
		("SphereHandleAdornment", None), ("PyramidHandleAdornment", None), ("LineHandleAdornment", None),
		("ImageHandleAdornment", None), ("WireframeHandleAdornment", None), ("HandlesBase", None), ("Handles", None),
		("ArcHandles", None), ("SelectionLasso", None), ("SelectionPartLasso", None), ("SelectionPointLasso", None),
	]),
	("vfx", "Beams, trails and particles", [("Attachment", ["Visible"]), ("Beam", None), ("Trail", None), ("ParticleEmitter", None)]),
	("effects", "Fire, smoke, sparkles and explosions", [
		("Fire", None), ("Smoke", None), ("Sparkles", None), ("Explosion", ["BlastRadius", "Position", "Visible"]),
		("ForceField", ["Visible"]),
	]),
	("terrain", "Terrain and water", [("Terrain", None), ("TerrainDetail", None)]),
	("camera", "Camera", [("Camera", None)]),
	("world-gui", "Billboards and surface GUIs in the world", [
		("SurfaceGuiBase", ["Active", "Adornee", "Face"]),
		("BillboardGui", ["Active", "Adornee", "AlwaysOnTop", "Brightness", "ClipsDescendants", "CurrentDistance", "DistanceLowerLimit",
			"DistanceStep", "DistanceUpperLimit", "ExtentsOffset", "ExtentsOffsetWorldSpace", "LightInfluence", "MaxDistance",
			"PlayerToHideFrom", "Size", "SizeOffset", "StudsOffset", "StudsOffsetWorldSpace"]),
		("SurfaceGui", ["AlwaysOnTop", "Brightness", "CanvasSize", "ClipsDescendants", "LightInfluence", "MaxDistance", "PixelsPerStud",
			"SizingMode", "ToolPunchThroughDistance", "ZOffset"]),
		# (r-object draws the world inside a ViewportFrame and r-interface draws the frame around it)
		("ViewportFrame", ["Ambient", "LightColor", "LightDirection"]),
		# (the name and health bar a client draws over a humanoid's head: r-object draws them, r-engine owns the properties)
		("Humanoid", ["DisplayDistanceType", "HealthDisplayDistance", "NameDisplayDistance", "NameOcclusion"]),
	]),
]

# Properties that do not change the picture, or that a later one documents in their place
SKIP = {
	"Camera": {"CameraSubject", "CameraType", "HeadLocked", "HeadScale", "VRTiltAndRollEnabled", "ViewportSize"},
	"Terrain": {"MaxExtents"},
	"MeshPart": {"HasJointOffset", "JointOffset", "HasSkinnedMesh"},
	"PartOperation": {"TriangleCount"},
	"SelectionLasso": {"Humanoid"},
}
# Deprecated properties that still change what Studio draws in a saved place
KEEP_DEPRECATED = {("Lighting", "Technology"), ("Lighting", "Outlines")}

# Methods that change what is drawn
METHODS = {
	"ParticleEmitter": ["Emit", "Clear"],
	"Trail": ["Clear"],
	"Beam": ["SetTextureOffset"],
	"Terrain": ["SetMaterialColor", "GetMaterialColor"],
	"MaterialService": ["GetMaterialVariant", "GetBaseMaterialOverride", "SetBaseMaterialOverride"],
}

# Enum properties whose items are cases of their own: each item looks different
ENUM_ITEMS = {
	("BasePart", "Material"), ("BasePart", "TopSurface"), ("Part", "Shape"), ("TrussPart", "Style"), ("MeshPart", "RenderFidelity"),
	("SpecialMesh", "MeshType"), ("PartOperation", "RenderFidelity"), ("FaceInstance", "Face"), ("SurfaceAppearance", "AlphaMode"),
	("SurfaceAppearance", "ResampleMode"), ("Lighting", "Technology"), ("Lighting", "LightingStyle"), ("SurfaceLight", "Face"),
	("SpotLight", "Face"), ("Highlight", "DepthMode"), ("HandleAdornment", "AdornCullingMode"), ("Beam", "TextureMode"),
	("Trail", "TextureMode"), ("ParticleEmitter", "Orientation"), ("ParticleEmitter", "Shape"), ("ParticleEmitter", "ShapeStyle"),
	("ParticleEmitter", "ShapeInOut"), ("ParticleEmitter", "FlipbookLayout"), ("ParticleEmitter", "FlipbookMode"),
	("ParticleEmitter", "EmissionDirection"), ("Camera", "FieldOfViewMode"), ("MaterialVariant", "BaseMaterial"),
	("MaterialVariant", "MaterialPattern"), ("ColorGradingEffect", "TonemapperPreset"), ("Handles", "Style"),
	("SurfaceGui", "SizingMode"), ("SurfaceGuiBase", "Face"),
	("Humanoid", "DisplayDistanceType"), ("Humanoid", "NameOcclusion"),
}

# Terrain draws these materials (Terrain page and the "Terrain" guide's material list)
TERRAIN_MATERIALS = ["Asphalt", "Basalt", "Brick", "Cobblestone", "Concrete", "CrackedLava", "Glacier", "Grass", "Ground", "Ice",
	"LeafyGrass", "Limestone", "Mud", "Pavement", "Rock", "Salt", "Sand", "Sandstone", "Slate", "Snow", "WoodPlanks", "Water"]


# Guides whose sentences state how things look, by area
GUIDES = {
	"parts": ["parts/index.md"],
	"materials": ["parts/materials.md"],
	"meshes": ["parts/meshes.md", "parts/solid-modeling.md"],
	"surfaces": ["parts/textures-decals.md"],
	"lighting": ["environment/lighting.md"],
	"lights": ["effects/light-sources.md"],
	"sky": ["environment/atmosphere.md", "environment/clouds.md", "environment/skybox.md"],
	"post": ["environment/post-processing-effects.md"],
	"adornments": ["effects/highlighting.md"],
	"vfx": ["effects/beams.md", "effects/trails.md", "effects/particle-emitters.md"],
	"terrain": ["parts/terrain.md", "parts/custom-terrain-materials.md"],
}

# A sentence states a rule of the picture when it names a limit, a default or what shows, and is not about Studio's
# editor (clicking, menus, windows)
RULE = re.compile(r"\b(defaults? (?:to|value|is|of)|by default|range[sd]? (?:from|between|of|is)|between -?\d|clamp|maximum|minimum|"
	r"at most|at least|exceed|capped|limit|only (?:render|appear|visible|work|appl|affect|show)|ignored|no effect|"
	r"(?:not|never|stops?) (?:render|be visible|visible|shown|show|appear|cast|affect|draw)|invisible|fully (?:transparent|opaque)|"
	r"renders?\b|rendered|glow|shadows?\b|reflect|blend|fades?\b|tint|brighter|darker|faces? the camera|repeats?\b|tiles?\b|"
	r"stretch|degrees|studs\b|pixels?\b|per second|percent|%)", re.I)
EDITOR = re.compile(r"\b(click|Explorer|Properties window|toolbar|menu|drag|hover|Toolbox|Asset Manager|upload|import|keyboard|"
	r"press|tutorial|plugin|widget|ribbon|tab\b|dialog|Studio's|in Studio|test session|playtest|API\b|Blender|modell?ing application|Creator Store|Marketplace)", re.I)


def plain(text):
	"""Markdown and reference markup as plain words: `Class.Beam.Width0|Width0` -> Width0, [a](b) -> a."""
	text = re.sub(r"`(?:Class|Enum|Datatype|Global|Library)\.([^`|]+)\|([^`]+)`", r"\2", text)
	text = re.sub(r"`(?:Class|Datatype|Global|Library)\.([^`]+)`", r"\1", text)
	text = re.sub(r"`Enum\.([^`]+)`", r"Enum.\1", text)
	text = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", text)
	text = re.sub(r"<[^>]+>", " ", text)
	text = html.unescape(text.replace("`", "").replace("**", ""))
	return re.sub(r"\s+", " ", text).strip()


def sentences(markdown):
	"""The prose sentences of a page that state a rule: paragraphs and list items, no code, tables, headings or HTML."""
	blocks, block, fenced = [], [], False
	item = re.compile(r"^(\d+\.|[-*])\s+")
	for line in markdown.splitlines() + [""]:
		bare = line.strip()
		if bare.startswith("```"):
			fenced = not fenced
			continue
		if fenced:
			continue
		if not bare or bare.startswith(("#", "|", "<", "!", "---")) or item.match(bare):
			if block:
				blocks.append(" ".join(block))
			block = [item.sub("", bare)] if item.match(bare) else []
			continue
		block.append(bare)
	found = []
	for para in blocks:
		for sentence in re.split(r"(?<=[.!?])\s+(?=[A-Z0-9\"(])", plain(para)):
			if 25 <= len(sentence) <= 400 and sentence.endswith((".", "!")) and RULE.search(sentence) and not EDITOR.search(sentence):
				found.append(sentence)
	return found


def words(text):
	return re.findall(r"[a-z0-9]+", text.lower())


def load(root, kind, name):
	path = root / kind / f"{name}.yaml"
	return yaml.safe_load(path.read_text(encoding="utf-8")) if path.exists() else None


def enum_items(root, name):
	page = load(root, "enums", name)
	if not page:
		raise SystemExit(f"documented: the docs have no page for the enum {name}, whose items the list should hold: was it renamed?")
	return [i["name"] for i in page["items"] if not i.get("deprecation_message") and "NotBrowsable" not in (i.get("tags") or [])]


def main(checkout):
	checkout = Path(checkout)
	root = checkout / "content/en-us/reference/engine"
	commit = subprocess.run(["git", "-C", str(checkout), "rev-parse", "HEAD"], capture_output=True, text=True, check=True).stdout.strip()
	studio = (root / "STUDIO_VERSION").read_text(encoding="utf-8").strip() if (root / "STUDIO_VERSION").exists() else None
	areas = []
	for area, title, classes in AREAS:
		cases, seen = [], set()

		def add(name, url, kind, quote=None):
			if name not in seen:
				seen.add(name)
				cases.append({"name": name, "kind": kind, "url": url, **({"quote": " ".join(words(quote))} if quote else {})})

		def statements(subject, text, url):
			for sentence in sentences(text or ""):
				short = sentence if len(sentence) <= 160 else sentence[:157].rsplit(" ", 1)[0] + "..."
				add(f"{subject}: {short}", url, "documented rule", sentence)

		for cls, wanted in classes:
			page = load(root, "classes", cls)
			if page is None:
				raise SystemExit(f"documented: no reference page for {cls}")
			props = {p["name"].split(".", 1)[1]: p for p in page.get("properties", [])}
			names = wanted if wanted is not None else [
				n for n, p in props.items()
				if (not p.get("deprecation_message") or (cls, n) in KEEP_DEPRECATED) and n not in SKIP.get(cls, set())
			]
			for n in names:
				p = props.get(n)
				if p is None:
					raise SystemExit(f"documented: {cls}.{n} is not on its reference page")
				url = f"{URL}/classes/{cls}#{n}"
				add(f"{cls}.{n}", url, "property")
				statements(f"{cls}.{n}", (p.get("summary") or "") + "\n\n" + (p.get("description") or ""), url)
				enum = p["type"]
				if (cls, n) == ("BasePart", "Material"):
					# (each material in both generations: MaterialService.Use2022Materials)
					for item in enum_items(root, "Material"):
						for generation in ("2022", "pre-2022"):
							add(f"Material.{item} ({generation} materials)", f"{URL}/enums/Material", "enum item")
				elif (cls, n) == ("BasePart", "TopSurface"):
					# (one set for the six faces' surface types)
					for item in enum_items(root, enum):
						add(f"SurfaceType.{item}", f"{URL}/enums/{enum}", "enum item")
				elif (cls, n) in ENUM_ITEMS:
					for item in enum_items(root, enum):
						add(f"{enum}.{item} ({cls}.{n})", f"{URL}/enums/{enum}", "enum item")
			for m in METHODS.get(cls, []):
				methods = {x["name"].replace(":", ".").split(".")[-1] for x in page.get("methods", [])}
				if m not in methods:
					raise SystemExit(f"documented: {cls}:{m} is not on its reference page")
				add(f"{cls}:{m}()", f"{URL}/classes/{cls}#{m}", "method")
				method = next(x for x in page["methods"] if x["name"].replace(":", ".").split(".")[-1] == m)
				statements(f"{cls}:{m}()", method.get("description"), f"{URL}/classes/{cls}#{m}")
			if wanted is None:
				statements(cls, page.get("description"), f"{URL}/classes/{cls}")
		if area == "terrain":
			for item in TERRAIN_MATERIALS:
				add(f"Terrain material {item}", f"{URL}/enums/Material", "enum item")
		for guide in GUIDES.get(area, []):
			text = re.sub(r"^---.*?---", "", (checkout / "content/en-us" / guide).read_text(encoding="utf-8"), count=1, flags=re.S)
			statements(guide.removesuffix(".md"), text, f"https://create.roblox.com/docs/{guide.removesuffix('.md')}")
		areas.append({"id": area, "name": title, "cases": cases})
	out = {
		"source": {"repo": "github.com/Roblox/creator-docs", "commit": commit, "studio": studio},
		"areas": areas,
	}
	sys.stdout.reconfigure(newline="\n")
	sys.stdout.write(json.dumps(out, indent="\t") + "\n")


if __name__ == "__main__":
	if len(sys.argv) != 2:
		raise SystemExit(__doc__)
	main(sys.argv[1])
