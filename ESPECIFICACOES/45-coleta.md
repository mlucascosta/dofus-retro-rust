# 45. Gathering (harvesting resources from map objects)

The rules below are written in the project's own words. **They are not yet confirmed against the official game.**
Each section says which parts are confirmed and which are pending.

## 1. Gathering in the game

- Gathering is driven by data tables and scripts: the `SKILLS` table (skill → function), the skills of each trade, and
  the animations of the objects. The code bridges are the action entry, the cell state with the `GA` packet, and the
  received item, the trade level and the character's XP.
- A resource is an **interactive object** of the map (tree, ore, plant, fish). The object has a list of skills
  (`RegisterIODef(id, ResourceObjectType, {perícia})`, for example the ash tree, id 1, skill 6). The object's graphic
  (sprite) links to the object id (example: `[7500] = 1`).
- The skill id is what the client sends: `GA500<célula>;<perícia>`.

## 2. Packets and steps, in order

1. **Client**: `GA500<célula>;<perícia>`. The server already reads and writes this packet (`UseSkill` in the client
   protocol).
2. **Entry**: the action is kept and the cell's action starts. On this path the game only checks whether the cell's
   object **allows** the skill (`allowSkill`). There is no distance check between the character and the cell. If the
   object does not allow it, nothing is sent (the game records "cheat attempt" and leaves).
3. **Dispatch**: the character calls `onSkillUse`, which falls into the player's skill handler. An unknown skill
   only produces a log.
4. **Requirements**: the character knows the trade (level greater than zero; zero is a refusal), has the minimum level
   of the skill, and the tool in the weapon matches the trade's type or the list of ids. Any failure: **return with no
   packet**. The chat message for this failure is not defined (§6).
5. **Cell state** must be `ready`. If not, return with no packet (internal message `OBJECT NOT READY`).
6. **Cell in `locked`**: `GDF` to the map, with frame 2.
7. **Swap action** `UsingObjectAction` on the character.
8. **Actor packet**: `GA0;501;<ator>;<célula>,<duração>` for everyone on the map, including the actor. The `GA` packet
   is assembled as `GA` + action id + `;` + type + `;` + actor + `;` + text.
9. **Wait** for the duration: see §3.
10. **Reward**: quantity (§3); `addItem(itemID, quantidade)` and `IQ<ator>|<quantidade>`; trade XP if greater than zero,
    with `JX` always and, if it rose a level, `JS`, `JN`, `STATS`, `Ow` and `JO` (§13.2).
11. **Cell in `in_use`** and end of the swap action.
12. **Animation by itself**: `in_use` lasts 633 ms on ores, plants and fish, and 1033 ms on trees; then the cell goes
    to `notready`. Each automatic swap sends `GDF`.
13. **Reappearance**: after the drawn `respawn`, counted from the reward, the cell returns only if it is still
    `notready`; then `readying` (frame 5, 1000 ms on ores and 1033 ms on trees) and `ready`.

Packets the server already handles: `GDF`, the map action `GA` (`SkillUse`), `IQ`, `JS`, `JX`, `JN`. **No new packet
is needed for gathering.**

## 3. Number rules

- **Duration**: `12000 - 100 × (trade level - minimum level of the skill)` ms. The level is that of the start of the
  action. With the minimum-level check, the difference goes from 0 to 100, so the duration goes from 12000 to 2000 ms.
- **Quantity**: integer drawn from 1 to `2 + difference / 5` (with division rounding down), **both extremes included**.
  The level used is that of the end of the action.
- **Reappearance**: integer drawn from 6000 to 10000 ms, extremes included. All the skills of the two lists (woodcutter
  and miner) use `{6000, 10000}`.
- **XP**: fixed per skill. Woodcutter: 10 to 75. Miner: 10 to 50.
- **Minimum level and item**: per skill, in the lists (for example, woodcutter, ash tree: level 0, item 303, XP 10;
  miner, iron: level 0, item 312, XP 10).
- **Tool**: woodcutter type 19, miner type 21, farmer type 22. The alchemist and the fisherman use a list of ids. The
  detail of the fisherman's list of ids is pending.
- **Trades**: woodcutter 2, miner 24, alchemist 26, fisherman 36, farmer 28, butcher 56, hunter 41.

## 4. What the generated data brings, and what does not come from it

The generated data from the client's language (the `skills`, `interactiveobjects` and `jobs` tables) brings:

- skills: name, trade, and whether it is a crafting skill;
- interactive objects: name, list of skills and type, and the graphic that links to the object;
- trade names.

On the map, the cell's object comes from the `object2` layer, and its skill is read from the object's list.

The following values do not come from the client. They come from the game's trade data tables (spec 46 §7 and §8),
read by the importer:

- per skill: minimum level, item id, XP, and reappearance range;
- per trade: type or list of tools;
- per object graphic: the duration of `in_use` and of `readying` (the animation table);
- trade XP: the trade level table (`ExperienceTables.jobs`). The `experiencia.txt` file is the character table, not the
  trade one;
- the formulas of the duration and of the quantity are game rules. They live in the code, not in the generator.

## 5. Test values

The headless test client answers with fixed values: skill 6, graphic 10, 4000 ms of gathering, 10 XP, trade 2 at
level 3, and an item of 1 to 3 units. These values are for the client test only. They are not a game rule.

## 6. Not ported, or not yet confirmed in the game

- **Skill 161 appears twice** in the miner's list: Bauxita (level 70) and Dolomita (level 100). The last record
  replaces the first in the `SKILLS` table, so Bauxita is not reached by skill 161. This is kept as a known error until
  it is checked against the official game (§9, item 5).
- **Reappearance times and rewards** of the woodcutter and miner lists are not yet confirmed.
- **Fishing has no rare-fish draw and no rod range** in the reference: the fishing skills use only the fish table per
  skill (skills 124 to 131). See §11.
- **Refusal**: no refusal sends a packet (`GA;0` does not appear on this path), and the client is left without an
  answer. It is not known whether the client expects something (`GKK`, or the end of the `GA`).
- **`GKK` after `GA501`**: what the game does at the end of a gathering action is pending. Until then, `GKK` has no
  effect (§12.4).
