# 15 — Fight

Written from the behavior and the message formats of the real server. Implementation:
`retro_protocol::fight` (messages), `retro_game::fight` (state and client-side checks), `retro_game::state` (link to the game),
`retro_game::ui` (reserve panel), `headless_client::fake_server`
(invented fight for the tests).

## 1. Server messages

| Message | Form | Type in code |
|---|---|---|
| entered the fight | `GJK<state>\|<cancel>\|<duel>\|<spectator>\|<time ms>\|<type>` | `FightJoined(FightJoin)` |
| placement cells | `GP<cells of team 0>\|<cells of team 1>\|<my team>` (two letters per cell, the path alphabet) | `FightPlaces` |
| cell swap during placement | `GIC\|<id>;<cell>;1\|...` | `FightCells` |
| ready | `GR<0\|1><id>` | `FighterReady` |
| start | `GS` | `FightStarted` |
| turn order | `GTL\|<id>\|...` | `TurnOrder` |
| start of turn | `GTS<id>\|<time ms>[\|<turn>]` | `TurnStarted` |
| end of turn, ready for the next | `GTF<id>`, `GTR<id>` | `TurnFinished`, `TurnReady` |
| fighters' state | `GTM\|<id>;1` (dead) or `\|<id>;0;<life>;<AP>;<MP>;<cell or -1>;;<max life>` | `FighterStates` |
| sequence of actions | `GAS<id>`, `GAF<n>\|<id>` | `ActionStarted`, `ActionFinishedBy` |
| end | `GE<duration ms>\|<character>\|<type>\|` and one entry `2;<id>;<name>;<level>;<sprite>;<dead>;<min xp>;<xp>;<max xp>;<xp gained>;;;;<kamas>\|` per character (spec 41 §4o); `retro_protocol::fight::read_fight_end` reads | `FightEnded`, `FightEnd` |

Fight actions inside `GA;<type>;<origin>;<data>` (`FightAction`): `300`/`301` spell cast (`<spell>,<cell>,
<sprite>,<level>,...`; 301 = critical hit), `100` life (`<target>,<±n>`), `102` AP and `129` MP (`<fighter>,<±n>`). Walking
in the fight is the same `GA<action>;1;<id>;<path>` as outside it. Death arrives through `GTM` (`;1`) and through life at zero;
a dedicated action number for death has not been confirmed on the real server and is not used.

From the client: `Gp<cell>` place, `GR1`/`GR0` ready, `GA001<path>` walk, `GA300<spell>;<cell>`
cast, `Gt` pass the turn, `GKK<action>` end of walk.

## 2. Client state

`FightState`: phase (placement, turns, end), placement cells of the two teams and mine, fighters (team,
cell, life, AP, MP, dead, ready), order, who plays and when the turn ends, spell chosen on the bar, spells
cast. A fighter's team is that of the first placement cell in which it appears. The fight starts at `GJK` and is
forgotten on map loading after `GE`.

## 3. Checks before sending (the server decides)

- Place: only in the placement phase, on a free cell of my team.
- Walk: on my turn; path in the four fight directions, avoiding the other fighters, with at most the MP that
  remain (`reachable` gives the reachable cells).
- Cast: on my turn; enough AP; distance between the minimum and maximum range of the level (range increase is not
  counted); "only in line" requires the same column or row of the grid; "free cell" requires a cell with no fighter; "line of
  sight" requires the map line (`12`) **and** no fighter in the middle cells. The second part is **not yet checked**
  against the server. `castable` gives the valid cells.
- Refusal: one reason (`FightRefusal`) and one text for the player in `retro_game::texts::fight_refusal`.

## 4. On screen

The logical scene (`13` §6) highlights: in placement, the cells of my team; on my turn, the reachable cells, or the range of the chosen spell.
Click on a cell: places, walks or casts (with the spell chosen); click on the bar
chooses the spell; Enter with an empty chat: ready (placement) or passes the turn.

The fight panel of the client is a **reserve panel** (plain text in the bottom panel: phase or turn, time, AP/MP, life
of each fighter). The fight screen must use the graphics and layout of the package (families `interface` and
`leiaute-1`), with the component → role link as in `14`. This is **not implemented**: the names of the fight templates
in the real package are not identified in this specification.

## 5. How it is tested

- Messages: round trip with synthetic samples in the server format (`retro-protocol/tests/fight.rs`).
- State and checks: synthetic map, no package (`retro-game/tests/fight.rs`).
- Whole fight without a window against the fake server (`client/tests/headless_fight.rs`): placement, ready, reachable
  cells, walk, spell choice and range, casts until the monster falls, return to the map. The fight rules of the fake
  server are invented (every spell costs 3 AP, range 1 to 6, takes 10 life).
- Images without a server: `client --shot <folder> --map <n> --fight` writes the placement and a turn with the range
  (`retro-game/tests/shot.rs` with the synthetic package). **Not yet run against the real server.**
