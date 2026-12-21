"""Rendering tricks: parts that are hidden but still cast a shadow, lights with a negative Brightness, faces and decals with
colours and transparencies outside 0-1, decals seen from behind, SelectionBox, SelectionSphere and SurfaceSelection set up
in the ways places use them, and Neon, Glass and ForceField with odd colours and transparencies."""

from kit import c3, camera, case, cf, e, floor, inst, lighting, part, ref, v3

TITLE = "Rendering tricks"
ORDER = 49

SHADOW_VIEW = camera((6, 7, 9), (0, 0.5, 0), 55)
LIGHT_VIEW = camera((7, 6, 9), (0, 1, 0), 55)
ADORN_VIEW = camera((5, 4, 7), (0, 1.5, 0), 50)
BALL_VIEW = camera((0, 3, 8), (0, 2, 0), 45)
HEAD = camera((0, 4.7, -3.2), (0, 4.5, 0), 40)
NIGHT = lighting(ClockTime=0, OutdoorAmbient=c3(0.05, 0.05, 0.06), Ambient=c3(0.02, 0.02, 0.02), Brightness=0)
FACE = "rbxasset://textures/face.png"
GRID = "rbxasset://textures/SurfacesDefault.png"
CIRCLE = "rbxasset://textures/whiteCircle.png"
WHITE = [["HeadColor3", c3(0.95, 0.95, 0.95)], ["TorsoColor3", c3(0.95, 0.95, 0.95)], ["LeftArmColor3", c3(0.95, 0.95, 0.95)],
	["RightArmColor3", c3(0.95, 0.95, 0.95)], ["LeftLegColor3", c3(0.95, 0.95, 0.95)], ["RightLegColor3", c3(0.95, 0.95, 0.95)]]


def caster(children=None, **props):
	"""A 2-stud block floating 2.5 studs up: whether it shows and whether its shadow does are apart in the picture."""
	base = {"Size": v3(2, 2, 2), "CFrame": cf(0, 3.5, 0, 0, 20, 0)}
	base.update(props)
	return part(children=children, **base)


def slab(**props):
	"""A plate lying on the floor: hidden, it shows only as the shadow it casts on the floor under it."""
	base = {"Size": v3(3, 0.4, 3), "CFrame": cf(2.5, 0.2, 1.5)}
	base.update(props)
	return part(**base)