- **Received item packet**: `addItem` chooses between `OAKO` and other packets by the `display` flag. Not closed.
- **Tool with no weapon**: whether an empty weapon slot fails the tool check is not confirmed. The game only fails if the
  type does not match.
- **Walking to the cell** before `GA500`: the game does not check the distance on this path. Whether the client must
  walk first is pending.
- **Skill without a trade**: skill 102 gives a fixed reward and has no trade. It is not ported.

## 7. Rule functions

The pure rules are functions of the gathering module (`jobs.rs`):

- `meets_level`: the trade must be known (level greater than zero), and the level must reach the minimum (§2, step 4).
- `gather_time_ms`: 12000 minus 100 per level above the minimum; `None` without a level (§3).
- `gather_quantity`: integer from 1 to `2 + difference / 5`, both extremes included, drawn with a seed (§3).
- `respawn_ms`: integer from 6000 to 10000, both extremes included, drawn with a seed (§3).
- `ToolRule` and `tool_matches`: the tool by type or by list of ids. Without a weapon, it never matches (§2, step 4).

The seed is given by the caller, as in the spells. With seeds, the tests check the limits and that both extremes come
out. Trade level 0 cannot draw; level 30 with minimum 10 gives 10000 ms.

## 9. Game trade data

**Source and method.** The numbers of this section come from the game's trade tables. They are read by the reader of
spec 46 §7, without running anything. The importer writes the files of spec 46 §8. None of this data goes into the
repository.

**The object is tied to the skill by the object's own list.** In the game, the gathering skill does not point to the
object through the trade table (the `obj` field only gives the name). The decision is made by the skill list of each
interactive object. So the importer looks, for each skill, for the resource objects that carry it. An `obj` field that
points to another object (the farmer has wheat redefined with an empty list) does not change the result.

**Rules confirmed by the reading** (what the generator does, and what the game checks):

- A repeated skill in the same trade: the last one recorded counts (that is what the game's skill table keeps). Only
  skill 161 is repeated (miner). The last is Dolomita (level 100, item 7033, XP 50). Bauxita, of level 70, has no object
  with skill 161, and does not enter.
- Tool: woodcutter type 19, miner type 21, farmer type 22. The alchemist passes a list of ids, but gathering only copies
  `toolType` and a field `toolID` (singular) for the rule, which the alchemist does not fill. So the alchemist's
  gathering does not check the tool. The craft checks the list (§18).
- Duration, quantity and reappearance: the formulas of §3 apply (the duration is calculated at the start of the action,
  the quantity at its end). The reappearance values of all the skills of woodcutter, miner, farmer and alchemist are
  `6000` to `10000`.
- Animation times: swap to `inuse` of 633 ms (ores, plants and cereals) and 1033 ms (trees); swap to `readying` of
  1000 ms (ores, plants and cereals) and 1033 ms (trees). The graphics and their objects are in the animation table.
- Trade XP table: a list of 100 values, with level 1 at `0`. It is written to `experiencia-oficios.txt`.

**Fisherman.** The fisherman's skills do not go through the common gathering. They have a chance of success (40%
below level 30; 100% at certain hours; 66.6% in the rest; 100% for a fixed skill), a time halved on success, and an
item chosen at random from a list. These rules are in §11 and §14.

**Research in community sources.** Guides of newer versions describe gathering differently from the tables. They say
gathering takes 3 seconds regardless of level, that the trade goes up to level 200, that the woodcutter needs no
tool, and that the levels of each resource are different (the ash tree opens at level 1, the oak at 60). The tables
bring 12 seconds minus 100 ms per level above the minimum, a maximum level of 100, and a required tool. When the two
diverge, the tables count. The divergence is pending (below) and changes nothing in the code.

**Pending items of this section:**

1. **Alchemist without a tool check in gathering** (spec 46, P10): the alchemist's list of ids does not reach the
   gathering rule, although the data seems to want it checked. The tables are followed as they are. To be confirmed in
   the game.
2. **Woodcutter's reappearance and reward**: the data itself carries a warning to "fix the times". The values come out
   as they are. To be confirmed in the game.
3. **Fisherman**: see §11 and §14.
4. **Divergence with the community** (fixed duration, maximum level 200, woodcutter without tool, resource levels). The
   tables count. Confirm in the game before changing anything.
5. **Skill 161** (spec 46, P5): the generator picks the last record. Confirm in the game whether Bauxita should exist.
6. **Object name different from the skill list** (ten cases in the miner's and one in the farmer's): the trade's list
   names an object, but the skill is in the list of another object. For example, the copper skill is in the list of the
   object of id 53, which the data calls copper, and the silver skill is in the list of object 24. The generator follows
   the list of the object (which is what the game does), and its warning lists each case. Check in the game which object
   is which before using the table. In the farmer's list, wheat has two objects with that name; the second brings no
   skill.
7. **Object without animation**: object 39 (the farmer's skill list brings it) has no animation time in the data.
   Without it, the swap does not return by itself. What the game does in that case is pending.

## 10. Gathering tables in the server

The server reads the four tables of spec 46 §8 (`coleta-pericias.txt`, `ferramentas-oficios.txt`,
`animacoes-coleta.txt` and `experiencia-oficios.txt`). It answers the queries that the rules need: the skill of an
object, the tool type of a trade, the times of a graphic, and the XP of a trade level. The readers are pure functions
of text. An error names the line number.

Query rules:

- Skill query: the key is the pair (skill, object). A skill with no line for the object is not a gathering skill.
- Tool: `type:N` checks the weapon's type; `none` checks nothing. Without a weapon, `type:N` does not match (the rule of
  `tool_matches`).
- Animation: the key is the graphic. A line exists only for graphics of objects that have a skill.
- Trade XP: level 1 is the first line. A level outside the table has no XP (the table has 100 levels).

The wiring that uses these readers, `GA500` in the session, is described in §12.

**Checked by tests:** the readers of the four tables, with synthetic text (a good line, a line with a bad field, a
repeated line, a missing field); the queries (skill of an object, tool of a trade, time of a graphic, XP per level); the
tool rule with `none`.

**Pending items:**

- The refusal with no packet (§6) and the packets `GA0;501` and `GDF` are described in §12.
- The fisherman (spec 46 §8, P12). The fishing rules are in §11 and §14.
- The pending items of §9 (object names, missing animation, alchemist).

