# 44. Monster AI

This specification describes how each monster AI decides its actions in a fight: the steps it takes, the rules that
decide each step, the numbers and tables those rules use, and the messages the server sends. It describes the game's
rules as far as they are known.

Two kinds of marks are used:

- **Not confirmed**: the rule was not checked against the game. The port follows the stated behaviour.
- **Choice**: the game leaves the order or the value open (for example a random draw or a hash-set order), and the port
  picks a deterministic one.

Section numbers are stable identifiers used by other documents. Numbers missing from the sequence were merged into other
sections.

## Status

Ported AI numbers and the sections that describe them:

| AI number | Monster | Sections |
|---|---|---|
| 1 | AI 1 | 2, 27, 28, 29, 55 |
| 2 | AI 2 | 8, 9, 31, 32, 35, 36, 37, 41, 89 |
| 3 | AI 3 | 33, with 2 |
| 10 | giant | 88 |
| 11 | Kraken tentacle | 87 |
| 17 | monster 1045 | 93 |
| 18 | disciple | 90 |
| 20 | monster of AI 20 | 90 |
| 22 | monster of AI 22 | 92 |
| 23 | helper of AI 23 | 86 |
| 100 | monster of AI 100 | 20, 21, 75, 76, 77 |
| 102 | monster of AI 102 | 13, 15, 17, 18, 34, 38, 65, R10 |
| 107 | monster of AI 107 | 86 |
| clone (effect 180) | `Blocker` | 81, 84 |
| 110 to 121 | AI 110 to 121 | 91 |

Monsters whose number has no AI (0, 15, 16, 30, 52, and any unknown number) do nothing in their turn.

Not ported or not checked:

- Harvesting (the server rule for the harvest action): not ported, no rule found.
- Invisibility (effect 150) is not applied by the spell engine, so no fighter is hidden in a fight (R10, item 3).
- Traps: the placement effect (400) and the glyph trigger are not ported (52). A trap spell of type 5 is cast as a
  normal spell (32, 33).
- States and the Kraken state check of the casting rule (47). Waiting times (`time`) are not ported: the order of play
  comes from the action messages.
- Model 676 summon swap of the attack targets (36). Model 1108 start flag (77). Effect 233 (67).
- The tackle of a monster that walks, with traps and the stop beside an enemy (85).

## 1. Where a monster's AI number comes from

- The server looks at the monster's **grade** in the fight. The grade gives the **model**, and the model gives an
  integer **AI number**, which decides the AI.
- A grade without a model: the game stops the AI at once. A clone uses the `Blocker` AI (81), whatever its number.
  A collector uses the collector AI, which is outside this specification. Without a grade the monster has no AI.
- AI numbers and what they select:
  - `1`, `2`, `3`: AI 1, AI 2, AI 3 (2, 27 to 38).
  - `10`, `11`, `17`, `18`, `20`, `22`, `23`: models of their own (86 to 93).
  - `100`: monster of AI 100 (77). `102`: monster of AI 102 (18). `107`: monster of AI 107 (86).
  - `110` to `121`: summons of the type "AI 110 to 121", one per character class (91).
  - any other number, `0` included: no AI; the monster does nothing and the turn ends (92, 93).
- The number of steps per turn (the count) is fixed by the AI, not by the grade:

| AI | Count per turn | AI | Count per turn |
|---|---|---|---|
| 1 | 4 (phase 1 resets it to 4, phase 2 to 3) | 17 | 6 |
| 2 and 3 | 7 (see 32) | 18 | 4 |
| 10 | 4 | 20 | 2 |
| 11 | 2 | 22 | 4 |
| 23 | 3 | 100 | 4 |
| 102 | 4 | 107 | 4 |
| 110 and 115 | 5 | 110 to 121 (others) | 4 |
| clone (`Blocker`) | 4 | | |

**The data path.** The table `monstros.txt` has 8 fields per line (`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível`).
The table generator exports the AI as a **ninth optional field** (`...:nível:ia`). The reader accepts 8 or 9 fields:
without the ninth, the AI is `0`, which means no AI. Spell types come from `feiticos-tipos.txt` (28).

**Code.** `Sheet.ia` and `Fighter.ia` hold the number. The hero and the common summons keep `0`.

**Not confirmed.** The team numbering of the data (allies at `team + 1`, enemies at `2` or `1`) may be a choice or a
mismatch. The port uses the rule that an ally is on the monster's own team and an enemy is on the other side, which the
fight requires.

## 2. AI 1 in brief

AI 1 has three phases in a loop; each step runs one phase:

1. **Buff.** Casts an ally buff (spell type 1) on itself or on a living ally, with high priority first, then low.
2. **Attack.** Attacks only an **adjacent** enemy (distance 1), with spells of type 0 that reach it without moving.
   High priority only.
3. **Walk.** Walks toward the nearest living enemy until the MP is spent.

The full rules are in 27; the choices and the lists by type are in 29. The attack casts in the same step in which it is chosen; there is no second, saved step (27).

## 8. Attack without moving: AI 2 and AI 3, phase 3

- **Targets:** the living enemies, ordered by the length of the path to them, shortest first.
- **High priority:** for each target and each damage spell (type 0), if the spell reaches the target **from the cell
  where the monster stands** (spell range, and the line when the spell requires it), it enters as a high-priority action.
  The monster does not move.
- **Low priority** (only if there is no high priority): walk to a cell from which the spell reaches, then attack. This is
  phase 5 of AI 2 (32).
- The teleport (effect 4) and line (effect 6) spells have their own rules (60, 61).
- **Range 0** spells are handled in 41.

**Difference from AI 1.** AI 2 and AI 3 attack without moving at **any** range, not only at distance 1. In AI 2 and AI 3
this phase comes **before** the heal (phase 3 before phase 4). AI 1 keeps only the adjacent attack (27).

**Choice.** The target with equal path length follows the order of the fighter list.
**Not confirmed.** The line of sight is not checked for the target chosen in this phase (`Chosen` does not carry it).

## 9. The summon step: AI 2 and AI 3, phase 1

- **AI 1 does not summon.** AI 1's phases are buff, adjacent attack and walk to the nearest enemy.
- **AI 2 and AI 3 summon first**, before the buff, only when the number of living summons is less than the **summon
  limit**. The limit is the characteristic 182 of the monster from its fight sheet (`i4` of `monstros-fichas.txt`); without
  it the limit is 0, so the monster does not summon. A character's limit is 1 plus the buffs of 182.
- Targets: enemies, by the shortest path. The summon spell is the first spell of the grade with effect 181 that fits in
  the AP and has a free cell. The cell is chosen as in 37.
- The AP is spent and the cast message is sent only if the summon happened.
- The phase repeats while a summon still fits (32); the summon is not stored as a repeated cast.
- **Left out:** the summons of bosses and of class summon spells, which depend on state rules that are only partly ported.

## 13. Nearest ally that is not a summon

**Game rule.** Among the fighters of the fight, the ally nearest to the fighter is the one that is alive, is not the
fighter itself and is not a summon. Returns none if there is no ally.

