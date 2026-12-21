# 12 — Grid, path, line of sight and zones (C11, C12)

Implementation: `retro_game::grid`, `retro_game::pathfinding`, `retro_game::sight`. Written from the behavior of the
real server, measured with a test rig that
runs the rules in isolation; no code copied.

## Grid

Cell numbers as in `03-mapa.md` (alternating rows of `w` and `w − 1`). All calculations use signed integers
and division that truncates toward zero (also true for negative numbers, which appear in the sight and zone rules).

- Coordinates: `y = c ÷ (2w − 1) − ((c mod (2w − 1)) mod w)`; `x = (c − (w − 1)·y) ÷ w`.
- Distance: `|Δx| + |Δy|`.
- Neighbor in direction `d`: 0 `+1`, 1 `+w`, 2 `+(2w − 1)`, 3 `+(w − 1)`, 4 `−1`, 5 `−w`, 6 `−(2w − 1)`, 7 `−(w − 1)`.
  In fights, the even directions (the screen's straight lines) do not apply. If the neighbor falls on the **edge**, there is no neighbor (−1).
- Edge: with `y' = (c mod t) mod w − c ÷ t` (`t = 2w − 1`) and `x' = (c + y'·(w − 1)) ÷ w`, the cell is an edge when
  `x' − y' = 0`, `x' + y' = 2(w − 1)`, `x' − y' = 2(h − 1)` or `x' + y' = 0`.
- Walkable: active and movement > 0 outside fights; movement ≥ 2 in fights. (The server also consults the interactive objects
  of the cell, which depend on server tables; the client does not have them, and the rig runs without them.)

## Path search (client)

A* in 8 directions (4 in fights), only through walkable and unoccupied cells; step cost = its length on screen
(53 for horizontals, 27 for verticals, ~29.7 for diagonals); estimate = on-screen distance to the target. Ties: the
one that entered the queue first. The original may choose another path of the same length; the server accepts any
valid path. **To check with the client open**: the cost of each direction (today, the on-screen distance).

Compression for the protocol: one step per straight stretch, with the direction and the cell at the end of the stretch; a stretch of more than
64 cells is split.

## Checking a path (server, outside fights)

A destination that is not walkable → refused. For each stretch (direction `d`, cell `T`), from the current cell, up to 64 times:
the next neighbor in `d`; if it is `T`, the stretch counts if `T` is walkable (otherwise it stops at the previous one, not counting the last step); if
it is not `T`: number off the map → continue; cell with an end-of-movement action → stop on it; cell that is not walkable → stop at
the previous one (counting the step). Without reaching `T` in 64 steps → invalid path (the server answers with a
movement that does not leave the spot). Stopping with 0 steps = refused.

## Line of sight (server rule)

Lists the "middle" cells: while the distance between the two ends is greater than 2 (up to 300 turns), moves both ends toward each other,
in the fight direction of the axis with the larger difference (`x`: directions 1/5; `y`: 3/7); an axis tie on the first turn = perfect diagonal (goes straight from the first to the second, with no fight rule, up to 100
steps); a tie later = axis switch. Each new end enters the list.
If the final distance is 2, the middle cell enters.
There is sight if no cell in the list (within the map) has its sight bit turned off.

## Zones

`<letra><tamanho>` (size in the 64-symbol alphabet): `C` circle (expands `tamanho` times in the 4 fight directions), `X`
cross (`tamanho` steps in each fight direction), `L` line (`tamanho` steps past the target, in the fight direction in which the target is in a straight line from the caster;
with no straight line, only the target); `P` and those not implemented on the server (`T`,
`O`, `D`, `R`) = only the target. Only cells inside the map enter, without repeats.

## Checked (19/11/2026, cloud)

rig against the real server, on 150 real maps (one per ~60 server map scripts),
fixed draw: **2.480 search paths accepted with the same number of steps and the same path returned; 1.483
random paths (straight ones, many wrong) with the same check; 2.550 lines of sight; 1.200 zones; 2.550
distances — 0 differences.** Test: `retro-game/tests/real_server.rs` (behind `DOFUS_RETRO_SERVER_DATA` and
`DOFUS_RETRO_RIG`); the repository's cases are synthetic (`tests/caminho_sintetico.rs`).

Outside what was measured: end-of-movement actions (they depend on the server's scripts; the client does not know them and the server
cuts the path at them), aggressive monsters, interactive objects and the fight rules (tackle, traps, occupied cells),
which belong to the fight phase.