def shadow_cases():
	out = []
	for name, props in [("t-0.98", {"Transparency": 0.98}), ("t-0.99", {"Transparency": 0.99}), ("t-0.999", {"Transparency": 0.999}),
			("t-1", {"Transparency": 1}), ("t-neg-0.5", {"Transparency": -0.5}), ("t-neg-1", {"Transparency": -1}),
			("t-neg-10", {"Transparency": -10}), ("t-1.5", {"Transparency": 1.5}), ("t-2", {"Transparency": 2}),
			("ltm-1", {"LocalTransparencyModifier": 1}), ("ltm-0.5", {"LocalTransparencyModifier": 0.5}),
			("forcefield-grey", {"Material": e("Material.ForceField")}),
			("forcefield-black", {"Material": e("Material.ForceField"), "Color": c3(0, 0, 0)}),
			("forcefield-white", {"Material": e("Material.ForceField"), "Color": c3(1, 1, 1)}),
			("forcefield-t-0.5", {"Material": e("Material.ForceField"), "Transparency": 0.5}),
			("forcefield-t-0.99", {"Material": e("Material.ForceField"), "Transparency": 0.99}),
			("forcefield-t-1", {"Material": e("Material.ForceField"), "Transparency": 1}),
			("forcefield-t-neg-1", {"Material": e("Material.ForceField"), "Transparency": -1}),
			("glass-t-0.99", {"Material": e("Material.Glass"), "Transparency": 0.99}),
			("glass-t-1", {"Material": e("Material.Glass"), "Transparency": 1}),
			("neon-t-0.99", {"Material": e("Material.Neon"), "Transparency": 0.99}),
			("neon-t-neg-1", {"Material": e("Material.Neon"), "Transparency": -1})]:
		out.append(case(f"caster-{name}", world=[floor(), caster(**props), slab(**props)], cam=SHADOW_VIEW))
	for name, kid in [("decal", inst("Decal", {"Face": e("NormalId.Top"), "Texture": FACE})),
			("decal-t-1", inst("Decal", {"Face": e("NormalId.Top"), "Texture": FACE, "Transparency": 1})),
			("texture", inst("Texture", {"Face": e("NormalId.Top"), "Texture": GRID})),
			("decal-no-image", inst("Decal", {"Face": e("NormalId.Top")}))]:
		out.append(case(f"caster-t-1-with-{name}", world=[floor(), caster(children=[kid], Transparency=1),
			slab(Transparency=1, children=[kid])], cam=SHADOW_VIEW))
	for name, value in (("nan", "nan"), ("inf", "inf"), ("neg-inf", "-inf")):
		out.append(case(f"caster-t-{name}", scene="tricks", world=[floor(), caster(id_="C"), slab(id_="S")], cam=SHADOW_VIEW,
			special=[["C", "Transparency", value], ["S", "Transparency", value]]))
	out.append(case("caster-ltm-nan", scene="tricks", world=[floor(), caster(id_="C"), slab(id_="S")], cam=SHADOW_VIEW,
		special=[["C", "LocalTransparencyModifier", "nan"], ["S", "LocalTransparencyModifier", "nan"]]))
	# follow-ups (12-19, from the Edit takes): what a hidden part's decals and textures cast
	for name, kid, props in [
			("decal-bottom", inst("Decal", {"Face": e("NormalId.Bottom"), "Texture": FACE}), {"Transparency": 1}),
			("texture-bottom", inst("Texture", {"Face": e("NormalId.Bottom"), "Texture": GRID}), {"Transparency": 1}),
			("texture-t-0.5", inst("Texture", {"Face": e("NormalId.Top"), "Texture": GRID, "Transparency": 0.5}), {"Transparency": 1}),
			("texture-t-0.9", inst("Texture", {"Face": e("NormalId.Top"), "Texture": GRID, "Transparency": 0.9}), {"Transparency": 1}),
			("circle-decal", inst("Decal", {"Face": e("NormalId.Top"), "Texture": CIRCLE}), {"Transparency": 1}),
			("circle-decal-part-t-0.5", inst("Decal", {"Face": e("NormalId.Top"), "Texture": CIRCLE}), {"Transparency": 0.5}),
			("circle-decal-part-t-0.8", inst("Decal", {"Face": e("NormalId.Top"), "Texture": CIRCLE}), {"Transparency": 0.8}),
			("circle-decal-castshadow-off", inst("Decal", {"Face": e("NormalId.Top"), "Texture": CIRCLE}),
				{"Transparency": 1, "CastShadow": False})]:
		out.append(case(f"caster-hidden-{name}", world=[floor(), caster(children=[kid], **props), slab(children=[kid], **props)],
			cam=SHADOW_VIEW))
	# a hidden caster beside a wall the sun lights, as under the bunting
	out.append(case("caster-t-1-decal-by-wall", world=[floor(), part(Size=v3(10, 6, 0.5), CFrame=cf(0, 3, -3), Color=c3(0.12, 0.14, 0.18)),
		part(Size=v3(3, 1, 0.1), CFrame=cf(0, 3.5, -1.5), Transparency=1, children=[inst("Decal", {"Face": e("NormalId.Back"),
		"Texture": CIRCLE, "Color3": c3(1, 0.5, 0.1)})])], cam=camera((3, 3, 8), (0, 3, -2), 55)))
	return out


def lamp(light, at=(0, 6, 0)):
	"""A grey panel overhead, with the light on it."""
	return part(Size=v3(3, 0.4, 1.5), CFrame=cf(*at), Color=c3(0.75, 0.75, 0.75), children=[light])


