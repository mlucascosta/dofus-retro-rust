# 13 — Scene and drawing (the drawing contract)

Own specification. It applies to the crate `retro-game` (core without a window) and to any shell that draws.

## 1. Division

- **Core** (`retro-game`): game state, actors, animations, sound (only the choice), minimal interface. It does not depend on
  a window, graphics card or sound. On each frame, it assembles a **scene**.
- **Shell**: opens the window, reads keyboard and mouse, turns the scene into pixels, plays the sound commands and takes care of
  the network. Today: `client` (winit + softbuffer, the core's software compositor). Another shell (Bevy, graphics card)
  only needs to implement the same contract.
- The scene is **the only contract** between game and drawing. The shell does not know maps, actors or animations; the core
  does not know windows.

## 2. The scene

Size (width × height), background colour and a list of items in order. Each item is one of:

| Item | Fields |
|---|---|
| Piece | sheet, page, crop (x, y, w, h) on the page, anchor (point of the crop over the origin), sheet zoom (sheet pixels per scene pixel), origin (x, y) in the scene, scale (sx, sy; negative = mirror), rotation in quarter turns (clockwise, after the scale), colours per slot (up to 5, optional), opacity 0–1 |
| Rectangle | x, y, width, height, RGBA colour |
| Text | x, y, text, colour, integer scale (8 × 8 bitmap font) |

Order: layer, then depth, then insertion order (the first one stays underneath). Layers: background (0), ground
(1), object 1 (2), world (3: map object 2 and actors together), above the world (4), interface (10). Depth in the
world: map object 2 of cell `c` uses the map depth (`08`); the actor on cell `c` uses `c × 100 + 50` (in front
of the object of its own cell, behind the following cells).

## 3. How a piece becomes pixels (software compositor)

For each pixel of the scene inside the piece's box, take the **centre** of the pixel, apply the inverse of
(scale/zoom, then rotation) relative to the origin, add the anchor and read the nearest sheet point (without
filtering). A transparent point does not paint. If the piece has colours and the sheet has a mask, the mask point with alpha ≥ 128
gives the slot (the nearest colour key of the sheet); the slot colour enters through the **paint rule** and the result is
blended on top with normal transparency multiplied by the opacity.

**Paint rule — to be checked against the original.** It lives in a single place (`compositor::PAINT_RULE`). Current value:
*replace* (the slot colour replaces the RGB of the point, keeping the transparency). Alternative already implemented:
*multiply*. The author checks on the Mac with the painted character side by side with the original client.

## 4. Animation

The frame comes from the **time** (ms since the start × the sheet's frames per second), not from the number of frames drawn.
A loop returns to the start; without a loop it stops on the last one. Sheet events (`som`, `fim`, `parar`, `remover`) fire **once**
when the frame is reached (also when several frames pass between two steps). `parar` freezes on the frame;
`fim` (or the last frame without a loop) notifies the owner, which goes back to the stopped animation; `remover` removes the effect.

Protocol direction (0–7) → sheet letter and mirror: 0 `R`, 1 `F`, 2 `S`, 3 `F` mirrored, 4 `R` mirrored,
5 `B` mirrored, 6 `L`, 7 `B`. **To be checked** (pending from `05`), in a single place (`animation::SHEET_DIRECTION`).
Missing animation: the opposite direction mirrored, then `S`, then the first of the action.

Animated map graphics start at frame 0, or at a randomly drawn frame (deterministic by seed, cell and number)
when marked `aleatorio`.

## 5. Actors

- Walk: 0.07 px/ms; run: 0.16 px/ms; runs when the path has 4 cells or more. The position comes from the time,
  interpolated between cell centres.
- Mount: when the actor has a mount, the rider's sheet has `tras` (back) and `frente` (front) layers; order: back mount,
  rider, front mount (test mount: sprite 7002).
- Accessories: the attachment points of the frame (position + matrix) receive the accessory's sheet through the item's graphic; the accessory's
  slot by position: 1 to 5 (to be checked).

## 6. Logical scene and 2D translation

There are two levels (C23, done on 19/11/2026):

1. **Logical scene** (`retro_game::logical::LogicalScene`), assembled by the core (`GameState::logical_scene`), **without
   pixels**: the map (number and seed of the randomly drawn initial frames), the instant, the highlighted cells (requested path,
   in order, without repetition) and each actor (`LogicalActor`) with number, type, name, sprite, scale, three colours,
   visible items, mount (sprite and colours), **place**, protocol direction, animation action by name (`static`,
   `walk`, `run`...) and the animation clock (`Animator`: start, loop, stopped frame). Place (`ActorPlace`): on
   a cell, or between two neighbouring cells with the progress from 0 to 1 while walking; the depth cell is the
   nearest one (progress < 0.5 → the exit one). Nothing here refers to sheet, page, crop or screen pixel.
2. **2D translation** (`retro_game::render2d::render`), used by the 2D shells: places the map pieces (`08`), the
   path rhombuses, the pieces of each actor (back mount, body or rider, accessories on the attachment points, front
   mount), a marker when the sprite is missing from the package and the names of the characters. The point of a place on the
   screen is the centre of the cell, or the line between the two centres (`screen_point`). `GameState::scene` is exactly
   `render(logical_scene())`.

A future 3D shell (decision of the author: 3D scenery, fixed isometric camera, characters with cel shading) reads the same
logical scene and changes only the translation: it places models on the cells, chooses the clip by action and direction, and uses the same
clock. Nothing 3D has been done yet.

## 7. How it is tested

With the synthetic package generated in the test (own art in blocks): positions by invariants (the figure's point over the
cell, coverage of the rhombus by the ground, mirror and rotation), not by stored images. The logical scene is tested **without
opening any package** (`retro-game/tests/logical_scene.rs`): places and progress during walking, actor order,
determinism, and a consumer that is not 2D (actors per cell) using only the logical scene.
