# 15 — Fight (C19)

Own specification, written from the behavior of the real server and the formats measured on it. Implementation:
`retro_protocol::fight` (messages), `retro_game::fight` (state and client-side checks), `retro_game::state` (link to the game),
`retro_game::ui` (reserve panel), `headless_client::fake_server`
(invented fight for the tests).

## 1. Server messages

| Message | Form | Type in code |
|---|---|---|
| entered the fight | `GJK<estado>\|<cancelar>\|<duelo>\|<espectador>\|<tempo ms>\|<tipo>` | `FightJoined(FightJoin)` |
| placement cells | `GP<células do time 0>\|<células do time 1>\|<meu time>` (two letters per cell, the path alphabet) | `FightPlaces` |
| cell swap during placement | `GIC\|<id>;<célula>;1\|...` | `FightCells` |
| ready | `GR<0\|1><id>` | `FighterReady` |
| start | `GS` | `FightStarted` |
| turn order | `GTL\|<id>\|...` | `TurnOrder` |
| start of turn | `GTS<id>\|<tempo ms>[\|<turno>]` | `TurnStarted` |
| end of turn, ready for the next | `GTF<id>`, `GTR<id>` | `TurnFinished`, `TurnReady` |
| fighters' state | `GTM\|<id>;1` (dead) or `\|<id>;0;<vida>;<PA>;<PM>;<célula ou -1>;;<vida máxima>` | `FighterStates` |
| sequence of actions | `GAS<id>`, `GAF<n>\|<id>` | `ActionStarted`, `ActionFinishedBy` |
| end | `GE<duração ms>\|<personagem>\|<tipo>\|` and one entry `2;<id>;<nome>;<nível>;<figura>;<morto>;<xp mín>;<xp>;<xp máx>;<xp ganho>;;;;<kamas>\|` per character (spec 41 §4o); `retro_protocol::fight::read_fight_end` reads | `FightEnded`, `FightEnd` |

Fight actions inside `GA;<tipo>;<origem>;<dados>` (`FightAction`): `300`/`301` spell cast (`<feitiço>,<célula>,
<figura>,<nível>,...`; 301 = critical hit), `100` life (`<alvo>,<±n>`), `102` AP and `129` MP (`<lutador>,<±n>`). Walking
in the fight is the same `GA<ação>;1;<id>;<caminho>` as outside it. Death arrives through `GTM` (`;1`) and through life at zero;
a dedicated action number for death has not been confirmed on the real server and is not used.

From the client (these already existed): `Gp<célula>` place, `GR1`/`GR0` ready, `GA001<caminho>` walk, `GA300<feitiço>;<célula>`
cast, `Gt` pass the turn, `GKK<ação>` end of walk.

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
  sight" requires the map line (`12`) **and** no fighter in the middle cells (this second part **to check** against
  the server; the map part was already checked in C12). `castable` gives the valid cells.
- Refusal: one reason (`FightRefusal`) and one text for the player in `retro_game::texts::fight_refusal`.

## 4. On screen

The logical scene (`13` §6) highlights: in placement, the cells of my team; on my turn, the reachable cells, or the range of the chosen spell.
Click on a cell: places, walks or casts (with the spell chosen); click on the bar
chooses the spell; Enter with an empty chat: ready (placement) or passes the turn.

Today's fight panel is the **own reserve** (plain text in the bottom panel: phase or turn, time, AP/MP, life
of each fighter). By the author's rule (19/11/2026), the fight screen must use the graphics and layout of the package
(families `interface` and `leiaute-1`), with the component → role link as in `14`; this **has not been done yet**: the
names of the fight templates in the real package were not identified here (there is no real package on this machine).

## 5. How it is tested

- Messages: round trip with synthetic samples in the server format (`retro-protocol/tests/fight.rs`).
- State and checks: synthetic map, no package (`retro-game/tests/fight.rs`).
- Whole fight without a window against the fake server (`client/tests/headless_fight.rs`): get close to the group, place,
  stand ready, see the reachable cells, walk, choose a spell, see the range, cast until the monster falls, return to the map. The
  fight rules of the fake server are invented (every spell costs 3 AP, range 1 to 6, takes 10 life).
- Frames without a server: `client --shot <pasta> --map <n> --fight` records the placement and a turn with the range
  (`retro-game/tests/shot.rs` with the synthetic package). **Against the real server: not run.**