def light_cases():
	out = []
	world = [floor(), part(Size=v3(1, 3, 1), CFrame=cf(1.5, 1.5, -1))]
	for b in (-1, -5, -100):
		for sh in (False, True):
			out.append(case(f"spot-brightness-{b}-shadows-{sh}", world=world + [lamp(inst("SpotLight", {"Range": 14, "Brightness": b,
				"Angle": 60, "Face": e("NormalId.Bottom"), "Shadows": sh}))], cam=LIGHT_VIEW))
	out.append(case("point-brightness--5", world=world + [lamp(inst("PointLight", {"Range": 10, "Brightness": -5}), (0, 3, 0))],
		cam=LIGHT_VIEW))
	out.append(case("surface-brightness--5", world=world + [lamp(inst("SurfaceLight", {"Range": 12, "Brightness": -5, "Angle": 90,
		"Face": e("NormalId.Bottom")}))], cam=LIGHT_VIEW))
	out.append(case("spot-brightness--5-night", world=world + [lamp(inst("PointLight", {"Range": 12, "Brightness": 2}), (3, 3, 2)),
		lamp(inst("SpotLight", {"Range": 14, "Brightness": -5, "Angle": 60, "Face": e("NormalId.Bottom")}))], cam=LIGHT_VIEW, light=NIGHT))
	for b in (1e4, 1e8, 1e20, 1e38):
		out.append(case(f"spot-brightness-{b:g}", world=world + [lamp(inst("SpotLight", {"Range": 14, "Brightness": b, "Angle": 60,
			"Face": e("NormalId.Bottom")}))], cam=LIGHT_VIEW))
	for name, value in (("nan", "nan"), ("inf", "inf"), ("neg-inf", "-inf")):
		out.append(case(f"spot-brightness-{name}", scene="tricks", world=world + [lamp(inst("SpotLight", {"Range": 14, "Brightness": 5,
			"Angle": 60, "Face": e("NormalId.Bottom")}, id_="L"))], cam=LIGHT_VIEW, special=[["L", "Brightness", value]]))
	out.append(case("point-brightness-inf", scene="tricks", world=world + [lamp(inst("PointLight", {"Range": 8, "Brightness": 5},
		id_="L"), (0, 3, 0))], cam=LIGHT_VIEW, special=[["L", "Brightness", "inf"]]))
	out.append(case("surface-brightness-inf", scene="tricks", world=world + [lamp(inst("SurfaceLight", {"Range": 12, "Brightness": 5,
		"Angle": 90, "Face": e("NormalId.Bottom")}, id_="L"))], cam=LIGHT_VIEW, special=[["L", "Brightness", "inf"]]))
	out.append(case("spot-color-huge", world=world + [lamp(inst("SpotLight", {"Range": 14, "Brightness": 5, "Angle": 60,
		"Face": e("NormalId.Bottom"), "Color": c3(1e30, 1e30, 1e30)}))], cam=LIGHT_VIEW))
	for b in (100, 300, 1000, 3000):
		out.append(case(f"spot-brightness-cap-{b}", world=world + [lamp(inst("SpotLight", {"Range": 14, "Brightness": b, "Angle": 60,
			"Face": e("NormalId.Bottom")}))], cam=LIGHT_VIEW))
	for name, col, extra in [("one-channel", c3(1, -1, 1), {}), ("tiny-negative", c3(-0.001, 1, 1), {}),
			("huge-one-channel", c3(1e30, 1, 1), {}), ("negative-shadows", c3(-1, -1, -1), {"Shadows": True}),
			("negative-dim", c3(-1, -1, -1), {"Brightness": 0.05})]:
		out.append(case(f"spot-color-{name}", world=world + [lamp(inst("SpotLight", {"Range": 14, "Brightness": 5, "Angle": 60,
			"Face": e("NormalId.Bottom"), "Color": col, **extra}))], cam=LIGHT_VIEW))
	out.append(case("point-color-negative", world=world + [lamp(inst("PointLight", {"Range": 8, "Brightness": 2,
		"Color": c3(-1, -1, -1)}), (0, 3, 0))], cam=LIGHT_VIEW))
	out.append(case("surface-color-negative", world=world + [lamp(inst("SurfaceLight", {"Range": 12, "Brightness": 2, "Angle": 90,
		"Face": e("NormalId.Bottom"), "Color": c3(-1, -1, -1)}))], cam=LIGHT_VIEW))
	out.append(case("spot-color-negative", world=world + [lamp(inst("SpotLight", {"Range": 14, "Brightness": 5, "Angle": 60,
		"Face": e("NormalId.Bottom"), "Color": c3(-1, -1, -1)}))], cam=LIGHT_VIEW))
	return out


def rig(**spec):
	out = {"type": "R6", "at": [0, 0, 0], "colors": WHITE}
	out.update(spec)
	return out


def face_cases():
	out = []
	for name, props in [("plain", []), ("color-black", [["Color3", c3(0, 0, 0)]]), ("color-5", [["Color3", c3(5, 5, 5)]]),
			("color-red-5", [["Color3", c3(5, 0, 0)]]), ("color-neg", [["Color3", c3(-1, -1, -1)]]),
			("t-neg-1", [["Transparency", -1]]), ("t-2", [["Transparency", 2]])]:
		out.append(case(f"R6-face-{name}", scene="avatar", world=[floor()], rigs=[rig(faceProps=props)], cam=HEAD))
	def plate(kids, t=0):
		return part(Size=v3(4, 3, 0.2), CFrame=cf(0, 2, 0), Color=c3(0.15, 0.17, 0.2), Transparency=t, children=kids)

	front, back = camera((1, 2.5, -7), (0, 2, 0)), camera((1, 2.5, 7), (0, 2, 0))
	for t in (0, 1):
		for side, cam in (("front", front), ("back", back)):
			out.append(case(f"decal-plate-t-{t}-from-{side}", world=[floor(), plate([inst("Decal", {"Face": e("NormalId.Front"),
				"Texture": FACE})], t)], cam=cam))
	for v in (1, 2, 4, 20):
		out.append(case(f"decal-color-{v}", world=[floor(), plate([inst("Decal", {"Face": e("NormalId.Back"), "Texture": CIRCLE,
			"Color3": c3(v, v * 0.5, v * 0.1)})])], cam=camera((1, 2.5, 7), (0, 2, 0))))
	out.append(case("decal-no-image-on-dark", world=[floor(), plate([inst("Decal", {"Face": e("NormalId.Back"),
		"Texture": "rbxassetid://0"})])], cam=camera((1, 2.5, 7), (0, 2, 0))))
	return out


