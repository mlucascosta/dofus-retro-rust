# 33. Bevy shell

Specification of the second shell (`PORTE.md`), the one that shows the core's frame with Bevy instead of
winit + softbuffer. Read together with `13-cena-e-desenho.md`.

## 1. Where it lives

- Crate `shells/bevy` (name `bevy-shell`), **outside the main workspace**: it has its own empty `[workspace]`, so
  `cargo test --workspace` at the root never compiles Bevy. It depends on `retro-game`, `retro-data` and the `client` crate
  (no features: the light client's `App`, no window or sound) by relative path.
- Bevy 0.15 (0.15.3 in Cargo.lock) with `default-features = false` and only: `bevy_asset`, `bevy_core_pipeline`,
  `bevy_render`, `bevy_sprite`, `bevy_window`, `bevy_winit` (mouse and keyboard come with `bevy_winit`). No 3D, audio,
  interface or image readers: the frame already comes in memory, in RGBA.
- The `shells/bevy/target` folder is outside git (`.gitignore`). It takes about 2.8 GB after building.
- Outside the repository's CI: the CI only knows the main workspace. Building the shell is manual, here.

## 2. What the shell does

- **Live core**: the `Core` trait (`step`, `event`, `frame`) is implemented by `client::app::App`, the same object the light shell
  runs. It stays as a non-`Send` resource (`CoreHandle`), because the `App` has a sound player `Box<dyn ...>`.
- **Frame per tick** (`step_and_draw`): gives the clock to the core (`step`), gets the frame (`frame`) and copies the pixels
  to the image already on screen (`FrameImage`, updated by `copy_frame`, without creating a new image).
- **Input** (`forward_input`), in this order: cursor movement (`Event::Pointer`), left button click
  (`Event::Click`, at the last cursor point) and keys.
  - Cursor and click go through `window_to_frame(cursor, janela, quadro)`: a pure function with the `AutoMin` camera scale
    (the largest scale that fits, centered). Side or top bars and anything outside the image return `None`.
  - Keys (`key_event`, by `KeyCode`): `Enter` and `NumpadEnter` → `Confirm`; `Backspace` → `Backspace`; `Tab` →
    `NextField`; `Space` → `Text(' ')`. The other keys send the characters of `logical_key` (`Key::Character`),
    without controls, as `Text(c)`. Only the press counts (not the release).
- `build_app(headless, core)`: with a window, `DefaultPlugins` (window of 742 × 556 on opening) and the 2D camera
  `AutoMin`; without a window (`headless = true`), `MinimalPlugins`, `AssetPlugin`, `InputPlugin` and the cursor event, only for
  tests.
- `main` (with a window): reads `DOFUS_RETRO_DADOS` (package folder, required), opens the core without a server, on the entry
  screen. It is not run in the development checks: it opens a window.
- `frame_from_pack(folder, map)` builds a frame from the package for `--shot`; `main` does not use it.

## 3. What is missing

1. **Local map**: `main` opens the entry screen. To open a package map, what `--shot` assembles is needed
   (character, map state and game screen); this is not implemented.
2. **Sound**: the light shell plays the core's commands with `rodio`; Bevy does not play anything yet.
3. **Atlas per page and color mask**: the core today delivers a ready frame. When the scene is drawn in pieces by the
   graphics card (sprites with an atlas per page, color mask as a material), that goes in here,
   without touching the core.
4. **Visual check**: not part of the automated checks, which open no window.

## 4. Scripted mode (no window)

- `bevy-shell --play SCRIPT [--record FOLDER] [--every MS] [--login ADDRESS] [--account ACCOUNT] [--password PASSWORD]`
  (with `DOFUS_RETRO_DADOS`). Assembles the Bevy `App` with `build_app(true, ...)` (no window or render), opens a fake
  window of 742 × 556 with `PrimaryWindow` only for input and sends each action through the events that `forward_input` reads.
- Script, one action per line (empty lines and `#` are ignored): `wait MS`, `click X Y` (points of the frame),
  `key Enter|Tab|Backspace|Space`, `type TEXTO` (`$CONTA` and `$SENHA` take the values given on the command line, so the
  script does not store the account), `shot NAME` (writes `FOLDER/NN-NAME.png`, NN is the frame order). With `--every MS`, writes
  a frame every MS during the `wait`s (`NN-tempo-<ms>.png`).
- A script error says the line (`linha N: ...`) and exits before opening the server.
- Module `shells/bevy/src/play.rs` (tests with a core that only records events: parsing, a click lands on a point of the
  frame, keys and text, `$CONTA` without a flag, `wait`, `shot` and `--every`).
- A run against a real local server goes through the login screen (click OK), the server list, the character choice and
  the starting map, and a click on a ground cell lands on the map.
- Not done: inventory and NPC (the button and its coordinate are not in the frame).

## 5. How it is tested

- `cargo test` inside `shells/bevy` (8 tests, no window): assembly with a frame of the core's size; each tick
  updates the same image (without creating another); `window_to_frame` (center, corners, outside, side bars, window with
  another scale and window with no area); input reaching the fake core (cursor, click, Enter, letter) and a click on a bar that
  does not reach it; mapping of the command keys.
- `cargo clippy --all-targets` inside `shells/bevy`: no warnings.
- `cargo build --release` inside `shells/bevy`: compiles (there is a future-incompatibility warning from the `block` crate, a Bevy dependency).
- The visual check is done by running the shell with `DOFUS_RETRO_DADOS` pointing to the package folder.
