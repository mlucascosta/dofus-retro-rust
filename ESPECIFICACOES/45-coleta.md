# 45. Gathering (harvesting resources from map objects)

State as of 25/11/2026. The rules below are in our own words. **Rules not yet confirmed against the official game.**

## 1. Gathering in the game

- Gathering is driven by data tables and scripts: the `SKILLS` table (skill → function), the skills of each trade and the animations of the objects. Code bridges: the action entry, the cell state with the `GA` packet, and the received item, the trade level and the character's XP.
- A resource is an **interactive object** of the map (tree, ore, plant, fish). The object has a list of skills (`RegisterIODef(id, ResourceObjectType, {perícia})`, for example the ash tree, id 1, skill 6). The object's graphic (sprite) links to the object id (example: `[7500] = 1`).
- The skill (id) is what the client sends: `GA500<célula>;<perícia>`.

## 2. Packets and steps, in order

1. **Client**: `GA500<célula>;<perícia>`. Our side already reads and writes this packet: `crates/retro-protocol/src/client.rs`
   (`UseSkill`, lines 70, 386 and 427).
2. **Entry**: the action is kept and `startActionOnCell` is called. On this path the game only checks whether the cell's object **allows** the skill (`allowSkill`). There is no distance check between the character and the
   cell. If it does not allow it, nothing is sent (the game records "cheat attempt" and leaves).
3. **Dispatch**: the character calls `onSkillUse`, which falls into the player's skill handler. Unknown skill: only a log.
4. **Requirements**: the character knows the trade (level greater than zero; zero is a refusal), has the minimum level of the skill, and the tool in the weapon matches the trade's type or the list of ids. Any failure: **return with no packet**.
   Pending: the chat message for this failure is not yet defined.
5. **Cell state** must be `ready`. If not, return with no packet (internal message `OBJECT NOT READY`).
6. **Cell in `locked`**: `GDF` to the map, with frame 2.
7. **Swap action** `UsingObjectAction` on the character.
8. **Actor packet**: `GA0;501;<ator>;<célula>,<duração>` for everyone on the map, including the actor. The `GA` packet is assembled as `GA` + action id + `;` + type + `;` + actor + `;` + text.
9. **Wait** for the duration: see §3.
10. **Reward**: quantity (§3); `addItem(itemID, quantidade)` and `IQ<ator>|<quantidade>`; trade XP if greater than zero, with `JX` always and, if it rose a level, `JS`, `JN`, `STATS`, `Ow` and `JO`.
11. **Cell in `in_use`** and end of the swap action.
12. **Animation by itself**: `in_use` lasts 633 ms on ores, plants and fish, and 1033 ms on trees; then it goes
    to `notready`. Each automatic swap sends `GDF`.
13. **Reappearance**: after the drawn `respawn`, counted from the reward, the cell only returns if
    it is still `notready`; then `readying` (frame 5, 1000 ms on ores and 1033 ms on trees) and `ready`.

Packets the game sends that we already have: `GDF` (`map.rs` 318-353), the map action `GA` (`map.rs` 355-395, `SkillUse`),
`IQ` (`server.rs` 408), `JS`, `JX`, `JN` (`server.rs` 328-334). **No new packet for gathering.**

## 3. Number rules

- **Duration**: `12000 - 100 x (trade level - minimum level of the skill)` ms. The level is that of the
  start of the action. With the minimum-level check, the difference goes from 0 to 100, so the duration goes from 12000 to 2000 ms.
- **Quantity**: integer drawn from 1 to `2 + difference / 5` (with division rounding down), **both extremes included**.
  The level used is that of the end of the action.
- **Reappearance**: integer drawn from 6000 to 10000 ms, extremes included. All the skills of the
  two lists (woodcutter and miner) use `{6000, 10000}`.
- **XP**: fixed per skill. Woodcutter: 10 to 75. Miner: 10 to 50.
- **Minimum level and item**: per skill, in the lists (e.g. woodcutter, ash tree: level 0, item 303,
  XP 10; miner, iron: level 0, item 312, XP 10).
- **Tool**: woodcutter type 19, miner type 21, farmer type 22. Alchemist and fisherman use a list of ids.
  Pending: the detail of the fisherman's list of ids.
- **Trades**: woodcutter 2, miner 24, alchemist 26, fisherman 36, farmer 28, butcher 56, hunter 41.

## 4. What we have and what is missing

Already in the repository, from the generated data of the client's language (`crates/retro-data/src/typed_lang.rs`):

- skills (`skills`): name, trade and whether it is a crafting skill (619-640);
- interactive objects (`interactiveobjects`): name, list of skills and type, and the graphic that links to the object (676-713);
- trade names (`jobs`, 790-800).
- On the map, the cell's object already comes from the `object2` layer and its skill is read in `state.rs` 847.

**Missing for gathering to really work** (none of this is in the generated data):

- per skill: minimum level, item id, XP, reappearance range (trade data tables, not the client);
- per trade: type or list of tools (trade data tables);
- per object graphic: duration of `in_use` and of `readying` (animation table); today we do not have the animation table;
- trade XP: the trade level table (`ExperienceTables.jobs`, comes from the database). Our
  `experiencia.txt` is the character table, not the trade one;
- the formula of the duration and of the quantity is a game rule; in Rust it lives in the code, not in the generator.

## 5. What our test client does (it is not the game's rule)

`crates/headless-client/src/fake_server.rs`: skill 6, graphic 10, 4000 ms of gathering (`GATHER_MS`), 10 XP
(`GATHER_XP`), trade 2 at level 3, an item of 1 to 3 units. All of this is our invention for the client test. Do not use it
as a rule.

## 6. Pending items (not ported, or not yet confirmed in the game)

- **Skill 161 appears twice** in the miner's list: Bauxita (level 70) and Dolomita (level 100). The last record replaces the first in the `SKILLS` table, so Bauxita is not reached by
  skill 161. Not corrected: it stays a known error until checked against the official game.
- Pending: the reappearance times and the rewards of the woodcutter and miner lists are not yet confirmed. Rare fish and the rod's distance have no rule in the reference (T294: the fishing there is only the fish table per skill, 124 to 131, with no rare draw and no range): they stop being a gap.
- **Refusal**: pending. No refusal sends a packet (`GA;0` does not appear on this path), and the client is left without an answer. We do not know
  whether the client expects something (`GKK`, end `GA`).
- **`GKK` after `GA501`**: pending what the game does at the end of a gathering action.
- **Received item packet**: `addItem` chooses between `OAKO` and others by the `display` flag. Not closed.
- **Tool with no weapon**: pending (`p:gearAt(WeaponSlot)` empty not confirmed); the game only fails if the type does not match.
- **Learning the trade**: pending (`tryLearnJob` and the initial trade level).
- **Walking to the cell** before `GA500`: pending; the game does not check distance on this path.
- **Skill without a trade**: skill 102 with a fixed reward, no trade. Left for later.

