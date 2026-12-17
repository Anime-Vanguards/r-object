"""Whether a material's map holds 4 x 4 tiles that join edge to edge as r-object's tile index lays them out
(crates/r-object/src/render/wang_index.rs): two kinds of edge each way, a tile's column saying which its left and right
edges are and its row which its top and bottom are. Only the maps are measured: no index of a Roblox install is read.

First how many tiles a side the map holds, without taking it for granted. Every tile with one kind of edge has the same
strip of picture along it, so a line of texels on a tile edge repeats every tile. Printed for 2, 4, 8 and 16 tiles a side:
the median, over the lines on their edges, of the step between texels a tile apart over the step between texels of the
line picked apart. Near 0: they repeat. About 1: they do not.

Then, for every two of 4 x 4 tiles, the step from the last texels of one to the first texels of the other, as put side by
side (and one under the other), over the step between neighbouring texels inside the tiles. About 1: they join. More:
a seam. Printed for each way: that ratio over the pairs of tiles the index's rule says join and over the pairs it says do
not, and whether every pair of the first kind steps less than every pair of the second ("apart").

    python tools/analysis/tile_edges.py <image>...

The images are the maps Roblox's Materials page lists (https://create.roblox.com/docs/parts/materials), as downloaded:
https://assetdelivery.roblox.com/v1/asset/?id=<the page's id>. Measured 2026-12-17 on its pre-2022 colour maps:

    Tiles a side, Brick 7546648254, Cobblestone 7546651802, Grass 7547167347, Marble 7547174345, WoodPlanks 7547301709:
        4. The lines on the edges of 4 repeat (0.03-0.23; WoodPlanks' rows, on the dark gaps between boards, 0.55), those
        of 8 and 16 do not (0.78 and more).
    Joins, Brick, Cobblestone, Grass: apart both ways (1.2-1.5 against 2.3-3.6).
    Joins, Marble, WoodPlanks: apart side by side (0.9 against 2.4, 1.5 against 4.9). One under the other they overlap:
        every tile of WoodPlanks ends on a gap between two boards, so any joins any, and Marble's veins are too faint
        there for this measure (1.2 against 1.5).
    Wood, Slate, Concrete, Granite, Pebble, CorrodedMetal, DiamondPlate, Metal, Sand, Fabric, Glass: the two kinds of
        pairs step alike (within 0.3 of one another, Glass 1.2): not tiles laid out by this rule. DiamondPlate's lines
        repeat every quarter as its plain pattern does, Sand's and Wood's rows every half.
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
	size = image.shape[0]
	print(f"{name}: {size} x {size}")
	for way, lines in (("columns", image.transpose(1, 0, 2)), ("rows", image)):
		# the mean step between texels of each line picked apart, and between texels a tile apart
		apart = np.mean([np.abs(lines - np.roll(lines, shift, axis=1)).mean(axis=(1, 2)) for shift in (size // 3, size // 5, size // 7)], axis=0)
		repeats = []
		for count in (2, 4, 8, 16):
			tile = size // count
			ratio = np.abs(lines - np.roll(lines, tile, axis=1)).mean(axis=(1, 2)) / np.maximum(apart, 1e-9)
			repeats.append(f"{count}: {np.median([ratio[edge] for edge in range(0, size, tile)]):.2f}")
		print(f"  {way} on the edges of so many tiles a side repeat every tile: {', '.join(repeats)}")
	side = size // 4
	tiles = [image[row * side : (row + 1) * side, column * side : (column + 1) * side] for row in range(4) for column in range(4)]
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
