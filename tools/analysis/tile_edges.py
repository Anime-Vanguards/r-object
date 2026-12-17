"""Whether a material's map holds 4 x 4 tiles that join edge to edge as r-object's tile index lays them out
(crates/r-object/src/render/wang_index.rs): two kinds of edge each way, a tile's column saying which its left and right
edges are and its row which its top and bottom are.

For every two tiles of the map, the step from the last texels of one to the first texels of the other, as put side by
side (and one under the other), over the step between neighbouring texels inside the tiles. About 1: they join. More:
a seam. Printed for each map and each way: that ratio over the pairs of tiles the index's rule says join and over the
pairs it says do not, and whether every pair of the first kind steps less than every pair of the second ("apart").

    python tools/analysis/tile_edges.py <image>...

The images are the maps Roblox's Materials page lists (https://create.roblox.com/docs/parts/materials), as downloaded:
https://assetdelivery.roblox.com/v1/asset/?id=<the page's id>. Measured 2026-12-17 on its pre-2022 colour maps:

    Brick 7546648254, Cobblestone 7546651802, Grass 7547167347: apart both ways (1.2-1.5 against 2.3-3.6).
    Marble 7547174345, WoodPlanks 7547301709: apart side by side (0.9 against 2.4, 1.5 against 4.9). One under the
        other they overlap: every tile of WoodPlanks ends on a gap between two boards, so any joins any, and Marble's
        veins are too faint there for this measure (1.2 against 1.5).
    Wood, Slate, Concrete, Granite, Pebble, CorrodedMetal, DiamondPlate, Metal, Sand, Fabric, Glass: the two kinds of
        pairs step alike (within 0.3 of one another): one picture each, not tiles.
"""

import sys

import numpy as np
from PIL import Image

# the kind of a tile's left (top) edge by its column (row), and of its right (bottom) edge: wang_index.rs NEAR, FAR
NEAR = [0, 0, 1, 1]
FAR = [0, 1, 1, 0]

for name in sys.argv[1:]:
	image = np.asarray(Image.open(name).convert("RGB"), dtype=np.float64)
	if image.shape[0] != image.shape[1] or image.shape[0] % 4:
		print(f"{name}: {image.shape[1]} x {image.shape[0]}, not a square of 4 x 4 tiles")
		continue
	side = image.shape[0] // 4
	tiles = [image[row * side : (row + 1) * side, column * side : (column + 1) * side] for row in range(4) for column in range(4)]
	print(f"{name}: {image.shape[1]} x {image.shape[0]}, tiles of {side}")
	for way in ("side by side", "one under the other"):
		if way == "side by side":
			inside = np.mean([np.abs(tile[:, 1:] - tile[:, :-1]).mean() for tile in tiles])
			step = np.array([[np.abs(a[:, -1] - b[:, 0]).mean() for b in tiles] for a in tiles]) / inside
			place = [index % 4 for index in range(16)]
		else:
			inside = np.mean([np.abs(tile[1:] - tile[:-1]).mean() for tile in tiles])
			step = np.array([[np.abs(a[-1] - b[0]).mean() for b in tiles] for a in tiles]) / inside
			place = [index // 4 for index in range(16)]
		joins = np.array([[FAR[place[a]] == NEAR[place[b]] for b in range(16)] for a in range(16)])
		joined, others = step[joins], step[~joins]
		apart = "apart" if joined.max() < others.min() else "overlap"
		print(f"  {way}: {joined.mean():.2f} (up to {joined.max():.2f}) where the rule says they join, {others.mean():.2f} (from {others.min():.2f}) where not: {apart}")
