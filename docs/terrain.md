# Terrain

r-object draws a Terrain's voxels as a smooth surface, with its water and grass (`crates/r-object/src/scene/terrain.rs`).
The rules follow Roblox's documentation (the Terrain class page, the Environmental terrain and Custom terrain materials guides).
Where the documentation leaves a detail open, the choice below is our own and is marked so.

## Where the voxels come from

- Binary and XML places store cells in `Terrain.SmoothGrid`. r-object reads the format starting with bytes 1 and 5,
  using the same material slots and occupancy bytes as r-engine's recordings. A recorded `RVoxels` snapshot replaces
  the entire saved grid, including when a script clears the terrain.
- As in r-engine, a saved cell with both ground and water keeps only the ground. Saved custom slot assignments
  are not read, so slots 23 to 63 draw in the unset colour. Cells outside the renderer's 32,000-cell extent on
  any axis are omitted. An empty grid draws nothing. An unsupported header, damaged grid or more than 32,768 filled
  chunks (16 cells per side, counting repeated blocks again) skips the whole grid with a warning.
- A recording written by r-engine's recorder (a `.luau` script, `r-interface play --session`) carries a `Terrain` at the top of
  `scene.rbxm` with the Terrain's look (Decoration, GrassLength, MaterialColors, WaterColor, WaterReflectance, WaterTransparency,
  WaterWaveSize, WaterWaveSpeed), the Workspace's `GlobalWind`, and the voxels in `RVoxels`. Later changes are playback actions
  on the target `Terrain`, binary values as base64 text.
- A scene drawn while it is recorded (`r-interface play`) gets the same Terrain without `RVoxels`. Its takes bring the voxels
  instead, in the RVoxels form below with only the chunks whose cells changed (one that emptied as all Air) and every slot entry.
  Cell edits rebuild the surface locally. Changing just a slot's base material can reuse the surface when its tint and
  grass stay the same.
- The recorded `GlobalWind` also drives the recording's particles (ParticleEmitter.WindAffectsDrag), with or without voxels.

## RVoxels

A BinaryString, little-endian:

| field | bytes |
|---|---|
| magic | `RTV1` |
| slot entries | u8 count, then per entry: u8 slot, u16 base material (`Enum.Material` value), u8 red, green, blue, u8 flags (1: cleared), u8 name length, the MaterialVariant name |
| chunks | u32 count, then per chunk: three i32 chunk coordinates (a chunk is 16 cells a side), then runs covering its 4096 cells in the order `(x * 16 + y) * 16 + z`: u16 length, u8 slot, u8 solid occupancy, u8 liquid occupancy (0 to 255 for 0 to 1) |

Cell `(x, y, z)` spans `4x` to `4x + 4` studs on each axis; cells past ±32000 (Terrain.MaxExtents) are dropped.

## Slots and colours

- Slot 0 is Air (draws nothing), 1 is Water, 2 to 22 the default materials, 23 to 63 custom materials. Which default material
  sits in which slot is not documented: r-object uses the order of the MaterialColors blob, Grass first (own).
- A default slot draws its MaterialColors colour; with default colours these are the colour key table of the Environmental
  terrain guide. A slot entry (SetMaterialSlot) draws its tint, also over a default slot. A cleared or unset slot draws bright
  purple, 255, 0, 255 (the shade is our own).