**Order.** The distance is the grid distance (`grid.distance`). The smallest wins. On a tie the port takes the first one
of the fighter list (the game's order of the teams is not confirmed).

**Variant with the summon rule.** The ally search that also serves the monster of AI 100 counts a fighter if: it is
not dead; it is not a summon, or the one asking is a summon; it is not hidden; it is not the one asking; and it has the
same team. Distance is the path distance, and the first of the smallest distance wins (strict comparison). This variant
is not the same as the one above: the one above always excludes summons, this one excludes them only when the one
asking is not a summon.

**Not confirmed.** The game compares teams with a field that may differ from the `team` field; the port assumes they are
the same for monsters and the character.

## 14. Walking away

**Game rule.** The monster walks away from its enemies, one step at a time, and never more than its MP. At each step it
looks at the four diagonal neighbours (offsets +15, +14, -15, -14) and chooses the one that leaves more enemies farther
away than they are now. At the end it walks along the path to the chosen cell, up to the MP. It returns the number of
steps (times 500); the callers do not use this value as a distance.

**Order.**
1. The list of the ten nearest living enemies, by distance from the monster, with no cell repeated.
2. Up to MP + 1 steps: from the current cell, test the four neighbours; count how many enemies on the list are farther
   from the neighbour than from the monster; choose the neighbour with more enemies moved away (strictly more than zero).
   The chosen cell enters the list of used cells, and the monster does not return to it.
3. Invalid destination (outside the cells 15 to 463, the cell itself, or not walkable) or no MP: nothing happens.
4. A* path to the destination, cut at the MP.

**Choice.** Neighbours are the odd directions (1, 3, 5, 7) of `grid.neighbor`, the four diagonals of the fight mode.
Occupied cells (a living fighter other than the monster) do not serve. The game repeats the destination twice in the list
of used cells when there is no improvement; the port does not keep the repetition. With no enemy nothing moves.

**Not confirmed.** The game's number of steps is MP + 1 (`i <= MP`); the port uses MP, and the cut of the path covers the
rest.

## 15. Healing with a limit

**Game rule.** With self-heal, the fighter heals itself if its share of life (`pdv * 100 / pdvMax`) is below the limit and
below 95. Without self-heal, it heals the living ally with the lowest share, provided that share is below the limit and
below 95, and a heal spell reaches the ally's cell. The limit becomes that ally's share at each choice. It returns 0 when it
healed, and a value other than 0 when it did not.

**Port.** `heal_if_possible` returns `true` when it healed. Allies are tried in id order so that a tie stays stable.
The range and AP of the heal spell are checked as in the casting rule (47).

**Which spells heal.** A heal spell is a spell of type 3 (28, 34). Its influence is given in R9-OURS (heal influence).

**Not confirmed.** The game may heal with a spell that does not reach the chosen cell if its range check uses the wrong cell.
Range is taken from the ally's cell, as in the reading.

## R9-OURS — Heal influence: the middle of the game's die

1. **Game rule.** The influence of a heal is 100 times the middle of the jet of each effect 108. The middle of a jet
   `n d f + a` is `((1 + f) / 2) * n + a`, with integer division of `(1 + f) / 2`. An effect 108 without a jet (`0d0+0`)
   is worth 0.
2. **Port.** An effect with a jet uses the middle above. An effect without a jet (`dice` absent) uses the average of its
   minimum and maximum. This branch is not confirmed: the data package does not yet bring the jet of effect 108 with
   certainty (42).
3. **Checks.** Effect 108 with `2d6+0` (minimum 2, maximum 12) has influence 600 (middle 6). Effect 108 with `1d5+6` has
   influence 900 (middle 9).

## 17. Walking until it can cast at an ally

**Game rule.** The monster walks until it can cast the spell at the target, if:
1. it has MP;
2. it cannot cast from where it is (the full casting check, 47, fails), the spell could be cast from some cell, and the
   target is not stuck to it;
3. there is a path (A*) to the target's cell.

It then walks along the path, up to the monster's MP and up to the first cell from which it can cast (inclusive). If no
cell of the path serves, it walks the full MP in the direction of the target. It returns true if it walked. If the MP
ends before a casting cell, the walk stops at the last cell reached.

**Walking to range (general).** The monster walks only if it cannot cast the spell from where it is and is not stuck to
the target. If the spell's minimum range is greater than 1 and the target is too close, it steps back: it looks for a free
neighbouring cell farther from the target, one at a time, up to the minimum range (at most 30 attempts). If the target is
not too close, it walks by the shortest path and stops at the first cell from which the spell reaches the target, without
exceeding the MP. The step back (`Fight::retreat`) moves one cell at a time to the first free neighbour farther from the
target, in direction order, until it reaches the minimum range or spends the MP.

**Not ported (on this path).** The step back when the target is too close is not used by the AI 102 walk (no heal
spell of the ported monsters has a minimum range above 1). The line adjustment (choice of cell on the same line as
the target) is not ported. Walking only to say whether the monster could walk (with no walk) has no caller.

**Choice.** The full casting check uses AP and range only. There is no line of sight here, because the grid does not
carry that data for this path.

**Not confirmed.** The game's "can be cast" rule is not confirmed; the same AP test is used.

## 18. The monster of AI 102

**Game rule, per step.**
- If stopped, without turn or without count, it stops for good (`stop`).
- No non-summon ally: it walks away (14). The phase does NOT advance.
- With an ally, by phase (`flag`):
  - **phase 0 (buff):** takes the best buff for the ally (34, 65). If it can cast from there, it tries to walk until it can
    cast (17). If it walked, `count = 4` and `flag = -1` (phase 0 returns after the step). If it did not walk, it casts on
    the ally.
  - **phases 1 and 2 (heal):** takes the best heal for the ally (34). Without a heal, nothing. If the heal has range 0, it
    heals itself (`count = 4`, `flag = 0`). Otherwise, it walks until it can heal the ally (`count = 3`, `flag = 0`).
    Otherwise it heals the ally with the lowest share below 95 (15; `count = 3`, `flag = 0`). Otherwise it heals itself
    below 95 and stops for good (`stop = true`).
  - **phase 3:** walks away (14).
- The phase adds 1 after each step with an ally (phase 3 goes to 4 and has no action after that).
- The count goes down 1 after each step.

**State.** `flag` and `stop` stay in the fighter from one turn to the next. The count starts at 4 each turn.

**Not confirmed.** The count of 4 per turn (the game fixes it in the constructor; 3 or 4 was not settled). Whether the
count goes down before or after the next step (here: after, as the rule describes). Whether the monster starts with the
game's count or the grade's. Whether the best buff, chosen by influence, is the one the game casts.

**Not ported.** Waiting times (1000 to 2000 ms). The monster of AI 102 does not attack.

## R10 — Entry into the fight, monster of AI 102, hidden, `friend` and order of iteration

The five items below close the choices of the fight code. For each one: what the game does, how the port stands, and what
stays pending.

**1. Order of the checks for entering a fight.**
- *Game rule.* A request to enter is refused, in this order: the one entering is already in a fight or is dead; the fight
  has already started (with a notice to the one entering); in attack and conquest fights, another fighter of the same IP is
  present; the team already has eight fighters or there is no free positioning cell (silent refusal).
- *Port.* The start and full-team checks keep the game's order. The map check is at the end and is a choice: the entry
  request does not bring a map. The response to the client is the same (`GA;0`); only the reason changes.
- *Pending.* The IP and alignment checks are not ported (the character has no such data in the fight). There is no dead
  state for the character, so the refusal for dead does not exist. The map guard is not confirmed.

**2. Monster of AI 102: buff filters and range without line of sight.**
- *Buff filters.* The game does not filter the choice of the buff by AP, by an ally that already has the buff, or by range;
  the casting check comes later, at the cast (65).
- *Range and sight.* When casting a buff or a heal, the game checks minimum and maximum range and the line of sight when the
  level requires it (47). The range check uses the level's sight signal.
- *Port.* No change. A buff that requires sight is not cast when a fighter stands between the monster and the ally and the monster
  has no MP to walk; without the fighter in the middle, it is cast.

**3. Hidden state as an AI target filter.**
- *Game rule.* A fighter is hidden when it has the invisibility buff (buff 150). Effect 150 puts this buff on the target for
  the spell's duration, and does not put it on someone already hidden or held. Spells 525, 546, 547 and 548 put the buff on
  the caster for three turns.
- *Where the game excludes the hidden.* In the buff candidates of AI 1 and in its attack candidates (living allies and
  enemies); in the nearest enemy; in the nearest ally (except summons); in the lowest-PDV enemy (56). The nearest-ally search
  of the monster of AI 102 does not look at the hidden state.
- *Port.* The filters are in place, reading the hidden state as buff 150. Effect 150 is not applied by the spell engine yet, so
  in a real fight the filters change nothing. 

**4. `friend` mode of AI 1 over allies.** Already described in 55: with the signal on, the attack list skips the allies;
the signal turns on when the target is null or of the same team. Only its duration (turn or fight) is pending (55).

**5. Order of the spells and of the fighters where the AI walks.**
- *5a. Spells.* The game keeps the monster's spells in a hash map keyed by the spell id. The choices of buff, heal, the
  list of types of AI 1 and the choice of the spell per target walk that map, and with equal influence the first wins.
  The map order follows its buckets: 16 at the start, doubled when more than 12 entries are in; each spell goes to the
  bucket of its id (with the high bit mixed in), and inside a bucket the order is the insertion order. The port uses this
  order.
- *5b. Fighters in the nearest searches.* The game walks the fight's list with the monsters (team 1) first, then the team 0
  fighters, each team in the order of the hash map by id. In the searches for the nearest enemy, the nearest ally and the
  ally without summons, the first of the smallest distance wins (strict comparison). The port follows this order.
- *5c. Tie of the candidates of AI 1.* The game builds the attack and buff candidates in a set with no reproducible order.
  There is no rule to copy; the port keeps the order of the fighter list (Choice).
- *5d. Lowest-PDV enemies.* They use the map order of 56.

**Pending.** The effect 150 in the spell engine (item 3). The duration of the `friend` signal (item 4). The fighters' ids
are assumed to be the game's (negative for monsters), not checked against the data package. The size of the team's map: the
port uses the fighters of the team with the dead included; not checked whether the game removes the dead.

## 20. Walking beside a target

Applies to any fighter with MP who wants to stand next to a target. The clone (81) does not use it.

**Rule, in the game's order.** F is the one who walks, T is the target.
1. No fight, no F, no T, or F's MP at zero: does not walk (false).
2. No cell of F or no cell of T: does not walk.
3. If F is already next to T: does not walk.
4. Computes the free cell next to T nearest to F (43). If that gives -1, the game runs through the enemies with the lowest
   life, looking for another cell. **This loop does not change the chosen cell**, which is never used afterwards: the path
   always goes to the cell of T. The effect of this step is none, so the port does not compute it.
5. Shortest path from F to the cell of T (A* path). The other living creatures are obstacles; the cell of T stays free for
   the path itself, as in the cast-move path.
6. Walks the first `min(MP of F, path length)` steps and **stops at the first cell next to T**. The game cuts only by MP;
   the port also stops next to T as the description says. If the A* path already stops next to the target, the cut is
   redundant and the result is the same.
7. The movement goes as in `walk_steps`: one MP per step, path and MP spending sent. If the fight refuses the movement, the
   result is false and nothing changes.

**Not confirmed.** The game finds the direction between two cells and returns false if it gives 0 before moving; the steps
come from a validated grid, so that case does not occur. "Beside" is distance 1, as in the cast-move path.

## 21. Lowest-PDV enemy, and walking around

**Lowest-PDV enemy.** The enemies of F are the living, non-hidden fighters of another team, not F. The rule chooses the
one with the lowest PDV at each step, and returns the whole list in the map order of 56.

**Walking around (ported, 76).** The guards are those of walking beside (20), but the result is a number: 0 when it does not
walk. The destination is the free cell next to T found by the cell-around rule (43); if that gives -1, the lowest-PDV enemies
are tried in turn. The walk follows the path and stops only at MP; it does not stop next to T (20 does).

## 22. Neighbours and free cells outside the GA rule

- Two cells are neighbours when the second is the first plus 14, 15, -14 or -15 (cell id, not distance). This matches the
  grid distance of 1 on the current grid; to be confirmed with the real map.
- Free cell, non-GA version: draws the order of the directions and returns the first free, walkable cell in the fight and
  outside the unavailable cells, otherwise 0. The draw is random in the game.
- Line cell, GA version: chooses the cell that brings it closer to the destination within the minimum distance, avoiding
  glyphs (spell 476 is an exception). Not used by any ported AI.
- The cell-around rule used by the walk around is 43. The summon cell uses 37 and the walk around uses 43.

## 27. AI 1: complete rules

**Step and count.** AI 1 has a phase number (`flag`, starts at 0) and a count (`count`, starts at 4). Each step: if the
count is zero, or the monster cannot play, or the fight is over, the turn ends. Otherwise it runs the current phase, adds
1 to the phase and takes 1 from the count; when the count reaches zero, the turn ends. A phase that records an action sets
the next phase and the count for the next step: they are **reset**, not only consumed.

**Phases.** Phase 0 has no action: it is the first step, idle.

- **Phase 1, buff.** Only with AP > 0. Builds the buff list (below) and uses the high-priority list; if that is empty, the
  low-priority list. Executes the first item. If the item cast a spell, it stores the target and the spell and records
  count 4 with phase 0, so the next step is phase 1 again. If the item was a walk, it records the same without storing a
  target. If the list has no item that executes, nothing is recorded and the phase goes to 2.
- **Phase 2, attack.** Only with AP > 0. Builds the attack list and uses **only the high-priority list**, never the
  low-priority one. Executes the first item. If it cast an attack: if the target cell is empty or of the same team, the
  `friend` flag is set; it stores the target and the spell and records count 3 with phase 1, so the next step is phase 2
  again. If there is no item, the phase goes to 3.
- **Phase 3, walk.** Does not record a new phase. Walks to the nearest living enemy (29). Afterwards no phase acts and the
  remaining steps do nothing; the count ends the turn.

**Repeated casting (the stored target).** Before the phase, if a target with a cell is stored, the monster tries to cast
the same spell on the same cell. This step does not spend a phase or the count. If the launch is accepted, the target stays
stored and the next step repeats. If it is refused, the target is forgotten and the step goes on normally. If the stored
target has no cell, it is forgotten without a try. A launch is accepted when the casting rule accepts it (AP, wait, limit
per turn and per target, range, and line when the spell requires it).

**Buff list.** Candidates: the living, non-hidden allies, **including the monster itself**, each with the shortest path from
the monster and the ally-buff spells (type 1) that the monster can cast on it. Candidates are ordered by path length,
smallest first (no path counts as 999).

- High priority: for each candidate and each spell, if the full casting check passes on the candidate's cell, a cast item
  enters. A range 0 spell on the monster itself enters at the **start** of the list; the others enter at the end, in the
  candidates' order.
- Low priority (only if the high list is empty): for each candidate and spell that the casting rule accepts, and for which
  a walk without casting finds a path, a walk item enters, then a cast item.

**Attack list.** Candidates: the living, non-hidden allies (including the monster) and the living, non-hidden enemies, each
with its shortest path and the attack spells (type 0) that the caster can cast on its cell. Ordered by path length (no path,
999). High priority: for each candidate (skipped when `friend` is on and it is of the monster's team), for each spell, if the
map distance to the candidate is **1** and the full casting check passes, an attack enters at its cell. The game also has a
low-priority attack list, but phase 2 never uses it, so the port does not build it.

**Phase 3, walk (no spell).** Target: the nearest living enemy, summons included (`nearest_foe`). It walks only if it has MP,
the target is not stuck to it, and there is a path to the target's cell. It walks along the shortest path until its MP is
spent (the walk stops beside the target, as in 20). Without a path it does not walk.

**Pending items of this section (numbered as cited).**
1. The spell type: resolved by the type file (28).
2. The order of the monster's spells: the game keeps them in a hash map (R10, item 5a).
3. The tie order between candidates: the game builds them in a set with no defined order; the port follows the fighter list (R10, item 5c).
4. The full casting check with a null spell (phase 3): assumed false, so phase 3 can walk to the target.
5. The path to an occupied target: the port makes it stop beside the target.
6. Whether an AI 1 is born each turn (so the `friend` flag lasts only the turn) and the initial count of 4 (55).
7. The `stop` state (AP and MP at zero, then 1000 ms and the end) is not a state in the port; the result is the same, because without AP or MP no phase acts.
8. Waits (`time`) are not ported; the order comes from the action messages.
9. Repetitions have no count in the game; they stop by AP, wait and the limit per turn. The port also has the step guard of 29, choice (c).

## 28. Spell types in our data

File `feiticos-tipos.txt`, written by the table generator next to `feiticos.txt`. One line per spell: `feitico:tipo`.
The type is the game's type field: 0 attack, 1 ally buff, 2 enemy buff, 3 heal, 4 teleport, 5 trap. Summon is effect 181.
The type belongs to the spell, not to the level: one value per spell.

Reading (optional: without the file no spell has a type, and no AI 1 or AI 102 list gets any spell):
- empty lines and lines starting with `#` are ignored;
- a line has two fields; spell and type are numbers; the type fits in 8 bits;
- a spell that does not appear in `feiticos.txt` at any level is refused, with the line number;
- the same spell on two lines is refused, with the number of the second line;
- a type outside 0 to 5 is kept as it comes, but no AI list uses it.

The file only passes on a datum that the generator already reads from the game's spell table. It adds no game rule.

**Lists built from a monster's spells.** Used by the AIs that need them:
- `BUFF`: type 1;
- `GLYPH`: type 4;
- `INVOCATION`: effect 181;
- `CAC`: type 0, without effect 4 or 6, maximum range less than 3;
- `HIGHEST`: type 0, without effect 4 or 6 (or 805), maximum range greater than 1.

The AI 102 does not use `GLYPH`, `INVOCATION`, `CAC` or `HIGHEST`; it uses only the buff and heal lists (34). AI 17 builds
its own lists (93).

## 29. AI 1: lists by type and the choices

**Lists by type.** Buff = the monster's spells of type 1; attack = type 0. A spell without a line in `feiticos-tipos.txt`
enters no list. The order of the spells is the monster's own order (27, item 1; R10, item 5a).

**Candidates.** Buff: the living fighters of the monster's team, the monster included. Attack: all living fighters, allies and
enemies together, in the order of the fighter list (27, item 3). In both, the order is stable by shortest path from the
monster (the monster itself is 0; no path is 999). The path is the fight's path, with the other fighters as obstacles and
the candidate's cell free.

**Buff list.** High: for each candidate and each type 1 spell, if the range (`reach_ok`) and the casting rule
(`monster_may_launch`, which includes AP, wait and limits) pass on the candidate's cell, a cast item enters. A range 0 spell
on the monster itself enters at the start. Low (only if the high list is empty): for each candidate and spell that the casting
rule accepts, and for which there is a path to the candidate with AP and MP, a walk item enters.

**Attack list (high only).** For each candidate (skipped if it is of the monster's team and the `friend` flag is on), for each
type 0 spell whose map distance to the candidate is 1 and that passes range and casting rule, an item enters.

**Steps.** Phase and count start at 0 and 4. Each step: if there is a stored target, tries the repetition (27). Then runs the
phase (27): phase 1 and phase 2 as in 27; phase 3 walks to the nearest living enemy (`nearest_foe`) until beside it or until
the MP is spent. Each step adds 1 to the phase and takes 1 from the count; when the count reaches zero, the turn ends.

**The choices (marked).**
- (a) The `friend` flag and the stored target last only the turn. This is the port's choice; the duration is not confirmed
  (55).
- (b) A zero-cost spell repeats while the launch is accepted. The game has no cap for it, so without a guard the repetition
  would not end. The port's cap in (c) is the only brake.
- (c) The turn has a cap of 64 iterations, repetitions included. It is a technical loop guard, not a game rule.
- (d) A cast of an item uses the same function as the other paths (`launch_at`): AP, failure, critical, the effect by the
  targets rule (`apply_spell`), and the wait.
- (e) A buff is **not** filtered for a fighter that already carries it, neither in the list nor in the repetition. The game
  does not filter, and the casting check did not refuse it in the cases checked. So a range 0 buff repeats while AP pays:
  with 6 AP and a 2 AP buff, the monster casts three buffs on itself. (The earlier filter was removed because the game does not
  do it.)

**Outside AI 1.** The long-range damage cast (the walk to range of the grade's damage spell) is not AI 1's: AI 1 only does the
adjacent attack and the walk to the nearest enemy. AIs 2 and 3 and the monster of AI 102 keep their own rules.

## 31. AI 2: step, lists by type and the phase table

**Step.** AI 2 runs the phase, then adds 1 to the phase, then drops the count. A repeated action undoes the step: phase and count
stay as they were. The stop by zero AP and MP is not a state in the port (27, item 6).

**Lists by type.** Not by effect: attack = type 0; ally buff = type 1; enemy buff = type 2; heal = type 3; teleport = type 4;
trap = type 5; summon = the spell that has effect 181. The type list comes from `feiticos-tipos.txt` (28).

**Phases of AI 2.** Phase 0 is idle: it is the first step, and the initial count is 7. Phase 1 is the first step with an
action; phase 7 has no action.

| Phase | Action | Only with | List | After (phase, count) |
|---|---|---|---|---|
| 1 | summon | AP > 0 | high; if empty, low | (0, 7) if it acted |
| 2 | buff | AP > 0 | high; if empty, low | (1, 6); stores the target if it was an attack |
| 3 | attack | AP > 0 | **high only** | (2, 5); stores the target |
| 4 | heal | AP > 0 | high; if empty, low | (3, 4); no stored target |
| 5 | attack | AP > 0 **or** MP > 0 | high; if empty, low | (4, 3); stores the target |
| 6 | enemy buff, trap, walk | MP > 0 for the walk | see 32 | see 32 |

Differences from AI 1 (27): AI 2 has the summon, heal and phase 6 phases; phase 3 does not use a low list; phase 5 uses a low
list when AP is zero and MP is not; the count is reset with one value per phase (7, 6, 5, 4, 3, 2), not with 4 and 3. A monster
with neither AP nor MP in phases 1 to 5 does nothing, and the count goes on.

**Repetition (stored target).** Stored for attack, buff, heal and attack (phases 2 to 5), and never for summon or phase 6.
In the next step, if a stored target with a cell exists, the game tries to cast again on the same cell. Accepted: the target
stays stored and phase and count do not change. Refused: the target is forgotten and the step does nothing more. As in AI 1,
the repetition spends no count, so a zero-cost spell with no other limit repeats without end, limited only by the step guard
of 29, choice (c).

## 32. AI 2: the phases in detail

**Step.** Starts with phase 0 (idle) and count 7. Each step: if a stored target has a cell, tries to repeat the same cast
on that cell (only in phases 2 to 5). Accepted: the step spends no phase or count. Refused: the target is forgotten, the step
ends without running a phase, and phase and count stay as they were. Otherwise it runs phase k:
- if it acted, it records phase k-1 and count 8-k; after the step's adds and drops, phase k runs again in the next step (this
  is the table of 31);
- if it did not act, the phase just advances.
After the step the count drops 1; at zero the turn ends. The step guard of 64 iterations (29, choice (c)) also applies.

1. **Summon.** Only with AP > 0. One summon by the summon step (9, which returns whether it acted). Targets: living enemies by
   the shortest path. If it acted, records (0, 7).
2. **Buff.** Only with AP > 0. Buff list as in 29: high, otherwise low. If it acted, records the target and the spell, (1, 6).
3. **Attack without moving (high only).** Only with AP > 0. Targets: living enemies by the shortest path (8). For each one, the
   type 0 spells that reach the monster's cell and fit the AP and the casting rule (`may_cast_at`). If it acted, records the
   target and the spell, (2, 5).
4. **Heal.** Only with AP > 0. Detailed in 35. It does not store a target.
5. **Attack (high, otherwise low).** With AP > 0 or MP > 0. High: as phase 3. Without a high item, low: for each enemy and each
   type 0 spell, if the casting rule passes and a path leads to a cell from which the spell reaches, walk and then cast (17).
   If it acted, records the target and the spell, (4, 3).
6. **Enemy buff, trap, walk.** Each part states its own condition.
   - **Enemy buff (effect 132 and the other type 2 spells).** For each enemy, in the order of the fighters, and each type 2 spell:
     if the spell has effect 132, skip the enemy when it already has more than 2 buffs put by the monster's team, or at most 1
     put by another team (the count is by the team of the caster). Otherwise, walk up to the spell's range (`move_to_cast`): if
     it walked, record (2, 3). If it reaches without walking, cast on it: if it cast, record (0, 5) and the phase ends.
   - **Trap (type 5).** Without a trap spell, nothing. Otherwise the cells around the target are listed: free, walkable,
     without a trap, and the free neighbours of those; the monster's own neighbours and the target's cell are removed. One cell
     is drawn (Choice: the port draws it from a seeded draw) and each trap spell is tried on it. If one was cast, record (2, 2).
   - **Walk to the nearest enemy (AI 2).** With MP > 0, walks to the nearest living enemy (`nearest_foe`, summons included) until
     beside it or until the MP is spent (`move_near`). If it walked and MP still remains, record (5, 2), so phase 6 runs again.
     AI 3 walks away instead (33).

**Choices (marked).**
- The summon cell is drawn among the free cells (37).
- The tie of targets follows the order of the fighter list.
- The `friend` signal does not enter AI 2: the attack rule does not cite it (36).
- The teleport and line attacks of phase 3 and 5 are described in 60 and 61.

**Not ported (AI 2).** The waits (1250 ms and others) and the `stop` state (27, items 7 to 9). Phase 4 is ported (35).

## 33. AI 3

AI 3 has the same six phases and the same step as AI 2 (31, 32), with one difference: its phase 6 moves **away** from the enemy.

- **Phases 1 to 5.** The same as AI 2: summon (0, 7), buff (1, 6), attack without moving with the high list only (2, 5), heal (3, 4),
  attack with high or low list with AP or MP (4, 3). The target is recorded by every cast; walking records nothing.
- **Repetition.** Same as 32. The repetition first undoes the step (records phase-1 and count+1) and only then tries the cast.
  Accepted: the step is undone and the target stays stored. Refused: the target is forgotten and the step ends without a phase.
- **Phase 6, with a target (the nearest living enemy, summons included).** First the enemy buff and then the trap (32, item 6).
  If neither acts and there is MP, the monster **walks away** (14), at most its MP. If it walked and MP remains, records (5, 2).
- **Phase 6, without a target.** Walks away, which does nothing: without an enemy the count of 14 gives zero.
- The waiting times (1250 ms, and 1000 ms without a target) are not ported.

**Difference that matters.** AI 2 walks to the nearest enemy in phase 6; AI 3 walks away from it.

**Chain removed.** The monster's turn no longer uses the old chain (buff, cast without moving, heal, long-range spell, the retreat and the walk of that
chain) has no caller once AI 2 and AI 3 use the phase loop, and is removed. The summon step stays, as phase 1.

## 34. The monster of AI 102: lists by type

**What changes.** The spells of the monster of AI 102 are chosen by their type in the data, not by a guess from the effects:
- **Ally buff** (phase 0): only type 1 spells, in the monster's order, the first one that the AP pays and that the ally does not
  already carry; the choice by influence is in 38.
- **Heal** (phases 1 and 2): only type 3 spells. The order among them follows the heal influence (15, R9-OURS). A spell whose
  influence is zero (an effect that is not a pure heal) stays out.

**What does not change.** The count of 4 per turn, the `flag` and `stop` in the fighter, and the escape of phase 3 (18).

**Spell without a type.** Without a line in `feiticos-tipos.txt`, a spell is in no list of the monster of AI 102: it neither
casts nor heals with it (28).

## 35. Phase 4 (heal) of AI 2 and AI 3

**Candidates.** The fighters of the monster's team, living and not hidden, and the monster itself. Only those below maximum life
(`pdv * 100 / pdvMax < 100`, integer division) enter.

**Order of the candidates.** By the length of the shortest path (A*) from the monster; the monster has path length zero and comes
first. A tie follows the order of the fighter list (Choice; the game's order is a set and is not deterministic).

**Spells.** Those of type 3, in the monster's order.

**High list (with AP > 0).** For each candidate, in order, each heal spell that the monster can cast on it now (range, AP and the
casting rule of 47). A range 0 spell cast on the monster itself goes to the start of the list; the others go to the end.

**Low list (only if the high list is empty).** For each candidate, in order, each heal spell that the casting rule accepts on the
candidate's cell and that a walk brings into range: the walk and then the cast (17, without the count). The same assembly as
phase 5 of 32, with type 3 in place of type 0.

**Effect on the phase.** Phase 4 acts with AP > 0. If it acts it records (3, 4). It does not record a target: the game stores the target
only for attack and buff (31). If it does not act, the phase advances.

**Repetition.** Like phase 1 of AI 1, the heal repeats while an ally is wounded and the AP pays: the step that heals records (3, 4), and
phase 4 runs again in the next step. With 6 AP and a 2 AP spell there are three heals. This follows the game's structure: the list
is rebuilt at each step.

## 36. The `friend` signal in the attack rule of AI 2 and AI 3

**Result.** The attack rule of AI 2 and AI 3 has no `friend` signal. The targets are the living enemies, hidden ones included, and,
for the monster of model 676 only, the enemy summons. No ally is a target, so these AIs attack only enemies (`ia2_reach_items`).

**Differences that the rule shows (not done):**
1. The order of the targets: the shortest path, plus the monster's MP when the target is hidden. The hidden case does not occur
   while the fighter has no hidden state (R10, item 3).
2. Hidden target: the enemy list includes hidden ones, and the ranked list counts all of them.
3. Model 676 (summon against summon): the game swaps the target list. The port does not swap it yet. It needs the monster's model
   in the data.
4. A range 0 spell: the game casts it only at distance 1 and from the monster's own cell. This is done in 41.
5. Spells with effect 6 (line) and 4 (teleport) are ported as described in 60 and 61.

**The `friend` signal in the code is AI 1's (27, 29).** Its duration (turn or fight) is pending (55).

## 37. The summon cell is drawn among the free cells

**What the game does.** For each enemy, in path order, and each summon spell (effect 181) that the casting rule accepts on the
enemy's cell:
- the anchor cell is the monster's own cell if the spell's maximum range is 1 or less; otherwise it is the enemy's cell;
- the summon cell is a free, walkable cell around the anchor, drawn in the game's order. Each free cell has the same chance: the draw
  is uniform among the free cells around the anchor;
- the drawn cell must still pass the full casting check (range and AP from the monster). If it does not, that enemy-spell pair gives no
  item, and the list goes on to the next pair;
- items of range 1 or less enter at the start of the list; the others at the end. The first item is the one that runs.

**Port.** `summon_items` builds the items in the game's order (enemies in path order, spells of effect 181 that the casting rule and
the range accept, the anchor as above). The cell is drawn among the free cells around the anchor with a seeded draw
(`spells::pick`), and `may_cast_at` must accept it. The first valid item is used. An item without a summon effect (a failure or
critical without 181) goes on as before.

**Free** means: inside the fight grid and walkable, without a living fighter, and different from the monster's own cell.

**Choices.** The seed of the draw is an implementation detail; with the same seed the result is fixed. The order of enemies with an
equal path follows the order by cell.

## 38. The best buff of the monster of AI 102 by influence

**Best buff.** Starts with influence -1500000. Goes through the monster's spells in the monster's list order (Choice). For each spell it
computes the influence, and keeps the spell if its influence is greater than the current one (strict: the first one with the greatest
influence wins) **and** it is of type 1.

**Influence of a spell** (`ss` is the spell, `C` the caster, `T` the target). The sum over the spell's effects. The value `inf` of each
effect is:
- 5: 500 x half; 77 and 84: 1500 x half; 89: 200 x half; 91 to 95: 150 x half; 96 to 100: 100 x half; 101: 1000 x half;
- 106: -900; 111: -1000 x half; 121: -100 x half; 127: 1000 x half; 128: -1000 x half; 131: 300 x half; 132: 2000;
- 138: -50 x half; 150: -2000; 168 and 169: 1000 x half; 210 to 214: -300 x half; 215 to 219: 300 x half;
- 265: it does not stop and falls into the case of 765 (the 265 branch would give -250 x half, but 765 then gives -1000): it is **-1000**;
- 765: -1000; 786: -1000; any other effect: 0.

If `C` and `T` are on the same team, `inf` is subtracted; otherwise it is added. The total is the influence.

**Average value of the dice (jet).** For a jet `<des>d<faces>+<add>`: `(1 + faces) / 2 * des + add`, with integer division before the product.
An unreadable jet is 0. The `Dice` has `count`, `faces` and `add`. The maximum of a jet is `count * faces + add` (48).

**Marked assumption (not confirmed).** The code uses the sixth field of the effect in `feiticos.txt` (for example `0d0+0`) as the game's jet.
With `0d0+0` the half is 0, so the influence of the effect is 0 and the tie leaves the first type 1 spell. This assumption was not checked
against the loaded effects.

**What the monster of AI 102 uses.** The choice among the type 1 buffs goes to the one with the greatest influence. The filters are
settled in 65 (none in the game). The heal influence is in R9-OURS (heal influence) and 15.

**Checks of the formulas.** `96` with the jet `0d0+1` (middle 1) is worth 100 for an ally and -100 for the monster's own team; `265` is worth
-1000 with any jet; the middle of `2d6+1` is 7; an unreadable jet is worth 0.

## 41. Range 0 of AI 2 and AI 3: cast from the monster's own cell

For each enemy target and each spell with neither effect 6 nor effect 4 (60 and 61 cover those):
1. If the spell's maximum range is zero, compute the distance between the monster's cell and the target's cell.
2. If that distance is exactly 1 **and** the full casting check (47) passes with the monster's own cell as the cast cell, an attack
   from the monster's cell enters the high-priority list; go to the next spell.
3. Otherwise, the common test on the target's cell. With range 0 it passes only for the monster itself, so a target on another cell
   does not enter by this path.

**Rule.** A range 0 spell against an enemy is cast only when the enemy stands next to the monster, and the cast is made from the
monster's cell. There is no range 0 cast at distance 2 or more.

**Port.** `attack_cell` decides the cast cell. The attack list (`ia2_reach_items`) and the execution (`Ia1Item::Cast`) use the same
function, so what enters the list is what is cast. AI 1 does not generate range 0 items against an enemy; its buffs on itself are unchanged.

**Not confirmed.** The definition of the full casting check and of "can be cast" (47).

## 42. Heal influence jet: pending check

- The heal influence is 100 times the middle of the jet of effect 108 (R9-OURS, heal influence). The jet is the sixth field of the
  effect (`value` is the first field, `turns` the fourth, `chance` the fifth, `jet` the sixth; the default is `"0d0+0"`).
- `Dice::range` and `middle_jet` (`(1 + faces) / 2 * count + add`) match the dice average rule (38). An effect without data uses its
  first value (`value`), as the game does.
- The generated data is not in this repository (the generator is external). The test fixtures use `0d0+0` for the heal jet; read from the data,
  that would make the influence of every heal 0.

**Pending, in order.**
1. Resolved: the enemy-around rule (75) and the cell-around rule (43) are confirmed.
2. Confirm the full casting check and the "can be cast" rule (47; states and krakens are not in the port).
3. Limit of casts per target: where it sits in the spell data (84).
4. Check the jet of effect 108 in the generated data, before the branch without jet is removed (the sixth field, see above).
5. Confirm the trap trigger on movement and the rest of the glyph rules (52).

## 43. Cell-around rule (GA version)

Starts with distance 1000 and the cell equal to the start; a null forbidden list is empty. Goes through the eight directions `a` to `h`,
in that order, with the neighbour in each direction (fight mode). A cell `c` counts only if: it exists; the distance from the end cell to
`c` is less than the current distance (`dis < dist`); it is walkable in the fight; it has no fighter; and it is not forbidden. A counted
cell sets `dist` and `cellID`. The result is -1 if `cellID` equals the start cell, otherwise `cellID`. There is no draw: a tie keeps the
first direction in a-h order (the comparison is strict).

**Port.** `Fight::nearest_cell_around_ga`, with the grid as a parameter. It uses `Grid::neighbor(c, d, true)` with `d` = a 0 to h 7, which
returns -1 for the even directions in the fight (a, c, e, g), and `Grid::walkable(c, true)`. A cell counts as occupied only with a fighter of
life above zero (the game removes the dead; the port keeps them with life zero), the same as `nearest_foe`.

**Used by.** The walk around (76), and the enemy-around check of the monster of AI 100 (75).

## 46. Best damage spell for a target

The damage spell that the monster of AI 100 picks for a target (AI 110 to 121 version; 77, phases 1 to 3).

- Only type 0 spells. Without a fight the result is null.
- A spell enters if the full casting check (47) accepts the target's cell and its damage influence (48) is not zero.
- The first chosen is the one with the greatest influence. For each other spell the code tries adding a second and a third spell within the
  monster's AP, and updates the maximum without changing the returned spell.
- **Copy point (as the game does).** The return is always the first spell (`ss = SS`), even when a sum with a second or third spell wins. A
  combination that wins is not returned: the game stores the first spell of the outer loop. The port copies this, with a note.
- **AP detail (as the game does).** `usedPA[1]` receives the second spell's cost only when the sum with it wins. The third spell is checked
  with `PA - usedPA[0] - usedPA[1]`, so if the second did not win, it is checked with `usedPA[1] = 0`.

## 47. The full casting check

Decides whether a spell can be cast from a cell. Its arguments are the caster, the spell, the cell and the target cell (-1 means the caster's own
cell). The checks, in order:

1. No current fight: false.
2. The casting cell is the target cell, or the caster's own cell if the target cell is -1 or less.
3. Null spell: false. A caster that is not the fighter whose turn it is: false.
4. With a cell: if the spell has effect 400 and a trap is on the cell, false. (Not ported: no traps in the fight.)
5. States: false if the spell has a state the caster must not have, or lacks one it needs. (Not ported.)
6. AP: false if the caster's current AP is less than the cost.
7. Null cell: false.
8. Line: false if the two cells are not on the same line (parameters `'z'` and 70; see 60 and 62).
9. Sight: for spell 67, the line of sight from the neighbouring cell in the direction of the target; otherwise, false if the spell needs line of
   sight and there is none between the cells.
10. Range: the distance between the cells against the spell's maximum and minimum range. In the monster branch, the caster's effect 117 is
    added to the maximum when the range can be modified; if the maximum becomes less than the minimum, it becomes the minimum plus 1 (strict
    comparison), and a maximum still below the minimum is set to the minimum. A distance outside the interval: false.
11. Cooldown: false if the spell is not ready.
12. Limit per turn: false if `limit - casts_made <= 0` and `limit > 0`.
13. Kraken state check: false if it fails (not ported).
14. Limit per target: the spell's limit against the casts made on the cell's first fighter. True if `limit - made > 0` or `limit <= 0`
    (a limit of zero or less means no limit).

The player's class branches are not part of this check. The port: `spell_range` does step 10; `monster_may_launch` does steps 6 and 11 to 14;
`direction_rules` does steps 8 and 9. Steps 4, 5 and 13 are not ported (no traps, states or krakens in the monster path).

## 48. Damage influence

- `getMaxJet(jet)` = `count` times `faces`, plus `add`. The special case `0d0` belongs to the draw of a jet only.
- The middle of the die = `(1 + faces) / 2 * count + add` (the same as `middle_jet`, 38).

`get_influence(effects)` sums, per effect: ids 91 to 100, 500 times the middle; id 101, 1000 times the maximum; id 168, 1500 times the
maximum; id 950, 2500 fixed; any other id, the middle. An effect without jet data (`dice` null) is worth 0. The function is pure, with no draw.
It is not the buff influence of 38, which has a different table and signs by team.

## 50. Self buff

The self buff (monster branch, the only one ported). Goes through the monster's spells in list order. Only a type 1 spell that can be cast on the
target's cell enters. Its influence is the buff influence of 38, signed by the team of the caster and the target. The comparison is strict and
starts at -1500000, so a negative influence can still be chosen and among equals the first stays. The collector branch is not ported: there is no
collector in the fight data.

**Points copied on purpose.**
1. The game's monster AP is the model's AP; the port uses the fighter's `max_ap` (the model's AP at creation). Not checked that they are always equal.
2. The game's casting cell is -1 for the caster's own cell. The port gives the target by its cell; the range and line check uses the target's cell,
   and the cast comes from the monster's cell, as in the game.
3. The AP detail of 46 applies.

## 52. Traps and glyphs: not ported

The trap spell of type 5 is cast as a normal spell (32, item 6). The rest is not ported, because these points are missing:
1. **Placement effect 400.** The spell engine does not handle it (no constant or branch). Not confirmed in the game's effect fields.
2. **Trap colour.** It comes from a server table that is not in the data.
3. **Zone geometry.** The trigger adds the neighbours in the directions `b`, `d`, `f`, `h`; the correspondence with the cell directions is not checked.
4. **Trigger point.** The trigger comes after each movement step. Not confirmed.
5. **Glyph.** Confirmed only in part; the trigger rule for spells 1072 and 1073 is not confirmed.
6. **Clone caster.** The trap's effect is applied with a clone of the caster on the trap's cell; this depends on effects not ported.

The packages `999` (`GDZ+`, `GDZ-`, `GDC`) and `307` wait for points 1 to 4.

## 55. The `friend` signal of AI 1

- `friend` is a field of AI 1, starts false, and is the only signal that phase 2 keeps between steps.
- In phase 2 the attack list is rebuilt at each step. While `friend` is on, the random attack rule skips the fighters of the monster's team, in the
  high list and in the low one.
- After an attack, `friend` turns on if the target is null or of the monster's team. The attack list holds only fighters, so in practice it turns on
  when the monster hits an ally.
- The repetition of the stored target does not look at `friend`: while the cast is accepted, it repeats on the ally.

**Duration.** At each AI selection the game creates a new AI 1 (phase 0, count 4) and schedules its step with 250 ms. So `friend`, the stored target,
the phase and the count live in one object per selection call. The port takes this to be the monster's turn (55). The selection call in the fight
is not confirmed.

**Detail with no effect today.** The game tests the null target with the first fighter of the cell, alive or dead; the port tests only the living. The
attack list never holds a dead target.

## 56. Order of the enemies by PDV

**What the rule does.**
1. The enemies form a hash map by id: the living, non-hidden fighters of another team, in fighter-list order.
2. Selection: while the map has enemies, each step goes through the map in its order and changes the chosen one only on a **strictly** lower PDV.
   On a tie, the first one the map reaches wins. The chosen one goes to the output and leaves the set.
3. The output is a hash map that received the chosen ones in selection order (increasing PDV).

**What the consumer sees.** Whoever walks the output (76 and 20) gets the map's own order: by bucket, and within a bucket by insertion. The bucket is
`hash & (capacity - 1)`, with `hash = h ^ (h >>> 16)` and `h` the id as an integer (`Integer.hashCode`). The capacity starts at 16 and doubles when the
entries pass 75% of it (12 entries fit in 16; the 13th makes 32). Negative ids (monsters, `FIRST_MONSTER_ID = -2000`) use the same calculation.

Example: ids -2000 (bucket 15 of 16) and -2001 (bucket 0). The consumer sees -2001 first, even when -2000 has the lower PDV. This is the game's observable order.

**Not ported.** Bucket trees (a bucket with 8 or more entries at capacity 64 or more); the fight counts do not reach them. The hidden filter is not used
(the fight has no hidden fighters).

## 60. Line spell (effect 6) in phase 3 of AI 2 and AI 3

A spell with exactly one effect 6 enters the monster's attack list under two filters:
1. The monster's path to the enemy has more steps than the current MP (the enemy is outside walking range). No path: no entry (the game would give size -1).
2. The spell passes the casting rule on the enemy's cell (AP, wait, limits per turn and per target).

The enemy's cell must be on one of the four diagonals of the monster's cell (`sight::straight_direction`) and within the level's maximum range. When both
filters pass, the attack on the enemy's cell enters the high-priority list **at the start**. This branch does not call the full casting check (47).
`may_cast_at` and the execution (`ia1_do`) test the same cell.

**Not confirmed.** The game's straight-line rule (the port uses the four diagonals and the maximum range). The order among enemies follows `ia1_ranked`,
which may differ from the game's when paths tie.

## 61. Teleport (effect 4) in phase 3 of AI 2 and AI 3

A spell with exactly one effect 4 acts only when the monster's path to the enemy has more steps than the current MP. Its destination is the
maximum-cell rule for teleport: without an enemy cell next to the monster's, take the A* path to the enemy; the path does not include the monster's
own cell, so look at the first `distance` cells of it (not counting the start), and keep the last one that has no fighter and is not the enemy's cell.
The result is that cell, or -1 when there is no path or no free cell, when the distance is below 1, or when the enemy is adjacent.

**Port.** `tp_cell` gives that cell (the first `maxPO` cells of the path, the last one free and different from the enemy's; without one the item does not
enter). The item is `Ia1Item::TeleportCast` with the cell, added at the **end** of the high-priority list. `ia1_do` tests the casting check again and casts
on the stored cell. Repetition of phase 3 stores the spell and the cell, like a common attack. The checks on the landing cell are in R9-OURS (teleport).

**Not confirmed.** Whether the game's A* path treats fighters as obstacles (the port uses `occupied`, as the rest of the module); whether the teleport
fits below the minimum range (the game does not test it here).

## R9-OURS — Teleport of AI 2 and AI 3: the checks of the teleport branch

1. **Game rule.** With a spell of exactly one effect 4 and a path to the enemy longer than the current MP, the game takes the cell of 61 and lists it if the
   casting check passes with that cell: AP, needed and forbidden states, wait, and limits per turn and per target. There is no sight, line, direction or
   range test (the cell comes from a search limited to the maximum range).
2. **Port.** `teleport_may_cast_at` has two checks: (a) the distance to the landing cell is within the maximum range (a guard that never refuses a cell that
   `tp_cell` returns); (b) `monster_may_launch` on the cell. There is no sight or direction check. `ia2_reach_items` and `ia1_do` use the same function,
   so the listed item and the executed one are the same.
3. **Pending.** The minimum range stays out, as in the game (70). The needed and forbidden state rule (`hasInvalidState`, `hasNeededState`) is not in the
   teleport branch and is pending, as in 47.

## 62. Straight line and spell 67, for the monster's choice

The character's refusal order in the game: straight line (message 1173); spell 67 without sight from the caster's neighbouring cell (message 1174);
sight (message 1174); range (message 1171). The monster's choice (`may_cast_at`) uses the same checks through `direction_rules`, in the same order: a
monster does not choose a line spell off the straight line, nor a spell 67 whose sight would be refused.

**Port.** `direction_rules` is used by `Fight::cast` for the character and by `may_cast_at` for the monster. The check for 67 acts only when the target is on one
of the four diagonals; off the lines, the port does not invent a cell.

**Not confirmed.** The direction of 67 off the straight line (the game uses the direction between two cells, not confirmed). Without it, 67 off the line is
checked neither for the character nor for the monster. Message 1174 is checked only when the neighbouring cell exists on the map.

## 64. Casting checks compared with `may_cast_at`

| 47 step | Port | Situation |
|---|---|---|
| 1 to 3 (no fight, cell, null spell, turn) | always a cell and a spell | same for the monster |
| 4 (effect 400 and trap) | no trap in the fight | pending: without trap data the check is empty |
| 5 (states) | no state model | pending (47) |
| 6 (AP) | `monster_may_launch` | same |
| 8 (line) | `direction_rules`, message 1173 | same (60) |
| 9 (sight) | the game treats 67 and common sight as if/else branches; 67 only does the neighbour check | corrected: the sight signal of 67 is off when `feiticos-alvos` is read, and `direction_rules` is its only check |
| 10 (range) | `spell_range` | same (`max` at least `min`) |
| 11 and 12 (cooldown, per turn) | `on_cooldown`, `launches` | same |
| 13 (kraken) | not in the port | pending |
| 14 (per target) | `monster_may_launch` with the fighter of the cell | same |

With this correction, a spell 67 with sight on passes when the neighbouring cell sees the target, even if the middle cell blocks the sight.

## 65. Monster of AI 102: buff choice without filters

**Game rule, phase 0 (buff).**
- The best buff for the ally goes through **all** the monster's spells, with no AP, range or already-carried filter. It keeps the one with the greatest
  influence among type 1 (strict; start -1500000). With no type 1 spell the result is null.
- The casting rule is then checked with the ally's cell. If it is false (or the spell is null), the phase does nothing in this step. **The game does not fall
  back to the second best buff.**
- If it passes: walks until it can cast (17). If it walked, `count = 4`, `flag = -1`. If not, it casts on the ally and, with result 0, waits. The phase adds 1
  after the step.

**Port.** `ia102_buff` chooses by the best buff rule (38). The step still runs the existing checks (`move_to_cast`, `reaches_from`: AP and range). When the best
buff does not fit, the step ends without casting and without switching buff.

**Not confirmed.**
1. The full casting rule of the buff (the game also checks cooldown and the per-turn and per-target limits). The port tests AP and range.
2. Whether the casting check refuses a buff the ally already carries. If it does not, the monster repeats the buff every turn; the port does so.
3. Range without line of sight: the game checks sight in its cast; the port uses the level's sight signal (R10, item 2).

## 66. Direction between two cells, neighbours and the edge

**Letters.** The neighbouring cell in the fight gives the letters `a` to `h` for the offsets `+1`, `+w`, `+2w-1`, `+w-1`, `-1`, `-w`, `-(2w-1)`, `-w+1`.
In the fight `a`, `c`, `e`, `g` (the straight ones) give -1. The diagonals `b`, `d`, `f`, `h` are indices 1, 3, 5, 7 of `Grid::neighbor`.

**Direction between two cells.** In the fight it tries `b`, `d`, `f`, `h`, in that order; in each it walks up to 65 cells from `c1` (`i <= 64`) and returns the first
direction whose line reaches `c2`. If none does, it returns 0. It is the diagonal line that contains the target, not the nearest diagonal
(`sight::straight_direction` in the rules crate).

**Push (five-argument variant).** The direction is that between origin and target; a pull uses the opposite. With direction 0 the neighbour is -1, which is not
walkable: the target does not move and the function returns a negative value. A target off the diagonal lines is not pushed.

**Edge.** With `t = 2w-1`: `y = (c % t) % w - c / t`, `x = (c + y(w-1)) / w`; the cell is on the edge when `x-y == 0`, `x+y == 2(w-1)`, `x-y == 2(h-1)` or
`x+y == 0` (`Grid::on_edge` does the same).

**Port.** `Fight::displace_target` (push and pull, effects 5 and 6) uses `sight::straight_direction`: without a line nothing moves and nothing is sent.

**Not confirmed.** Another game function gives one of the four letters by the larger axis between the coordinates; not ported.

## 67. MP gain: the caster only

- `setCurPm` adds to the fight's MP. `canPlay` is a fighter field, on at the start of its turn and off at the end.
- An MP gain from a buff (effects 115 and 128, and the caster's total) raises the turn's MP only if `target == caster` and `canPlay`. A fighter that is not the
  caster only receives the buff; its MP rises in the next turn.
- Effect 233 adds the buff of 128 to the target and calls `setCurPm(1)` on it **without** the `canPlay` check and without `target == caster`. This is an exception
  in the game; it is not ported.

**Port.** `Fight::gain_mp` raises the caster's MP in the act if `target == caster` and `is_active(caster)`. For a caster who casts on its own turn the two give the
same result.

**Not confirmed.** The end of turn of a fighter who dies in the middle of its turn. An MP gain given to an ally only gives the buff; the ally's MP does not rise in the act.

## 70. Teleport: the minimum range and the checked cell

**Checked against the game:** the maximum-cell rule for teleport, the constructor, the attack assembly and the A* path rule.

**Ported differences.**
1. The game's A* path **does not include the monster's cell** (the search stops before the start). So the loop looks at the first `dist` cells after the
   monster's, not `dist - 1`.
2. The path condition: in the constructor (effect 6) and in the assembly (teleport), the game compares the path size minus 1 with the MP. The port's
   `path_steps` excludes the starting cell, so the check is `steps - 1 > MP`.
3. In the choice of cell, the game skips a cell with a fighter and the cell whose number equals the target fighter's id (it compares the id with the cell
   number). The port keeps both checks.

**Minimum range.** The game does not check the minimum range of the teleport; the port does not either, so the landing cell may be below it. The landing-cell
checks are in R9-OURS (teleport), after 61.

## 75. Enemy-around rule

**Game rule.** It looks only at the directions `b`, `d`, `f`, `h`, in that order. In each one it takes the neighbour; if the neighbour has a fighter (the first of
the cell), it keeps that fighter when it is in the fight, not hidden, and of a team different from the fighter whose turn it is. With the null flag on, it returns
null when the list is empty or holds four enemies; without the flag it returns the list (possibly empty). A null map returns an empty list.

**Port.** `enemy_fighter_around(grid, cell, team, return_null) -> Option<Vec<i64>>` in `fight/`. Read-only, no draw. The directions are indices 1, 3, 5, 7 of
`Grid::neighbor`. A cell holds at most one living fighter. The list order (b, d, f, h) matters for the random choice of 77. The fight has no hidden fighters,
so that filter does not apply.

## 76. Walking around

1. No fight, no `F`, no `T`, no map or no cell: nothing. MP of `F` zero or less: nothing.
2. If `F` is already next to `T` (next-to rule): nothing.
3. Asks for the free cell next to `T` nearest to `F` (cell-around rule, 43).
4. If that gives -1, goes through the enemies of `F` in lowest-life order (56) and uses the first cell found next to an enemy.
5. Shortest path from `F` to that cell (A* path). No path, or an empty one: nothing.
6. Walks the first `MP of F` steps. It never stops early, even when it reaches the side of `T`.
7. Sends the movement. If the fight refuses, the result is 0; otherwise `steps * 500`, the game's waiting time.

**Port.** `is_next_to` looks at the neighbours `1, 3, 5, 7`, the same set as the game's rule. The waiting time is not used: the AI has no delay between steps.

**Not confirmed.** The game's A* path swaps the destination when it has no free cell around it; the port does not, and the frequency of that case was not measured.

## 77. Monster of AI 100 (AI 100)

**State per turn.** The selection creates the AI with count 4 at each turn, so `flag`, the target and the count start from zero every turn: `flag` 0 (or -1 for
model 1108; not ported, `Fighter` keeps no model), null target, count 4. The state is local to the turn (unlike 18).

**Each game step**, when the AI is not stopped, can play and has count above 0:
1. `friend` = nearest ally (13, summon variant); `enemy` = nearest enemy with summons (`nearest_foe`).
2. No target: if `friend` exists, a draw from 1 to 3 that gives 1 (one chance in three) makes the target `friend`; otherwise `enemy`. The draw happens only when
   `friend` exists (short circuit), and only when there is no target at the start of the step. **Probability: 1 in 3 for the ally, 2 in 3 for the enemy.**
3. No target after that: walks away (14) and nothing else. `flag` is not advanced (it is advanced only in the branch with a target). The AP and MP test still runs.
4. With a target, by `flag`:
   - `-1`: self buff (50). If a spell exists, casts it on its own cell (47).
   - `0`: stores the cell. If the enemy-around rule (75) finds one to three enemies, walks around the target (76). Otherwise walks beside it (20). If it did not walk, and
     `friend` exists and is more than 1 away by the diagonal rule of 66 (the distance between cells, not fighters), the target becomes `enemy`, `count = 4`, `flag = -1`.
   - `1`, `2`, `3`: the best damage spell for the target (46), on the target's cell. If it finds one and the cast worked: if the limit per target is 1, lists the enemies
     around (without summons), removes the current target and draws one of the rest (uniform); if the list is empty, the target becomes `friend` when it was `enemy`
     and `enemy` otherwise (the game's expression is `target == friend ? enemy : friend`). Then `count = 4`, `flag = -1`. If the limit is not 1: `count = 4`,
     `flag = -1`, null target. If it found no spell or did not cast: walks beside the target; if it walked, goes on; otherwise stops.
5. `flag++`, only in the branch with a target (including the walk).
6. AP and MP at zero: stops.
7. The count falls by 1 at each step; the AI stops at zero or when stopped.

**Choice.** The uniform draw uses `roll(seed, k) % n`; the game's draw is different but has the same distribution. The enemy-around list with four enemies gives null,
so phase 0 walks beside the target instead of around it.

**Notes on the rule.**
- A pass through phases 1 to 3 without a cast leaves `flag` at 4 in the game. No phase acts with 4, so only `flag++` and the count fall; the port never goes past 4 in
  one turn, since the count ends first.
- The distance in phase 0 is by the diagonal rule of 66 and returns 0 off the four diagonals, so the swap to `enemy` happens only when `friend` is on a diagonal of the
  monster's cell, more than one step away (`diagonal_steps`).
- The walk around returns a value the flow does not use. `try_cast_at` calls `launch_at`, which handles the failure (`GA302`) and the critical.

**Confirmed and reused.** The 1-in-3 draw and its moment; the rule "target becomes enemy" (its condition is on the ally); `flag++` at every step with a target; the stop
when AP and MP are both zero.

**Not confirmed.** The nearest ally and enemy rules (13) follow the fighter list order in a tie. The best damage spell (46) is the AI 110 to 121 version.

## 81. The clone: the `Blocker` AI

**Rule.** The selection gives `Blocker` (count 4) to every clone before it looks at the AI number. A clone has no creature model. The AI is born at each turn start, so
phase and count reset each turn. At each step:
- Finds the nearest living enemy, summons included. Without one, the step only spends the count.
- With an enemy, in phase 0: if it can walk until it is next to the enemy, the phase moves to 1. Otherwise, if it can walk around the enemy (result above 0), the count
  goes back to 4 and the phase to -1. If neither walks, the phase advances to 1.
- Phases 1, 2 and 3 try a spell of the monster's model; a clone has none, so it never casts.
- Each step takes 1 from the count; at 0 the turn ends.

In practice the clone walks to the nearest enemy, or walks around it while it has MP; with nothing to walk it spends its 4 steps. It casts nothing.

**Port.** `blocker_turn` is called before the AI number in `monster_turn`, because the game chooses by the fighter's class. There is no time delay.

**Not ported.** The branch in which the fighter cannot play (`canPlay` false) only sets `stop` and does not end the turn in the AI; the port ends the clone's turn at the
end of the steps. Phase 4 or more does nothing, as in the game.

## 84. Casting limits: wait, per turn, per target

**The three checks.** The clone's complete casting check runs, in order: invalid and needed states; AP (current AP below the cost); wait; limit per turn; and, when there is a cell,
limit per target with the fighter of that cell. `monster_may_launch` has the same three limits and adds line, sight, range, the kraken check and the requirement that the caster
be the fighter whose turn it is.

**The records (what the game keeps).**
- Wait: blocks if there is a record of the spell with a wait above 0.
- Limit per turn: counts the caster's records of the spell, whatever the target. Limit per target: counts the records whose target is the fighter of the cell; an empty cell
  gives 0, so the per-target limit does not block on it.
- A record keeps the target (the fighter of the cell at the cast) and the spell's wait. A critical failure writes no record.

**Countdown.** The game counts the waits down at the **start** of the caster's own turn, and removes records that reach 0 or less. The port does it at the end of the
fighter's turn. The results are the same: a wait-1 record blocks the rest of its turn and is gone before the next; a wait-2 record blocks the next turn and is gone after it;
a wait-0 record counts for the per-turn limit until the end of the caster's turn.

**The limits in the data.** The per-turn limit is in the spell's statistics. The per-target limit is read from the range and target line (8th field, `per_target` in
`spells.rs`); zero means no limit. The column's position in the raw file is not checked (the generated file is not in the repository). The monster of AI 100 compares it with 1 (77).

**Not ported.** The state checks, the kraken check, and the class wait reduction (object 286, players only). The summon has no limit per target.

**Not confirmed.** A cell occupied by a dead fighter: the game uses the cell's fighter and does not show whether a dead one leaves it; the port requires a living fighter.

## 85. Tackle of a monster that walks

**Rule.** Every movement of a monster goes through the tackle check that the character also suffers. A monster leaving a cell next to living enemies is drawn against them, in
the order `b`, `d`, `f`, `h`, with the chance from the two agilities. When a tackle happens the monster does not walk, its MP goes to zero, and the AP loss is sent in the
tackle packets (without an action number, as for the character). Without a tackle the path walks as before.

**Effect on the AI.** The routine that asked for the path gets "did not walk", as it does when the path is refused. Zero MP refuses any new walk attempt in the turn before the
draw, so a tackle does not repeat in the same turn. The turn follows the monster's next option with the count it already had. The walk around, when the approach fails, tries
with zero MP and refuses: no second draw.

The draw is seeded (fight seed, the monster's action number and a counter of the fight's checks), so two checks in one turn differ.

**Not ported.** The stop in the middle of a path next to an enemy and the traps; the challenges after a tackle.

**Not confirmed.** (1) The port follows the code's draw, not the deterministic tackle that outside notes describe; confirm with a real client. (2) The tackle packets come out
without an action number, since the code writes zero and the protocol has no such form; confirm. (3) Outside notes say an invisible monster is not tackled; the port has no such case.

## 86. Monster of AI 107 and the helper of AI 23

**Models.** This section covers AI 107 and the helper of AI 23. The holder field (`carried_by`) and the fighter's states exist, and spells 1674 and 1675 are read from the spell table.

**Monster of AI 107 (count 4 per turn; a new AI each turn, so the barrel's list starts empty).** Each step:
1. If the barrel is loaded by someone: casts 1675 on its own cell (a spell of the monster's list; without it, nothing). If it cast, the game's time is 2500 ms (no wait in the port).
2. Otherwise: goes through the fighters in the game's order and keeps the living ones of another team or with state 1 (soul), that are not next to the barrel (none of its four
   diagonal neighbours), that are on one of the four diagonal lines of the barrel (the direction is measured from the target to the barrel; the distance 666 never limits), and
   that the full casting check of 1674 accepts. It removes those already in the barrel's list. If any remain, it casts 1674 at the first and puts it in the list, whether the cast
   happened or not.
3. The count falls by one per step.

**Monster of AI 23 (count 3).** Each step: the nearest friend that is not a summon (13, without summons). If it cannot walk to it (no friend, no MP, or already next to it), it tries to heal
with the ally heal of 15, limit 100, choosing the ally with least life. The caster heals only allies. The count falls by one per step.

**Pending.** (1) The soul state needs an effect that puts it. (2) The loaded barrel's cast 1675 comes from the barrel's own cell; what it does comes from the effects.

## 87. Kraken tentacle (AI 11)

Count 2 per turn, a new AI each turn, no waiting time.

**Game rule, step.**
1. The Kraken's lance (below).
2. Finds the nearest enemy at distance 0 to 10, or 0 to 50 when none. The search walks the fighters in the game's order, ignores the dead and the hidden, and first tries without
   summons (if the monster is not a summon); only when it finds nothing does it try with them. A fighter of another team takes over when its distance is less than or equal to the
   best so far: on a tie the last one of the walk wins (unlike 2's search, which keeps the first).
3. If there is no enemy in one of the four neighbouring cells, walks up to the enemy found (when there is one). With an enemy beside it, it does not walk.
4. The Kraken's lance again, then the other spell.

**Kraken's lance.** The first spell that exists in the list, in order: 1096 (no state), 1097 (state 31), 1098 (state 32), 1099 (state 33). For one with a state: without the state it
passes to the next; if the next state (32, 33 or 34) is already on, the lance ends with no cast. With 1096 and exactly 4 AP it first casts 261 on its own cell. Then it draws one of the enemies
in the four neighbouring cells (75, with the flag) and casts the spell on it, if there was a draw; it always casts the same spell on its own cell. The lance ends with or without a cast.

**Other spell.** The first of 261, 1100, 1101, 1102. It looks for the best zone from its own cell; without a zone it draws a neighbouring enemy; with a zone it uses that cell. It casts on
that cell if the cell is not 0.

**Best zone.** Without a spell zone, or with a zone starting with "Pa", nothing. The casting cells are its own cell, or, with a maximum range other than 0, the circle of that radius
(at most 20). For each cell the full casting check accepts, it counts the fighters of another team in the spell's zone centred on it; it keeps the first cell that beats the previous count
(strictly greater) and ignores a cell with an ally on top. The zone of this search is the game's: a circle (from inside out, directions `b`, `d`, `f`, `h`), a cross, a line (from the caster
toward the cell) and, for other letters, the cell alone. The result is the cell plus a thousand times the count, or 0. The port has its own function for this search, not the general zone
function. The draw is seeded.

**Not ported.** (1) Without any of 261, 1100, 1101, 1102 the game fails; the port does nothing. (2) The "static" marker of a fighter exists only in a special game fight. (3) The first
fighter of a cell does not apply the hidden rule (89).

## 88. Model 10 and the models with no AI

**No game AI.** Model 0 (no model in the game; 84 monsters in the data), and 15, 16, 30, 52 (one or two monsters each), get the empty model: the monster does nothing and the turn ends (1).

**Game rule, model 10 (giant, AI 10; count 4, a new AI each turn, initial phase 0).** Each step runs the state's phase, then adds 1 to the phase and takes 1 from the count; phase 0
and phases above 4 do nothing. It never walks and does not repeat its last cast.
- Phase 1 (needs AP): the buff list of model 1 (high, otherwise low); if it acted, back to phase 0 with count 5.
- Phase 2 (needs AP): the summon of model 2, without the spells 1107, 1108, 1109 and 1110 whose monsters (424, 1092, 1091, 1090, in this order) are already alive. If it summoned, it
  removes the state of the first of those monsters alive (38 for 1092, 37 for 1091, 36 for 1090, 35 for 424, in this search order), and goes back to phase 1 with count 4.
- Phase 3 (needs AP): the attack without walking of model 2 (first item); if it acted, back to phase 2 with count 3.
- Phase 4 (needs AP): the buff of phase 1; if it acted, back to phase 3 with count 2.
- The state is valid only for the turn (not confirmed). The living monster is found by the monster number recorded on the summoned fighter. Monster 422 has no spells 1107 to 1110 on its
  sheet, so in practice it only attacks and buffs.

The hidden target in the choice is in 89.

## 89. Hidden target in the choice of target

**Rule.** The hidden filters of the fighter searches (nearest enemy and ally, lowest-PDV enemy, candidates of AI 1, cell around of 43, the kraken's lance) read the invisibility buff
(R10, item 3). The monster of AI 107 does not look at the hidden fighter in the game. The one place where the game **includes** hidden fighters on purpose is the attack list of AI 2 and AI 3:

1. The target list is all living enemies, hidden ones included (unlike AI 1).
2. The order is by the shortest path to the target's cell, plus the target's MP when it is hidden; no path: 999. A tie follows the build order of the list.
3. The hidden fighter's cell is not its own: the game draws a cell around it. With the target's MP equal to 1, the four neighbours (no checks); with another MP, the free neighbours
   (no fighter, walkable, no trap) and the free neighbours of those. The draw is an index between 0 and (list size minus 2), so the last cell never comes out. An empty list, or a cell
   off the map, keeps the real cell.
4. The draw is made again each time the game reads the hidden fighter's cell: one for the path sorting, another for the high-priority casts.
5. The spell enters for the hidden fighter if the casting check accepts the **real** cell and also the drawn cell. The cast comes out on the drawn cell (it may hit no one).

**Port.** The draw is seeded (monster id, cells, monster state). Instead of a decision tree, the list has an item `CastAt` that carries the drawn cell.

**Not ported or not confirmed.**
1. A list with exactly one cell: the game's index would be -1 (undefined); the port drops that hidden target, without a cell.
2. Line spells (effect 6), teleports (4) and range 0 spells on a hidden fighter have their own game rules, not ported.
3. The low priority (walk up to a hidden fighter and cast) also draws a cell; not ported, so only visible enemies walk.
4. The MP used in the sum is the target's current MP; not checked against the base.

## 90. Disciple (AI 18) and monster of AI 20

Both use the fighter's glyphs (`glyphs`) and a cast with a result. A cast that the check refuses, or of a spell the monster lacks, counts as "did not work".

**Game rule, AI 18 (count 4; the marks `par`, `ímpar` and `ok` and the stop start again each turn).** Each step:
1. Looks for monster 1045: the first fighter of the monster's team whose monster is 1045 (team map order). If it has state 30, removes it, turns on `par` and puts state 30 (1 turn) on
   the disciple. If it has 29, the same with `ímpar` and 29. The two are read in this order, and the search runs again each step.
2. If `ok` is on and the disciple has MP: walks up to monster 1045 (no monster 1045, or already next to it: no walk). If it walked, the turn ends.
3. Otherwise, with `par` it casts 1072 on its own cell; with `ímpar` (and not `par`), 1073. **The game turns `ok` on when the cast did not work** (a cast that works returns 0). When `ok`
   turns on, for each glyph on the disciple's cell it puts buff 128 (value 1, 1 turn, spell 1072) and sends action packet 78.
4. The count falls by one.

**Game rule, AI 20 (count 2; the mark `coop` starts false each turn).** Each step:
1. Finds the nearest enemy at 0 to 10 cells, or 0 to 60 (the search of 87).
2. Walks up to it if it can (`move_near`).
3. Without `coop`: if the monster's cell is one of its glyphs, it searches again at 0 to 10 and tries 445 on the enemy's cell (no enemy counts as a good result). If that did not work, it
   walks up to the enemy, tries 445 again, and `coop` takes that second result. If it worked, `coop` turns on.
4. Attack with 949 on an enemy up to 1 cell away: draws an order of the enemy's four neighbours (`f`, `d`, `b`, `h`) and keeps the first that is free and walkable (none: cell 0); without a
   fighter on the cell, it casts 949 there. No enemy: nothing.
5. The count falls by one.

**Far enemy (AI 20).** When the enemy is not next to the monster after the walk, the attack (949) goes to a cell of the path: of the first two cells of the greedy path (least distance
to the enemy at each step), the last one that is neither the enemy's nor a glyph of the monster; without any, the neighbouring cell toward the enemy (nothing if occupied).
**Choice:** the path is the greedy four-direction one, not the game's shortest path between cells.

**Not confirmed or not ported.** (1) The action packet 78 has the format `id,,1`, which is not that of the other MP packets; the port sends the buff only. (2) Buff 128 gives no MP at once
(it only marks), as in the game. (3) `par` and `ímpar` are the AI's state; only states 29 and 30 of monster 1045 turn them on, and who puts those states is outside this area. (4) The draw is seeded.

## 91. AI 110 to 121

**The common machine.** The twelve models share one phase machine, with their own initial count (110 and 115: 5; others: 4; a new AI each turn; phase 0; time 0). Each step, while the AI is
not stopped and the count is above zero:
1. If the saved time is 0 and the monster has no AP and no MP, the AI stops (the step still runs once more).
2. Runs the current phase. It may set the next phase, count and time (`próxima(fase, contagem, tempo)`); the phase set is the one before the desired one, since the phase goes up right after.
3. The phase goes up by one and the count falls by one. A phase outside the list does nothing. The saved time is not reset each step.

The game does not wait here: only whether the time is zero matters. A guard of 64 steps per turn stops a turn that does nothing (the game stops only for AP and MP).

**Pieces used.** "Target" is the nearest enemy, summons included. "Cast at X" is a cast with a result (no spell, no target, or a refusal counts as "did not work"). "Walk until cast" is 17; "walk away"
is 14; "walk near" is the walk of 20 and 76; "summoner" is the fighter who summoned the AI 110 to 121. "ok" means the cast worked.

**Rules per model** (phase: effect).
- class 12 (110): 0 walks until it can cast 1677 on the summoner (if it walked: next(-1, 6)); otherwise casts on the summoner (no summoner: nothing). 1: walks until it can cast 1678 on the
  target. 2: casts 1676 on itself. 3: casts 1678 on the target. 4: casts 687 on the target; ok: next(3, 2); otherwise walks away.
- class 1 (111): 0: 4 on the summoner (walks: next(-1, 5)). 1: 16 on the summoner. 2: 2 on the target (walks: next(1, 3)). 3: 3 on the target; ok: next(2, 2); otherwise walks away.
- class 11 (112): 0: 437 on itself. 1: 434 on the target; ok: next(1, 3); otherwise the staying-in-front step, below. 2: 432 on the target, ok: next(1, 3). 3: 442 on the target: walks until it can
  cast (next(2, 2)); otherwise casts (next(2, 2)); otherwise walks away.
- class 10 (113): 0: 199 on itself. 1: if 193 or 182 pass the limit checks (no target), walks near the target. 2: summon (see below). 3: 183 on the target: walks until it can cast, or casts, next(1, 2);
  otherwise walks away.
- class 2 (114): 1: 22 on the summoner (walks: next(0, 4); ok: next(1, 3)). 2: 29 on the summoner (walks: next(1, 3); ok: next(2, 2)). 3: 24 on the target: walks or casts, next(2, 2); otherwise
  walks away. Phase 0 does not read the summoner's cell (see below).
- class 3 (115): the time becomes 200 at each step. 0: 55 on the summoner (walks: next(-1, 5)). 1: 52 on itself. 2: 54 on itself. 3 and 4: the "list" target is the nearest enemy at 0 to 666 cells
  outside the list of those already cast on (the list is emptied and searched again when none is left). If the nearest one passes the limit checks and 51 on it worked: next(2, 2), and it enters
  the list. Otherwise: walks until it can cast 51 on the list target (next(2, 2)); or casts on it (next(2, 2)) and it enters the list; otherwise walks away. The list holds for the turn.
- class 4 (116): 0: 62 on itself. 1: walks near the target. 2: if an enemy is in one of the four neighbours (hidden included), casts 68 on itself, and if ok, next(1, 3). Without one: with no MP the
  time becomes 500; with MP, next(0, 4). 3: the free cells around the target (the list of 89, two rings), without the monster's four neighbours; draws one (uniform over the list) and casts 65
  on it; ok: next(2, 2); otherwise, or with an empty list, walks away.
- class 5 (117): 2: walks until it can cast 87 on the target (next(1, 3)); otherwise casts (ok: time). 3: 83 on the target, as class 1 phase 3 with next(2, 2). Phase 0 is a summon (see below); phase 1
  reads the summoner (see below).
- class 6 (118): 2: 101 on itself. 3: 109 on the target: walks or casts, next(2, 2); otherwise walks away. Phases 0 and 1 only with a summoner.
- class 7 (119): 1: 2021 on itself. 2: 123 on the target (walks: next(1, 3)). 3: 122 on the target (walks or casts: next(2, 2); otherwise away). Phase 0 only with a summoner.
- class 8 (120): 0: 147 on itself. 2: 148 on itself. 3: if it has 150 and there is a target, it takes the AP and casts on the target, ok: next(2, 2). Otherwise, if the target is not on a diagonal line
  at the maximum range, walks until it can cast (next(2, 2)); the line branch uses the staying-in-front step, below. With none of that, it walks away (the time becomes the result). Phase 1 only with a summoner.
- class 9 (121): 0: if 172 passes the limit checks on its own cell, walks near the summoner (no summoner: no walk), and if it walked, next(-1, 5); otherwise casts 172 on itself. 2: if it has 177, takes the
  AP and casts on the target (ok: next(1, 3)); otherwise walks until it can cast (next(1, 3)). 3: 173 on the target: walks or casts, next(2, 2); otherwise walks away. Phase 1 only with a summoner.

**Summoner.** The game reads the summoner's cell without checking. Without a summoner it fails (undefined value), so those steps are left out of the common AI 110 to 121. With a summoner: the spell's limit check on his cell,
then walk until it can cast or cast on him, as above.

**Staying in front of the target (`move_in_front`).** A monster with MP, outside the cell next to the target, chooses on each of the four lines through the target, within the spell's range, the free
cell nearest to itself (the first wins a tie; a line stops at the first non-walkable or occupied cell), and walks the shortest path to it, counting MP, stopping at the first cell in line with the target.
Class 11 phase 1: 434 not cast, target not in line within range, and the step walked: next(0, 4, 1500). Class 8 phase 3: 150 not cast and target already in line: if the step walked, next(2, 2, 2000).

**Back-off (`retreat_for_min_range`).** When the target is nearer than the spell's minimum range (and not a neighbour, and the monster cannot cast from its cell), the monster looks up to 30 times for a
free, walkable neighbour farther from the target from which the spell reaches, and walks there within its MP. The common walk of 17 has no back-off.

**Null summoner.** The helper functions (`moveToAttack`, `tryCastSpell`) accept a null target and do nothing: those steps have no effect and the machine keeps counting. The steps that read the
summoner's cell before the spell (`canLaunchSpell(..., invocador.getCell)`) fail: the machine stops and the turn is left to the clock. The port stops the machine (`Machine::stop`) in
`friend_phase` and phase 1 of class 5 when there is no summoner; phase 0 of class 2 (spell 23) does not read the cell and has no effect; phase 3 of class 4 without an enemy also fails and stops the machine.

**Summons of classes 10 and 5.** Phase 2 of class 10 (`(113, 2)`) and phase 0 of class 5 (`(117, 0)`) call the summon step (9, the game's `invocIfPossible`). Class 10 records (1, 3, 1500) if it
summoned; class 5 only sets the time to 1500.

**Not confirmed or not ported.**
1. Steps that the game fails without a summoner: class 2 phase 0, class 5 phase 1, class 6 phases 0 and 1, class 7 phase 0, class 8 phase 1, class 9 phase 1 (undefined). The port stops or does
   nothing there, as above.
2. The summons of classes 10 and 5 use the summon step of 9; the game's cell rule for them is not confirmed.
3. The staying-in-front step (see below) is ported.
4. The walk until cast has no step back below the minimum range, and no line adjustment (17).
5. Class 4 phase 3 without an enemy, and phases without a spell, fail in the game; the port does nothing in that step.
6. Class 12 phase 4 and the other "walk away" steps use the simplified rule of 14.

## 92. Monster of AI 22

**Survey.** The monsters of the Incarnam maps (10240 to 10370, including the rooms 10360 to 10364), of the rooms 2073 to 2083 and around Astrub (7300 to 8000) use only AI 2 (aggressive), AI 3
(distance) and 0 (blank: monsters 999 and 1003 of Incarnam). The package has the AI numbers 0, 1, 2, 3, 10, 11, 15, 16, 17, 18, 20, 22, 23, 30, 52, 100, 102, 107 and 110 to 121. The game handles 1, 2, 3, 10,
11, 17, 18, 20, 22, 23, 100, 102, 107 and 110 to 121; the numbers 0, 15, 16, 30 and 52 fall to the blank AI, which does nothing and ends the turn.

**Game rule, AI 22 (monster 1071, count 4, no state).** Each step:
1. The vulnerability: if the base AP is less than 14, the step counts as done; otherwise it casts 1039 on itself, and counts as done if that cast worked.
2. Done: casts 1041 (teleport) on the nearest enemy's cell. If it cast, walks away. If not, walks up to the enemy, tries 1041 again and, if it cast, walks away. Then tries to summon.
3. Not done (AP 14 or more and 1039 failed): casts the best buff on itself and walks up to the enemy. Without an enemy, 1041 is not cast.

The grades of the package have 8 AP, so with today's data only branch 2 does anything.

**Port.** `ia22_turn` is chosen for AI 22 in `monster_turn`, using the existing blocks (`try_cast_at`, `nearest_foe`, `move_near`, `far_from_foes`, `summon_step`, `get_buff_spell`). The base AP is the
fighter's `max_ap`. The game's extra packet on a failed vulnerability is not sent; there are no time delays.

## 93. Monster of AI 17 (monster 1045)

Only monster 1045 uses AI 17. Of the package's AI numbers, the numbers 0, 15, 16, 30 and 52 fall to the blank AI (1).

**Lists.** Built from the monster's spells in the game's order: summons (effect 181); melee (type 0, without effect 4 or 6, maximum range below 3); far (type 0, maximum range above 1, without effect 4 or 6, except spell 805); jump (the last spell with effect 4 or 6).

**Game rule, AI 17 (count 6, no state).** Each step, with `target` = the visible enemy at 0 to 2 cells (the search of 87, which also leaves out static summons on the first pass):
1. With AP, tries to summon, and again if it did not act. The game's search for the cell nearest the enemy accepts only edge cells, which its neighbour function never returns; so the port looks only at the monster's own cell: the first spell of the list the rules accept there is cast there. A spell of range 4 to 4 (the one of monster 1045) is never cast.
2. With MP and no target, walks around the nearest enemy (`move_autour`, 76); if it walked, the step counts as done and the target is read again.
3. With AP and no target, jumps onto the nearest enemy: on its cell if the spell pulls (effect 6); otherwise on the first free, walkable cell beside it, in the order `f`, `d`, `b`, `h` (none: cell 0).
4. Still without acting, with AP and no target: the far attack; with a target: the melee attack. The attack casts on the zone with the most enemies (the first spell of the list with the maximum, `best_target_zone`, 87; cell from 15 to 463). Without a zone, the best spell (`best_spell_for_target`, 46) is cast on the first enemy by life, weakest first, for which there is one.
5. Still without acting and with MP, walks around the nearest enemy. Without AP and MP, the turn ends.

**Quirk kept.** The game's cast returns 0 when it worked and another code when the rules refuse; the jump and the attack return the spell's duration (300 in the table, never zero) in that second case. So a cast that worked does NOT count as "acted", and one the rules refuse does count. The port keeps this (`ia17_cast` returns true when it refuses). "Static" is the list of monsters the game never loads (a fighter marker the port does not have).

**Today's data.** Monster 1045 has spell 1071 (buff), 1074 (summon, range 4), 1118 (jump, range 1 to 8, effect 4) and 1115 (melee). Lists: summons [1074], melee [1115], far empty, jump [1118]. In practice it walks around, jumps to the enemy's side and hits in melee; the buff 1071 and the summon are never cast by AI 17.