## 11. Fishing: pure rules

**Why it is another rule.** The fisherman (trade 36) does not follow the common gathering of §2 and §3. Each fishing
skill has its own base time, luck, item choice and tool. The common gathering stays the same.

**What the game does.**

- **Base time**: 16 seconds, minus 100 ms per level above the skill's minimum. (Common gathering uses 12 s.)
- **Luck**: at the start of the action the game draws whether the fishing succeeds. The chance, in percent:
  - 100% on the skill of the right fish (the only one that does not miss);
  - 40% when the trade is below level 30;
  - 100% at certain hours of the server's clock: from 23h to 2h59, from 6h to 8h59, and from 18h to 20h59;
  - 66.6% in the rest.
- **Time with success**: the time is halved. Without success, the time stays full, from 6 s to 16 s. With success, it
  goes from 3 s to 8 s.
- **Failure**: the action lasts the full time and ends with no item and no XP.
- **Success, item**: the game chooses at random, with the same chance for each item, among the skill's item list.
- **Success, quantity**: the same as common gathering (§3): from 1 to `2 + difference / 5`, with the level at the end of
  the action.
- **Success, XP**: fixed per skill.
- **Tool**: the rod. The fishing skills use the game's list of rods. The skill of the right fish accepts only one rod.
  Without a rod, the action does not go through (as in §2, step 4).
- **Level**: the trade must be learned and reach the skill's minimum (§7).
- **Reappearance**: 6 to 10 s, as in §3.
- **Drawing**: the luck is drawn at the start of the action, and the item and the quantity at the end, with the seeds of
  the caller.

**Research in community sources.** A fisherman guide describes the fish table by level (goujon at level 1, trout at 20,
eel at 100, poisskaille at 200), with rare fish that fall in 0.5% of the protected resources. It diverges from the
game's data at three points, and the game's data counts: (a) the guide says fishing needs no tool, and the data asks
for a rod; (b) the fish levels are different; (c) the guide does not describe the chance of success nor the hours, so
these rules come only from the game's data. The guide does not describe the time with success.

**Pending items of this section** (not confirmed in the game; they stay out, or follow the data with a warning):

1. **Server hour**: the data reads the clock of the computer where the server runs, in that computer's time zone. The
   time zone of the official game is not known. The rule receives the hour from the caller. §19 gives the time zone the
   server uses.
2. **40% and 66.6% chance**: the data carries a warning to "find the official chance". The values come out as they are.
3. **Rare fish (0.5% in the community)**: the data declares the constant but does not use it. Not ported.
4. **Rod distance**: an old path of the game checks whether the fisherman is within a certain distance of the cell, by the
   rod's type. §2 says there is no distance check, and the path that brings the fishing skills does not check either.
   Not ported: the distance waits until it is confirmed which path counts.
5. **Fish table by level**: the data and the guide do not match (see above). The data counts.
6. **Failure message**: pending (see §2, step 4, and §14).
7. **Reading order of the data**: the fishing table uses local names that other trades also use. The importer (spec 46,
   §9) reads fishing only if its file comes last among those that define the same names. See spec 46, P16.

## 12. Gathering in the server: object state, timer and `GA500`

Gathering is wired into the server. The object of each cell has a state. A map timer changes this state by itself and
sends `GDF` to whoever is on the map. `GA500` runs from start to end: the item, the XP, and the reappearance. Where the
game is not clear, see the pending list in §12.8.

### 12.1 Parts

- `timers.rs`: event queue per instant, in milliseconds. It receives the instant from the caller (the server's clock, or
  a fake clock in tests). It comes out in instant order and, on a tie, in entry order.
- `objects.rs`: state of each interactive cell of each map (the phase, the graphic, and the times of the graphic's
  animation). It knows nothing of packets: it returns the events that were asked of it.
- `gather.rs`: the checks of `GA500`, the reward, the XP per trade (`GatherTable` table), the queue, and the phase swap
  with the packets. It uses `jobs.rs` only for the rule functions (`meets_level`, `gather_time_ms`, `gather_quantity`,
  `respawn_ms`, `tool_matches`).
- `session/`: `GA500` calls `gather.rs`. When the map is asked for (`GI`), it sends the `GDF` of the cells that are not
  ready.
- `net.rs`: a task every 1 second calls the queue's trigger with the server's clock, as it does with the monster groups.
- `main.rs`: the option `--gather DIR` loads the four gathering tables (outside the repository, §9). Without the option,
  the tables stay empty, `GA500` finds no skill, and no gathering happens.

### 12.2 Object state machine

Phases, with the frame number of `GDF` (`object_state` of the protocol):

| Phase | Frame | When |
|---|---|---|
| ready (`READY`) | 1 | initial state of every interactive cell |
| locked (`LOCKED`) | 2 | the start of gathering was accepted |
| in use (`IN_USE`) | 3 | gathering ended and gave the reward |
| not ready (`NOT_READY`) | 4 | the graphic's `in_use` time has passed (by itself) |
| reappearing (`READYING`) | 5 | the drawn reappearance has passed, and the cell is still not ready |

Transitions (all by themselves, with no request from the client, except the first):

1. ready → locked: `GA500` accepted (§12.4).
2. locked → in use: end of the gathering duration. The reward leaves before the swap (§12.5).
3. in use → not ready: the graphic's `in_use_ms` after the reward.
4. not ready → reappearing: the drawn reappearance (6000 to 10000 ms), counted from the reward. It swaps only if the cell
   is still not ready. If it is not, nothing happens.
5. reappearing → ready: the graphic's `readying_ms` after the swap to reappearing.

Each swap sends `GDF` to everyone on the map. The time of each frame comes from the graphic's animation line
(`animacoes-coleta.txt`, §9). Without that line, the graphic has no time, and the cell does not gather (§12.8).

### 12.3 Timer

- There is one queue on the server, and each event carries the map and the cell. Thus the time is per map, without a
  queue per map.
- Events: `Frame` (object frame change), `Harvest` (end of the duration, with the reward), and `Respawn` (end of the
  drawn reappearance).
