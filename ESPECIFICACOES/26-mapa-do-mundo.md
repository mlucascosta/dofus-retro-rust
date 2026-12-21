# 26 — World map (world and social, fourth part)

Where the character is in the world. Everything comes from the `maps` language (`02-idioma.md`); the server does not take part. Data in
`retro_data::typed_lang::Maps`, panel in `retro_game::character` (`rows` of `Kind::WorldMap`).

## 1. Data

- Each map has a position (`x`, `y`) and a subarea; the subarea belongs to an area; the area, to a region (superarea).
- North is a smaller `y`; east is a larger `x`.
- Several maps can share the same position (interiors, floors, dungeons). The panel keeps the one with the lowest number.
- Positions are only compared within the same region: the same position in another region is another place.

## 2. On screen

The window opens from the map button on the bar (reserve panel):

- the position of the current map, the subarea, the area and the region;
- what is one position to the north, south, west and east, by the subarea's name (or "nada");
- the surroundings drawn with marks, nine by nine positions with the character in the middle: `[@]` where it is, `[ ]`
  where there is a map, ` . ` where there is not.

A map that the language does not position shows only the notice that it is not on the world map.

## 3. To check and to do

- The original's illustrated world map (the images of the regions, with scrolling and zoom), the place hints, the
  flag the player places and the compass the server sends (`IC`).
- Marking where there is actually a passage: having a map in the neighbouring position does not mean there is an exit there.
- Proven with the synthetic language and checked in a frame with the real language; it does not depend on the server.
