# 09 — Effects: spells, auras and cinematics

Reader: `retro_data::effect::Effect` (file `efeito.json`, `formato: efeito-1`) together with the sheet in the same folder
(`05-figura.md`). Converter: profile `feiticos` (and `interface`, for auras and cinematics).

## Origin

- `clips/spells/<n>.swf`: 274 spell animations. The animation may be on the main timeline (`raiz` animation
  of the sheet) and in exported symbols (that the code creates during the effect).
- `clips/spells/icons/<n>.swf`: 541 spell icons (image sheet; zoom 1; no `efeito.json`).
- `clips/auras/*.swf` (4) and `clips/cinematics/*.swf` (11): same classification.

## What the code does

Classification by the code of each file (without running it), in three types:

| `tipo` | Criterion | What the engine does |
|---|---|---|
| `linha_do_tempo` | the code only plays sound, signals end, stops or removes the clip | plays the sheet; the events are in the sheet |
| `orientado` | uses data the game passes to the effect — origin cell (`origem`), destination cell (`destino`), angle (`angulo`), angle computed between two points (`angulo_calculado`), spell level (`nivel`) or rotation (`rotacao`) — without creating clips or drawing numbers | plays the sheet positioned and rotated by the `entradas`; **needs the engine** for the exact rule of each entry |
| `particulas` | creates clips (`clipes_criados` = exported names the code uses), draws random numbers, runs code on each frame or uses a timer | **needs the engine**: a particle executor; the sheet carries each particle as an animation |

`efeito.json`: `tipo`, `entradas`, `sinais` (hints: `onEnterFrame`, `attachMovie`, `setInterval`, `Math`,
`aleatorio`, `duplica_clipe`, `relogio`), `clipes_criados`, `precisa_do_motor`, `duracao_quadros` (frames of the
main timeline).

Numeric parameters of trajectory and particles (speeds, quantities, fixed angles) are in the code as constants, not as
data: they are not extracted. For the `orientado` and `particulas` effects, the exact behavior is reimplemented in the
engine from the game's behavior, one effect at a time (`PORTE.md`).

## Classification in the real files (815 files of `clips/spells`)

| Type | Files |
|---|---|
| icon (`icons/`) | 541 |
| `linha_do_tempo` | 83 |
| `orientado` | 35 |
| `particulas` | 156 (76 only draw numbers — frame or initial position —, 80 create clips or run code on each frame; 66 of the 156 also use entries) |
| **total** | **815** |

Entries used by the 274 animation files: destination 55, origin 32, angle 27, level 23, rotation 14, computed
angle 11. Auras: 2 `linha_do_tempo`, 2 `particulas` (timer and draw). Cinematics: 11 `linha_do_tempo`.

## Executor in the scene (19/11/2026)

The effect of a spell cast in a fight plays on the scene by the animation number the server sends (`GA;300`): see
`16-interface-do-pacote.md` §4 (place per type, events, end). Particles: there is a new executor
(`crates/retro-game/src/particles.rs`, which `16` §4 describes); the trajectory and quantity values are ours, to be checked against the original.