- The trigger happens at 1-second instants on the server, as the reappearance of the groups does. An event can be
  delayed by up to 1 second. The game uses a millisecond clock; the precision is pending (§12.8).
- The tests use a fake clock: the instant is passed on each call, so the result is the same on each run.

### 12.4 `GA500` accepted (packet order)

When the client sends `GA500<célula>;<perícia>`, the server accepts only if everything below holds. Any failure: no
packet (refusal, §6).

1. The character has a place (map and cell) and is not in a fight.
2. The cell has an interactive object whose graphic has an animation line, and the object of that line has the skill in
   the table `coleta-pericias.txt` (pair skill, object).
3. The trade is known (level greater than zero), and the level reaches the skill's minimum (`meets_level`).
4. The tool matches the trade (`tool_matches`; a trade with no check does not ask for a tool).
5. The cell is ready. If not, no packet (the game records "OBJECT NOT READY" and leaves).
6. With §19, the character is not already gathering or fishing, and the bag is not full.

When accepted, the duration comes from the rule of §3 with the level at the start (`gather_time_ms`). Then, in this order:

1. The cell goes to locked, and the server sends `GDF|<célula>;2` to everyone on the map, the actor included.
2. The server sends `GA0;501;<ator>;<célula>,<duração>` to everyone on the map, the actor included.
3. It schedules the `Harvest` for after the duration.

The `GKK` that the client sends after `GA501` has no effect in this section.

### 12.5 End of the duration (reward, in this order)

1. The quantity comes from the rule of §3 with the level at the end of the action (`gather_quantity`). The item goes to
   the character's bag (`Inventories::add`). `IQ<ator>|<quantidade>` goes to the character (§13.1).
2. If the skill gives XP, it adds to the trade. `JX` goes to the character whenever the XP is greater than zero. If the
   level rose, `JN<ofício>|<nível>` goes too.
3. The cell goes to in use: `GDF|<célula>;3` to everyone on the map.
4. It schedules `Frame` for not ready, after `in_use_ms`, and schedules `Respawn` after the drawn `respawn_ms`.

About the trade's XP: the level rises while the XP is greater than or equal to the threshold of the next level in the
table `experiencia-oficios.txt` (§9), and it stops at the end of the table. The threshold of the current level is the
base of the bar in `JX`. At the last level, the ceiling is the threshold itself.

### 12.6 Reappearance

- `Respawn` fired: if the cell is not in not ready, nothing happens. If it is, it goes to reappearing (`GDF|<célula>;5`),
  and the `Frame` for ready is scheduled after `readying_ms`.
- `Frame` for ready: `GDF|<célula>;1` to everyone on the map.

### 12.7 Map the character enters

When the character receives the map's content, the server sends `GDF` with the cells that are not ready, as the game
does for whoever enters a map with objects outside the initial state. The ready cells do not enter the packet.

### 12.8 Not ported and not checked

- **Interruption and map change**: see §13.3. The gathering itself goes on in both cases.
- **Interactive flag**: the `GDF` comes out as `célula;quadro`, without the frame's flag. The animation table does not
  bring the flag of each frame. Confirm in the game whether the client needs it.
- **Reward packets**: the item packets and the level-up packets of §13.1 and §13.2 are the reference order. The server
  sends the trade packets of §15 and `IQ`/`JX`/`JN` as stated above. The new-item packet (`OAKO`, or another, §6) is not
  yet sent.
- **State outside memory**: the state of the cells and the queue live in memory. Restarting the server returns all the
  cells to ready. The game has not said anything about this.
- **Precision of the trigger**: 1 second (§12.3).
- **Community**: community sources say gathering takes 3 seconds and that the tool is not required for the woodcutter,
  and they do not talk about exhaustion or reappearance. The tables are followed, as in §9. The divergence remains to be
  confirmed in the official game.
- **Graphic with no animation line**: refused, with no packet, as the game does (without animation there is no state
  to change).

## 13. Reward packets, trade level-up and interruption

Rules of the reference game (packet order and checks). The `IQ` goes only to the character who gathered, and the reward
is not refused for lack of weight (§13.5). Learning the trade is in §16 (§13.6).

### 13.1 Reward: item packets (game order)

When gathering ends (§12.5, item 1), the game puts the item in the bag and sends, only to the character and in this
order:

1. If there is already a stack of the same model, with no effects and outside the equipment, the stack grows and the
   game sends `OQ<id>|<total>`. If there is none, the new object goes as `OAKO<objeto>`.
2. Only on the stack: `Ow<peso>|<máximo>`. The game does not send `Ow` when the object is new (followed as is; §13.7).
3. `Im021;<quantidade>~<modelo>` (received item notice).
4. `IQ<personagem>|<quantidade>` (the number that rises over the character).
5. Then, the trade's XP (§13.2).

The packets go to the character's connection, even if it has changed map (§13.3). Without an open connection, nothing
goes out, and the bag is updated the same way.

### 13.2 Level-up and XP (game order)

- When the XP adds up and the level rises, the game sends, in this order: `JS` (trade abilities), `JN<ofício>|<nível>`,
  `STATS` (sheet), `Ow` (weight and pods), and `JO` (trade options). `JS` and `JO` are described in §15.
- Then, whenever gathering gives XP, `JX<ofício>;<nível>;<piso>;<XP>;<teto>` goes to the character, even without a
  level-up.
- Level 100 is the ceiling: a trade that is already at level 100 does not add XP (the game leaves before adding). `JX`
  still goes out, with the same numbers.

### 13.3 Interruption and map change

- `GKE` (the client cancels) during gathering has no effect: the game only removes the pending action from the list, and
  the timer goes on. The reward, the XP and the object's frames come out as if nothing had happened.
- A map change during gathering does not stop it. The character's packets (§13.1, §13.2) go to its connection, on the
  new map. The object's `GDF` goes only to those who are on the map where the object is.
- A disconnection does not stop gathering. The reward enters the bag, with no packet, since there is no connection.

### 13.4 Two gatherings at the same time

In the reference game, the second gathering starts even with the first one in progress (the swap action is only marked
if the character has no other). At the end of the first, the cleanup of the action fails. The server does not follow
this: it refuses the second, as §19 describes. Whether the official game lets the second one start is not known (§13.7).

