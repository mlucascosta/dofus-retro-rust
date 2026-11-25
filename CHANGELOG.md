# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).
Detailed state per feature: [PORTE.md](PORTE.md).

## [Unreleased]

## [0.1.0] - 2026-11-25

First state of the lab.

### Protocol and data (2026-11-19)

- `retro-protocol`: wire format in both directions, password cipher, typed ids, login, character, map and movement
  messages, typed fight messages.
- `retro-data`: readers of the original client files (language, maps, documents) and of every format of the data
  pack (PNG, frame sheets, sounds, map graphics, effects, layouts, pack index), with synthetic tests.
- `converter`: `retro-converter` builds the language, maps, documents and index of the data pack, plus a
  completeness table.

### Client (2026-11-19 to 2026-11-24)

- `retro-game` core without a window: grid, path and line of sight, scene contract, software compositor, animation
  with events, actors, sound choice, synthetic data pack for tests.
- UI drawn from the data pack (templates, styles, roles), with an own fallback: login, server and character
  screens, nickname, queue, character creation and deletion.
- Game windows: characteristics, spells, inventory and worn objects, bank, quests, friends and enemies, party,
  guild, world map, emotes, NPC dialogs and shops, trades, jobs and crafting, chat.
- Fights: placement, turns, timeline with portraits, spell range, fighter card, fight end.
- `client`: light shell (winit + softbuffer) and sound (rodio) behind features; `--shot` frames without a window.
- `headless-client`: logs in, picks a character, walks, runs scripted steps (fight, exit, inventory, wear, shop, buy,
  sell, trade) for end-to-end tests.
- First step of a Bevy shell.

### Servers (2026-11-23 to 2026-11-25)

- `login-server`: accounts, server list, queue.
- `game-server`: characters, maps and exits, presence and chat, NPCs and shops, inventories, trades, parties, friends.
- Fights: solo and group fights, spells and their levels, cast checks, critical hits and failures, effects (damage,
  heal, buffs, AP/MP loss and steal, push and pull, teleport, summons, character clone, buffs triggered on damage),
  armour, erosion, formulas, fight end with XP and kamas.
- Monster AI: the game's AI types, including summons and their own behaviours.
- Jobs: gathering rules (time, quantity, respawn, tool, level).
- `server`: both servers in one binary, with end-to-end tests over sockets.

### Project (2026-11-25)

- MIT license, notice, contributing and security guides, this changelog.
- Code, comments and tests in English; player text kept in `retro_game::texts`.
- Specification of the lab's data format for the server tables.

[Unreleased]: https://github.com/mlucascosta/dofus-retro-rust/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/mlucascosta/dofus-retro-rust/releases/tag/v0.1.0
