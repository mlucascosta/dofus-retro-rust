# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).
Detailed state per feature: [PORTE.md](PORTE.md).

## [Unreleased]

### Added

- `importer` crate: reads the game database dump as a stream and writes the spell, monster and grade, experience,
  gathering and fishing tables, the monster groups of the maps and of the map scripts, dialog answer actions, monster
  alignment and wisdom.
- Gathering from map objects: per-cell state, a map timer and the gathering action, with reward packets, job
  level-up packets and interruption when the character leaves the map.
- Fishing on the same gathering action: chance by level and hour, rods, and items from a list.
- Jobs learned from NPC dialog answers; dialog answers can also give or take items, add kamas and teleport the
  character. Jobs and their experience are saved in the character file.
- Spell effects 79 and 788 (damage turned into a heal or multiplied, and gains per fight), 606 to 611 (triggered by
  damage taken), 150 (invisibility), 50 and 51 (carrying and throwing), and 8 (cell swap).
- Fighter states (effects 950 and 951) with turns and end-of-buff removal, cast checks for needed and forbidden
  states, and state packets for a fighter who joins a fight in progress.
- Tackle: a fighter that walks next to foes can be stopped by the game's random check, for characters and monsters.
- Reconnection: a fighter whose connection drops stays in its fight, its turn passes on its own, and the character
  comes back on login. It leaves the fight after the sixth disconnection or when its countdown reaches zero.
- Turn clock for every fighter (30 seconds plus 2 seconds) and a 45-second placement that starts the fight by itself.
- Character energy (0 to 10000): a character that loses a fight loses 10 times its level, and the energy is saved in the character file.
- Monster groups: random groups draw only neutral monsters, fixed groups come from the map scripts with a respawn
  time, and groups are limited per map.
- Monster behaviour for the game's models 1, 2, 3, 100 and 102, and for the clone created by effect 180.

### Changed

- Effect 180 clones the character with the character's fighter line.
- Teleport of a monster lands without a sight or direction test, as in the game.
- A group count of zero or less gives no monster group.

### Fixed

- Heal jets take the middle value of their dice.
- AP and MP losses are no longer capped at the points the target has left in the turn.
- Rooted fighters stay in place under push and pull.

Detailed state and pending items: [PORTE.md](PORTE.md).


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