### 13.5 Full bag and weight

The reference game has no weight or bag check on the reward: once gathering has started, the item always enters. A
community source says the opposite (gathering is lost when there are no free pods, with a warning in the chat). The
server applies the start check of §19: with the weight at the maximum, `GA500` does not start. The reward of a gathering
already in progress always enters.

### 13.6 Learning the trade

Learning the trade is in §16.

### 13.7 Pending items of this section

- **Abilities per level (`JS`, `JO`)**: the game builds the trade's list of abilities per level in its own table, with
  minimum and maximum quantity and time. The gathering table (§9) only has the minimum level of each skill. Numbers that
  are not in the data are not invented.
- **Fishing data**: the game's table and the scripts agree on the minimum levels of fishing, but not on the duration (the
  table gives 12000 ms minus 100 per character level; the scripts give 16000 ms minus 100 per level above the minimum), nor
  on the quantity (the table gives 0 to 1; the scripts give 1 to 2 plus the difference over 5). The scripts are followed
  for fishing (§11 and §14).
- **`Ow` on the new object**: the game does not send `Ow` when the reward is a new object, only on the stack. It is
  followed; to be confirmed in the official game, because the weight changes in both cases.
- **Weight and full bag**: the reference does not refuse (§13.5). A community source (a guide for a newer version) says
  gathering is lost with the inventory full. The server follows §19.
- **Two gatherings at the same time**: §13.4.
- **Movement during gathering**: the reference does not block walking on the server during gathering. It is not confirmed
  whether the official client blocks it; the server does not block either.
- **Maximum trade level**: the reference uses 100. The community cites 200 (a newer version). The value 100 is used.
- **Gathering duration**: the community cites 3 seconds. The table of §9 and the reference follow another count (§12.8).

## 14. Fishing through `GA500`

**Why.** Fishing uses the same object action as gathering (`GA500`, §12.4). The pure fishing rules (§11) are the rule
functions of the gathering module. This section connects them to the gathering path.

**Order of a fishing `GA500`.** The same as gathering (§12.4), with these differences:

1. The skill is a fishing one (`fish` or `fish-sure`, from the skills table). The trade must be learned (level above 0)
   and reach the skill's minimum (§7).
2. The rod: the weapon in hand must be in the list of rods of the skill itself. The skill of the right fish accepts only
   its rod (the data brings only one rod). The rod list comes from the table. Without its own list, the trade's tool
   counts.
3. The object must be ready, as in gathering. If it is not ready, nothing is sent.
4. The success draw is made at the start of the action. The chance comes from the trade's level and the hour (§11). The
   seed is that of the instant of the start, of the character, and of a fishing-specific constant.
5. The duration is the full fishing time (16 s minus 100 ms per level above the minimum) if it fails, and half of it if it
   succeeds.
6. The object goes to locked, and the action packet goes out with the cell and the duration, as in §12.4.

**End of the action.**

- Success: an item is drawn with the same chance among the skill's item list. The quantity follows the gathering rule (1
  to `2 + difference / 5`, with the level at the end). The XP is fixed per skill. The packets are those of §13.1 and §13.2.
- Failure: nothing goes to the bag, and there is no XP. The object goes through the same two changes of §12.5 (in use,
  then not ready), and reappears at the skill's time (§12.6).

**Hour.** The fishing chance depends on the server's clock hour. This section uses the hour in UTC, obtained from the
server's millisecond clock (§19).

**Failure message.** The reference does not send a message when fishing fails, nor when the object is not ready or the
tool is wrong (the warnings there are "to do" comments). A community guide on fishing also describes no failure
message. So the failure sends nothing beyond the action. To be confirmed in the official game.

**Pending items of this section:**

1. **Time zone of the hour**: the reference reads the hour of the computer where the server runs (local time zone). This
   section uses UTC. It is still necessary to confirm which time zone the official game used.
2. **Rare fish**: the reference declares a constant of 10% but does not use it (it is marked "to do"). The community cites
   0.5%. Not ported.
3. **Chances of 40% and 66.6%**: the reference marks them as "to find the official chance". The values stay as they are
   (§11).
4. **Rod distance**: still pending (§11, item 4).
5. **Failure message**: the reference does not send one. To be confirmed in the official game (above).
6. **Duration**: the reference has two counts. The skills table gives 12 s minus 100 ms per character level. The fishing
   execution rule gives 16 s minus 100 ms per level above the minimum. The execution rule is followed (§13.7).

## 15. Trade skill packets (`JS`) and options (`JO`)

**What the game sends.** Three packets of the trade:

- `JS`: the abilities of each trade, with the current level. Each entry has the ability, the minimum and maximum quantity
  (or the number of slots and 0, at creation), and the time (or the chance of success, at creation). In the game's
  format: `JS` followed by `|ofício;habilidade~a~b~0~d,...`.
- `JX`: level and XP of each trade (§13.2).
- `JO`: options and public slots of a trade, at its position (slot): `JO<vaga>|<opções>|<vagas>`.

**When the game sends them, per the reference.**

- On entering the game: `JS` with all the trades the character has, then `JX` and `JO` of each one.
- On leveling up: `JS` only of the trade that rose, then `JN` (the level notice), then `STATS` and `Ow`, then `JO` of the
  trade. The XP order (§13.2) keeps `JX` at the end.

