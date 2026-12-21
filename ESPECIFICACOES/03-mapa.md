# 03 — Maps and cells

Implementation: `crates/retro-data` (`map`).

## 1. File

`data/maps/<id>_<date>X.swf` on the client. Flash container (see `02-idioma.md`) with a code block that writes:
`id`, `width`, `height`, `backgroundNum` (background), `ambianceId`, `musicId`, `bOutdoor`, `capabilities`, `mapData`
(the cell text, **encrypted**, in hexadecimal) and some flags (`canAggro`, `canUseInventory`...).
The key is not in the file: the server sends it in `GDM|<id>|<date>|<key>`.

## 2. Decryption

1. **Key**: the hexadecimal pairs of the key become bytes (a lone digit at the end counts on its own); in the result,
   each `%XX` becomes the byte XX. Call it K, with length L.
2. **Offset**: sum `byte mod 16` over all bytes of K; take mod 16 and multiply by 2. Call it d.
3. **Bytes**: each hexadecimal pair *i* of `mapData` becomes a byte, which is XORed (exclusive or) with `K[(i + d) mod L]`.
4. **Unescape**: in the resulting text, each `%XX` becomes the byte XX.
5. **Check**: the plain text only has the 64 symbols of the alphabet and its length is a multiple of 10. If not, the
   key is wrong.

In the real files the text, before unescaping, already has only alphabet symbols (`-` and `_` are not escaped).
The real keys, once prepared, are 128 to 400 bytes long.

## 3. Cells

10 symbols per cell; each symbol is worth 0–63 (6 bits). With `d0..d9` the values:

| Field | Bits |
|---|---|
| active | `d0 & 0x20` |
| line of sight | `d0 & 0x01` |
| height (level) | `d1 & 0x0F` |
| movement (0 = does not move) | `(d2 & 0x38) >> 3` |
| slope | `(d4 & 0x3C) >> 2` |
| floor (11 bits) | `((d0 & 0x18) << 6) | ((d2 & 0x07) << 6) | d3` |
| object 1 (14 bits) | `((d0 & 0x04) << 11) | ((d4 & 0x01) << 12) | (d5 << 6) | d6` |
| object 2 (14 bits) | `((d0 & 0x02) << 12) | ((d7 & 0x01) << 12) | (d8 << 6) | d9` |
| interactive | `(d7 & 0x02) >> 1` |

Rotation and mirroring of the floor and the objects: see `08-graficos-de-mapa.md` (`Cell::layers`). The remaining bits
have no known field; the cell keeps the 10 raw values.

## 4. Geometry

The map is drawn at the origin (0, 0) of the play area, **without centering**: the cells occupy 0 to 742 × 0 to 432 and the half-tiles
along the top and left edges are cut off by the window, as in the original client (an earlier version had centered the map).

- Alternating rows: the first with `largura` cells, the second with `largura - 1` (offset by half a cell), and so on.
  The number of cells is usually `largura × altura + (largura − 1) × (altura − 1)` (479 for 15×17),
  but there are maps with another total: use what the text gives.
- Rhombus of 53 × 27 pixels in the original client; row by row, 13.5 pixels down; each height level above
  7 rises 20 pixels.

## 5. Verified

With the real files and the server keys (tests behind an environment variable): 9,460 files open;
9,245 of 9,248 maps with a key on the server decrypt (the remaining 3 have a wrong key on the server itself);
4,163,672 cells read.
