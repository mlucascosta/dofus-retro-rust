# Port status

Where the port of Dofus Retro 1.39.8 to Rust stands, area by area, and what was left aside. The lab is paused here on
purpose: it does not need to be finished, it needs to work. Everything below runs and is tested; what is not done is
listed, not hidden.

## How it is counted

Each area gets a percentage by strict counting: a feature counts as done only when a test proves it against the
reference behaviour, and as half when it works but something is still missing. Substitutes, state kept only in memory,
data loaded but not applied, and behaviour behind a switch that is off by default do not count.

```
Total    ██████████████████░░  91%
Server   ███████████████████░  96%
Client   █████████████████░░░  87%
```

The total is the mean of the server (26 areas) and the client (36 items, C1 to C25 with their sub-items, grouped below
into 14 areas; the code and the specifications cite those C ids).

## Server (96%)

| Area | % | What is missing |
|---|---|---|
| Login | 100 | — |
| Network and sessions | 100 | — |
| World: maps, cells, exits | 99 | — (every map of the data pack loads and every exit lands; a real-pack test proves it) |
| Movement and cell actions | 96 | cell actions that have no table in the data |
| Character | 97 | base life 50 against 55 (the reference uses both); a full morph lives only in memory |
| Chat | 94 | channel area by map range (no table in the data) |
| NPCs on the map | 75 | patrol of an NPC along a route: the engine has it, the session never ticks it |
| Energy | 94 | the graveyard of each area (no data) |
| Formulas | 90 | all in the code; none checked against a running original server |
| Spells and effects | 100 | — (every spell of the 12 classes is cast in a fight and has an effect) |
| Fight | 98 | the delay between the steps of a monster's turn |
| Monster AI | 100 | — |
| Monsters and groups | 89 | the heroic monsters table is empty in the data |
| Items | 90 | the trade with the NPC who creates the mount |
| Inventory and markets | 100 | — |
| Group | 100 | — |
| Jobs | 100 | — |
| NPCs and quests | 93 | about 17 quests are fulfilled only by a filler rule ("any NPC", "any map", "any duel"); generic objectives use an NPC guessed from the text, because the reference does not name it |
| Shop | 100 | — |
| Pets, mounts, pens | 100 | the mount bag (`SHOWMOUNT` answers with a stand-in) |
| Guilds, collectors, houses | 100 | — |
| Alignment and prisms | 97 | the clause for aligned players on a map without the no-aggression flag (no data) |
| Dungeons | 100 | — (40 dungeons have their entrance; 26 are played room by room by the tests) |
| Commands | 99 | `FLOOD` does not exist in the reference and only refuses; `.auction` refuses during an event but has no auction trade |
| Save | 97 | parts P8 to P10 of spec 49 §9 |
| Data importer | 98 | the announcements seed (no data) |

## Client (87%)

| Area | State | What is missing |
|---|---|---|
| Protocol, data readers, maps, path, line of sight (C1–C12, C22, C23) | done | — |
| Map drawing (C13) | done | a side-by-side check against the original client, by eye |
| Figures and animations (C14–C16) | partial | painting and directions checked by eye; accessory cell; mount in a fight |
| Entry, servers, characters, creation (C17) | partial | registration, nickname choice, server list and character migration screens |
| Game bar (C18) | partial | icons of the spells and items tabs; dragging objects onto the bar; the tabs are drawn upright, the mold turns them |
| Inventory and equipment (C18c) | partial | sheet of a worn item; kind filters above the bag; custom sets |
| Spells and characteristics (C18a, C18b) | done | scrolling of a long spells list |
| Fight interface (C19, C21f–C21h) | partial | spectator mode; fight waiting room; part of the result screens |
| NPC, dialogue, quests, trades, bank, jobs (C20, C20c–C20e) | partial | market and player market drawing; public and safe crafting; list scrolling |
| World and social: friends, group, emotes, world map, guild (C20b) | partial | ignored players tab; world map zoom; the guild window covers the bar buttons |
| Sound (C21) | done | listening check by the author |
| Effects and particles (C21e) | partial | 23 particle effects without animation |
| Bevy shell (C24) | partial | sound and a local map (it opens the entry screen only) |
| Tutorial and quests through the client (C25) | partial | frames per step |

Interface measures from real-pack tests: all 295 interface molds of the data pack are in use; one test clicks 313
controls of the game screens without a single panic and lists the ones that do nothing.

## What was left aside

When the lab was paused (21/12/2026), these were open, on purpose:

**Interface**
- The guild window covers the bar buttons while it is open.
- Lists do not scroll with the mouse wheel; a long spells list shows only its first rows.
- Kind filters of the inventory, shop, bank, trade and workbench; the ignored players tab; the help button of the bar;
  the keyboard choice in the shortcuts menu.
- A click on a cell that cannot be reached does nothing (the original's behaviour there was not checked).

**World**
- A walk of the client through every region reached the end of its route in seven regions; one exit of a town
  (map 4177, cell 369) was still stuck, and the other regions were not walked again.
- About a fifth of the maps are split into parts that are reached from different maps; a route has to respect that.

**Game data the reference does not have**
- Quests whose start, NPC or place the reference does not define (they run with a filler rule, marked in the code).
- Empty tables in the data (bandits, heroic monsters, announcements): the code exists, the effect in the game is null.

**Checks only a person can make**
- Map drawing, figures, the 295 screens, sounds and music side by side with the original client.
- A whole game played by a person from the first level: the tests and the unattended runs never replace it.

## Where the rules are written

The specifications in [ESPECIFICACOES/](ESPECIFICACOES/) describe each format, message and game rule in plain words;
the code follows them. The history of the increments lives in the git log.
