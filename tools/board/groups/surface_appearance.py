"""SurfaceAppearances: how a normal map leans the light. A level square under the sun alone has a SurfaceAppearance of one-colour
EditableImages, its normal map (127, 127, 255), which Roblox's page for SurfaceAppearance.NormalMap calls flat and a client leans by 1/255
against u and against up, or (125, 129, 255); or it has the four maps Roblox's materials page lists for Metal
(create.roblox.com/docs/parts/materials), whose fine grain the sun shows; or Metal's with the deeper relief that page lists for Leather or
Slate over Metal's, Foil's, Leather's or Salt's roughness, where a client widens the shine for the relief it loses with distance. Turned by
quarters, a square that leans changes its light.

The frames are cut from recordings of 35 plates in one picture. Two sessions had these squares at the same places among other plates.
Each frame lies inside its square, so the scene has the square alone."""

from kit import c3, camera, case, cf, e, lighting, v3

TITLE = "Surface appearances"
ORDER = 13

def sun(brightness):
	return lighting(Ambient=c3(0, 0, 0), OutdoorAmbient=c3(0, 0, 0), Brightness=brightness, EnvironmentDiffuseScale=0, EnvironmentSpecularScale=0,
		ExposureCompensation=-1)


# The camera stands 40 studs from the middle, where level ground throws the sun's highlight
HIGHLIGHT = camera((23.574710845947266, 31.22314453125, -10.016057968139648), (0, 0.5, 0), 26)
VIEW = (2880, 1620)
def flat(x, y):
	return {"ColorMap": [0, 0, 0], "NormalMap": [x, y, 255], "MetalnessMap": [0, 0, 0], "RoughnessMap": [45, 45, 45]}


def uploaded(normal, roughness):
	return {"ColorMap": "rbxassetid://9920574687", "NormalMap": normal, "MetalnessMap": "rbxassetid://9873318201", "RoughnessMap": roughness}


METAL_RELIEF, LEATHER_RELIEF, SLATE_RELIEF = "rbxassetid://9873295432", "rbxassetid://14108670486", "rbxassetid://9439612514"
METAL_ROUGHNESS, FOIL_ROUGHNESS = "rbxassetid://9873318890", "rbxassetid://9424786620"
LEATHER_ROUGHNESS, SALT_ROUGHNESS = "rbxassetid://14108670748", "rbxassetid://9439566688"
METAL = uploaded(METAL_RELIEF, METAL_ROUGHNESS)
# By what a square wears: its maps, its SurfaceAppearance.Color, and the squares: where each stood (x, z), its frame's size and corner in the view
SQUARES = {
	"normal-map-127": (flat(127, 127), None, {"a": ((-4.4, -4.4), (136, 80), (1860, 618)), "b": ((-6.6, 4.4), (104, 72), (1273, 306))}),
	"normal-map-125-129": (flat(125, 129), None, {
		"a": ((0.0, -4.4), (136, 96), (1737, 880)), "b": ((2.2, -2.2), (136, 104), (1479, 961)),
		"c": ((-6.6, 0.0), (120, 72), (1586, 400)), "d": ((4.4, 2.2), (120, 112), (1033, 980)),
		"e": ((4.4, 4.4), (104, 112), (861, 916)),
	}),
	"metal-maps": (METAL, 0.2, {
		"a": ((-6.6, -4.4), (128, 72), (1920, 499)), "b": ((2.2, -4.4), (136, 104), (1669, 1026)),
		"c": ((-4.4, -2.2), (128, 80), (1688, 565)), "d": ((6.6, -2.2), (128, 128), (1321, 1271)),
		"e": ((-2.2, 0.0), (120, 88), (1453, 633)), "f": ((2.2, 0.0), (120, 104), (1301, 898)),
		"g": ((0.0, 2.2), (112, 96), (1208, 704)), "h": ((6.6, 2.2), (120, 120), (938, 1133)),
		"i": ((-4.4, 4.4), (104, 80), (1200, 413)), "j": ((6.6, 4.4), (112, 120), (758, 1065)),
	}),
	"leather-relief-metal-roughness": (uploaded(LEATHER_RELIEF, METAL_ROUGHNESS), 0.2, {
		"a": ((-6.6, -4.4), (128, 72), (1920, 499)), "b": ((-2.2, 0.0), (120, 88), (1453, 633)),
		"c": ((2.2, 2.2), (112, 104), (1125, 837)),
	}),
	"leather-relief-foil-roughness": (uploaded(LEATHER_RELIEF, FOIL_ROUGHNESS), 0.2, {
		"a": ((-4.4, -2.2), (128, 80), (1688, 565)), "b": ((2.2, 0.0), (120, 104), (1301, 898)),
		"c": ((6.6, 2.2), (120, 120), (938, 1133)),
	}),
	"leather-relief-leather-roughness": (uploaded(LEATHER_RELIEF, LEATHER_ROUGHNESS), 0.2, {
		"a": ((-2.2, -4.4), (136, 88), (1800, 745)), "b": ((4.4, -2.2), (136, 112), (1400, 1113)),
		"c": ((-4.4, 0.0), (120, 80), (1521, 513)),
	}),
	"leather-relief-salt-roughness": (uploaded(LEATHER_RELIEF, SALT_ROUGHNESS), 0.2, {
		"a": ((2.2, -4.4), (136, 104), (1669, 1026)), "b": ((0.0, -2.2), (128, 96), (1556, 820)),
		"c": ((-2.2, 2.2), (112, 88), (1286, 579)),
	}),
	"slate-relief-metal-roughness": (uploaded(SLATE_RELIEF, METAL_ROUGHNESS), 0.2, {
		"a": ((4.4, -4.4), (144, 112), (1593, 1182)), "b": ((-4.4, 4.4), (104, 80), (1200, 413)),
	}),
	"slate-relief-foil-roughness": (uploaded(SLATE_RELIEF, FOIL_ROUGHNESS), 0.2, {
		"a": ((6.6, -2.2), (128, 128), (1321, 1271)), "b": ((-6.6, 2.2), (112, 72), (1427, 352)),
	}),
}
# Rough squares shine too dimly at the others' Brightness of 2 for a frame to say much: five times the sun
BRIGHT = ("leather-relief-leather-roughness", "leather-relief-salt-roughness")


def cases():
	out = []
	for what, (maps, tint, squares) in SQUARES.items():
		for name, ((x, z), size, at) in squares.items():
			for turn in (0, 90, 180, 270):
				plate = {"props": [["Size", v3(2, 0.05, 2)], ["CFrame", cf(x, 0.5, z, 0, turn, 0)], ["Material", e("Material.SmoothPlastic")],
					["Color", c3(0, 0, 0)], ["CastShadow", False]], "maps": maps}
				if tint is not None:
					plate["tint"] = [tint, tint, tint]
				out.append(case(f"{what}-{name}-turned-{turn}", scene="appearance", light=sun(10 if what in BRIGHT else 2), cam=HIGHLIGHT, size=size, view=VIEW, at=at,
					plates=[plate]))
	return out