def box(at, id_):
	return part(Size=v3(3, 1, 1.5), CFrame=cf(*at), Color=c3(0.85, 0.85, 0.85), id_=id_)


def adorn_cases():
	out = []
	blue = c3(0.05, 0.4, 0.75)
	sel = lambda **p: inst("SelectionBox", {"Adornee": ref("T"), "Color3": blue, "LineThickness": 0.15, **p})
	out.append(case("selbox-thick", world=[floor(), box((0, 1, 0), "T"), sel()], cam=ADORN_VIEW))
	out.append(case("selbox-no-adornee", world=[floor(), part(Size=v3(3, 1, 1.5), CFrame=cf(0, 1, 0), Color=c3(0.85, 0.85, 0.85),
		children=[inst("SelectionBox", {"Color3": blue, "LineThickness": 0.15})])], cam=ADORN_VIEW))
	for st in (0, 0.5):
		out.append(case(f"selbox-fill-{st}", world=[floor(), box((0, 1, 0), "T"), sel(SurfaceColor3=blue, SurfaceTransparency=st)],
			cam=ADORN_VIEW))
	out.append(case("selbox-stacked", world=[floor(), box((0, 0.5, 0), "A"), box((0, 1.6, 0), "B"),
		inst("SelectionBox", {"Adornee": ref("A"), "Color3": blue, "LineThickness": 0.15}),
		inst("SelectionBox", {"Adornee": ref("B"), "Color3": blue, "LineThickness": 0.15, "SurfaceColor3": blue,
			"SurfaceTransparency": 0})], cam=ADORN_VIEW))
	out.append(case("selbox-model", world=[floor(), inst("Model", {}, [box((0, 0.5, 0), None), box((0, 1.6, 0), None)], id_="T"),
		sel()], cam=ADORN_VIEW))
	out.append(case("selbox-line-transparent", world=[floor(), box((0, 1, 0), "T"), sel(Transparency=0.5, SurfaceColor3=blue,
		SurfaceTransparency=0.5)], cam=ADORN_VIEW))
	ball = part(Shape=e("PartType.Ball"), Size=v3(1.5, 1.5, 1.5), CFrame=cf(0, 1.5, 0), Color=c3(0.85, 0.85, 0.85), id_="T")
	cyan = c3(0, 0.8, 1)
	out.append(case("selsphere-default", world=[floor(), ball, inst("SelectionSphere", {"Adornee": ref("T")})], cam=ADORN_VIEW))
	out.append(case("selsphere-fill-0", world=[floor(), ball, inst("SelectionSphere", {"Adornee": ref("T"), "SurfaceColor3": cyan,
		"SurfaceTransparency": 0, "Color3": cyan})], cam=ADORN_VIEW))
	out.append(case("selsphere-fill-0.5", world=[floor(), ball, inst("SelectionSphere", {"Adornee": ref("T"), "SurfaceColor3": cyan,
		"SurfaceTransparency": 0.5})], cam=ADORN_VIEW))
	for face in ("Top", "Front"):
		out.append(case(f"surfacesel-{face}", world=[floor(), box((0, 1, 0), "T"), inst("SurfaceSelection", {"Adornee": ref("T"),
			"TargetSurface": e(f"NormalId.{face}"), "Color3": blue})], cam=ADORN_VIEW))
	out.append(case("surfacesel-t-1", world=[floor(), box((0, 1, 0), "T"), inst("SurfaceSelection", {"Adornee": ref("T"),
		"TargetSurface": e("NormalId.Top"), "Color3": blue, "Transparency": 1})], cam=ADORN_VIEW))
	for name, props in [("outline-t-0.5", {"Transparency": 0.5}), ("outline-t-0.5-fill-0.5", {"Transparency": 0.5,
			"SurfaceColor3": cyan, "SurfaceTransparency": 0.5})]:
		out.append(case(f"selsphere-{name}", world=[floor(), ball, inst("SelectionSphere", {"Adornee": ref("T"), **props})],
			cam=ADORN_VIEW))
	out.append(case("surfacesel-transparent", world=[floor(), box((0, 1, 0), "T"), inst("SurfaceSelection", {"Adornee": ref("T"),
		"TargetSurface": e("NormalId.Top"), "Color3": blue, "Transparency": 0.5})], cam=ADORN_VIEW))
	return out


def wall():
	kids = [inst("Texture", {"Face": e("NormalId.Front"), "Texture": "rbxasset://textures/grid4.png", "StudsPerTileU": 2,
		"StudsPerTileV": 2})]
	return part(Size=v3(12, 8, 0.4), CFrame=cf(0, 4, -3), Color=c3(0.9, 0.9, 0.9), children=kids)


