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


def cases():
	return shadow_cases() + light_cases() + face_cases() + adorn_cases() + material_cases()
