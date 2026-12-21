# 08 — Map graphics: ground, objects, backgrounds and how to draw a map

Reader: `retro_data::map_graphics` (`map_pieces`, `MapGraphics`, `screen_corner`). Converter: profile
`graficos` of the conversion tools.

## Source and destination

| Source | What it has | Destination |
|---|---|---|
| `clips/gfx/g1.swf`, `g2.swf` | ground: one symbol exported by number; symbols with several frames = one frame per slope | `graficos-de-mapa/g1`, `g2` |
| `clips/gfx/o1.swf` to `o12.swf`, `cell.swf` | objects (layers 1 and 2 of the cell); some animated, some start on a randomly drawn frame | `graficos-de-mapa/o1` … `o12`, `cell` |
| `clips/maps/0.swf`, `2`, `3`, `hints`, `dungeon` | subarea art of the world map and markers (**not** the map backgrounds) | `graficos-de-mapa/fundos/<nome>` (not read by the map client) |

Each file becomes **one sheet** (`05-figura.md`) with one animation per exported number (`nome` and `numero` = the number;
`aleatorio` = the symbol's code draws the initial frame). A file without exported names goes in whole (animation
`raiz`).

**Map background (`backgroundNum`).** The background is a symbol of the ground library, with the same number: look up
`backgroundNum` among the `g*` sheets (`g1` before `g2`), by the `numero` field. The symbol's code (`simbolo`) is an
internal number of the SWF file and is **not** the background's number: the background is never chosen by it (iteration 97 did this and
picked the wrong piece, `2_0` of `fundos/0`). Background 71 = the animation `71` of `g1` (994 × 620, anchor 21.25 / 18.25).
Since the library is the same as the ground's, number 71 is the same symbol the ground would use.

Drawn at zoom 1 (pixels of the original client); the anchor is the origin of the symbol, which the program places at the point of
the cell given by `screen_position`.

There are repeated numbers among the object files (646, according to the dossier). `MapGraphics` uses the first one in the
alphabetical order of the folders; **which one the program uses has not been checked** (the files are gathered by another file, which
imports the twelve).

## Cell bits (complement to `03-mapa.md`)

| Field | Bits |
|---|---|
| ground rotation (quarter turns) | `(d1 & 0x30) >> 4` |
| mirrored ground | `d4 & 0x02` |
| object 1 rotation | `(d7 & 0x30) >> 4` |
| mirrored object 1 | `d7 & 0x08` |
| mirrored object 2 | `d7 & 0x04` |

Reading: `Cell::layers()`; synthetic assembly: `Cell::with_layers`.

## Drawing rules (of the game)

For each **active** cell, at the position of `screen_position` (`03-mapa.md`):

1. **Background**: if `backgroundNum` > 0, the symbol `backgroundNum` of `g*` at the origin of the map (0, 0), behind everything. No
   zoom and no rotation: the corner of the sheet is at origin − anchor. At 742 × 432 it covers the whole window (the 994 × 620 piece
   starts 21.25 px to the left and 18.25 px above the origin).
2. **Ground** (if the number ≠ 0): if the slope ≠ 1, the symbol stays **still on the slope's frame** (frame
   `inclinação`, counting from 1) and does not rotate; if the slope = 1 (flat) and the rotation ≠ 0, it rotates `giro × 90°` and, when the
   rotation is odd (a quarter or three quarters), the scale becomes 51.85 % horizontally and 192.86 % vertically (the lying
   rhombus). Mirrored: horizontal scale with the sign flipped.
3. **Object 1** (if ≠ 0): same position; rotates like the ground, but **only when the ground is flat**; mirrored like the ground.
4. **Object 2** (if ≠ 0): same position; does not rotate; mirrored = horizontal scale −100 %; can be interactive.
5. Order: layers background < ground < object 1 < object 2; within the layer, by the cell index (object 2 uses
   depth cell × 100, so that figures can stay between objects of neighbouring cells).

`map_pieces(&PlainMap)` returns exactly this list (layer, cell, number, x, y, rotation, scale, fixed frame,
interactive, depth). The corner of a piece without rotation is `origem − âncora ÷ zoom` (`screen_corner`).

## Check on the real files (19/11/2026, cloud, 2 cores)

20 files, 20 converted (the `dungeon`, with no exported name, failed on the first pass and converted after the
fix that takes it whole). 7,540 symbols, 21,660 frames — equal to the number of frames the files declare;
anchor checked in all; 251 symbols come out empty (248 of them have no drawing at all in the file). 228 MB of output,
8 min 20 s (one process).