def material_cases():
	out = []
	for name, props in [("neon-magenta", {"Material": e("Material.Neon"), "Color": c3(1, 0, 1)}),
			("neon-t-0.5", {"Material": e("Material.Neon"), "Color": c3(1, 0, 1), "Transparency": 0.5}),
			("forcefield-magenta", {"Material": e("Material.ForceField"), "Color": c3(1, 0, 1)}),
			("forcefield-purple", {"Material": e("Material.ForceField"), "Color": c3(0.6, 0.2, 1)}),
			("forcefield-red", {"Material": e("Material.ForceField"), "Color": c3(1, 0, 0)}),
			("glass-magenta-t-0.5", {"Material": e("Material.Glass"), "Color": c3(1, 0, 1), "Transparency": 0.5}),
			("glass-t-neg-1", {"Material": e("Material.Glass"), "Color": c3(1, 0, 1), "Transparency": -1})]:
		out.append(case(f"ball-{name}", world=[floor(), wall(), part(Shape=e("PartType.Ball"), Size=v3(2, 2, 2), CFrame=cf(0, 2, 0),
			**props)], cam=BALL_VIEW))
	out.append(case("ball-neon-in-glass", world=[floor(), wall(), part(Shape=e("PartType.Ball"), Size=v3(2.4, 2.4, 2.4),
		CFrame=cf(0, 2, 0), Material=e("Material.Glass"), Transparency=0.6, Color=c3(0.7, 0.8, 1)),
		part(Shape=e("PartType.Ball"), Size=v3(1, 1, 1), CFrame=cf(0, 2, 0), Material=e("Material.Neon"), Color=c3(0.7, 0.2, 1))],
		cam=BALL_VIEW))
	# Glass balls before Neon balls on a checker wall: what the glass shows of the Neon behind it
	neon = [part(Shape=e("PartType.Ball"), Size=v3(1.6, 1.6, 1.6), CFrame=cf(x, y, -1.5), Material=e("Material.Neon"), Color=col)
		for x, y, col in ((-0.9, 1.6, c3(1, 0, 1)), (0.9, 1.6, c3(1, 0, 1)), (0, 3.1, c3(0.3, 0.2, 1)))]
	for t in (0, 0.5):
		out.append(case(f"glass-before-neon-t-{t}", world=[floor(), wall()] + neon + [part(Shape=e("PartType.Ball"), Size=v3(1.4, 1.4, 1.4),
			CFrame=cf(0.6, 1.2, 1), Material=e("Material.Glass"), Transparency=t, Color=c3(0.9, 0.9, 0.95))], cam=BALL_VIEW))
	for t in (0.3, 0.6, 0.9):
		for side, at in (("above", (0, 3.6, -1.5)), ("below", (0, 0.9, -1.5)), ("side", (1.6, 2, -1.5))):
			out.append(case(f"glass-t-{t}-neon-{side}", world=[floor(), wall(), part(Shape=e("PartType.Ball"), Size=v3(1.4, 1.4, 1.4),
				CFrame=cf(*at), Material=e("Material.Neon"), Color=c3(1, 0, 1)), part(Shape=e("PartType.Ball"), Size=v3(2, 2, 2),
				CFrame=cf(0, 2, 1), Material=e("Material.Glass"), Transparency=t, Color=c3(0.9, 0.9, 0.95))], cam=BALL_VIEW))
	out.append(case("ball-forcefield-mesh-purple", world=[floor(), wall(), part(Size=v3(2, 2, 2), CFrame=cf(0, 2, 0),
		Material=e("Material.ForceField"), Color=c3(0.6, 0.2, 1), children=[inst("SpecialMesh", {"MeshType": e("MeshType.Sphere")})])],
		cam=BALL_VIEW))
	return out


def backdrop():
	"""A wall with a pattern on the side the camera sees, so what shows through a hidden thing can be told from the thing."""
	return part(Size=v3(14, 9, 0.4), CFrame=cf(0, 4.5, -3), Color=c3(0.9, 0.9, 0.9), children=[inst("Texture", {"Face": e("NormalId.Back"),
		"Texture": "rbxasset://textures/grid4.png", "StudsPerTileU": 2, "StudsPerTileV": 2})])


def ball(d, at, **props):
	return part(Shape=e("PartType.Ball"), Size=v3(d, d, d), CFrame=cf(*at), **props)


