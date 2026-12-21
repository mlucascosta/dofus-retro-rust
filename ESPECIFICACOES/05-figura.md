# 05 — Frame sheet (`folha-2`): the format of all converted art

All the client's art (figures, items, illustrations, spells, map graphics, interface) becomes a **sheet folder**.
Reader: `retro_data::sheet::FrameSheet` (`folha-2`). The old format (`folha.json` with a single `base.png` and
`mascara.png`, without a `formato` field) is still read by `retro_data::destination::Sheet`, only for compatibility.

## Files

| File | Content |
|---|---|
| `folha.json` | metadata (below) |
| `base_<n>.png` | page `n`: RGBA, frames drawn without the player's color, arranged in shelves; page of at most 4096 × 4096 |
| `mascara_<n>.png` | only when the art is painted by the program: same size as the page; each opaque point has the key color of the color cell it belongs to |
| `efeito.json` | only on spells, auras and cinematics (`09-efeitos.md`) |
| `fluxo.mp3` | only on cinematics with continuous sound on the timeline |
| `moldes/<tela>.json` | only in the program (`10-interface-e-leiautes.md`) |

## `folha.json`

| Field | Type | Meaning |
|---|---|---|
| `formato` | text | `folha-2` |
| `origem` | text | client file it came from |
| `zoom` | integer | drawing scale (the original is vector): 1 = pixels of the original client |
| `quadros_por_segundo` | number | rhythm of the original file |
| `casas_de_cor` | object `"casa": peças` | color cells (1 to 5) used and how many paintable pieces each one has |
| `chaves_da_mascara` | object `"casa": [r, g, b]` | color of each cell in the mask (1 red, 2 green, 3 blue, 4 yellow, 5 cyan) |
| `paginas` | list | `{base, mascara (or null), largura, altura}` |
| `animacoes` | list | one entry per drawn symbol (below) |
| `sem_desenho` | list of names | symbols that the external drawer could not draw (corrupted shape in the file); they stay out of `animacoes` |
| `quadros_repetidos` | integer | how many frames reuse the position of an identical frame |

Animation: `nome` (the exported name in the file, or `raiz` for the main timeline), `acao` and `direcao` (from the
name: `walkR` → `walk`, `R`; directions `S R L F B`), `camada` (`frente`, `tras` or null: suffixes `_Front`/`_Back` of
mounts), `largura` and `altura` of the frame (all frames of the animation have the same size), `ancora` `[x, y]`,
`ancora_conferida`, `quadros` (list of `[página, x, y]`, upper-left corner), and when present: `eventos`,
`encaixes`, `simbolo` (number in the original file), `aleatorio` and `numero` (map graphics, `08`),
`quadros_que_faltam` (when the external drawer fell in the middle of the animation: the frames that exist are right,
the last ones are missing).

Frames identical point by point (base and mask) are stored only once: the following ones point to the same
`[página, x, y]` (`quadros_repetidos` in `folha.json` counts how many). The reader does not require distinct positions.

The reader refuses: different format, page with a name that leaves the folder, frame outside the page, animation without
frames, event after the last frame, attachment with a different number of frames, page with a size different from the declared one.

## Anchor

The anchor is the point of the frame (in sheet pixels) that sits over the **symbol's origin**: the center of the cell, for
figures and map graphics. To place on screen a frame drawn with zoom `z`: corner = origin − anchor ÷ `z`.

How the converter arrives at an exact anchor (and why the earlier one was wrong):

- The external drawer (JPEXS) draws each frame on a canvas the size of the **box of everything the clip contains in
  all frames**. The old calculation redid this box, but ignored two things the drawer counts: (1) empty clips — such as the
  attachment point of an accessory — enter the box as a point at their position; (2) pieces placed with the new placement
  form (the one that admits filters), which were skipped. That is why it matched only in part. Measured on
  character 80 (101 animations drawn by JPEXS, zoom 1): counting the new placements but not the empty clips, 80 of 101
  match; counting the empties, 96 of 101 (in the other 4 the calculation gives a box larger than the drawer's; cause not
  isolated). With the envelope, the anchor no longer depends on this calculation.
- To avoid depending on redoing the drawer's calculation, each symbol is drawn inside an **envelope**: a new clip with the
  symbol at the origin and a transparent frame the size of the computed box plus 32 pixels of margin.
  The canvas comes out the size of the frame and the symbol's origin falls on a known point. When there is a filter (blur,
  glow, shadow), the drawer widens the canvas equally on both sides; the margin is half the surplus (checked with
  synthetic files with different blurs in x and y).
- Then each animation is cropped by the box of the visible points of all frames, and the anchor follows the crop.
- `ancora_conferida` = the canvas came out the expected size (or larger, only where there is a filter).

## Painting (color cells)

The program paints pieces by the character's colors (cells 1 to 5; 1 to 3 are the colors chosen by the player, deduction).
The converter makes a second copy of the file in which each paintable piece becomes the flat key color of its cell; where the
two versions differ, the point goes to the mask. Reading: `point_slot` (nearest key color, tolerance 96).
The exact rule for mixing the color with the drawing **has not yet been checked** with the client open (the preview multiplies).

## Per-frame events

Read from the code of each frame, simulating the timeline: each child clip advances one frame per frame of the parent since
it was placed (and returns to the start at the end). The code of a frame counts when the clip reaches that frame; a clip of
one frame only counts on arrival.

| `tipo` | When | Fields |
|---|---|---|
| `som` | the code requests a sound by name from the program's sound object; or the frame starts an embedded sound | `nome`; `som` = id in the sound index (`07-sons.md`) or null if the name does not exist there |
| `fim` | the code tells the program that the animation ended | — |
| `parar` | the animation's own timeline stops | — |
| `remover` | a clip removes itself (end of effect) | `caminho` |

## Attachment points for accessories

Empty clips whose code asks the program to "attach the accessory of cell N (in direction D)" mark where hat, cape,
weapon etc. are placed. For each one: `encaixes["N"]` or `encaixes["N:D"]` = list with one item per frame, `[x, y, a, b,
c, d]` (position in pixels of the sheet relative to the frame's corner, and the point's scale/rotation matrix) or null when the
point is not visible in that frame.

## Mount

Each action of the mount has two animations, `..._Back` (`camada: tras`) and `..._Front` (`camada: frente`); the engine
draws back, rider, front. The rider comes from `figuras/chevauchor/<n>`.

## Pending

- Directions that are missing (3 of the 8) come out by mirroring: to be specified with the client open.
- The exact painting rule (above).
- Accessories (`figuras/accessories/*`): each exported symbol is an animation; the link item → symbol comes from the
  `items` language and from the server (to be specified).
