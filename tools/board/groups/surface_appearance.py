"""SurfaceAppearances: how a normal map leans the light. A level square under the sun alone has a SurfaceAppearance of one-colour
EditableImages, its normal map (127, 127, 255), which Roblox's page for SurfaceAppearance.NormalMap calls flat and a client leans by 1/255
against u and against up. Turned by quarters, a square that leans changes its light, and a flat one doesn't.

The frames are cut from recordings of 35 plates in one picture. Two sessions had these two squares at the same place among other plates.
Each frame lies inside its square, so the scene has the square alone."""

from kit import c3, camera, case, cf, e, lighting, v3

TITLE = "Surface appearances"
ORDER = 13

SUN = lighting(Ambient=c3(0, 0, 0), OutdoorAmbient=c3(0, 0, 0), Brightness=2, EnvironmentDiffuseScale=0, EnvironmentSpecularScale=0, ExposureCompensation=-1)
# The camera stands 40 studs from the middle, where level ground throws the sun's highlight
HIGHLIGHT = camera((23.574710845947266, 31.22314453125, -10.016057968139648), (0, 0.5, 0), 26)
VIEW = (2880, 1620)
MAPS = {"ColorMap": [0, 0, 0], "NormalMap": [127, 127, 255], "MetalnessMap": [0, 0, 0], "RoughnessMap": [45, 45, 45]}
# Two squares: where each stood (x, z), and its frame's size and corner in the view
SQUARES = {"a": ((-4.4, -4.4), (136, 80), (1860, 618)), "b": ((-6.6, 4.4), (104, 72), (1273, 306))}


def cases():
	out = []
	for name, ((x, z), size, at) in SQUARES.items():
		for turn in (0, 90, 180, 270):
			plate = {"props": [["Size", v3(2, 0.05, 2)], ["CFrame", cf(x, 0.5, z, 0, turn, 0)], ["Material", e("Material.SmoothPlastic")],
				["Color", c3(0, 0, 0)], ["CastShadow", False]], "maps": MAPS}
			out.append(case(f"normal-map-127-{name}-turned-{turn}", scene="appearance", light=SUN, cam=HIGHLIGHT, size=size, view=VIEW, at=at,
				plates=[plate]))
	return out