def place_cases():
	"""Set-ups places use: ForceField parts with no finite Transparency, hidden Glass round an object, Highlights kept on hidden Glass,
	a Reflectance far past 1, and faint or one-sided selections."""
	out = []
	field = {"Material": e("Material.ForceField")}
	for name, value in (("neg-inf", "-inf"), ("inf", "inf"), ("nan", "nan")):
		out.append(case(f"caster-forcefield-t-{name}", scene="tricks", world=[floor(), caster(id_="C", **field), slab(id_="S", **field)],
			cam=SHADOW_VIEW, special=[["C", "Transparency", value], ["S", "Transparency", value]]))
	for t in (-10, -1000, -1e10, -1e38):
		out.append(case(f"caster-forcefield-t-{t:g}", world=[floor(), caster(Transparency=t, **field), slab(Transparency=t, **field)],
			cam=SHADOW_VIEW))
	glass = {"Material": e("Material.Glass")}
	inside = ball(2, (0, 1, 0), Transparency=0.1, Color=c3(0.9, 0.5, 0.2))
	solid = ball(2, (0, 1, 0), Color=c3(0.9, 0.5, 0.2))
	cloak = lambda t: part(Size=v3(2, 5.5, 2), CFrame=cf(0, 3, 0), Transparency=t, **glass)
	for name, world in (("cloak", [inside, cloak(1)]), ("cloak-solid-ball", [solid, cloak(1)]), ("cloak-glass-t-0.5", [inside, cloak(0.5)]),
			("cloak-no-glass", [inside])):
		out.append(case(name, world=[floor(), backdrop()] + world, cam=BALL_VIEW))
	# the largest Transparency below 1 a part can hold: the Glass is as good as clear, and still drawn
	under = 0.9999999403953552
	for name, world in (("cloak-just-under-1", [inside, cloak(under)]), ("cloak-just-under-1-solid-ball", [solid, cloak(under)])):
		out.append(case(name, world=[floor(), backdrop()] + world, cam=BALL_VIEW))
	for t in (1, 2, 10):
		out.append(case(f"highlit-glass-t-{t}", world=[floor(), backdrop(), ball(2.4, (0, 2, 0), Transparency=t, Color=c3(1, 1, 1), id_="T", **glass),
			inst("Highlight", {"Adornee": ref("T"), "FillColor": c3(1, 1, 1), "FillTransparency": 6666, "OutlineTransparency": 1})], cam=BALL_VIEW))
	out.append(case("highlit-glass-t-2-fill-1", world=[floor(), backdrop(), ball(2.4, (0, 2, 0), Transparency=2, Color=c3(1, 1, 1), id_="T", **glass),
		inst("Highlight", {"Adornee": ref("T"), "FillTransparency": 1, "OutlineTransparency": 1})], cam=BALL_VIEW))
	out.append(case("highlit-part-fill-6666", world=[floor(), backdrop(), ball(2.4, (0, 2, 0), Color=c3(0.4, 0.6, 0.4), id_="T"),
		inst("Highlight", {"Adornee": ref("T"), "FillColor": c3(1, 1, 1), "FillTransparency": 6666, "OutlineTransparency": 1})], cam=BALL_VIEW))
	green = c3(0.43, 1, 0.27)
	for r in (1, 2, 10, 666):
		out.append(case(f"mirror-{r}", world=[floor(), backdrop(), ball(2.4, (0, 2, 0), Reflectance=r, Color=green)], cam=BALL_VIEW))
	out.append(case("mirror-666-white", world=[floor(), backdrop(), ball(2.4, (0, 2, 0), Reflectance=666, Color=c3(1, 1, 1))], cam=BALL_VIEW))
	out.append(case("mirror-666-block", world=[floor(), backdrop(), part(Size=v3(2.4, 2.4, 2.4), CFrame=cf(0, 2, 0, 20, 30, 0), Reflectance=666,
		Color=green)], cam=BALL_VIEW))
	out.append(case("mirror-666-glass", world=[floor(), backdrop(), ball(2.4, (0, 2, 0), Reflectance=666, Color=green, **glass)], cam=BALL_VIEW))
	target = box((0, 1, 0), "T")
	out.append(case("selbox-faint-black", world=[floor(), target, inst("SelectionBox", {"Adornee": ref("T"), "Color3": c3(0, 0, 0),
		"LineThickness": 0.01, "Transparency": 0.8, "SurfaceTransparency": 1})], cam=ADORN_VIEW))
	one = ball(1, (0, 1.5, 0), Color=c3(0.64, 0.64, 0.64), id_="T")
	for name, props in (("surface-only", {"SurfaceTransparency": 0, "Transparency": 1}), ("outline-only", {"SurfaceTransparency": 1, "Transparency": 0})):
		out.append(case(f"selsphere-{name}", world=[floor(), one, inst("SelectionSphere", {"Adornee": ref("T"), **props})], cam=ADORN_VIEW))
	return out


BODY = {"Torso": ((2, 2, 1), (0, 3, 0)), "Left Arm": ((1, 2, 1), (-1.5, 3, 0)), "Right Arm": ((1, 2, 1), (1.5, 3, 0)),
	"Left Leg": ((1, 2, 1), (-0.5, 1, 0)), "Right Leg": ((1, 2, 1), (0.5, 1, 0))}