- Without a MaterialVariant or base material override, both default and custom slots show their base material's maps.
  [SetMaterialSlot](https://create.roblox.com/docs/reference/engine/classes/Terrain#SetMaterialSlot) supplies the tint for
  a configured slot, even when its variant is missing. Other default slots use MaterialColors. With the 2022 materials the maps are the
  2022 ones from the Materials guide. They tile every 8 studs (measured), laid along
  world axes at each vertex by the way it faces, one of eighteen: the six sides' and one half way between any two that meet (measured).
  How high its normal points tells which kind (its unit vector's Y, measured): from 0.9 the top's, from 0.4 a slope's, from -0.6 a
  side's, from -0.8 an overhang's, below that the bottom's. A side's is
  half way between two where the normal goes at least half as far along one level axis as along the other; a slope that leans as far
  along X as along Z lies along Z (measured). On WoodPlanks and Brick every face takes its own side's. Every vertex also shifts its maps by a random amount, and a triangle mixes the
  three it gets, so no tile repeats across a field. Each of the three takes the material's colour, as far as its own texel's alpha says, before
  they are mixed (measured on Pavement, whose dark joints take little of it). No larger copy comes in with distance, as on parts of Cobblestone and Salt (measured on
  Cobblestone). How far a vertex may shift them is the maps' own: Brick,
  WoodPlanks, Basalt, Cobblestone and Pavement's top stay in place, every other top but Grass's moves by a measured step, and so do the sides
  of Pavement and Sand (the other sides move as their tops, own); which vertex gets which shift is our own choice. Twelve materials have other maps on their sides, and Grass and Glacier others
  again at the bottom (["Current Terrain"](https://create.roblox.com/docs/parts/materials)): Grass's sides are bare earth, whatever
  the slot's tint. A vertex on a slope shows the top's, one on a side the side's, and an overhang and a bottom the bottom's, or the
  top's where the guide lists none for it (measured on Pavement; that an overhang of Grass and Glacier shows the bottom's is own). Water keeps its own look.
- Where two materials meet they mix in a band. Each has a height and a softness of its own (measured for all 21, against a MaterialVariant
  without textures): the higher one reaches further out over the other, and the softer they are the wider the band. Concrete, Rock and Slate stand
  highest, Cobblestone and WoodPlanks lowest; MaterialVariants all stand half as high as Concrete and mix in a narrow band, a tenth of the way
  to either side. In Roblox the hollows of a material (the joints of Pavement, Cobblestone and Brick, the grain of WoodPlanks, the cracks of
  CrackedLava, Asphalt and Basalt, the dips of Snow, Mud, Sand and Sandstone, and those of a MaterialVariant's NormalMap) are lower than the
  rest, so that the neighbour fills them first; r-object takes one height for all of a material.
- In a place without the 2022 materials (`MaterialService.Use2022Materials` off, or not saved) the terrain shows the maps the
  Materials guide lists under [Pre-2022 Terrain](https://create.roblox.com/docs/parts/materials#pre-2022-terrain), loaded by
  asset id (`scene/terrain/old_materials.rs`; measured in Studio 0.751). Their tiles are 5 to 21 studs across. A material with
  maps of their own for its faces shows the top ones where the surface points up by more than 0.4, the bottom ones where it
  points down by more than 0.6, and the side ones between. Each vertex of the surface shifts the maps, and in some materials
  turns them, and a triangle blends its three (measured on flat ground); they lie on slopes, and mix where two materials meet, as the
  2022 ones do (own). The shifts are r-object's own, fixed by the place. A colour does
  not multiply the maps: it moves them from the material's default colour by hue, saturation and value, the last two at most
  doubled. Any grey makes the material grey, and red Grass is pink. CrackedLava
  also glows in the slot's colour, the brighter the map's own texel is the more, and more than in proportion. A colour map that is
  not there (offline, or a failed download) leaves the slot's colour without a glow (own). A slot with a MaterialVariant is not changed.
- A slot whose MaterialVariant is in the place (the one it names, else its base material's override) is drawn with the variant's
  maps, StudsPerTile and MaterialPattern in the slot's tint. A TerrainDetail in the variant replaces them on its face: Top, Side
  or Bottom, each vertex by the way it faces, Top where that is up and out (as Pavement's own). A default slot whose colour was not set takes its variant untinted (own).
- Every vertex of the surface has the material that leads among the eight cells around it. Where a triangle's vertices differ, the
  materials blend along a narrow, curved border between them (measured).

## Shape, water and grass (our own where the docs say nothing)

- The surface has one vertex for each cube of eight cell centres with both solid and empty corners (measured). Any occupancy is
  solid. An edge from a solid centre to an empty one is crossed at the solid cell's occupancy, so a full cell reaches half a cell
  past its own side, and the vertex is the mean of the crossings on the cube's edges. Occupancies count in steps of 1/256.
- Some materials move their vertices from there (measured): Brick and WoodPlanks to blocks, Concrete, Pavement and Cobblestone to
  steps, and Slate, CrackedLava, Ice, Basalt and Rock by a random amount (the amounts are measured, the draw is our own). Where a
  cube's corners are of several materials, the one that leads among them shapes its vertex.
- Normals are the mean of the triangles around a vertex, weighed by their areas. Concrete, Brick, WoodPlanks, Pavement,
  Cobblestone, Rock and Basalt keep each triangle flat instead (measured).
- In the voxels that hold a lamp's shadow, a solid cell fills its own 4 studs by its occupancy, from the side where the ground
  goes on (own). Air between cells stays open, however rough the ground is.
- Water is the surface between liquid cells and air. Its light was measured in Studio 0.751 (`shade_water` and `water_opacity` in
  `shaders/mesh.wgsl`):
  - WaterColor takes the sun's light whatever the sun's angle.
  - WaterTransparency mixes it, in linear light, with what is behind it. Every stud under the water takes 0.00048 from the
    transparency, counted to 500 studs from the camera. The water closes from 250 studs away to 500, where nothing shows through.
  - Below graphics quality level 16 it is mixed as a part with Transparency is, in the square root of light, and lets less through:
    0.5525 of its WaterTransparency at the camera, falling in a line to nothing at 250 studs, however deep something lies.
    (Fitted without the views from 120 studs and from 15 degrees over the water, which it meets within one step of 255. The share at 120
    studs had been seen before the fit.)
  - A camera in the water sees no sky, clouds or sun through its surface, but one flat colour: WaterColor, decoded and squared, times
    the most light a picture holds. Ambient, OutdoorAmbient, Brightness and ExposureCompensation do not change that colour, only
    that of the water in front of it (recorded at 14:00). At midnight Studio shows about 0.4 of its light. r-object does not follow that:
    the hours between are not measured.
    At a WaterTransparency of 0 Studio's camera sees nothing but WaterColor from there. r-object still shows the parts in the water and the sky's reflection.
  - From below it has the same colours as from above. A SelectionBox under the water shows at every level here. In Studio it shows
    only below 16.
  - WaterReflectance times 0.31 seen from above, up to 1 at grazing views, gives way to the sky.
  - From graphics quality level 16 it mirrors the opaque parts of the picture too (Neon among them), at a WaterTransparency of 0 as at 0.3
    (recorded at levels 1, 5, 10 and 15 to 21). The ray off the water runs 1.3 times as far as the water lies ahead of the camera and
    11 studs more, and at most about 190 studs, so a tall post shows its foot and not its top. It is looked at in seven places, so a thin
    thing (a bar 1 stud high, 100 studs away) shows in part of the pixels only, and a part that stands on the water without going on under
    it shows its lowest stud and not the rest when it is near and seen steeply. What the camera does not see is not mirrored, and
    neither are parts with Transparency or Glass. At level 17 water farther ahead than 250 studs mirrors the sky alone. r-object ends it
    at 200 studs at 16 and at 350 from 18 (own: Studio's end lies between 150 and 222, and between 306 and 400).
  - Parts with Transparency and Glass do not show through it, as in Studio.
  - Ripples bend what is behind it by up to 0.05 of the picture's width and height, whatever the depth or distance (from graphics
    quality level 16, as Glass). They turn what the water mirrors by about a fifth of their lean, and break the sun's highlight into
    glints. Far water is smoother than the maps are, as in Studio: they are read there without anisotropic filtering.
    The glints fade with the view depth to none where the level stops lighting parts per pixel: 73 studs at level 7, 257 at
    10, 1,200 from 19, and none through 4. The ripples are a loop of 24 normal maps in the user's Studio install, read from there at
    run time: without an install the water is smooth and has no glints. A tile is 20 studs wide, moved by its own tenths of a
    tile at each corner of the 4-stud grid. Studio's are fixed by the place too: filling the same cells again gives the same
    picture. How it draws them is not known, so here they are a hash of the corner, and a place does not look pixel by pixel as in Studio.
  - The ripples run through 1.2 maps a second per WaterWaveSpeed, blended into one another in eighths, and stand still at 0.
    WaterWaveSize does not change them. A scene at a given time always draws the same ripples.
- Waves move the water's top 1.27 studs up and down per WaterWaveSize (at most 1). They stand along Z and go towards -X,
  WaterWaveSpeed studs a second (at most 100), and are 85 studs times the root of WaterWaveSize long both ways, drawn in 64 steps
  per cycle. They do not turn the water's normals. (Studio 0.751; the documentation gives the size as the most in studs and the speed
  as times a minute.) The sides of the water keep the ripples of the axis they face (own).
- With Decoration on, each upward-facing Grass triangle grows blades in its own slot's tint, even at a boundary with another
  material. At GrassLength 0.1 the tallest are 1.65 studs, 0.21 studs wide at the foot, and 2.1 stand on a square stud. At 1 they are
  4.42 studs tall and 0.53 wide, and 1.05 stand on a square stud (measured; straight lines between the two are our own). The shortest are
  half as tall. Roblox grows them thicker near the camera, which r-object does not. Where each blade stands is our own choice.
  They take their colour from the slot's tint and their light from above, as the ground does (measured), sway gently with no wind and
  lean along GlobalWind as it grows (own).
