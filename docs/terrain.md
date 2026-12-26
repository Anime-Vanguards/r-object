# Terrain

r-object draws a Terrain's voxels as a smooth surface, with its water and grass (`crates/r-object/src/scene/terrain.rs`).
The rules follow Roblox's documentation (the Terrain class page, the Environmental terrain and Custom terrain materials guides).
Where the documentation leaves a detail open, the choice below is our own and is marked so.

## Where the voxels come from

- A place file keeps its terrain in `Terrain.SmoothGrid`. That format is not documented, so r-object does not read it: the
  scene names the terrain as not drawn.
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
  a configured slot, even when its variant is missing. Other default slots use MaterialColors. With the 2022 materials the
  maps are the 2022 ones from the Materials guide. They tile every 8 studs, projected along the axis the surface faces most
  (own until measured). Water keeps its own look.
- In a place without the 2022 materials (`MaterialService.Use2022Materials` off, or not saved) the terrain shows the maps the
  Materials guide lists under [Pre-2022 Terrain](https://create.roblox.com/docs/parts/materials#pre-2022-terrain), loaded by
  asset id (`scene/terrain/old_materials.rs`; measured in Studio 0.751). Their tiles are 5 to 21 studs across. A material with
  maps of their own for its faces shows the top ones where the surface points up by more than 0.4, the bottom ones where it
  points down by more than 0.6, and the side ones between. At each corner of the 4-stud grid the maps are shifted, and in some
  materials turned, and the three nearest corners are blended. The shifts are r-object's own, fixed by the place. A colour does
  not multiply the maps: it moves them from the material's default colour by hue, saturation and value, the last two at most
  doubled. Any grey makes the material grey, and red Grass is pink. CrackedLava
  also glows in the slot's colour, the brighter the map's own texel is the more, and more than in proportion. A colour map that is
  not there (offline, or a failed download) leaves the slot's colour without a glow (own). A slot with a MaterialVariant is not changed.
- A slot whose MaterialVariant is in the place (the one it names, else its base material's override) is drawn with the variant's
  maps, StudsPerTile and MaterialPattern in the slot's tint. A TerrainDetail in the variant replaces them on its face: Top, Side
  or Bottom. Each quad of the surface is the side of one cell, and its triangles take that cell's slot (Terrain: "the material of
  the cell") and the face their normal is nearest to (own), so two materials meet at their cells' common side, unblended. A default slot whose colour was not set takes its variant untinted (own).

## Shape, water and grass (our own where the docs say nothing)

- The surface is a surface net over the solid occupancy sampled at the cell centres, crossing at 0.5; normals follow the field.
- Water is the surface between liquid cells and air, drawn with WaterColor, WaterTransparency and WaterReflectance (reflecting
  the sky). Waves are two crossed sine trains whose trough-to-crest height is WaterWaveSize (at most 1) and which go up and down
  WaterWaveSpeed times a minute (at most 100), drawn in 64 steps per cycle.
- With Decoration on, each upward-facing Grass triangle grows blades in its own slot's tint, even at a boundary with another
  material. There are 1.5 blades per square stud, GrassLength studs tall (0.1 to 1).
  They sway gently with no wind and lean along GlobalWind as it grows.