def wearer(texture=None, face=FACE, humanoid=True, body_colors=False, neck=False, description=False, built_in=False):
	"""An R6 character whose head is a SpecialMesh of a head file, with a texture and a face Decal where given."""
	skin, kids = c3(0.85, 0.35, 0.3), []
	mesh = {"MeshType": e("MeshType.Head")} if built_in else {"MeshType": e("MeshType.FileMesh"), "MeshId": "rbxasset://avatar/heads/headA.mesh"}
	if texture:
		mesh["TextureId"] = texture
	kids.append(inst("SpecialMesh", mesh))
	if face:
		kids.append(inst("Decal", {"Name": "face", "Face": e("NormalId.Front"), "Texture": face}))
	plastic = {"Color": skin, "Material": e("Material.Plastic")}
	parts = [part(Name="Head", Size=v3(2, 1, 1), CFrame=cf(0, 4.5, 0), children=kids, **plastic)]
	parts += [part(Name=name, Size=v3(*size), CFrame=cf(*at), **plastic) for name, (size, at) in BODY.items()]
	if humanoid:
		parts.append(part(Name="HumanoidRootPart", Size=v3(2, 2, 1), CFrame=cf(0, 3, 0), Transparency=1, CanCollide=False))
		parts.append(inst("Humanoid", {"RigType": e("HumanoidRigType.R6"), "DisplayDistanceType": e("HumanoidDisplayDistanceType.None")},
			[inst("HumanoidDescription", {})] if description else None))
	if body_colors:
		parts.append(inst("BodyColors", dict((k, c3(0.97, 0.97, 0.97)) for k, _ in WHITE)))
	if neck:
		parts[1]["children"] = (parts[1].get("children") or []) + [inst("Motor6D", {"Name": "Neck", "Part0": ref("WT"), "Part1": ref("WH"),
			"C0": cf(0, 1, 0), "C1": cf(0, -0.5, 0)})]
		parts[0]["id"], parts[1]["id"] = "WH", "WT"
	return inst("Model", {"Name": "Wearer"}, parts)


def head_cases():
	"""A head's own texture with alpha under a face Decal: whose colour shows where the texture is see-through, and whether the face does."""
	out = []
	for name, spec in (("gradient", {"texture": "rbxasset://textures/gradient.png"}), ("sparkle", {"texture": "rbxasset://textures/sparkle.png"}),
			("circle", {"texture": CIRCLE}), ("grid", {"texture": "rbxasset://textures/grid4.png"}), ("none", {}),
			("gradient-no-face", {"texture": "rbxasset://textures/gradient.png", "face": None}),
			("gradient-no-humanoid", {"texture": "rbxasset://textures/gradient.png", "humanoid": False}),
			("body-colors", {"body_colors": True}), ("body-colors-gradient", {"texture": "rbxasset://textures/gradient.png", "body_colors": True}),
			("neck", {"neck": True}), ("body-colors-no-humanoid", {"body_colors": True, "humanoid": False}),
			("description", {"description": True}), ("description-body-colors", {"description": True, "body_colors": True, "neck": True}),
			("description-built-in", {"description": True, "built_in": True})):
		out.append(case(f"head-mesh-texture-{name}", world=[floor(), wearer(**spec)], cam=camera((1.2, 4.9, -3.2), (0, 4.5, 0), 40)))
	# a SpecialMesh tagged NoFace (CollectionService) on a Humanoid's Head, untagged beside it, and tagged without a Humanoid, as a
	# place file of my own (the board writes no tags): places/no-face-tag.rbxlx, written by a script, no scripts in it
	out.append(case("head-mesh-no-face-tag", place_file="no-face-tag.rbxlx", cam=camera((0, 3.6, -13), (0, 3.2, 0), 45)))
	# and the tagged mesh under a Decal named logo, under a Texture, and as a built-in Head (no-face-tag-2.rbxlx)
	out.append(case("head-mesh-no-face-tag-2", place_file="no-face-tag-2.rbxlx", cam=camera((0, 3.6, -13), (0, 3.2, 0), 45)))
	return out


def bar_cases():
	"""What lights a SurfaceSelection's bars: the same selection inside its part or beside it, under other suns."""
	out = []
	low = lighting(ClockTime=14.5, GeographicLatitude=0, Ambient=c3(0.2745, 0.2745, 0.2745), OutdoorAmbient=c3(0.2745, 0.2745, 0.2745), Brightness=3)
	for name, inside, light, props in (("in-part", True, None, {}), ("in-part-sun", True, low, {}), ("sun", False, low, {}), ("night", False, NIGHT, {}),
			("in-part-night", True, NIGHT, {}), ("default-color", True, low, {"Color3": None})):
		p = {"Adornee": ref("T"), "TargetSurface": e("NormalId.Top"), "Color3": c3(0.05, 0.4, 0.75), **props}
		selection = inst("SurfaceSelection", {k: v for k, v in p.items() if v is not None})
		target = part(Size=v3(3, 1, 1.5), CFrame=cf(0, 1, 0), Color=c3(0.85, 0.85, 0.85), id_="T", children=[selection] if inside else None)
		out.append(case(f"surfacesel-{name}", world=[floor(), target] + ([] if inside else [selection]), light=light, cam=ADORN_VIEW))
	return out


