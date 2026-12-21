# dofus-retro-rust

A Dofus Retro 1.39.8 lab in Rust: client, login server and game server, written from scratch as a study project.

This repository contains only original Rust code, documentation and synthetic test data. It ships no game files:
no art, maps, sounds, texts or data from Dofus. To see real art or play against real data, you need your own legal
installation of the game client and your own data (see [Data pack](#data-pack)). See [NOTICE.md](NOTICE.md).

## What this is, and what it is not

- A **lab**: a study of how the Dofus Retro client and servers work, and a test bed for porting them to Rust. It is
  not a product, not a game service and not a private server, and it is not for commercial use.
- **Nothing here is for piracy.** The repository holds no game file and no way around buying or owning the game. It
  only reads files you already have from your own legal install, on your own machine.
- **All rights belong to Ankama.** Dofus, Dofus Retro, their names, worlds, characters, art, maps, music, sounds,
  texts, data and code are the property of Ankama. If Ankama asks, any part of this project comes down.

## Use of AI

This project was written with the help of AI coding assistants: they drafted code, tests and documentation under
the author's direction. The author reviews, tests and answers for every change that enters the repository.

## Status

A work in progress. [PORTE.md](PORTE.md) lists every feature with its state and what is left; the
specifications in [ESPECIFICACOES/](ESPECIFICACOES/) describe each format, message and game rule in plain words. The code follows the specifications, not the other way round.

### Progress

```
Total    ██████████████████░░  91%
Server   ███████████████████░  96%
Client   █████████████████░░░  87%
```

What each bar counts (strict counting, from the tables of [PORTE.md](PORTE.md); a feature counts as done only when a test proves it against the reference, half when it works but something is still missing):

- **Server (96%)**: 26 areas of the game server, from login and the world to fights, spells, monsters, quests,
  jobs, trade, guilds, houses, mounts, alignment, dungeons, admin commands, saving and the data importer. What is
  left is mostly data the reference itself does not have (empty tables, quests without a known start) and checks
  against a running original server.
- **Client (87%)**: 36 items of the client (grouped into 14 areas in PORTE.md): map and character drawing, animations, sound, every interface
  window, fights, the shortcut bar, the inventory, keyboard shortcuts and the two shells. What is left needs a
  person: looking at the screens and listening to the sounds side by side with the original, and playing whole
  sessions with the window.
- **Total (91%)**: the mean of the two.

Other measures, from tests that use a real data pack:

- every map of the pack loads and every exit lands on a map and a cell that exist;
- 40 dungeons have their entrance, and 26 of them are played room by room by the tests;
- 362 quests can start; 107 of them are played to the end by the server tests;
- every spell of the 12 classes is cast in a fight and has an effect;
- 313 controls of the interface are clicked by one test, which lists the ones that do nothing.

### What was left aside

The lab is paused as a working study, not a finished game (21/12/2026). Left open on purpose, detailed in
[PORTE.md](PORTE.md#what-was-left-aside):

- a few interface gaps: the guild window covers the bar buttons, lists do not scroll with the mouse wheel, some
  filter and tab buttons do nothing;
- one stuck town exit in the walk through the regions, and most regions not walked again after the route fix;
- quests and tables the reference itself does not define (they run with marked filler rules, or have no effect);
- every check that needs a person: looking at the screens and listening side by side with the original, and playing
  the whole game from the first level.

### How the lab works

The port goes in small increments, one feature at a time:

1. **Read the reference.** Each increment starts from the behaviour of the original client and server, written down
   first as a specification in plain words.
2. **Write the code and its test.** An AI coding agent writes the Rust code and a test that proves the behaviour,
   each increment in its own git worktree and branch.
3. **Check before it enters.** A script builds the increment, runs the tests and the lints of the crates it touched,
   and a name guard refuses any proper name of the game in code, comments or tests. The author (with a reviewing
   agent) reads the test changes of every increment: a test may not be loosened, deleted or renamed to pass.
4. **Test against real data.** Tests that need game data read the author's own data pack from outside the
   repository and skip when it is absent, so the repository stays free of game files.
5. **Play it.** Unattended runs drive the real client with scripts (walking every region, dungeons, quests) and
   record frames; the author plays and reports what looks or sounds wrong, and those reports become increments.
6. **Count honestly.** After each increment, [PORTE.md](PORTE.md) is updated by the strict counting above.

## Crates

| Crate | What it is |
|---|---|
| `crates/retro-protocol` | Wire format in both directions, password cipher, typed ids, every client and server message |
| `crates/retro-data` | Readers of the original client files and of every format of the data pack (PNG, frame sheets, sounds, map graphics, effects, layouts, documents, pack index) |
| `crates/converter` | `retro-converter`: builds the data pack from your own client install (language, maps, documents, index, completeness table) |
| `crates/retro-game` | Windowless core: grid, path and line of sight, scene contract, software compositor, animation, actors, sound choice, fight, UI drawn from the pack, game windows, player texts (`texts`), synthetic pack for tests |
| `crates/headless-client` | Binary that logs in, lists, creates and picks characters, enters a map and walks; fake server for tests |
| `crates/client` | The game with a window: light shell (winit + softbuffer) behind the `window` feature, sound (rodio) behind `sound` |
| `crates/server-common` | Code shared by the servers |
| `crates/login-server` | Login server: accounts, server list, queue |
| `crates/game-server` | Game server: characters, maps, NPCs, shops, trades, parties, fights (spells, effects, formulas, monster AI), jobs |
| `crates/server` | Both servers in one binary, with end-to-end tests |
| `crates/importer` | Reads the game database dump and writes the server's data tables into the data pack (outside the repository) |
| `crates/store` | Embedded database used by the servers (accounts, characters, bans, friends, items; spec 49) |
| `shells/bevy` | First step of a Bevy shell (outside the default workspace members) |

## Build and test

Requires Rust 1.85 or newer.

```sh
cargo test --workspace                       # everything, with synthetic data only
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p headless-client -- --help
```

Tests against real files or an external server are behind environment variables and do nothing when the
variables are not set.

## Play

```sh
# no data pack and no server: a synthetic world (own blocks and sounds) to see the window, walk and listen
cargo run --release -p client --features window,sound -- --synthetic

# with your data pack and a running server
DOFUS_RETRO_DADOS=~/DofusData cargo run --release -p client --features window,sound -- \
    --account <account> --password <password> --client-dir "<client folder with data/maps>"
```

What you should see: the login screen, the server list, the character list (create: pick a class, a name, Create),
then the map with animated figures. Clicking a cell shows the path and the character walks (runs from 4 cells);
clicking an edge with an exit changes map; the map music plays; the chat strip at the bottom sends a message.
`--headless 5 --capture frame.png` runs without a window.

Frames without a window: `cargo run --release -p client -- --shot ~/frames --map <id> --fight` writes
`screen-login.png`, `screen-characters.png`, `map-<id>.png`, `fight-<id>-placement.png` and `fight-<id>-turn.png`.

## Data pack

The Rust game opens no `.swf`. Everything visual and audible, and all game data, come from a folder built on your
own machine from your own client install, outside any repository, given by `DOFUS_RETRO_DADOS`. See
`ESPECIFICACOES/06-pacote-de-dados.md` for the pack and `ESPECIFICACOES/46-formato-de-dados.md` for the server
tables.

```sh
cargo build --release -p converter           # binary target/release/retro-converter
retro-converter lang <folder with versions_*.txt and swf/> <pack>
retro-converter maps <client data/maps folder> <server data folder> <pack>
retro-converter import-maps <folder with plain maps> <pack>
retro-converter docs <client folder> <pack>
retro-converter index <client folder> <pack> [pt]
retro-converter completeness <pack>
```

## Languages

- Code, comments, tests, command-line options and commit messages: English.
- Player-facing text: Brazilian Portuguese, in one place only, `retro_game::texts` (and `converter::texts` for the
  converter). The client opens the `pt` language of the data pack.
- Specifications, `PORTE.md` and every other Markdown file: English. The files keep their original (Portuguese)
  names, which the code cites. The glossary of game terms and their code names is `ESPECIFICACOES/00-glossario.md`.

## Two shells

The core (`retro-game`) knows nothing about windows; the scene is the only contract with whoever draws it
(`ESPECIFICACOES/13-cena-e-desenho.md`). The light shell (`crates/client`) draws with the core's software
compositor. The Bevy shell (`shells/bevy`, `ESPECIFICACOES/33-casca-bevy.md`) shows the core's frame as a
full-screen sprite; it takes keyboard and mouse input but plays no sound yet.

## License

MIT, see [LICENSE](LICENSE), for the original code and documentation of this repository only. Dofus is a trademark
of Ankama, and all rights on Dofus and Dofus Retro belong to Ankama; this project is not affiliated with or endorsed
by Ankama. See [NOTICE.md](NOTICE.md).