## 7. Port (round 2): pure rules in `crates/game-server/src/jobs.rs`

- `meets_level`: the trade must be known (level greater than zero) and the level must reach the minimum (§2, step 4).
- `gather_time_ms`: 12000 minus 100 per level above the minimum, `None` without a level (§3).
- `gather_quantity`: integer from 1 to `2 + difference / 5`, extremes included, drawn with a seed (§3).
- `respawn_ms`: integer from 6000 to 10000, extremes included, drawn with a seed (§3).
- `ToolRule` and `tool_matches`: tool by type or by list of ids; without a weapon, it never matches (§2, step 4).

Drawing: the seed is given by the caller, as in the spells (`spells.rs`). The tests check the limits with 20 thousand
seeds and that both extremes come out. Two wrong expectations of mine were corrected before the commit (trade 0 cannot
draw; level 30 with minimum 10 gives 10000 ms). The formula did not change.

## 8. Stop (round 3): wiring in `session/` not done

The `GA500` action still falls into `_ => Reply::default()` of `session/` (line 290 in the game-message branch), so the
client receives nothing. To connect gathering, the following is missing, in this order:

1. **Gathering skill table** (generator outside the repository, from the trade data): per skill, id,
   trade, object id (or graphic), minimum level, item id, XP, minimum and maximum reappearance (today only `skills`
   and `interactiveobjects` come from the client's language).
2. **Tool per trade**: type (19 woodcutter, 21 miner, 22 farmer) or list of ids (alchemist, fisherman; read
   the alchemist's and fisherman's data first).
3. **Animation times per graphic**: duration of `in_use` and of `readying` (animation table); without them the object does not
   return by itself to `notready`.
4. **Trade XP table** (`ExperienceTables.jobs`, from the database): today we only have the
   character's (`experiencia.txt`).
5. **Scheduler per map**: the game waits 12 s (minus what the level takes) and then 6 to 10 s; the Rust server has no time queue for that. It is not the trade's, it is the map house's: pending for whoever looks after the
   map.
6. **Object state on the map** (`LOCKED`, `IN_USE`, `NOT_READY`, `READYING`, `READY`) kept per cell, with `GDF` at
   each swap. The `GDF` type exists (`map.rs` 318-353); what keeps the state is missing.
7. **Character bridges**: `addItem` with the new object packet (not closed), `IQ` and `JX`.

With 1 to 4 ready, round 3 wires `GA500` in `session/` with an integration test (one character, a synthetic map, an
object, time passed by the test clock). With 5 and 6 missing, round 3 stays on the rule side and does not close gathering.

Extra pending item: skill 161 appears twice in the miner's list (§6). Any generated table has to say
which of the two counts (the last recorded) or leave Bauxita out, with a warning.

## 9. Game trade data (round 2 of imp2)

**Source and method.** The numbers of this section come from the game's trade tables, read by the reader of spec 46 §7
(without running anything). The importer writes the files of spec 46 §8. None of this goes into the repository.

**Object tied to the skill by the object's own list.** In the game, the gathering skill does not point to the
object through the trade table (the `obj` field only gives the name). The decision is made by the skill list of each interactive object.
So the importer looks, for each skill, for the resource objects that carry it. An `obj` field that points to another
object (the farmer has wheat redefined with an empty list) does not change the result.

**Rules confirmed by the reading** (what the generator does and what the game checks):
- Repeated skill in the same trade: the last one recorded counts (that is what the game's skill table keeps). Only
  skill 161 is repeated (miner); the last is Dolomita (level 100, item 7033, XP 50). Bauxita, of level 70, has no
  object with skill 161 and does not enter. This closes pending item P5 of spec 46 from the generator's side.
- Tool: woodcutter type 19, miner type 21, farmer type 22. The alchemist passes a list of ids, but
  gathering only copies `toolType` and a field `toolID` (singular) for the rule, which the alchemist does not fill. So the
  alchemist's gathering does not check the tool. The craft checks the list (another rule, outside this spec).
- Duration, quantity and reappearance: the formulas of §3 apply (duration calculated at the start of the action, quantity at the end). The reappearance values of all the skills of woodcutter, miner, farmer and
  alchemist are `6000` to `10000`.
- Animation times: swap to `inuse` of 633 ms (ores, plants and cereals) and 1033 ms (trees); swap to
  `readying` of 1000 ms (ores, plants and cereals) and 1033 ms (trees). The graphics and their objects are in
  `animacoes-coleta.txt`.
- Trade XP table: a list of 100 values, with level 1 at `0`. It becomes `experiencia-oficios.txt`.

**Fisherman (outside this round).** The fisherman's skills do not go through the common gathering: they have a chance of success (40% below
level 30; 100% at certain hours; 66.6% in the rest; 100% for a fixed skill), time halved on success, and the item
is chosen at random from a list. Not ported: it stays for later (spec 46 §8, P12). The draw with the same chance
and the same choice is a game rule, so it comes in together with the game's clock.

**Research in community sources.** Guides of newer versions describe gathering differently from what the tables bring.
They say gathering takes 3 seconds regardless of level, that the trade goes up to level 200, that the woodcutter
needs no tool, and that the levels of each resource are different (the ash tree opens at level 1, the oak
at 60). The tables bring: 12 seconds minus 100 ms per level above the minimum, maximum level 100, tool required.
When the two diverge, what the tables bring counts. The divergence stays as a pending item (below), and changes nothing in the code.

**Pending items (of this round)**
1. **Alchemist without tool check in gathering** (spec 46 P10): the alchemist's list of ids does not reach the
   gathering rule, although the data seems to want it checked. We follow what the tables bring. Confirm in the game.
2. **Woodcutter's reappearance and reward**: the data itself carries a warning to "fix the times". The values come out as
   they are. Confirm in the game.
3. **Fisherman** outside the table (see above).
4. **Divergence with the community** (fixed duration, maximum level 200, woodcutter without tool, resource levels). The
   table counts. Confirm in the game before changing anything.
5. **Skill 161** (spec 46 P5): the generator picks the last recorded. Confirm in the game whether Bauxita should exist.
6. **Object name different from the skill list** (ten cases in the miner's and one in the farmer's): the trade's list
   names an object, but the skill is in the list of another object. For example, the copper skill is in the list of the
   object of id 53, which the data calls copper, and the silver skill is in the list of object 24. The generator follows the list
   of the object (which is what the game does). The generator's warning lists each case. Check in the game which object is which before
   using the table. In the farmer's, wheat has two objects with that name; the second brings no skill.
7. **Object without animation**: object 39 (the farmer's skill list brings it) has no animation time in the
   data. Without it, the swap does not return by itself. Pending: what the game does in that case.

## 10. Round 3 of imp2: gathering tables in the server (partial)

**What this round does.** The server reads the four tables of spec 46 §8 (`coleta-pericias.txt`, `ferramentas-oficios.txt`,
`animacoes-coleta.txt` and `experiencia-oficios.txt`) and answers the queries the rule needs: the skill of an object,
the tool type of a trade, the times of a graphic and the XP of a trade level. The readers are pure functions of
text, with the line number in the error, like the server's other files.

**What it does not do, and why.** The action `GA500` still falls into the default path of `session/`. Actually wiring
gathering depends on two items of this section that the server does not yet have (§8, items 5 and 6):
- **Object state per cell.** The server's map keeps, per cell, only whether the object is interactive (`grid.rs`);
  it does not keep the graphic nor the object number. Without that, the server does not know which skill the cell accepts nor which animation
  to use.
- **Time scheduler.** The animation swap and the reappearance need a clock that sends `GDF` without the client
  asking. There is `world.now` for the monster groups, but no scheduler per map.
With these two parts, the wiring in `session/` is small; without them, any wiring would invent the time rule.

**Rules that the round fixes** (all coming from spec 45 §2 to §3 and §9):
- Skill query: the key is the pair (skill, object). A skill with no line for the object is not a gathering skill.
- Tool: `type:N` checks the weapon's type; `none` checks nothing. Without a weapon, `type:N` does not match (it is already the rule of
  `tool_matches`).
- Animation: the key is the graphic. The line only exists for graphics of objects that have a skill.
- Trade XP: level 1 is the first line. A level outside the table has no XP (the table has 100 levels).

**Tests of this round**: the readers of the four tables, with synthetic text (good line, line with a bad field, repeated line,
missing field); the queries (skill of an object, tool of a trade, time of a graphic, XP per
level); the tool rule with `none`.

**Pending items that continue**
- Wiring in `session/` (`GA500`), refusal with no packet (spec 45 §6), and the packets `GA0;501` and `GDF`: they depend on
  items 5 and 6 above.
- Fisherman (spec 46 §8, P12).
- The pending items of spec 45 §9 (object names, missing animation, alchemist).

## 11. Fishing (round 1 of the fisherman): pure rules

**Why it is another rule.** The fisherman (trade 36) does not follow the common gathering of §2 and §3. Each fishing skill has its
own base time, luck, item choice and tool. The common gathering stays the same.

**What the game does (our words).**
- **Base time**: 16 seconds, minus 100 ms per level above the skill's minimum. (Common gathering uses 12 s.)
- **Luck**: at the start of the action the game draws whether the fishing succeeds. The chance, in percentage:
  - 100% on the skill of the right fish (the only one that does not miss);
  - 40% when the trade is below level 30;
  - 100% at certain hours of the server's clock: from 23h to 2h59, from 6h to 8h59 and from 18h to 20h59;
  - 66.6% in the rest.
- **Time with success**: the time is halved. Without success, the time stays full and goes from 6 s to 16 s; with success, it goes from
  3 s to 8 s.
- **Failure**: the action lasts the full time and ends with no item and no XP.
- **Success, item**: the game chooses at random, with the same chance for each item, among the skill's item list.
- **Success, quantity**: the same as common gathering (§3): from 1 to `2 + difference / 5`, with the level of the end of the action.
- **Success, XP**: fixed per skill.
- **Tool**: the rod. The fishing skills use the game's list of rods; the skill of the right fish accepts only one rod.
  Without a rod, the action does not go through (as in §2, step 4).
- **Level**: the trade must be learned and reach the skill's minimum (§7).
- **Reappearance**: 6 to 10 s, as in §3.
- **Drawing**: the luck is drawn at the start of the action and the item and the quantity at the end, with the seeds of the caller.

**Research in community sources.** The fisherman guide consulted describes the fish table by level (goujon at
level 1, trout at 20, eel at 100, poisskaille at 200), with rare ones that fall in 0.5% of the protected resources. It diverges from the
game's data at three points, and the game's data counts: (a) the guide says fishing needs no tool, and the data asks for a rod;
(b) the fish levels are different; (c) the guide does not describe the chance of success nor the hours, and so these rules
come only from the game's data. The guide does not describe the time with success.

**Pending items of this round** (not confirmed in the game; they stay out or follow the data with a warning):
1. **Server hour**: the data reads the clock of the computer where the server runs, in that computer's time zone. We do not know
   which time zone the official game used. The rule receives the hour from the caller; the time zone waits for the game clock round.
2. **40% and 66.6% chance**: the data carries a warning to "find the official chance". The values come out as they are.
3. **Rare fish (0.5% in the community)**: the data declares the constant, but does not use it. Not ported.
4. **Rod distance**: an old path of the game checks whether the fisherman is within a certain distance of the cell, by the
   rod's type. §2 said there is no distance check; the path that brings the fishing skills does not check. Not
   ported: the distance waits until we confirm which path counts.
5. **Fish table by level**: the data and the guide do not match (see above). The data counts.
6. **Failure message**: pending (same as §2, step 4).
7. **Reading order of the data**: the fishing table uses local names that other trades also use. The importer
   (spec 46 §9) only reads fishing if its file comes last among those that define the same names; see spec 46 P16.
## 12. Round 4 (g1): object state per cell, timer and `GA500` in the server

State as of 27/11/2026. This round wires gathering into the server: the object of each cell has a state, a map timer changes this
state by itself and sends `GDF` to whoever is on the map, and `GA500` runs from start to end (item, XP,
reappearance). Game rules, in our words; where the game is not clear, it stays in the pending list (§12.8).

### 12.1 Parts

- `timers.rs`: event queue per instant, in milliseconds. Receives the instant from the caller (the server's clock or the
  test's fake clock). Comes out in instant order and, on a tie, in entry order.
- `objects.rs`: state of each interactive cell of each map (the phase, the graphic, and the times of the graphic's animation).
  It knows nothing of packets: it returns the events that were asked of it.
- `gather.rs`: the checks of `GA500`, the reward, the XP per trade (`GatherTable` table), the queue and the phase swap
  with the packets. It uses `jobs.rs` only for the rule functions (`meets_level`, `gather_time_ms`, `gather_quantity`,
  `respawn_ms`, `tool_matches`).
- `session/`: `GA500` calls `gather.rs`; the map, when asked (`GI`), sends the `GDF` of the cells not ready.
- `net.rs`: a task every 1 second calls the queue's trigger with the server's clock (as it does with the groups).
- `main.rs`: the option `--gather DIR` loads the four gathering tables (outside the repository, §9). Without the option, the
  tables stay empty and `GA500` finds no skill: no gathering happens.

### 12.2 Object state machine

Phases, with the frame number of `GDF` (`retro-protocol`, `object_state`):

| Phase | Frame | When |
|---|---|---|
| ready (`READY`) | 1 | initial state of every interactive cell |
| locked (`LOCKED`) | 2 | the start of gathering was accepted |
| in use (`IN_USE`) | 3 | gathering ended and gave the reward |
| not ready (`NOT_READY`) | 4 | the graphic's `in_use` time passed (by itself) |
| reappearing (`READYING`) | 5 | the drawn reappearance passed, and the cell is still not ready |

Transitions (all by themselves, with no request from the client, except the first):

1. ready -> locked: `GA500` accepted (§12.4).
2. locked -> in use: end of the gathering duration; the reward leaves before the swap (§12.5).
3. in use -> not ready: the graphic's `in_use_ms` after the reward.
4. not ready -> reappearing: the drawn reappearance (6000 to 10000 ms) counted from the reward. It only swaps if the
   cell is still not ready; if it is not, nothing happens.
5. reappearing -> ready: the graphic's `readying_ms` after the swap to reappearing.

Each swap sends `GDF` to everyone on the map. The time of each frame comes from the graphic's animation line
(`animacoes-coleta.txt`, §9). Without that line the graphic has no time and the cell does not gather (§12.4, item 2).

### 12.3 Timer

- The queue is one only on the server and each event carries the map and the cell. Thus the time is per map without a queue per map.
- Events: `Frame` (object frame change), `Harvest` (end of the duration, with the reward) and `Respawn` (end of the
  wakes the reappearance drawn).
- The trigger happens at 1-second instants on the server, as the reappearance of the groups does: an event can be delayed
  by up to 1 second. The game uses a millisecond clock; the precision stays in the pending item §12.8.
- The tests use a fake clock: the instant is passed on each call, so the result is the same on each run.

### 12.4 `GA500` accepted (packet order)

When the client sends `GA500<célula>;<perícia>`, the server only accepts if everything below holds. Any failure: no
packet (pending item §6, refusal).

1. The character has a place (map and cell) and is not in a fight.
2. The cell has an interactive object whose graphic has an animation line, and the object of that line has the skill in the
   table `coleta-pericias.txt` (pair skill, object).
3. The trade is known (level greater than zero) and the level reaches the skill's minimum (`meets_level`).
4. The tool matches the trade (`tool_matches`; a trade with no check does not ask for a tool).
5. The cell is ready. If not, no packet (the game records "OBJECT NOT READY" and leaves).

Accepted: the duration comes from the rule of §3 with the level at the start (`gather_time_ms`). Then, in this order:

1. The cell goes to locked and the server sends `GDF|<célula>;2` to everyone on the map, the actor included.
2. The server sends `GA0;501;<ator>;<célula>,<duração>` to everyone on the map, the actor included.
3. Schedules the `Harvest` for after the duration.

The `GKK` that the client sends after `GA501` has no effect in this round (the game does nothing with it either, §6).

### 12.5 End of the duration (reward, in this order)

1. The quantity comes from the rule of §3 with the level at the end of the action (`gather_quantity`), and the item goes to the
   character's bag (`Inventories::add`). `IQ<ator>|<quantidade>` goes to everyone on the map.
2. If the skill gives XP, it adds to the trade. `JX` goes to the character whenever the XP is greater than zero; if the level rose,
   `JN<ofício>|<nível>` too.
3. The cell goes to in use: `GDF|<célula>;3` to everyone on the map.
4. Schedules `Frame` for not ready, after `in_use_ms`; and schedules `Respawn`, after the drawn `respawn_ms`.

About the trade's XP: the level rises while the XP is greater than or equal to the threshold of the next level in the table
`experiencia-oficios.txt` (§9), and it stops at the end of the table. The threshold of the current level is the base of the bar in `JX`; at the last
level the ceiling is the threshold itself.

### 12.6 Reappearance

- `Respawn` fired: if the cell is not in not ready, nothing. If it is, it goes to reappearing (`GDF|<célula>;5`)
  and schedules the `Frame` for ready after `readying_ms`.
- `Frame` for ready: `GDF|<célula>;1` to everyone on the map.

### 12.7 Map the character enters

When the character receives the map's content, the server sends `GDF` with the cells that are not ready (as the
game does for whoever enters a map with objects outside the initial state). The ready cells do not enter the packet.

### 12.8 Pending items of this round

- **Interruption and leaving the map**: `GKE` and the map change in the middle of gathering are not handled. The reward still comes out
  like that, and the packet only reaches whoever is on the map.
- **Full bag**: the game does not give the reward when there is no free weight (community data, not confirmed in the
  official game). Not handled here; today the reward enters without a check.
- **Packet of the new item**: the server only puts the item in the bag. The packet the client uses to show the new object
  (`OAKO` or another, §6) is not sent.
- **Level-up**: `JS`, `STATS`, `Ow` and `JO` (§2, step 10) are not sent; the server does not have the trade's abilities
  nor the trade stats state.
- **Interactive flag**: the `GDF` comes out as `célula;quadro`, without the frame's flag. The animation table does not bring
  the flag of each frame. Confirm in the game whether the client needs it.
- **Learning the trade**: done through the dialogue (§16). The gathering tests still put the trade directly in the trades table.
- **State outside memory**: the state of the cells and the queue live in memory. Restarting the server returns all the
  cells to ready. The game has not said anything about this.
- **Precision of the trigger**: 1 second (§12.3).
- **Community**: community sources say gathering takes 3 seconds and that the tool is not required for the
  woodcutter, and do not talk about exhaustion or reappearance. We follow the table, as in §9. The divergence remains
  pending confirmation in the official game.
- **Graphic with no animation line** (§9, item 7): refused, with no packet, as the game does (without animation there is no state
  to change).

## 13. Round 5 (g2): reward packets, trade level-up and interruption

State as of 27/11/2026. Rules of the reference game (packet order and checks), in our words. This section
corrects two points of §12: (a) the `IQ` goes only to the character who gathered, not to the whole map (§13.1); (b) the game
does not refuse the reward for lack of weight or bag (§13.5). Learning the trade (§13.6) stays out.

### 13.1 Reward: item packets (game order)

When gathering ends (§12.5, item 1), the game puts the item in the bag and sends, only to the character and in this order:

1. If there is already a stack of the same model, with no effects and outside the equipment, the stack grows and goes `OQ<id>|<total>`.
   If there is none, the new object goes `OAKO<objeto>`.
2. Only on the stack: `Ow<peso>|<máximo>` (the game does not send `Ow` when the object is new; we follow this, §13.7).
3. `Im021;<quantidade>~<modelo>` (received item notice).
4. `IQ<personagem>|<quantidade>` (the number that rises over the character).
5. Then, the trade's XP (§13.2).

The packets go to the character's connection, even if it has changed map (§13.3). Without an open connection, nothing goes out and the
bag is updated the same way.

### 13.2 Level-up and XP (game order)

- When the XP adds up and the level rises, the game sends, in this order: `JS` (trade abilities), `JN<ofício>|<nível>`,
  `STATS` (sheet), `Ow` (weight and pods), `JO` (trade options). `JS` and `JO` stay pending (§13.7).
- Then, whenever gathering gives XP, `JX<ofício>;<nível>;<piso>;<XP>;<teto>` goes to the character, even without a level-up.
- Level 100 is the ceiling: a trade that is already at level 100 does not add XP (the game leaves before adding). `JX` still goes out,
  with the same numbers.

### 13.3 Interruption and map change

- `GKE` (the client cancels) during gathering has no effect: the game only removes the pending action from the list; the timer
  goes on. The reward, the XP and the object's frames come out as if nothing had happened.
- Map change during gathering: gathering goes on. The character's packets (§13.1, §13.2) go to its connection, on the
  new map. The object's `GDF` goes only to those who are on the map where the object is.
- Disconnection: gathering goes on and the reward enters the bag (with no packet, since there is no connection).

### 13.4 Two gatherings at the same time (pending)

In the reference game the second gathering starts even with the first one in progress (the swap action is only marked if the
character has no other). At the end of the first, the cleanup of the action fails. We do not port this behavior: it is not known
whether the official game lets the second one start (§13.7).

### 13.5 Full bag and weight

The reference game has no weight or bag check on the reward: the item always enters. Our rule follows this.
A community source says the opposite (gathering is lost when there are no free pods, with a warning in the chat). The
reference counts, and the divergence stays in §13.7.

### 13.6 Learning the trade

Not ported. The game learns the trade in a dialogue with an NPC (a dialogue action), with limits: at most 6
trades, the new trade requires that all current trades are at 30 or more, and the magic trade requires that the
base trade is at 65 or more. The packets would be `Im02;<ofício>`, `JS`, `JX`, `JO` and `OT` (if the weapon is the
tool). The dialogue system (`dialogs.rs`) only has `Ask` and `Close`: it does not load "learn" nor the checks. Without
changing the dialogue, this round does not learn a trade. The exact reason: the dialogue's `Action` type only has ask and close; a variant that learns the trade is missing.

### 13.7 Pending items of this round

- **Abilities per level (`JS`, `JO`)**: the game builds the trade's list of abilities per level in its own table,
  with minimum and maximum quantity and time. Our gathering table (§9) only has the minimum level of each skill. We do not
  invent the numbers. Also, the game's table and the script records agree on the minimum levels of fishing,
  but not on the duration (the table gives 12000 ms minus 100 per character level; the scripts give 16000 ms minus 100 per
  level above the minimum) nor on the quantity (the table gives 0 to 1; the scripts give 1 to 2 plus the difference over 5). We follow
  the scripts (§12.4).
- **`Ow` on the new object**: the game does not send `Ow` when the reward is a new object, only on the stack. We follow it; confirm
  in the official game, because the weight changes in both cases.
- **Weight and full bag**: the reference does not refuse (§13.5). A community source (Dofus guide, about a newer version)
  says gathering is lost with the inventory full and sends a warning. Divergence: the reference counts; it stays
  pending confirmation in the official game.
- **Two gatherings at the same time** (§13.4).
- **Movement during gathering**: the reference does not block walking on the server during gathering. Not
  confirmed whether the official client blocks; our server does not block either.
- **Maximum trade level**: the reference uses 100. The community cites 200 (newer version). We follow 100.
- **Gathering duration**: the community cites 3 seconds; the table of §9 and the reference follow another count (§12.8).
- **Learning the trade**: §13.6.

## 14. Fish2 round: fishing through `GA500` (same path as gathering)

**Why.** Fishing uses the same object action as gathering (`GA500`, §12.4). Before, only common gathering went through it.
The pure fishing rules (§11) already exist in `jobs.rs`; this round connects them to the gathering path.

**Order of a fishing `GA500`.** The same as gathering (§12.4), with these differences:
1. The skill is a fishing one (`fish` or `fish-sure`, from the skills table). The trade must be learned (level above
   0) and reach the skill's minimum (§7).
2. The rod: the weapon in hand must be in the list of rods of the skill itself. The skill of the right fish accepts only its
   rod (the data brings only one rod). The rod list comes from the table; without its own list, the trade's tool counts.
3. Object ready: as in gathering. If it is not ready, nothing is sent.
4. Success draw, at the start of the action. The chance comes from the trade's level and the hour (§11). The seed is that of the
   instant of the start, of the character and of a fishing-specific salt.
5. Duration: the full fishing time (16 s minus 100 ms per level above the minimum) if it fails; half if it succeeds.
6. The object goes to locked and the action packet goes out with the cell and the duration, as in §12.4.

**End of the action.**
- Success: an item drawn with the same chance among the skill's item list; quantity by the gathering rule
  (1 to `2 + difference / 5`, with the level at the end); fixed XP of the skill. The packets are those of §13.1 and §13.2.
- Failure: nothing goes to the bag, no XP. The object goes through the same two changes of §12.5 (in use, then not ready) and
  reappears at the skill's time (§12.6).

**Hour.** The fishing chance depends on the server's clock hour. This round uses the hour in UTC, obtained from the server's
millisecond clock (§14, item 1).

**Failure message.** The reference does not send a message when fishing fails, nor when the object is not ready or the
tool is wrong (the warnings there are "to do" comments). A community guide on fishing also does not
describe a failure message. So the failure sends nothing beyond the action. Confirm in the official game.

**Pending items of this round**
1. **Time zone of the hour**: the reference reads the hour of the computer where the server runs (local time zone). This round uses UTC. It is
   still necessary to confirm which time zone the official game used.
2. **Rare fish (10%)**: the reference declares the constant, but does not use it (noted as "to do"). Not ported.
3. **Chances of 40% and 66.6%**: the reference marks them as "to find the official chance". The values stay as they are (§11).
4. **Rod distance**: still pending (§11, item 4).
5. **Failure message**: the reference does not send one; confirm in the official game (above).
6. **Duration**: the reference has two counts. The skills table (§15) gives 12 s minus 100 ms per character level;
   the fishing execution rule gives 16 s minus 100 ms per level above the minimum. We follow the execution one (§13.7).

## 15. Fish2 round: trade skill packets (`JS`) and options (`JO`)

**What the game sends.** Three packets of the trade:
- `JS`: the abilities of each trade, with the current level. Each entry has the ability, the minimum and maximum quantity
  (or the number of slots and 0, at creation), the time (or the chance of success, at creation). In the game's format: `JS` followed
  by `|ofício;habilidade~a~b~0~d,...`.
- `JX`: level and XP of each trade (§13.2).
- `JO`: options and public slots of a trade, at its position (slot): `JO<vaga>|<opções>|<vagas>`.

**When the game sends, per the reference.**
- On entering the game: `JS` with all the trades the character has, then `JX` and `JO` of each one.
- On leveling up: `JS` only of the trade that rose, then `JN` (the level notice), then `STATS` and `Ow`, then `JO` of the
  trade. The XP order (§13.2) keeps `JX` at the end.

**List of abilities per level (the game's count).** For each trade, the list the game builds depends on the level:
- Gathering (woodcutter, miner, alchemist, farmer): each ability appears from a level on. The minimum quantity
  is 1, or 6 at level 100 (the game adds 5 to the minimum at the top). The maximum quantity is a constant of the ability
  plus `level / 5`. The time is 12 000 ms minus 100 per level (at the character's level, not above the minimum).
- Fishing: the abilities appear at fixed levels (see §11). The quantity is 0 to 1, and the right fish 1 to 1. The time is the same
  as gathering.
- Crafting (the trade's "create" skills, like emptying the fish for the fisherman): slots = 2 up to level 9; then
  `level / 20 + 3`; at level 100, 9. The chance is 50 up to level 9; then `54 + (level / 10 - 1) * 5`; at level 100, 99.
- Farmer has a "thresh" skill with 1 slot and a chance of 100, always.

**Trades covered.** This round ports the list of five trades: woodcutter (2), miner (24), alchemist (26),
farmer (28) and fisherman (36); the cobbler (15), whom the Astrub NPC teaches, comes in with the two creation skills, boots (13) and belt (14). A trade outside this list does not enter the `JS`, but does enter the `JX` and the `JO` (see pending items).

**Trade slot (`JO`).** The reference puts each trade in a slot. For common trades the slot is the lowest free one among
0, 1 and 2. For magic trades (identifiers 43 to 50 and 62 to 64) it is the lowest free one among 3, 4 and 5. The slot is given
when the trade is learned and does not change afterwards.

**Options.** This round sends `JO` with options 0 and public slots 0 (the reference default). The game keeps these options
per trade and the client can change them (the reference answers an option change with `JO`). Not ported: no
persistence of options.

**Pending items of this round**
1. **Trades outside the list**: the `JS` does not bring the trades that do not yet have a ported list (crafting of weapon trades,
   tools and others). They appear in the `JX` and the `JO`. Their list will be ported in another round.
2. **Level that the list shows and level that the gathering table requires**: the reference list starts some skills
   at a different level from the script data table (§9). Example: skill 55 of the miner starts at level 50 in the
   list and at 40 in the table. The execution follows the table (§12.4); the `JS` follows the list. A divergence between the game's data;
   confirm in the official game.
3. **Gathering quantity**: the list gives a minimum of 1 (6 at level 100) and a maximum by the constant plus `level / 5`; the execution
   (§12, §13.1) gives 1 to `2 + difference / 5`. We follow the list in the `JS` and the execution in gathering. Confirm.
4. **Options and public slots**: no persistence (above).
5. **`JX` at login**: the reference sends it; this round also sends it, in the same place as the `JS`.

## 16. Learning the trade through the dialogue (dlg round)

Closes the pending item §13.6. The trade is learned by a dialogue answer with action `J` (table in `46-formato-de-dados.md`
§6.16). Game rules, in our words:

### 16.1 Which trades

- Basic trades: 2, 11, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 31, 36, 41, 56, 58, 60, 65.
- Magic trades (specialization), with the base trade of each: 43 (17), 44 (11), 45 (14), 46 (20), 47 (31), 48 (13),
  49 (19), 50 (18), 62 (15), 63 (16), 64 (27).
- A trade outside these lists is not learned through the dialogue; nothing is sent. The server does not read the game's trade
  table, so the list is the game's own.

### 16.2 Checks, in order

1. **Already knows** the trade: `Im111`, the dialogue closes.
2. **Basic trade ceiling**: with three basic trades, `Im19`, closes. The check holds for any trade, including the magic one (this is
   what the game does).
3. **Level**: all the trades the character has, basic and magic, must be at 30 or more. Below that:
   if the answer has a failure question, it is shown; if it does not, `Im18;30` and the dialogue closes.
4. **Magic trade**: with three magic trades, `Im19`, closes. The base trade must be learned and at 65 or more;
   otherwise `Im111`, closes.
5. **Learns**: enters at level 1 with 0 experience. The position in the character is the game's: basic ones in positions 0 to 2,
   magic in positions 3 to 5 (the ceiling of six).

The ceiling is six in total: three basic and three magic. A community guide on Dofus Retro 1.29 describes the same
ceiling; level 30 and 65 do not appear in it.

### 16.3 Packets of a learned trade

In order: `Im02;<ofício>`, `JS` (the trade's abilities at level 1, by the list of §15), `JX<ofício>;1;<piso>;0;<teto>` (the
progress, by the experience table), `JO` (the trade's position, without options), and `OT<ofício>` only if the weapon in hand is the
trade's tool. Then the success question, if there is one; otherwise the dialogue closes.

### 16.4 Pending items of this round

- **Trade outside the list**: a trade that the administrator gave by command enters the account at the game's minimum level, but is not
  seen by the dialogue; the level check only looks at the trades of the list (§16.1).
- **Magic trade with three basic ones**: the game, as the reference shows, refuses with `Im19`; the community does not cite
  this. We follow the reference and leave the divergence open.
- **Level 30 with no failure question**: the reference has two paths (the answers path sends `Im18;30`; the scripts path
  sends nothing). We follow the answers path.
- **Magic trade through the answers path**: the game's answers path only learns the basic ones; the magic one is
  in the scripts. Here both count, with the checks of §16.2.
- **Persistence**: done in the jobs round; the trade is saved with the character (§17).

## 17. Jobs round: trades saved with the character

Closes the persistence pending item of §16.4 and the one of §12.8 about the trade that is lost. Game rules, in our words.
The reference saves each character's trades at the moment the game saves the character.

### 17.1 What the game saves

- For each trade the character knows: the trade identifier and its total experience. Nothing more.
- The level is not saved. On entering, the level comes out of the experience by the trade table (§13.2): the game starts at level 1
  with 0 experience and adds the saved experience, rising a level when it reaches the floor of the next level.
- The trade's slot (§15) is not saved. On entering, the trades are learned in the order they were in, and each one takes the
  lowest free slot of its group (common 0 to 2, magic 3 to 5), as in learning.
- The trade's options and the public slots (`JO`, §15) are not saved. The game comes back with the default (option 0, slots 0),
  as the entry `JO` already sends today.

### 17.2 Format in the character file

- One more field, always the last of the line: `j<ofício>,<experiência>;<ofício>,<experiência>`. The field starts with `j`,
  which sets it apart from the place and experience fields, which are numbers.
- Without the field, the character has no trade: old lines read the same, and no old line needs to change.
- With or without place and experience, the field comes after them. A line with no place and with a trade stays
  `...:cor3:j<ofício>,<experiência>`.
- The trades come out in slot order, so that reading keeps the slots.

### 17.3 When it saves

- When the character's connection closes, in a fight or not, the game saves the character at that moment (the reference saves on exit,
  also when there is a fight).
- Together with the saves that already existed (map change, end of walk, end of fight, buying and selling). Each one
  also saves the trades.

### 17.4 On server start

- Each trade read is learned and receives the saved experience by the same sum the game makes when loading. When the
  gathering table was not given (`--gather` absent), the level stays 1 and the experience stays saved for when the table
  exists.

### 17.5 Pending items of this round

- **Options and public slots not saved**: the reference does not save them; we follow. The request to save options stays
  open until the official game shows otherwise.
- **Gathering that ends after leaving**: the experience from the end of gathering enters the trade, but is only saved at the
  next save (for example, the next map change). There is no save at the end of gathering.
- **Six-trade limit in the hand-written file**: the read does not refuse a seventh trade; the game refuses the
  learning, and the file saved by the server never goes past six.
- **Trade given by the administrator command**: enters the file like the others.
- **Community**: the search of community sources on the Dofus Retro trade system did not bring the
  saving detail; the rule follows only the reference.

## 18. Item crafting (craft round)

Craft an object in a workshop: the character uses the crafting skill on an interactive object of the map, puts ingredients
in the window, the game draws the result and delivers the object and the trade's experience. Messages in `retro-protocol`
(`CraftStarted`, `CraftResult`, `TradeItem`), rule in `crates/game-server/src/crafting.rs`, wiring in `session/`.
The recipes come from the table `receitas.txt` (spec 46, §10).

### 18.1 What the game has per trade

- Each trade has a list of crafting skills (the `JS` line, the same one used in gathering; spec 45 §15). Crafting
  has the number of ingredient slots (`a`) and the chance in percentage (`d`), which change with the level.
- Slots: 2 at levels 1 to 9; `level ÷ 20 + 3` at levels 10 to 99; 9 at level 100.
- The base chance: 50 at level 1 to 9; `54 + (level ÷ 10 − 1) × 5` between levels 10 and 99; 99 at level 100.
- To craft, the character must know the trade (level 1 or more). The skill has no minimum level of its own.

### 18.2 Recipe

- A recipe says: the trade, the skill, the crafted object and the list of ingredients (model and quantity).
- The game looks for the recipe among the skill's recipes, in table order, and takes the first one that matches. It matches when
  the number of ingredient types is equal and each type has the exact quantity. The quantity counts as it is: there is no
  "at least".
- With no recipe that matches, the window answers that the crafting is impossible (`Ec EI`). Nothing leaves the inventory.

### 18.3 Opening

- The character uses the skill on the object (`GA500<célula>;<habilidade>`, as gathering). The workshop accepts the
  skill when: the character knows the skill's trade, the skill has a recipe, the cell's object is
  ready and the character is not in a fight, in a trade, in a shop nor in a dialogue, nor already crafting.
- Opened, the window receives `ECK3|<espaços>;<habilidade>`, with the slots of the trade's current level.
- No answer when the check fails (the same as gathering).

### 18.4 Putting in and taking out ingredients

- Putting in: the trade packet `EMO+<objeto>|<quantidade>` (the same as the trade between players). The object must be in the bag
  and outside the equipment. The quantity is limited to what the bag has.
- Taking out: `EMO-<objeto>`. The character's side receives `EMKO+<objeto>|<total>` or `EMKO-<objeto>`.
- Each object type takes one slot. With the slots full, putting in a new type does nothing.
- Nothing leaves the bag on putting in: the bag only changes on crafting.

### 18.5 Craft

- The client sends `EK` (ready). The server checks the ingredients: all must be in the bag, in the quantities. If one
  is missing, it answers `EI` and takes nothing.
- It looks for the recipe. With no recipe, it answers `EI` and empties the window, taking nothing from the bag.
- With a recipe, it draws the result (see 18.6) and takes the ingredients from the bag, with success or failure.
- Success: the crafted object enters the bag (a new object, or adds to an equal stack). Answer: the stack change
  (`OQ`) or the new object (`OAKO`), the weight (`Ow`), `Ec K;<modelo>`.
- Failure: `Ec EF` and the notice `Im0118`, with the weight (`Ow`) after the removal.
- In any result, the window stays open and empty, ready to put in again. `EV` (or the client's `EV`) closes it.

### 18.6 Draw

- Distinct ingredients (types, not quantity) = `k`. If `k` fits in the level's slots without the last pair (when
  `k ≤ slots − 2`), the chance is 100. Otherwise, it is the base chance of the level (18.1).
- Level 100 always succeeds. Skill 109 also always succeeds.
- Draw: a number from 0 to 100, equal (with the same chance of each number). Success when the number is less than or equal to the
  chance. With chance 50, success comes out on 51 of the 101 numbers.
- The draw uses a seed of the moment and of the character; the same input at the same instant gives the same result.

### 18.7 Experience

- The crafting experience, with or without success, is that of the number of ingredient types `k` and the level: 1 (k=1, level
  below 40), 10 (k=2, below 60), 25 (k=3, from 10 to 79), 50 (k=4, above 19), 100 (k=5, above 39), 250 (k=6,
  above 59), 500 (k=7, above 79), 1000 (k=8, above 99). Zero in the other cases and at level 100.
- The experience enters the trade (as in gathering: the same level-up rule, `JX` and `JN`).

### 18.8 Packet order

1. On opening: `ECK3`.
2. On putting in or taking out: `EMKO` (only to the character; the window is private, nobody else sees it).
3. On crafting: the ingredients' output, the object or the stack, `Ow`, the result (`Ec`), then `JX` (and `JN` and the sheet
   when it rises a level, as in gathering).

### 18.9 Outside this round (pending)

- **P1.** Ingredients with no recipe: the game takes the ingredients from the bag before looking for the recipe, and the window
  is emptied with `EI`. This round does not do that: nothing leaves the bag. Confirm in the game before porting.
- **P2.** Missing ingredient in the middle: the game takes the ones it has already checked and stops. This round takes nothing (all or nothing).
- **P3.** Time between `EK` and the result: the game waits half a second before crafting. This round crafts at once.
- **P4.** Putting ingredients into a craft window alone: the rule this round follows is putting in and taking out by the
  trade packet. The game has not yet been seen doing this. Confirm in the game.
- **P5.** The slots: the game does not refuse a new type beyond the slots in the rules code; the round refuses, because the
  window has only those slots. Confirm.
- **P6.** Slots: one of the game's rules gives `level ÷ 20 + 4` and another gives `+ 3`. The round follows the `+ 3`, as
  gathering already does in the `JS`. Confirm which one counts.
- **P7.** The quantity on putting in: the game limits each packet to the quantity in the bag, not to the total in the window. The round limits the
  total.
- **P8.** The multiplication of the trade's experience (server configuration rate) is 1 in this round.
- **P9.** Workshop object: the game only accepts crafting on the object that lists the skill. The map's interactive object
  table does not have this link yet; the round accepts any ready object of an interactive cell.
- **P10.** Workshop animation (use and wait of about 55 s) and the object packets for the others on the map: not
  ported.
- **P11.** The subscription item (which records the name of who crafted) is not ported.
- **P12.** Magic trades (runeforging, rune and spell forging): another crafting path, outside this round.
- **P13.** Redoing the last craft and crafting several times in a row (`R`, `L`): not ported.
- **P14.** Closing the workshop by map change: not needed, because walking is refused with the window open.
- **P15.** Success chance and experience described by community guides: these guides talk about another version of the
  game (maximum level 200 and 8 slots from level 1). Not used; the rule this round follows counts.

### 18.10 Fix round: crafting as the game does it (closes P1, P2, P5, P6 and P7)

This round checks the crafting against the path the game runs and replaces five of our choices with game rules. Where the
game and rounds 18.1 to 18.9 differ, the game counts.

**Putting in and taking out ingredients (closes P5 and P7).** The game does not look at the window's slots when putting in an ingredient: there is no limit
of types, and the server accepts a type beyond the slots. What it does on each putting-in packet:
- refuses zero or negative quantity, and refuses an object the character does not have;
- cuts **the packet's quantity** to the quantity the bag has of the object (not the total in the window);
- adds the packet to what was already in the window and reports the total (`EMKO+<objeto>|<total>`).
So, together, two packets can pass what the bag has. The craft decides: it checks the quantity again at the moment of taking from the bag (see below)
and answers `EI` if it is missing.

When taking out (`EMO-`), the game silently refuses the packet that asks for more than the window has of the object (or an object that is not
in the window). If quantity is left over, the notice is `EMKO+<objeto>|<sobra>` (the same as putting in, with the total that remained), and if
nothing is left the notice is `EMKO-<objeto>`. Round 18.4 sent `-` even when something was left over; that was ours.

**Slots (closes P6).** There are two rules, one for each thing:
- the window opens with `ECK3|<espaços>;<habilidade>`, and the slots are: level less than 10, 2; level 100, 9; otherwise,
  `level ÷ 20 + 4` (integer division);
- the success chance uses another count, `level less than 10, 2; level 100, 9; otherwise level ÷ 20 + 3`, and the ingredient
  types in the window: with up to that number minus two, the chance is 100; above that it is the base chance of 18.1.
Round 18.6 used the `+ 3` count for both things. Now the window opens with `+ 4`, and the chance keeps `+ 3`.

**When crafting, the game's order (closes P1 and P2).** The game takes each ingredient from the bag **before** looking for the recipe, in
order of the object numbers:
1. For each ingredient: if the object is no longer in the bag, or the bag has less than the window says, the game sends
   `EI` and **stops**. What was already taken from the earlier ingredients stays taken, and the window is not emptied. (Round
   18.5 took nothing: all or nothing.)
2. If the bag has it, it takes the quantity: removes the object (`OR`) if it reached zero, or sends the new quantity (`OQ`).
3. After taking them all, it sends the weight (`Ow`), and then looks for the recipe by the models taken. When two objects of the
   window are of the same model, the game keeps only the last one (the model does not add up the quantities).
4. No recipe: sends `EI`, empties the window, and **the ingredients stay taken**. (Round 18.5 did not take them.)
5. With a recipe: the draw, the object or the failure, the result and the experience, as in 18.6 and 18.7.

The packets of case 1 are: the outputs of the ingredients already taken and `EI`. Those of case 4 are: the outputs, `Ow` and `EI`.

**Outside this round.** The game's window without an object, the subscription item (P11) and the notice of the result to the others on the map
(P10) stay outside. In this source, the path of putting in and taking out in the self-crafting is commented, and the game only keeps the block
described above as a rule; so P4 stays pending.

### 18.11 Fix round: the half second between `EK` and the result (closes P3)

On receiving `EK` with the window open, the game does not craft at once: it marks the craft and waits 500 ms; only then it takes the
ingredients and sends the packets of 18.10. While it waits:
- the game does not send anything to the player;
- putting in and taking out ingredients is ignored, because the game only accepts that with no craft marked;
- a second `EK` does not mark another craft (the game would mark another, which would find the window empty and answer `EI`; this
  count stays out and is pending P3b).

After the 500 ms, the ingredients and the window are the current ones. The server keeps the instant of the marked craft in the
session and does it in the first cycle of the connection's clock after that instant (the connection checks every 50 ms). Leaving the
window (`EV`) before that cancels the marked craft: the game does not show what happens in that case (P3c).

**New pending items of this section:** P3b (second `EK` during the wait), P3c (`EV` during the wait), P16 (the game accepts putting in the
window an equipped object, since it only asks whether the character has it; the round only accepts an object from the bag), P17 (the `/` of the
script that gives the window's slots is floating point; we follow integer division).

**Tests** (invented ids and values): the window opens with `level ÷ 20 + 4` slots (2 below 10, 9 at 100); the chance
uses `+ 3` (level 20, 3 types: 5 window slots but total of cells 4, so 100 only up to 2 types); a type beyond the
slots enters; two packets together pass what the bag has but each is cut to the bag; taking out more than there is does nothing,
taking part notifies `+` with the leftover, taking all notifies `-`; with no recipe the ingredients leave the bag and the answer is `EI`;
missing the second of three ingredients, the first leaves and the third stays; `EK` does not answer before 500 ms and answers
in the first cycle after; putting in an ingredient during the wait is ignored; `EV` during the wait cancels.

## 19. One gathering at a time, full bag, time zone and trade options `JO` (T270)

- **One gathering at a time (closes §13.4).** The reference lets the second one start; the official game does not let the character act in
  two places. We follow the second: with a gathering or fishing in progress, a new `GA500` answers nothing (as any refusal)
  until the end of the first. The state is `Gathering::busy` (per character); it leaves at the end of the action, even when the
  table lost the skill.
- **Full bag (closes §13.5, in the sense of the community source).** With the weight carried at the maximum or above (`Ow`),
  `GA500` does not start and the character reads the weight notice (`texts::BAG_FULL`, in `session/merchant.rs`). The reward of a
  gathering already in progress always enters (the reference does not check).
- **Time zone of the fishing hour (§11, item 1).** `server_hour_in(clock, offset)` gives the hour of the day in the time zone; the
  constant `SERVER_UTC_OFFSET_HOURS` (0, UTC) is the server's time zone until the author says otherwise. The game reads the machine's clock.
- **Client's `JO<vaga>|<opções>|<vagas>`.** The game records the trade's options in the slot (bits 1, 2 and 4) and the public slots, and
  answers with the `JO` of what stayed (`JobBook::set_options`). Slot without a trade: no answer. Only the three bits count. The
  options live in memory (they are not saved in the character file, see spec 49) and come back in each `JO` of login and of level-up
  level.
- **Not ported, no data:** rare fish (0.5% of the community; the data declares the constant and does not use it), rod distance
  (the game's old path, with no distance table per rod) and reappearance times of woodcutter and miner
  (§6, to be confirmed in the official game).
- **Tests:** `JobBook::set_options` (keeps options and slots, nonexistent slot and character), `JO` through the session (bits,
  answer, slot without a trade), second gathering refused and released at the end, full bag, time zone in both directions.