def mixed_cases():
	"""A SurfaceSelection beside a SelectionSphere (the place's bars are one shade a face while its spheres are there): seen from
	three sides, turned, and with the sphere hidden, see-through or far away."""
	out = []
	blue, cyan = c3(0.05, 0.4, 0.75), c3(0, 0.8, 1)
	def world(face="Front", turn=0, sphere=None, ball_at=(-3, 1.5, 0)):
		target = part(Size=v3(3, 1, 1.5), CFrame=cf(0, 1, 0, 0, turn, 0), Color=c3(0.85, 0.85, 0.85), id_="T")
		ball = part(Shape=e("PartType.Ball"), Size=v3(1.5, 1.5, 1.5), CFrame=cf(*ball_at), Color=c3(0.85, 0.85, 0.85), id_="B")
		out = [floor(), target, ball, inst("SurfaceSelection", {"Adornee": ref("T"), "TargetSurface": e(f"NormalId.{face}"), "Color3": blue})]
		if sphere is not False:
			out.append(inst("SelectionSphere", {"Adornee": ref("B"), "SurfaceColor3": cyan, "SurfaceTransparency": 0, "Color3": cyan, **(sphere or {})}))
		return out
	views = {"": ADORN_VIEW, "-left": camera((-6, 3, 6), (0, 1, 0), 50), "-high": camera((2, 8, 5), (0, 1, 0), 50)}
	for face in ("Front", "Top"):
		for view, cam in views.items():
			out.append(case(f"surfacesel-sphere-{face}{view}", world=world(face), cam=cam))
		out.append(case(f"surfacesel-no-sphere-{face}", world=world(face, sphere=False), cam=ADORN_VIEW))
	out.append(case("surfacesel-sphere-turned", world=world("Front", turn=40), cam=ADORN_VIEW))
	out.append(case("surfacesel-sphere-hidden", world=world("Front", sphere={"Visible": False}), cam=ADORN_VIEW))
	out.append(case("surfacesel-sphere-see-through", world=world("Front", sphere={"Transparency": 1, "SurfaceTransparency": 1}), cam=ADORN_VIEW))
	out.append(case("surfacesel-sphere-far", world=world("Front", ball_at=(0, 1.5, 300)), cam=ADORN_VIEW))
	# the sphere made before the selection, as the place's are stored
	for face in ("Front", "Top"):
		w = world(face)
		out.append(case(f"surfacesel-after-sphere-{face}", world=w[:3] + [w[4], w[3]], cam=ADORN_VIEW))
	return out


def haze_cases():
	"""What a light blacks out, seen through an Atmosphere's haze and through fog."""
	black = inst("SpotLight", {"Range": 14, "Brightness": 5, "Angle": 60, "Face": e("NormalId.Bottom"), "Color": c3(-1, -1, -1)})
	world = [floor(), part(Size=v3(1, 3, 1), CFrame=cf(1.5, 1.5, -1)), lamp(black)]
	haze = inst("Atmosphere", {"Density": 0.5, "Haze": 2}, parent="Lighting")
	return [case("spot-color-negative-haze", world=world + [haze], cam=LIGHT_VIEW),
		case("spot-color-negative-fog", world=world, light=lighting(FogStart=0, FogEnd=40, FogColor=c3(0.7, 0.75, 0.8)), cam=LIGHT_VIEW)]


def side_cases():
	"""Glass a Highlight keeps past Transparency 1, away from the picture's middle: which way it moves the wall behind it."""
	out = []
	for t, (x, y) in ((1.5, (-3, 3.2)), (2, (-3, 3.2)), (2, (3, 1.2)), (3, (3, 3.2))):
		out.append(case(f"highlit-glass-t-{t}-{'left' if x < 0 else 'right'}", world=[floor(), backdrop(), ball(2.4, (x, y, 0), Transparency=t, Color=c3(1, 1, 1),
			id_="T", Material=e("Material.Glass")), inst("Highlight", {"Adornee": ref("T"), "FillTransparency": 1, "OutlineTransparency": 1})], cam=BALL_VIEW))
	return out


def cases():
	return (shadow_cases() + light_cases() + face_cases() + adorn_cases() + material_cases() + place_cases() + head_cases() +
		bar_cases() + mixed_cases() + haze_cases() + side_cases())