**List of abilities per level (the game's count).** For each trade, the list the game builds depends on the level:

- Gathering (woodcutter, miner, alchemist, farmer): each ability appears from a level on. The minimum quantity is 1, or 6
  at level 100 (the game adds 5 to the minimum at the top). The maximum quantity is a constant of the ability plus
  `level / 5`. The time is 12 000 ms minus 100 per level (at the character's level, not above the minimum).
- Fishing: the abilities appear at fixed levels (see §11). The quantity is 0 to 1, and the right fish 1 to 1. The time is
  the same as gathering.
- Crafting (the trade's "create" skills, such as emptying the fish for the fisherman): slots = 2 up to level 9; then
  `level / 20 + 3`; at level 100, 9. The chance is 50 up to level 9; then `54 + (level / 10 - 1) × 5`; at level 100, 99.
- The farmer has a "thresh" skill with 1 slot and a chance of 100, always.

**Trades covered.** The list covers five trades: woodcutter (2), miner (24), alchemist (26), farmer (28) and fisherman
(36). The cobbler (15), whom the Astrub NPC teaches, comes in with the two creation skills, boots (13) and belt (14). A
trade outside this list does not enter the `JS`, but it does enter the `JX` and the `JO` (see the pending items).

**Trade slot (`JO`).** The reference puts each trade in a slot. For common trades, the slot is the lowest free one among
0, 1 and 2. For magic trades (identifiers 43 to 50 and 62 to 64), it is the lowest free one among 3, 4 and 5. The slot is
given when the trade is learned, and does not change afterwards.

**Options.** The server sends `JO` with options 0 and public slots 0, which is the reference default. The options are
kept per trade, and the client can change them: the reference answers an option change with `JO`. The options are not
saved with the character (§17); §19 describes how they are kept while the character is in memory.

**Pending items of this section:**

1. **Trades outside the list**: the `JS` does not bring the trades that do not yet have a ported list (crafting of weapon
   trades, tools and others). They appear in the `JX` and the `JO`. Their list will be ported later.
2. **Level in the list and level in the gathering table**: the reference list starts some skills at a different level from
   the script data table (§9). For example, skill 55 of the miner starts at level 50 in the list and at 40 in the table.
   The execution follows the table (§12.4), and the `JS` follows the list. This divergence is in the game's data; it is
   to be confirmed in the official game.
3. **Gathering quantity**: the list gives a minimum of 1 (6 at level 100) and a maximum of the constant plus `level / 5`.
   The execution (§12, §13.1) gives 1 to `2 + difference / 5`. The list in the `JS` and the execution in gathering are
   both followed. To be confirmed.
4. **`JX` at login**: the reference sends it. This section also sends it, in the same place as the `JS`.

## 16. Learning the trade through the dialogue

The trade is learned by a dialogue answer with action `J` (table in `46-formato-de-dados.md`, §6.16). Game rules:

### 16.1 Which trades

- Basic trades: 2, 11, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 31, 36, 41, 56, 58, 60, 65.
- Magic trades (specialization), with the base trade of each: 43 (17), 44 (11), 45 (14), 46 (20), 47 (31), 48 (13),
  49 (19), 50 (18), 62 (15), 63 (16), 64 (27).
- A trade outside these lists is not learned through the dialogue, and nothing is sent. The server does not read the
  game's trade table, so the list is the game's own.

### 16.2 Checks, in order

1. **Already knows** the trade: `Im111`, and the dialogue closes.
2. **Basic trade ceiling**: with three basic trades, `Im19`, and the dialogue closes. The check holds for any trade,
   including the magic one (this is what the game does).
3. **Level**: all the trades the character has, basic and magic, must be at 30 or more. Below that, if the answer has a
   failure question, the question is shown; if it does not, `Im18;30` is sent and the dialogue closes.
4. **Magic trade**: with three magic trades, `Im19`, and the dialogue closes. The base trade must be learned and at 65 or
   more; otherwise `Im111`, and the dialogue closes.
5. **Learns**: the trade enters at level 1 with 0 experience. The position in the character is the game's: basic trades
   in positions 0 to 2, magic trades in positions 3 to 5 (the ceiling of six).

The ceiling is six in total: three basic and three magic. A community guide for Retro describes the same ceiling; the
levels 30 and 65 do not appear in it.

### 16.3 Packets of a learned trade

In order: `Im02;<ofício>`, `JS` (the trade's abilities at level 1, by the list of §15), `JX<ofício>;1;<piso>;0;<teto>`
(the progress, by the experience table), `JO` (the trade's position, without options), and `OT<ofício>` only if the
weapon in hand is the trade's tool. Then the success question, if there is one; otherwise the dialogue closes.

### 16.4 Pending items of this section

- **Trade outside the list**: a trade that the administrator gave by command enters the account at the game's minimum
  level, but it is not seen by the dialogue. The level check looks only at the trades of the list (§16.1).
- **Magic trade with three basic ones**: the reference refuses with `Im19`. The community does not cite this. The
  reference is followed, and the divergence is left open.
- **Level 30 with no failure question**: the reference has two paths. The answers path sends `Im18;30`; the scripts path
  sends nothing. The answers path is followed.
- **Magic trade through the answers path**: the game's answers path learns only the basic ones; the magic one is in the
  scripts. Here both count, with the checks of §16.2.
- **Persistence**: the trade is saved with the character (§17).

## 17. Trades saved with the character

The reference saves each character's trades at the moment the game saves the character.

### 17.1 What the game saves

- For each trade the character knows: the trade identifier and its total experience. Nothing more.
- The level is not saved. On entering, the level comes out of the experience by the trade table (§13.2): the game starts
  at level 1 with 0 experience, and adds the saved experience, rising a level when it reaches the floor of the next level.
- The trade's slot (§15) is not saved. On entering, the trades are learned in the order they were in, and each one takes
  the lowest free slot of its group (common 0 to 2, magic 3 to 5), as in learning.
- The trade's options and the public slots (`JO`, §15) are not saved. The game comes back with the default (option 0,
  slots 0), as the entry `JO` already sends.

### 17.2 Format in the character file

- One more field, always the last of the line: `j<ofício>,<experiência>;<ofício>,<experiência>`. The field starts with
  `j`, which sets it apart from the place and experience fields, which are numbers.
- Without the field, the character has no trade. Old lines read the same, and no old line needs to change.
- With or without place and experience, the field comes after them. A line with no place and with a trade stays
  `...:cor3:j<ofício>,<experiência>`.
- The trades come out in slot order, so that reading keeps the slots.

### 17.3 When it saves

- When the character's connection closes, in a fight or not, the game saves the character at that moment. The reference
  saves on exit, also when there is a fight.
- Together with the saves that already exist (map change, end of walk, end of fight, buying and selling). Each one also
  saves the trades.

### 17.4 On server start

- Each trade read is learned, and receives the saved experience by the same sum the game makes when loading. When the
  gathering table was not given (`--gather` absent), the level stays 1, and the experience stays saved for when the table
  exists.

### 17.5 Pending items of this section

- **Options and public slots not saved**: the reference does not save them, and this is followed. The request to save
  them stays open until the official game shows otherwise.
- **Gathering that ends after leaving**: the experience from the end of gathering enters the trade, but it is saved only
  at the next save (for example, the next map change). There is no save at the end of gathering.
- **Six-trade limit in a hand-written file**: the read does not refuse a seventh trade. The game refuses the learning, and
  the file saved by the server never goes past six.
- **Trade given by the administrator command**: it enters the file like the others.
- **Community**: the community sources on the Retro trade system do not describe the saving detail; the rule follows
  only the reference.

## 18. Item crafting

Craft an object in a workshop: the character uses the crafting skill on an interactive object of the map, puts
ingredients in the window, the game draws the result, and the object and the trade's experience are delivered.
The messages are in the protocol (`CraftStarted`, `CraftResult`, `TradeItem`); the rule is in the crafting module; the
wiring is in `session/`. The recipes come from the table `receitas.txt` (spec 46, §10).

### 18.1 What the game has per trade

- Each trade has a list of crafting skills (the `JS` line, the same one used in gathering; §15). Crafting has two
  counts that depend on the level. The window count is the number of ingredient slots (§18.10). The chance count gives
  the success chance in percent.
- Window slots: 2 at levels 1 to 9; `level ÷ 20 + 4` at levels 10 to 99; 9 at level 100.
- Chance count: 2 at levels 1 to 9; `level ÷ 20 + 3` at levels 10 to 99; 9 at level 100.
- The base chance: 50 at level 1 to 9; `54 + (level ÷ 10 − 1) × 5` between levels 10 and 99; 99 at level 100.
- To craft, the character must know the trade (level 1 or more). The skill has no minimum level of its own.

### 18.2 Recipe

- A recipe says: the trade, the skill, the crafted object, and the list of ingredients (model and quantity).
- The game looks for the recipe among the skill's recipes, in table order, and takes the first one that matches. It
  matches when the number of ingredient types is equal and each type has the exact quantity. The quantity counts as it
  is: there is no "at least".
- With no recipe that matches, the window answers that the crafting is impossible (`Ec EI`). The order of §18.10 applies
  to what leaves the bag.

### 18.3 Opening

- The character uses the skill on the object (`GA500<célula>;<habilidade>`, as in gathering). The workshop accepts the skill
  when: the character knows the skill's trade, the skill has a recipe, the cell's object is ready, and the character is not
  in a fight, in a trade, in a shop, in a dialogue, nor already crafting.
- Opened, the window receives `ECK3|<espaços>;<habilidade>`, with the window slots of the trade's current level (§18.1).
- No answer when the check fails (the same as gathering).

### 18.4 Putting in and taking out ingredients

- Putting in: the trade packet `EMO+<objeto>|<quantidade>` (the same as the trade between players). The object must be in
  the bag and outside the equipment. The quantity of each packet is limited to what the bag has (§18.10).
- Taking out: `EMO-<objeto>` (§18.10 gives the notices).
- Nothing leaves the bag on putting in: the bag changes only on crafting.

### 18.5 Craft

- The client sends `EK` (ready). The server waits as §18.11 describes, then takes the ingredients in the order of §18.10.
- If an ingredient is missing, the server answers `EI` and stops (§18.10, item 1).
- It looks for the recipe by the models taken. With no recipe, it answers `EI` and empties the window. The ingredients
  taken stay taken (§18.10, item 4).
- With a recipe, it draws the result (§18.6) and delivers the object, or the failure.
- Success: the crafted object enters the bag (a new object, or it adds to an equal stack). The answer is the stack change
  (`OQ`) or the new object (`OAKO`), the weight (`Ow`), and `Ec K;<modelo>`.
- Failure: `Ec EF` and the notice `Im0118`, with the weight (`Ow`) after the removal.
- In any result, the window stays open and empty, ready to put ingredients in again. `EV` (or the client's `EV`) closes it.

### 18.6 Draw

- The distinct ingredients (types, not quantity) = `k`. If `k` is at most the chance count minus two (`k ≤ count − 2`), the
  chance is 100. Otherwise, it is the base chance of the level (§18.1).
- Level 100 always succeeds. Skill 109 also always succeeds.
- The draw is a number from 0 to 100, each number with the same chance. Success when the number is less than or equal to
  the chance. With chance 50, success comes out on 51 of the 101 numbers.
- The draw uses a seed of the moment and of the character. The same input at the same instant gives the same result.

### 18.7 Experience

- The crafting experience, with or without success, depends on the number of ingredient types `k` and the level: 1 (k=1,
  level below 40), 10 (k=2, below 60), 25 (k=3, from 10 to 79), 50 (k=4, above 19), 100 (k=5, above 39), 250 (k=6, above
  59), 500 (k=7, above 79), 1000 (k=8, above 99). Zero in the other cases, and at level 100.
- The experience enters the trade, as in gathering: the same level-up rule, `JX`, and `JN`.

### 18.8 Packet order

1. On opening: `ECK3`.
2. On putting in or taking out: `EMKO` (only to the character; the window is private, nobody else sees it).
3. On crafting: the ingredients' output (`OR` or `OQ`, §18.10), then `Ow`, then the result (`Ec`), then `JX` (and `JN` and
   the sheet, when the trade rises a level, as in gathering).

### 18.9 Outside this section (pending)

- **P3b and P3c.** A second `EK` during the wait, and `EV` during the wait: see §18.11.
- **P4.** Putting ingredients into a craft window alone: the rule followed is putting in and taking out by the trade
  packet. The game has not been seen doing this. To be confirmed in the game.
- **P8.** The multiplication of the trade's experience (server configuration rate) is 1 in this section.
- **P9.** Workshop object: the game only accepts crafting on the object that lists the skill. The map's interactive object
  table does not have this link yet, so the server accepts any ready object of an interactive cell.
- **P10.** Workshop animation (use, and wait of about 55 s) and the object packets for the others on the map: not
  ported.
- **P11.** The subscription item (which records the name of who crafted) is not ported.
- **P12.** Magic trades (runeforging, rune and spell forging): another crafting path, outside this section.
- **P13.** Redoing the last craft, and crafting several times in a row (`R`, `L`): not ported.
- **P14.** Closing the workshop by map change: not needed, because walking is refused with the window open.
- **P15.** The success chance and experience described by community guides belong to another version of the game
  (maximum level 200, and 8 slots from level 1). They are not used; the rule of this section counts.

### 18.10 Crafting order and limits (game rules)

This section states the game's rules. Where §18.4 to §18.9 differ, this section counts.

**Putting in and taking out.** The game does not limit the number of ingredient types by the window's slots: a type
beyond the slots is accepted. On each putting-in packet, the game:

- refuses a zero or negative quantity, and refuses an object the character does not have;
- cuts **the packet's quantity** to the quantity the bag has of the object (not the total in the window);
- adds the packet to what was already in the window, and reports the total (`EMKO+<objeto>|<total>`).

So two packets together can pass what the bag has. The craft decides: it checks the quantity again when it takes from the
bag, and answers `EI` if it is missing.

When taking out (`EMO-`), the game silently refuses a packet that asks for more than the window has of the object, or an
object that is not in the window. If quantity is left over, the notice is `EMKO+<objeto>|<sobra>` (the total that
remained). If nothing is left, the notice is `EMKO-<objeto>`.

**Slots and chance.** Two rules, one for each use:

- the window opens with `ECK3|<espaços>;<habilidade>`, and its slots are: level less than 10, 2; level 100, 9; otherwise,
  `level ÷ 20 + 4` (integer division);
- the success chance uses the chance count of §18.1 (`level less than 10, 2; level 100, 9; otherwise level ÷ 20 + 3`).
  With up to that count minus two ingredient types in the window, the chance is 100. Above that, it is the base chance of
  §18.1.

**When crafting, the game's order.** The game takes each ingredient from the bag **before** looking for the recipe, in
the order of the object numbers:

1. For each ingredient: if the object is no longer in the bag, or the bag has less than the window says, the game sends
   `EI` and **stops**. What was already taken from the earlier ingredients stays taken, and the window is not emptied.
2. If the bag has it, the game takes the quantity: it removes the object (`OR`) if the quantity reached zero, or sends the
   new quantity (`OQ`).
3. After taking them all, it sends the weight (`Ow`), and then looks for the recipe by the models taken. When two objects
   of the window are of the same model, the game keeps only the last one (the model does not add up the quantities).
4. No recipe: it sends `EI`, empties the window, and **the ingredients stay taken**.
5. With a recipe: the draw, the object or the failure, the result, and the experience, as in §18.6 and §18.7.

The packets of case 1 are the outputs of the ingredients already taken, and `EI`. The packets of case 4 are the outputs,
`Ow`, and `EI`.

**Outside this section.** The game's window without an object, the subscription item (P11), and the notice of the result
to the others on the map (P10) are outside. The self-crafting path of putting in and taking out is not seen in the game
source, so P4 stays pending.

### 18.11 Wait before crafting

On receiving `EK` with the window open, the game does not craft at once. It marks the craft and waits 500 ms. Only then
does it take the ingredients and send the packets of §18.10. While it waits:

- the game does not send anything to the player;
- putting in and taking out ingredients is ignored, because the game accepts them only with no craft marked;
- a second `EK` does not mark another craft. (The game would mark another, which would find the window empty and answer
  `EI`. This count is pending, P3b.)

After the 500 ms, the ingredients and the window are the current ones. The server keeps the instant of the marked craft in
the session, and does it in the first cycle of the connection's clock after that instant (the connection checks every
50 ms). Leaving the window (`EV`) before that cancels the marked craft. The game does not show what happens in that case
(P3c).

**New pending items of this section:** P3b (a second `EK` during the wait); P3c (`EV` during the wait); P16 (the game
accepts putting an equipped object in the window, since it only asks whether the character has it; the server accepts
only an object from the bag); P17 (the script that gives the window's slots uses floating point; integer division is
followed).

**Checked by tests** (with test values): the window opens with `level ÷ 20 + 4` slots (2 below level 10, 9 at level
100); the chance uses `+ 3` (at level 20 the window has 5 slots, and the chance is 100 with up to two types); a type beyond
the slots is accepted; two packets together pass what the bag has, but each is cut to the bag; taking out more than there
is does nothing, taking out part notifies `+` with the leftover, and taking out all notifies `-`; with no recipe, the
ingredients leave the bag and the answer is `EI`; with the second of three ingredients missing, the first one leaves and
the third stays; `EK` does not answer before 500 ms and answers in the first cycle after; putting in an ingredient during
the wait is ignored; `EV` during the wait cancels.

## 19. Gathering start rules, time zone and trade options

- **One gathering at a time.** The official game does not let the character act in two places. The server refuses a
  second one: with a gathering or fishing in progress, a new `GA500` answers nothing (as any refusal) until the end of the
  first. The state is kept per character, and is released at the end of the action, even when the table lost the skill.
  The reference lets the second one start (§13.4).
- **Full bag.** With the weight carried at the maximum or above (`Ow`), `GA500` does not start, and the character reads
  the weight notice (`texts::BAG_FULL`). The reward of a gathering already in progress always enters, as the reference
  does (§13.5).
- **Time zone of the fishing hour.** `server_hour_in(clock, offset)` gives the hour of the day in a given time zone. The
  constant `SERVER_UTC_OFFSET_HOURS` (0, UTC) is the server's time zone. The reference reads the machine's clock, and the
  official game's time zone is not known (§11, item 1).
- **Client's `JO<vaga>|<opções>|<vagas>`.** The game records the trade's options in the slot (bits 1, 2 and 4) and the
  public slots, and answers with the `JO` of what stayed (`JobBook::set_options`). A slot without a trade gets no answer.
  Only the three bits count. The options live in memory: they are not saved in the character file (see spec 49), and they
  come back in each `JO` of login and of level-up.
- **Not ported, no data:** the rare fish (the community cites 0.5%; the data declares the constant and does not use it);
  the rod distance (the game's old path, with no distance table per rod); and the reappearance times of the woodcutter and
  the miner (§6, to be confirmed in the official game).

**Checked by tests:** `JobBook::set_options` (keeps options and slots; a nonexistent slot and character); `JO` through the
session (bits, answer, slot without a trade); a second gathering is refused and released at the end; the full bag; the
time zone in both directions.
