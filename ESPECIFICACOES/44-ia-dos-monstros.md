# 44. Monster AI

Game rules, in this project's own words.
**Rules not yet confirmed against the game.**

## 1. Where a monster's AI number comes from

- The server picks the AI by looking at the monster's **grade** in the fight: the grade brings the
  model, and the model brings an integer AI number. This number decides which AI the monster uses.
- If the grade has no model, the game stops the AI at once. If the fighter is a clone, it uses the AI of the `Blocker` summon;
  if it is a collector, the collector AI. Without a grade, the monster has no AI (it does not play).
- AI numbers that the game ties to behaviours (only those that matter now):
  - `1` → AI 1, `2` → AI 2, `3` → AI 3;
  - `10`, `11`, `17`, `18`, `20`, `22`, `23` → bosses;
  - `100` → `monster of AI 100`, `102` → `monster of AI 102`, `107` → `monster of AI 107` (summons);
  - `110` to `121` → summons of the type "AI 110 to 121" (one per character class, unrelated to this step);
  - any other number → no AI (does not play).
- The number of decision steps each AI takes per turn (3, 4, 5, 6, 7...) is the step count
  (`count`); it is not a range.

**The path.** Today the table `monstros.txt` has 8 fields per line (`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível`)
and does not say the AI. The table generator must export the AI as a **ninth optional field** (`...:nível:ia`). The
reader accepts 8 or 9 fields: without the ninth, the AI is `0`, which means "not ported, uses the current behaviour"
(the *fallback*). This way the old tables keep working.

## 2. What AI 1 does per turn (decision order)

> Earlier reading. Where it differs from the current rule, §27 applies, read in the stage.

AI 1 is not a single step: it has three **phases** and a loop. Each step (called `run`) chooses an action,
waits a while and passes to the next phase. The step count (`count`) is reset when a phase acts and falls to
zero when nothing else fits in the turn.

1. **Phase 1, buff.** Looks, among the living and non-hidden allies (including itself), for an
   **ally buff** spell (spell type 1) that it can cast now, without moving.
   - High priority: spells with range 0 cast on itself; then those cast on an ally already in range.
   - If there is nothing of high priority, looks at low priority: walk to range and cast.
   - If it found an action, it casts and repeats the phase (count reset); if not, it passes to phase 2.
2. **Phase 2, attack.** Only attacks whoever is **adjacent** (distance 1) and whom it can hit without moving.
   - Chooses, among the attack spells (type 0) that the range allows, the target with the shortest path first.
   - If the chosen target is an ally (or there is no target), a `friend` flag is set: from then on, phase 2 only aims
     at enemies. The flag is permanent in the fight.
   - Repeats the phase while there is an adjacent attack; if not, passes to phase 3.
3. **Phase 3, move.** Moves toward the nearest enemy (the one that can be seen) until within range of an attack
   (`moveToAttack`). Spends MP and recalculates the step time. Then the count ends and the monster stops.

**Two-stage casting.** When phase 1 or 2 chooses an attack spell, the actual cast happens in the next step
(the "saved action"): if the spell fails when cast, the action is forgotten. For us, the effect is the
same as casting in the same step; the difference is only in screen timing.

**The choices (what the rules do not fix):**
- the waiting time after moving is the game's (twice 200 ms per MP spent when up to 3 MP, 100 ms
  per MP above that); on the server the order of play comes from the action messages, not from the clock;
- the draw of tied targets is deterministic (seed of the fight and of the monster), never the clock;
- the limit of steps per turn (3 to 4) stays as in the game.

## 3. Open questions

- Pending: the numbering of teams (allies at `team + 1`; enemies at `2` when `team + 1` is `1`, otherwise `1`) looks like a team
  numbering (0/1 against 1/2) but it is not clear whether it is a choice or a mismatch. The code will follow the
  rule "ally is on the monster's team, enemy is the other side", which is what the fight requires.
- Pending: the exact value of `count` for each AI (3 or 4); it is not know whether it changes with the grade.
- Pending: the exact rule for walking to range and the shortest path algorithm; phase 3 depends on them.

## 4. Plan of the rounds

- Stage: this specification and the ninth optional field `ia` in `monstros.txt`, read and tested; no new AI.
- Stage: phase 1 and phase 2 of AI 1 in Rust, with the step loop and the *fallback* for models without a ported AI.
- Stage: phase 3 (walking), with `moveToAttack` and the path.
- Later: AI 2 and AI 3, and the summons (`Blocker`, `monster of AI 107`, `monster of AI 102`, `monster of AI 100`).

## 5. What is in Rust (round 2)

- `Sheet.ia` and `Fighter.ia`: the AI number comes from the field `ia` of `monstros.txt`, through the grade table; the hero and
  the common summons stay at `0`.
- Phase 1 of AI 1, only the **self-buff** part (`Fight::monster_buff`): before the damage-spell decision,
  the monster with AI 1 casts the first spell of the grade that (a) has no damage, heal or summon, (b) has an effect with
  duration, (c) has range 0, (d) it can pay for, and (e) does not yet have a buff. Not in the reference: the table `feiticos.txt` does not
  carry the spell type (the game has it), so the type is deduced from the effects.
- Stage: phase 1 accepts a buff on a **living ally** of the same team, within the spell's range, ordered by
  distance (itself first, at distance zero). Not in the reference: no line of sight in this section, because the game
  requires the full casting check and it is not yet have the line check for buffs.
- Stage: phase 2 in Rust: damage on an **adjacent** enemy, without moving, before any walking (`Fight::adjacent_cast`).
  Not in the reference: only enemies (never allies), by identity number; the game's `friend` mode is not ported.
- Correction: the game's AI 1 **does not heal** (phase 1 reads only ally buffs; the heal list is not part of AI 1).
  Ally healing is left for the AIs that use it, when the code reads them.
- Stage: the monster with AI 1 chooses as its target the **nearest** living enemy (grid distance, then the lowest
  number), walks to it and hits it (`Fight::nearest_foe`). Not in the reference: the exact rule for walking to range (§7) is not ported; the walking
  follows the path that already existed.
- Missing: the `friend` mode of phase 2 (allies as target), the exact walking rule of phase 3, and the step loop
  (`count`). The monster without a ported AI keeps working as before.

## 6. AI 2 (reading of 25/11, round 6)

Game decision order, by phases (loop with a count of 7 steps):

1. **Summon**: summons when it can (not yet ported; summons are another stage).
2. **Buff**: same as phase 1 of AI 1 (buff on itself and on an ally).
3. **High-priority attack**: attack without moving (detailed rule in §8).
4. **Heal**: among living allies with life below maximum (the monster itself counts, first),
   casts a **heal** spell (effect 108 in the case) that the range allows, without moving; if it cannot, walks until it can cast
   (low priority).
5. **Attack** again: high priority, otherwise walk and attack.
6. **End**: goes to the nearest enemy; before that, tries an enemy buff (effect 132, with the buff counts
   of the target) and a trap (not ported); if MP is left, walks to it (`moveToAttack`), waits 1250 ms and returns to
   phase 5 while there is MP.

**Not in the reference:** AI 2 uses the same sequence as AI 1 (buff, adjacent attack, walk to the nearest) with the
**ally heal** placed after the adjacent attack and before walking. The heal: a living ally with life below maximum,
nearest first (the monster itself counts in the distance order); the spell is the one that has effect 108 and fits in the
range and AP. It is not port: summons, phase 5 again, the enemy buff (132) and traps.

**Doubt (resolved in §8):** it is assumed the high-priority attack of phase 3 is the adjacent attack, as for AI 1.

- Stage: AI 2 in code: buff, adjacent attack, **heal** of a wounded ally (`Fight::monster_heal`, the monster itself counts,
  the nearest first), then walk to the nearest. AI 1 does not heal (separate test).

## 7. Walking to range (round 7)

Game rule for walking to range: the monster only walks if it cannot cast the spell from where it
is and is not stuck to the target. Before walking, if the spell's minimum range is greater than 1 and it is too close,
it looks for a free neighbouring cell farther from the target, one at a time, up to the minimum range (at most 30 attempts).
If it is not too close, it walks by the shortest path and stops at the first cell from which the spell reaches the target, without
exceeding the MP.

**What is not in the reference in this section:**
- the step back: `Fight::retreat` moves one cell at a time to the first free neighbour farther from the target (direction order,
  the first found, as in the game), until it reaches the minimum range or spends the MP;
- the normal walk (`walk_monster`) already stopped at the first cell within range, so it did not change;
- it is not port the line of sight nor the choice of cell for line spells: the range is only by
  distance, as it already was in `monster_turn`.

**Doubts:** the game tests whether the spell can be cast, which includes line of sight when the spell requires it; it is not have that
data in the `Chosen`, so the range is by distance only. The game also gives up when the path to the target does not
pass through a cell of range; here the step back simply stops when there is no farther neighbour.

**Tests:** `a_monster_too_close_for_its_spell_steps_back_and_then_casts_it` (fight-level: the monster stuck to the hero
steps back to distance 2 and casts; the hero loses only the 4 of the spell, without a melee blow).

## 8. The phase 3 of AI 2 is the attack without moving, from any range (round 8)

Rule read. The doubt in section 6 is resolved: phase 3 is **not** only the
adjacent attack.

- Targets: the living enemies, ordered by the length of the path to them (shortest first).
- High priority, for each target and damage spell: if the spell reaches the target **from where the monster stands** (spell range,
  and the line when that applies), it enters as a high-priority action. It does not move.
- Low priority (only if there was no high): walk to a place from which the spell reaches and attack. This is phase 5 of AI 2.
- The teleport (effect 4) and line (effect 6) spells have their own rules; it is not port them.

**What changes for us:** in AI 2, the attack without moving now applies to any enemy in range, not only the
adjacent one, and comes **before** the heal (phase 3 before phase 4), as in the game. AI 1 remains only with
adjacent ones, because that is what section 2 records.

**Not in the reference:** the target is the nearest enemy in range (grid distance, then the lowest number), in place of the
shortest path; the spell is the first in the grade's list that fits in the range and AP, as before. The line of sight remains
out (the `Chosen` does not have that data).

**Note:** the attack without moving at range already existed in the general path of `monster_turn` (after the heal). The change is only of
order for AI 2 and of range for the attack before the heal.

## 9. The summon step (round 9)

- **AI 1 does not summon.** Rule: the phases are buff, random attack
  and walk to the nearest. There is no summon step; so AI 1 gains nothing.
- **AI 2 summons first** (before the buff): only if the number of living summons is less than the
  total of characteristic 182. Targets: enemies, by the shortest path. Summon spell that reaches a free cell:
  if the maximum range is 1 or less, the cell is next to the monster itself; otherwise, next to the target.

**What is not in the reference:**
- `Fight::summon_step` (AI 2): uses the first spell of the grade with effect 181 that fits in the AP and has a free cell; the cell is
  next to the monster (range up to 1) or next to the nearest enemy. Effect 181 is the `summon_effect` that already existed;
  the AP spending and the cast message only happen if the summon actually happened.
- One summon per turn; then AI 2 goes on with buff, attack and heal in the same turn. The game repeats phase 1
  while it fits (the step loop is not ported).
- The summon limit is the `summon_limit` (one, plus what the buffs of 182 add). **Doubt:** the game
  compares with the total of characteristic 182 of the monster; it is not know whether the base value of a monster is zero (then it would never
  summon without a buff) or whether the one is right for the grade. It stays not in the reference, to be confirmed.

**Tests:** `ia_2_summons_next_to_the_nearest_foe_once_while_it_has_room_and_ia_1_does_not` (fight-level: the
summon appears next to the hero, a second one does not appear while the first lives, and AI 1 does not summon).

**Left out:** the bosses and the class summon spells (the summon by states 35 to 38, with the
monsters 424, 1091 and 1092): they depend on fight state that does not exist yet.

## 10. AI 3 (reading of 25/11, round 10)

Rule: six phases in a loop, with the same order as AI 2 in the first five:
1. summon; 2. buff; 3. high-priority attack, without moving; 4. heal; 5. attack (high
priority, otherwise walk and attack). Up to here, AI 3 is AI 2.
6. **Sixth phase, not ported:** with no target in range, AI 3 tries an enemy buff and a trap (not ported) and then
   moves away from the nearest enemy (rule not yet confirmed; see §14).

**Not in the reference:** AI 3 uses the chain of AI 2 (summon, buff, attack without moving, heal, walk to range) and
does not have phase 6: when there is nothing to attack, it behaves as before (walks to range, as AI 2). That is the
difference left out. Test: `ia_2_and_ia_3_attack_a_foe_in_reach_before_they_heal_an_ally` and the summon test
cover AI 3 in the same decisions.

## 11. The summon AIs (item 5, round 11): blocked, partly confirmed

- **`Blocker` (clone):** rule read. Order: find the nearest enemy; walk beside it or walk around
  it; then cast the best damage spell at the target (the AI 110 to 121 version) and repeat.
  **Blocked:** (a) the fights have no clones (no clone fighter in the model), so there is no one to use the AI;
  (b) pending: the rules for walking beside and walking around.
- **`monster of AI 102` (AI 102):** rule read. Order: find the nearest ally that is not a summon; with no ally, walk
  away; with an ally, buff, then heal (with the limit 95); the base is the general rule of spell with need.
  **Blocked:** pending: the rules for healing with a limit, for walking away, for the nearest ally that is not a summon, and the
  base of spell with need (see §12 to §14).
- **`monster of AI 100` (AI 100) and `monster of AI 107` (AI 107):** pending; not confirmed in this section.
- The numbers 100, 102 and 107 come from the table `monstros.txt`; it is not possible to count here which monsters use them.
- **Pending:** the rule for walking away (also used in phase 6 of AI 3, section 10) is the one that unlocks the most things.
  Next step: confirm the rules for walking beside, walking around, healing with a limit and the nearest ally
  that is not a summon.

## 12. Pending supporting rules (round 12, documentation only)

Nothing here was ported. What follows is only what remains to be confirmed.

- Confirmed in this section: the rules for walking beside, walking around, walking away, healing with a limit and
  the nearest ally that is not a summon. With them, the block in section 11 ends.
- Pending: the base of spell with need of the monster of AI 102.
- Doubt: in the rule for walking beside, the fallback loop does not update the chosen cell. Whoever ports it must decide whether to copy
  the real effect (none) or the apparent intention. Not in the reference: copy the real effect.
- Pending: in the rule for influence of effects, effect 265 does not stop and falls to 765. Copy exactly, with a note.

## 13. Helper for the nearest ally that is not a summon (round 13)

Game rule: among the fighters of the fight, the ally nearest to the fighter itself
that is alive, is not itself and is not a summon. The summon condition, confirmed, reduces to "is not a summon".
Returns none if there is no ally.

**Order:** goes through the fighters; the distance is the grid's (`grid.distance`); the smallest wins.

**Not in the reference:** "summon" is `summoner.is_some` (the field that stage already uses). Distance ties go to the smaller id, as in `nearest_foe` (not in the reference; the game keeps the first of the list).

**Nothing calls the helper yet.** The fight test (`Fight::pass` isolating the decision) comes with the monster of AI 102 (next stage),
which is the first to use it. In this section, the test is only of the helper.

**Doubts:** the game compares the team by a field of its own, which may not be the same as the `team`. It is assumed they are
the same for monsters and the character (one side of the fight each). If the table generator shows otherwise, review.

## 14. Helper for walking away (round 14, used by phase 6 of AI 3 and by the monster of AI 102 without an ally)

Game rule: the monster walks away from the enemies, one step at a time, never more than the MP. At each step, it chooses
among the four diagonal neighbouring cells (deviations +15, +14, -15, -14) the one that leaves more enemies farther away
than they are now. In the end, it walks along the path to the chosen cell, at most up to the MP. Returns the number of steps (x 500,
a value the caller does not use as distance).

**Game order:**
1. List of the ten nearest living enemies, by distance from the monster, without repeating a cell.
2. Up to MP + 1 steps: from the current cell, tests the four neighbours; counts how many enemies in the list are
   farther from the neighbour than from the monster; chooses the neighbour with more enemies moved away (strictly more than zero).
   The chosen cell enters the list of used cells, and it is not returned to.
3. Invalid destination (outside 15 to 463, equal to the cell itself or not walkable) or no MP: nothing.
4. A* path to the destination, cut at the MP.

**Not in the reference:**
- Neighbours: `grid.neighbor` with the odd directions (1, 3, 5, 7), which are the four diagonals of fight mode (the
  same sums +15, +14, -15, -14). The game's edge check is already inside `neighbor`, which returns -1 at the edge.
- Edge check from the cell where the step starts. The game, after choosing a neighbour, tests the
  following ones from the chosen one (not from the starting one). That is an implementation detail, not a game rule:
  it is not copy it.
- Occupation: a cell with a living fighter (other than the monster itself) does not serve; same as `retreat`.
- Path: `find_path` with the obstacles of the fight; the monster walks at most along the MP.
- The game repeats the destination twice in the list of used cells when there is no improvement; it is not keep the repetition.
- No enemy, nothing moves (the count gives zero at every step).

**Still without a call in the fight.** The fight test (`Fight::pass`) comes with phase 6 of AI 3 or with the monster of AI 102. This section
tests only the helper `Fight::far_from_foes`, which returns the cells to walk to, and the fight does not change.

**Doubts:** the game's number of steps is MP + 1 (`i <= MP`); the code uses MP (the cut of the path covers the rest).
If phase 6 shows a difference, review.

## 15. Helper for healing with a limit (round 15, used by the monster of AI 102)

Process note: in this section the code came out before the writing of this section (my mistake, corrected here). The rule below is
the one confirmed in stage (integer form; the boolean form is not used by the monster of AI 102).

**Game rule:** with self-heal, the fighter heals itself if its share of life (`pdv * 100 / pdvMax`) is
below the limit and below 95. Without self-heal, it heals the living ally with the lowest share below the limit and below 95, as long as
a heal spell reaches its cell; the limit becomes that ally's share at each choice. A heal spell is
one that has only effect 108 (the rule of heal influence), with influence 100 by the average value. Returns 0 when it healed;
different from 0 when not (the monster of AI 102 tests `== 0`).

**Not in the reference:**
- `heal_if_possible` returns `true` when it healed (the game's 0). Allies in id order, so that the tie stays
  stable; the game follows the list's order.
- Influence: average of `min` and `max` in place of the average value of the dice, which it is not have yet.
- Range and AP: `best_heal` requires the AP and the spell's range, like the game's casting check.
- The body of the cast left `monster_heal` for `cast_heal`, without changing the behaviour (the AI 2 tests stay green).

**Still without a call in the fight:** the monster of AI 102 is the first caller. Tests: `the_heal_goes_to_the_hurt_ally_with_the_lowest_share_first`,
`a_monster_heals_itself_only_under_the_limit_and_not_above_95_percent`, `an_ally_above_the_limit_or_a_monster_without_a_heal_spell_is_not_healed`.

**Doubts:** the game may heal with a spell that does not reach the chosen cell if the range check uses the
wrong cell; not verified. Not in the reference: range from the ally's cell, as in the reading.

**Decision:** the rules for walking beside and walking around will not be ported while only the `Blocker`
uses them, and the `Blocker` remains blocked (no clones in the fight).

## 16. The base of spell with need and what the monster of AI 102 uses from it (round 16)

Rule read in this section: the base of spell with need (integer), the monster of AI 102 (integer) and the choice of the best buff.

**Game rule:** the base builds five lists from the monster's spells:
- `BUFF`: spells of type 1;
- `GLYPH`: type 4;
- `INVOCATION`: spells with effect 181;
- `CAC`: type 0, without effect 4 or 6, with maximum range less than 3;
- `HIGHEST`: type 0, without effect 4 or 6 (or 805), with maximum range greater than 1.

The monster of AI 102 does not use the `GLYPH`, `INVOCATION`, `CAC` or `HIGHEST` lists. It depends on only two points of the base: the
assembly of the lists, of which it uses only `buffs`, and the choice of the best buff, which filters type 1 and picks by
influence (the rule of influence of effects, not yet ported). The choice of the best buff goes through the spells of the
monster and keeps the one with the greatest influence among those of type 1.

**Order of the monster of AI 102:** with no non-summon ally, it walks away; with an ally, in phase 0 it chooses the
best buff for the ally and casts it (or walks until it can cast); in phases 1 and 2 it tries a heal; in phase 3 it walks away.

**Not in the reference in this section:**
- The table `feiticos.txt` does not carry the type (said in section 2). Type 1 is deduced from the effects, as in
  `Fight::monster_buff`: no damage, no heal, no summon, and with some duration effect.
- This criterion leaves `monster_buff` and becomes a pure function (`is_buff_level`), used by both. The behaviour
  does not change; the AI 1 tests remain the same.
- The choice of the best buff (the rule of influence of effects) remains unported. Meanwhile, not in the reference keeps the
  first rule of `monster_buff` (id and spell order), not the greatest influence.
- The lists `GLYPH`, `INVOCATION`, `CAC` and `HIGHEST` stay out: no ported AI uses them yet. When `monster of AI 100` or
  `monster of AI 107` ask for them, port the missing ones.

**Doubts:**
- The deduction "buff = no damage, no heal, no summon, and with duration" may catch spells that the game does not have as
  type 1, and leave out others. Not verified against the real types: not in the reference, until the table carries the type.
- The game orders the buffs by influence; without it, the monster of AI 102 may cast a different buff from the one the game would choose.

## 17. Walking until it can cast at an ally (round 17)

Rule read in this section: the targeted form of walking until it can cast. Only the path with `doneMove = true` (the one that
the monster of AI 102 calls) enters in this section.

**Game rule:** the monster walks until it can cast the spell at the target, if:
1. it has MP;
2. it cannot cast from where it is (the full casting check fails), the spell can be cast, and the target is not
   stuck to it;
3. there is a path (A*) to the target's cell.

Then it walks along the path, at most the monster's MP and up to the first cell from which it can cast (inclusive). If no
cell of the path serves, it walks the full MP in the direction of the target. Returns true if it walked. If the MP ends before the
casting cell, the stop is the last cell reached.

**Outside this section (not in the reference or postponed):**
- Step back when the target is too close (distance less than the minimum range, with minimum range above
  1): not ported. None of the heal spells of the ported monsters has a minimum range above 1; if one had, the game
  walks away first.
- Casting line (choice of cell on the same line as the target): not ported. Adjust the target's cell to be
  on the same line.
- `doneMove = false` (only say whether it can walk until casting, without walking): not ported, no caller.

**Not in the reference:**
- The full casting check becomes: the AP of the monster covers the cost and the distance is within the range of the level. No line
  of sight, as in `best_heal` (it is not have the line check yet).
- Pending: the rule of "can be cast" is not yet confirmed (the search did not find it in the available sources). Not in the reference:
  the same AP test. Open doubt.
- The path is `find_path` of the grid, with the ally's cell free as the destination, as `approach` does with the hero.
- The function returns whether it walked; whoever calls it (the monster of AI 102, stage) decides what comes next.

**Test:** the function is private, so the fight test (`Fight`) calls it directly, as the `approach` tests do. Scenarios:
the far monster walks to range and stops at the first casting cell; already in range, it does not walk; without AP, it does not walk;
with MP 1, it walks one cell and stops.

## 18. The monster of AI 102 (AI 102, round 18)

**Game rule, per step:**
- If stopped, without turn or without count, it stops for good (`stop`).
- No non-summon ally: it walks away (rule of §14). The phase does NOT advance.
- With an ally, by phase (`flag`):
  - **phase 0 (buff):** takes the best buff for the ally. If it can cast from there, it tries to walk until it can cast; if it walked,
    `count = 4`, `flag = -1` (phase 0 returns after the step). If it did not walk, it casts on the ally.
  - **phases 1 and 2 (heal):** takes the best heal for the ally. Without a heal, it does nothing. If the heal has range 0, it heals
    itself (`count = 4`, `flag = 0`). Otherwise, it walks until it can heal the ally (`count = 3`, `flag = 0`). Otherwise, it heals
    the ally with the lowest share below 95 (the rule of healing with a limit, §15, returns false; `count = 3`, `flag = 0`).
    Otherwise, it heals itself below 95 and stops for good (`stop = true`).
  - **phase 3:** walks away (rule of §14).
- The phase adds 1 after each step with an ally (phase 3 goes to 4 and has no more action).
- The count goes down 1 after each step.

**Not in the reference:**
- Count of 4 per turn (the game fixes the value in the constructor; not confirmed, section 3: 3 or 4). Doubt.
- State (`flag` and `stop`) stays in the fighter, from one turn to the next, as in the game. The count starts at 4 each
  turn (not in the reference; the game does not reset it per turn, only in the step that acts). Doubt.
- Best buff: the first buff (rule of `is_buff_level`, §16) that the AP pays, with no equal buff already on the ally. Without the rule
  of influence of effects, so it is not the one with the greatest influence. Doubt.
- The casting check = AP of the spell (section 17).
- Heal: `best_heal`, and the rule of healing with a limit.
- Buff cast on the ally: the body of `cast_heal` (which serves any targeted spell, despite the name).
- Waiting times (1000 to 2000 ms) left out.
- The monster of AI 102 does not attack: it is the only path in its turn (it does not go through phases 1 to 3 of AI 2).

**Doubts:**
- Whether the count goes down before or after the next step (here: after the step, as the rule describes).
- Whether the monster of AI 102 starts with the game's count or with the grade's.
- The buff chosen by influence may be another.

**Done:** `Fight::ia102_turn` (state machine with `flag` and `stop` stored in the fighter, in
`IaState`, and a count of 4 per turn), hooked into `monster_turn` by the number `IA_102` (102). Fight tests:
`a_ia102_buffs_its_hurt_ally_and_then_heals_it_in_the_same_turn` and
`a_ia102_without_a_friend_walks_away_from_its_foes`. Tests: 524, all green; clippy clean.

## 19. The monster of AI 100 (AI 100, round 19): known rule, no code yet

The helpers it uses are in the pending list of §12.

**Correction of an old note:** sections 11 and 15 say the rules for walking beside, walking around and the nearest ally
that is not a summon "were not confirmed". §12 already confirms them. What is missing is porting them, and §15 postponed
the porting only because the `Blocker` was the only one using them.

**Game rule, per step:**
- It starts in phase -1 if the monster is model 1108; otherwise, in phase 0.
- No target: draws (1 in 3) between the nearest ally and the nearest enemy. With no target at all, it walks away.
- **Phase -1 (self buff):** the type 1 buff on itself; if it can cast and does, 1500 ms.
- **Phase 0 (approach):** if there is an enemy around the cell, it walks around the target (rule of walking around); otherwise it walks
  until it is beside it (rule of walking beside); if it did not walk and the ally is more than 1 away, the target becomes the enemy,
  `count = 4` and `flag = -1`.
- **Phases 1, 2 and 3 (cast):** the best spell for the target (AI 110 to 121 version). If it casts:
  - with a limit of one cast per target: chooses another enemy around (random), or swaps ally and enemy;
    `count = 4`, `flag = -1`;
  - without a limit: `count = 4`, `flag = -1`, null target, 1000 ms.
  If it does not cast: walks until it is beside the target (2000 ms); if it cannot, it stops for good.
- At the end of each step with a target: `flag++`. With AP and MP at zero, it stops for good.

**Not in the reference (to be decided in the code stage):**
- The draw (the game's random) is not reproducible: not in the reference is deterministic (the rule will be chosen when the code
  comes out; candidate: the ally if there is one, otherwise the enemy).
- the casting check = AP (as in the monster of AI 102, §17).
- The choice of the self buff = the first self buff that the AP pays (as the monster of AI 102, §18), without the rule of influence of effects.
- The rule of enemy around the cell (outside the index): not confirmed. Not in the reference: first living enemy around, by id.
- Cast limit per target: the `feiticos.txt` does not carry this field. Doubt: treat as no limit.

**What blocks the code, in order:**
1. The rule of walking beside: see §20. Note: the fallback loop does not update the chosen cell (§12).
2. The rule of walking around: see §21.
3. The rule of nearest ally and nearest enemy: not in the reference has `nearest_friend_no_summon` and `nearest_foe`;
   the summon rule is missing (nearest ally only if the ally itself is a summon).
4. The rule of the best spell for the target (AI 110 to 121 version): combines up to three damage spells within the AP; it needs the
   rule of influence of effects for damage, which the `Blocker` also requests. It can wait until after phase 0.
5. The rule of enemy around the cell: outside the index, confirm when needed.

**Doubts:** the draw (1 in 3) and the cast limit per target are the biggest points without data confirmation.

## 20. Rule of walking beside (round 20): specified before the code

Applies to any fighter with MP who wants to stand next to a target; the `Blocker` (clone) remains unused, because
there is no clones.

**Rule, in the game's order** (F is the one who walks, T is the target):
1. No fight, no F, no T, or F's MP at zero (`F.getCurPm <= 0`): does not walk (false).
2. No cell of F or no cell of T: does not walk.
3. If F is already next to T: does not walk.
4. Computes the cell around T nearest to F. If it gives -1, it runs through the enemies with the lowest life in a loop looking for
   another cell. **This loop does not update the chosen cell**, and that cell is not used afterwards: the path is always to the
   cell of T. Real effect of this step: none. **Not in the reference:** do not port the calculation, because it changes nothing; this note
   is the record.
5. Shortest path from F to the cell of T (A* path). **Not in the reference:** the other living creatures are obstacles; the cell
   of T stays free for the path itself (the same criterion as `move_to_cast`).
6. Walks the first `min(MP of F, path length)` steps and **stops at the first cell next to T** (not in the reference).
   The game does not cut next to T; it cuts only by MP. **Not in the reference:** the cut next to T follows the rule's description
   (§12, "until it is beside the target"). Doubt: if the A* path already stops next to the target, the cut is redundant and the
   result is the same.
7. The movement goes as in `walk_steps`: spends one MP per step, sends the path and the MP spending. If the fight refuses the
   movement, the result is false and nothing changes.

**Doubts:** (a) the game finds the direction between two cells and, if it gives 0, returns false before moving; the steps come
from an already validated grid, so the case does not appear here; (b) "beside" is distance 1 (same as `move_to_cast`).

**Planned tests (fight already started):** walks until the MP and stays far from the target when the target is far; stops next to the
target when it is in range; does not walk when already beside or with no MP; no cell of the path belongs to another fighter.

## 21. Lowest-PDV enemy and rule of walking around (round 21): part ported

The rule of walking around has not been ported yet, because it depends on the rule of the cell around (GA version, see §22),
which is not yet confirmed (next stage).

**Rule of the lowest-PDV enemy:** F's enemies are the living, non-hidden ones of another team, who are not F. The rule
chooses the one with the lowest PDV at each step (strict comparison, so the first found wins the tie) and returns the whole
list.
**Doubt that changes the result:** the return is a hash map indexed by id. Whoever goes through this map (the fallback loop of the rule of walking
around and the one of the rule of walking beside) sees the order of the map itself, which follows the id, and not the PDV. In other
words, the "lowest PDV first" intent is lost in the consumer. **Not in the reference:** port the intent of the name (increasing PDV; tie by the
lowest id, to be deterministic). It is not reproduce the bucket order of the source map. The fight has no hidden ones, so this filter has no
effect (not in the reference).

**Rule of walking around (what is known):**
1. The same guards as the rule of walking beside (§20), but the result is a number: 0 when it does not walk.
2. The chosen cell is the one from the rule of the cell around T (GA version), and here it **is used**: if it gives -1, the loop over the
   lowest-PDV enemies replaces the cell with the first cell around them that it finds. Different from §20.
3. Shortest path from F to the chosen cell; walks the first `min(MP, length)` steps, counting each step.
4. If the fight refuses the movement, the result is 0; otherwise, it is `steps x 500`. Not in the reference: the step count goes to the
   caller; the factor 500 is the game's score and only enters when there is a caller that uses it.
5. Difference from §20: here the path goes to the chosen cell around T, it does not stop next to T.

**Pending:** the exact meaning of the rule of the cell around T (GA version: which cell, and the tie-break rule),
which decides the destination. next stage: confirm this rule before porting the rule of walking around.

## 22. Pending items for the cell around (round 22): no code

- Neighbourhood between cells: neighbours when the second is a+14, a+15, a-14 or a-15 (cell id, not distance). Matches
  the `grid.distance == 1` on the current grid; to be confirmed with the real map (not in the reference).
- Free cell around (non-GA version): draws the order of the directions and returns the first free cell, walkable in
  fight and outside the unavailable cells; otherwise 0. This is random. It does not say what the GA version is, which is the one that the rule of
  walking around uses.
- Line cell (GA version): chooses the cell that brings it closer to the destination within the minimum distance from the start, avoiding
  glyphs (spell 476 is an exception). It is not the rule requested.
- **Pending:** the rule of the cell around (GA version), not yet confirmed. This part of the game still needs confirmation.

## 23. The monster of AI 100 (AI 100, round 23): rule confirmed in round 28; code reverted

The code ported in stage was reverted in stage, because it had rules that were not confirmed in the game.

**Game rule, per step:**
- Called at each step: `friend` = nearest ally, `enemy` = nearest enemy (with summons).
- If there is no target: draws a number from 1 to 3, and 1 chooses the ally (`friend`, only if it exists); otherwise the enemy
  (`enemy`). **That is the probability: 1 in 3 for the ally, 2 in 3 for the enemy.** The draw is made only when the
  target is null, at the start of the step.
- No target after the draw: walks away (see §14).
- Phase -1 (starts in it if the monster's model is 1108): self buff, 1500 ms.
- Phase 0: if it finds an enemy around the monster of AI 100's cell, walks around the target (1500 ms); otherwise walks until it is beside
  it (1500 ms); if it did not walk and the cell did not change, and the ally (`friend`) is more than 1 cell away, the target becomes
  `enemy`, `count = 4` and `flag = -1`.
- Phases 1, 2 and 3: the best spell for the target (AI 110 to 121 version). If it casts: if the limit of casts per target is 1,
  chooses another enemy around, random; otherwise `count = 4`, `flag = -1`, null target, 1000 ms. If it does not cast: walks until
  it is beside the target (2000 ms); if it did not walk, `stop = true`.
- After the phase: `flag++` at every step with a target (including walking). There is no phase 4: with phase 4 nothing happens.
- With AP and MP at zero: `stop = true`.

**What was left without code (blocked, with the reason):**
1. The best spell for the target (AI 110 to 121 version): not confirmed. Without it, phases 1 to 3 have no spell choice.
2. Nearest ally and nearest enemy: not confirmed. The code uses `nearest_friend_no_summon` (rule of the monster of AI 102) and
   `nearest_foe`, but it is not know whether the game excludes summons from the ally.
3. Self buff and model 1108: without phase -1.
4. Rule of walking around: depends on the rule of the cell around (§22) and on the rule of enemy around (not confirmed).
5. Initial `count`: the value is not confirmed. The 4 the code uses for the monster of AI 102 is not either.
6. Limit of casts per target: comes from the spell; the `feiticos.txt` does not carry the field.

**Errors of the reverted code (so as not to repeat them):** the target of phase 0 became the lowest-PDV enemy (the game says the nearest enemy);
the condition to switch was on the target (the game speaks of the ally); the phase went back to 0 after 3 (the game
has no phase 4, it stays stopped); walking did not count as a step; the spell was the first one that fit (the game chooses by the
best spell for the target, AI 110 to 121 version).

**Confirmed and correct (can be reused):** the 1-in-3 draw and its moment; the rule "target becomes enemy" (the conditional is on the
ally); `flag++` at every step with a target; the stop with AP and MP at zero.

## 24. The monster of AI 107 (AI 107, round 24): known rule, blocked, no code

**Game rule, per step:**
- Only acts if it is not stopped (`stop`), can play (`canPlay`) and has a count (greater than 0); otherwise stops for good.
- If it is held by someone: casts spell 1675 on itself; if it casts, 2500 ms.
- Otherwise: takes the fighters in line of another team or with state 1, who are not beside it, are on the same straight line
  (distance 666) and whom the caster can hit with 1674 (full casting check). Removes those already on the list
  of the barrel itself. If any remain, casts 1674 at the first and keeps it in the list. Then decrements the count.

**Blocked:** the "hold" effect does not exist in the server (no state 1, no field for who holds); spells
1674 and 1675 are not in the data (the search in the data finds nothing); the straight-line rule and the direction rule between two cells
are not confirmed. Not ported.

## 25. Rule pending items (round 26, no code)

- Rule of the cell around (GA version, §22): pending; no code.
- Rule of enemy around (used by the monster of AI 100, phase 0): pending.
- Rule of walking around (§21): not ported; depends on the two pending items above.
- Phase 6 of AI 3 (`far_from_foes` for AI 3): tried in stage and reverted. The test did not isolate the phase: by the
  `monster_turn`, AI 3 already walks to range or beside the target before, and the comparison with AI 2 gave the same
  result. Without the exact order of phases 4 and 5 of AI 3, phase 6 stays pending.

## 26. Harvesting (S13): blocked in round 27

Pending: the server rule for `GA500` on an interactive object and what it sends (`GA0;501`, `GKK0`, `OAKO`, `IQ`).
The client rule is in `ESPECIFICACOES/28-colheita.md`. A harvesting server with skill 6, wheat 100 and
quantity 2 was written and **discarded** because it was an invented rule. Nothing in the repository.

## 27. AI 1 (round 1 of the 25/11 round, complete rules)

This section **replaces §2** where the two differ (see "Corrections" below).

**Step and count.** The AI has a phase number (`flag`, starts at 0) and a count (`count`, initial value 4 for
AI 1). Each step: if the count is at zero, the monster cannot play or the fight is over, the turn ends. Otherwise it runs the
current phase, adds 1 to the phase and takes 1 from the count; if the count reaches zero, the turn ends. The phase that an action records
is valid for the next step, and so is the recorded count: it is **reset**, not only consumed.

**The phases** (phase 0 has no action: it is the first step, idle):
- **Phase 1, buff.** Only with AP > 0. Builds the buff list (below): uses the high-priority one; if it is empty, the low-priority one.
  Executes the first item. If the item cast a spell, it stores the target and the spell and records count 4 with
  phase 0 (the next step again falls into phase 1). If the item was a walk, it records the same. If the list has no item that
  executes, nothing is recorded and the phase goes to 2.
- **Phase 2, attack.** Only with AP > 0. Builds the attack list and uses **only the high-priority one**, never the low-priority one.
  Executes the first item. If it cast an attack: if the target is empty or of the same team, it sets the `friend` flag; stores
  target and spell; records count 3 with phase 1 (the next step again falls into phase 2). If there is no item, the phase goes to 3.
- **Phase 3, walk.** Does not record a new phase: walks to the nearest enemy (below). Afterwards there is no more phase; the remaining steps
  do nothing and the count ends.

**Repeated casting (the stored target).** Before the phase, if there is a stored target with a cell, the monster tries to cast the
same spell on this same cell. The steps are not spent: the phase and the count go back to what they were before. If the
launch is accepted, the target stays stored and the next pass repeats. If it is refused, the target is forgotten and the turn
goes on normally. If the stored target no longer has a cell, it is forgotten without trying. The launch is accepted when the casting
rule itself accepts it (AP, wait, limit per turn and per target, range, line when the spell requires it).

**Buff list.** Candidates: the living, non-hidden allies, **including the monster itself**, each with the shortest path from the monster and the
ally-buff spells (type 1) that the monster can cast on it. Order of the candidates: by path length, smallest first
(no path counts as 999).
- High priority: for each candidate and each spell, if the full casting check passes on the candidate's cell, a cast item enters. A range 0
  spell on the monster itself enters **at the start** of the list (inserted at the front); the others enter at the end,
  in the candidates' order.
- Low priority (only if the high is empty): for each candidate and spell that the casting rule accepts (rule of casting) and
  for which walking without executing (check only) finds a path, a walk item enters and then a cast item.

**Attack list.** Candidates: the living, non-hidden allies (including the monster) and the living, non-hidden
enemies; each with the shortest path and the attack spells (type 0) that the caster can cast on
its cell. Order: by path length (no path, 999). High priority: for each candidate (skipped if `friend` is on and it is of the monster's team),
for each spell, if the map distance to it is **1** and the casting check
in full passes, an attack enters at its cell. The low-priority list exists in the game, but phase 2
does not use it; for that reason it is not port it.

**Phase 3, walk (no spell).** Target: the nearest living enemy, with summons counting (already ported in
`nearest_foe`). It walks only if: it has MP; the target is not stuck to it; and there is a path to the target's cell. It walks along the path
by the shortest route until the MP is spent. Without a spell there is no "first cell from which it casts": the stop is only the MP (and what the path
allows: see pending items). Without a path, it does not walk.

**Corrections to §2 (what the review changed):**
- §2 said the attack cast happens in the next step. **Wrong:** the attack action casts already in the step, and only
  the repetition on the same target happens in the next step.
- §2 said the limit is 3 to 4 steps. The count is reset at each buff (4) and each attack (3); what really stops the
  monster is the lack of AP, of range or of wait, not the count.
- §2 said the `friend` flag is "permanent in the fight". Not confirmed: it is a field of AI 1 itself. If AI 1 is created
  once per turn, the flag is valid only for the turn. Pending below.
- §2 said the tie-break draw is not in the reference and deterministic. In the game the tie order comes from hash collections (see
  pending items): there is no rule to copy; the choice stays deterministic and is marked.

**Pending items of this section (not ported or choices without confirmation):**
1. **Spell type (resolved in stage of the stage: §28, `feiticos-tipos.txt`).** The game's rule separates the spells
   by type: 0 attack, 1 ally buff, 2 enemy buff, 3 heal, 4 teleport, 5 trap; summon is effect
   181. The `feiticos.txt` does not carry the type. Without it, AI 1 does not separate the lists. Deducing the type from the effects (as
   stage did) is out by the project's rule. Path: an optional field or type file generated by the owner
   of the data, in the way of the `ia` field of `monstros.txt`.
2. Order of the monster's spells: the game uses a map of the monster's spells; the step order was not confirmed.
3. Tie order between candidates: the game builds the candidates in a hash set (no defined order) and the team in a
   map. The tie follows the order of the fighter list.
4. The full casting check with a null spell (phase 3): not confirmed. It is assumed false, because without a spell nothing
   can be cast, and that is what lets phase 3 walk to the target.
5. Path to an occupied target: the game makes the path to the target's cell; it has not confirmed whether the path stops beside the
   target or enters it. Not in the reference: the path stops beside it (as `walk_monster`).
6. Confirm whether an AI 1 is born per turn (the `friend` lasts the turn) and the initial `count` 4.
7. `stop` state (AP and MP at zero: 1000 ms wait and end): not ported as a state; in the simulation it comes to the same,
   because without AP or MP no phase acts.
8. Waits (`time`): not ported; the order comes from the action messages.
9. Repetitions without count: there is no cap in the game; they stop by AP, wait and the limit per turn. The port keeps without a cap; a zero-cost spell
   that repeated without stopping would be a loop, and that was not seen (no zero-cost spell was checked).

## 28. Spell type in our data (round 1 of the 25/11 round, late)

File `feiticos-tipos.txt`, which the table generator writes next to `feiticos.txt`. One line per spell:
`feitico:tipo`. The type is the game's type field (0 attack, 1 ally buff, 2 enemy buff, 3 heal,
4 teleport, 5 trap). The type belongs to the spell, not to the level: the game keeps one value per spell.

Reading (optional; without the file, no spell has a type and no AI 1 list gets any):
- empty lines and those starting with `#` are ignored;
- a line with two fields; spell and type are numbers; the type fits in 8 bits;
- a spell that does not appear in `feiticos.txt` at any level is refused with the line number (as the target, in stage
  2);
- the same spell on two lines is refused with the number of the second;
- a type outside 0 to 5 is kept as it comes, but no AI list uses that value.

Not in this section: the assembly of the AI 1 lists, the order of the monster's spells (pending 2 of §27) and
the choice of AI. No new game rule: the file only carries to the program a datum that the generator already reads from the
game's spell table.

## 29. The new AI 1, by the lists by type (round 2 of the 25/11 round, late)

Base: §27 (steps, phases, repetition, lists) and §28 (types). Nothing beyond what §27 describes; where §27 asks, what
follows is the choice, marked.

**Lists by type.** Buff = the monster's spells of type 1; attack = type 0. A spell without a line in `feiticos-tipos.txt`
does not enter any list. The order of the spells is the monster's (`f.spells`, not in the reference; pending 2 of §27).

**Candidates.** Buff: the living fighters of the monster's team (it included). Attack: all the living, in the order of the
fighter list, allies and enemies together (pending 3: the tie follows this list). In both: stable order by the shortest path
from the monster (the monster itself is 0; no path, 999). The path is the fight's (`find_path`, with the other fighters as
obstacles and the candidate's cell free).

**Buff list.** High: for each candidate and each type 1 spell, if the range (`reach_ok`) and the casting rule
(`monster_may_launch`, which includes AP, wait and limits) pass on the candidate's cell, a cast item enters. Range
0 on the monster itself enters at the start of the list. Low (only if the high is empty): for each candidate and spell that the
casting rule accepts and for which there is a path to the candidate with AP and MP, a walk item enters. The buff list
does not put a buff on one who already has it (the choice, see below): the game does not filter, and the rule that would do so (the full casting
check) was not confirmed. If it does not refuse, the filter goes.

**Attack list (high only).** For each candidate (skipped if it is of the monster's team and the `friend` flag is on),
for each type 0 spell with the map distance to it equal to 1 and with range and casting rule: an item enters.

**Steps.** Phase and count start at 0 and 4 (AI 1 starts with 4). Each step: if there is still a stored target, tries to
repeat the same cast on the same cell; accepted, the step spends no phase or count and the repetition goes on; refused,
the target is forgotten and the step goes on normally. Then runs the phase:
- phase 0: idle;
- phase 1 (buff, only with AP): the first item of the list. Cast, stores target and spell, count 4, phase 0. Walked, the same
  without storing a target. Without an item, the phase goes to 2;
- phase 2 (attack, only with AP): the first item of the high list. Cast: `friend` flag set if the cell was empty
  or was of the team; stores target and spell; count 3, phase 1. Without an item, the phase goes to 3;
- phase 3 (walk): walks to the nearest living enemy (`nearest_foe`), until beside it or spending the MP. Does not
  record a new phase. Afterwards, the remaining steps do nothing.
Each step adds 1 to the phase and takes 1 from the count; when the count reaches zero: the turn ends.

**The choices and cap.** (a) The `friend` lasts only the turn, and so does the stored target (pending 6 of §27: the game may
keep the state from one turn to the next; without confirmation, it is not keep it). (b) Repetition of a zero-cost spell is not
done (without that the loop would be infinite). (c) As buffs do not filter and zero-cost spells do not spend AP, a turn has
a cap of 64 steps; it is the technical guard, not a game rule, and it stays in the pending items. (d) The cast of an item uses the
same function as the other paths (`launch_at`, extracted from `cast_without_moving`): AP, failure, critical, the effect by the
targets rule (`apply_spell`), the wait.
(e) A buff is not put again on one who already carries it, neither in the list nor in the repetition (`carries_at`). Pending: check
the full casting check in the game; if it does not refuse, the filter goes and the tests `ia_1_buffs_itself...` change.

**Outside the new AI 1:** the long-range damage cast (`monster_spell`, the walk to the range of the grade's damage spell)
is not AI 1's under §27: AI 1 only does adjacent attack and walking to the nearest enemy. AIs 2 and 3 and the monster of AI 102 stay as
they are (`is_buff_level` continues in them). Fight tests that asserted these the AI 1 choices are adapted and
say so in the note of the stage.

## 30. Cleanup of our AI 1 choices (25/11 round, round 1 of round 2)

Author's rule: only the Dofus Retro rule; what the game does not do goes. This section reviews choices (a) to (e) of §29.

- **(e) Buff on one who already carries it: goes.** The game does not filter: the high list puts the spell on every candidate that passes
  the full casting check, without checking whether a buff is already present. It has not confirmed whether that check refuses; as far as
  is known, the game does not refuse. The filter went out of the list and of the repetition (`carries_at` removed). Effect: a range 0 buff
  repeats while the AP pays (6 AP with a 2 AP buff: 3 buffs on the monster itself). Tests adapted:
  `ia_1_buffs_itself_before_it_acts_and_repeats_the_buff_while_the_ap_pays`, `ia_1_buffs_an_ally_in_range...` (3 buffs
  on the ally), `ia_1_buffs_itself_first_and_repeats_the_buff_while_the_ap_pays` (no attack: the AP ends on the buffs).
- **Repetition of zero-cost spell: the AP guard went out.** Author's request: depend on the step budget. By §27,
  the repetition **does not spend count** in the game: the count only falls in the phases. So, for a zero-cost spell with no other
  limit, the 4 steps do not end the turn; the game would repeat without end. Only the cap of 64 stops it. This is the divergence the
  author needs to see: the stage kept the cap as the only brake, and the test
  `ia_1_repeats_a_zero_ap_buff_until_the_loop_guard_stops_it` asserts 63 casts (the first step is phase 0,
  idle). Pending: confirm in the game the limit of casts per turn (full casting check and rule
  of casting), to see whether there is any real limit for that case.
- **Cap of 64 steps: stays, as a loop guard.** It counts all iterations, repetitions included. It is not a game rule.
  The 4 steps **do not** reach the cap in the repetition cases (see above), so the cap is only a guard, not the budget.
- **`friend` signal and stored target only in the turn: to check.** The AI's selection rule has not yet been confirmed in the game.
  The current behaviour is kept; marked "to check", not "not in the reference as a rule".

Tests: 589 pass (588 + 1 new).

## 31. AI 2 (round 2 of round 2, rules only: code in the next round)

**Step.** Runs the phase, then adds 1 to the phase, then schedules the count drop with a wait. Same as AI 1 (§27).
Repeating an action undoes the step: phase and count stay as they were. The stop by zero AP and MP (`stop`, 1000 ms)
continues without porting (pending 7 of §27).

**Lists by type.** Not by effect: attack = type 0; ally buff = type 1; enemy buff = type 2; heal =
type 3; teleport = type 4; trap = type 5; summon = the spell that has effect 181. The type list comes from
`feiticos-tipos.txt` (§28); the summon still asks for effect 181 of the spell itself, which the data already carries.

**Phases of AI 2 (phase 0 is idle: it is the first step; the initial count is 7).** Phase 1 is the first step with an action;
the one numbered 7 has no action, so the step does nothing.

| Phase | Action | Only with | List | After (phase, count) |
|---|---|---|---|---|
| 1 | summon | AP > 0 | high; if empty, low | (0, 7) if it acted |
| 2 | buff | AP > 0 | high; if empty, low | (1, 6); stores the target if it was an attack |
| 3 | attack | AP > 0 | **high only** | (2, 5); stores the target |
| 4 | heal | AP > 0 | high; if empty, low | (3, 4); stores the target if it was an attack |
| 5 | attack | AP > 0 **or** MP > 0 | high; if empty, low | (4, 3); stores the target |
| 6 | enemy (below) | nothing | — | (5, 2) only if there is still MP after walking |

Differences from AI 1 (§27): AI 2 has summon, heal and phase 6 (enemy) phases; attack phase 3 does not use a
low list; phase 5 uses a low list when AP is zero and MP is not; and the count is reset with one value per phase (7, 6, 5, 4, 3, 2),
not with 4 and 3. Whoever has neither AP nor MP in phases 1 to 5 does nothing, and the count goes on the same.

**Repetition (`last`).** Stored for attack, buff, heal and attack (phases 2 to 5), never for summon nor phase 6.
In the next step, if there is a stored target with a cell, the game tries to cast again on the same cell. Accepted: the target stays
stored, phase and count do not change. Refused: the target is forgotten and this step does nothing more (phase and count also
do not change; the right phase runs in the next step). That is, as in AI 1, the repetition does not spend count; a zero-cost spell
with no other limit would repeat without end in the game. The guard of §30 (step cap) is not in the reference.

**Phase 6 (enemy).** Target: the nearest living enemy (with summons). In this order, stopping at the first that acts:
1. Enemy buff: for each enemy in a set of fighters (see pending items) and each enemy buff spell
   (type 2): if the spell has effect 132, it skips the enemy when it has more than 2 ally buffs of the monster or at
   most 1 enemy buff (counts the buffs by the team of the caster). Otherwise, walks until the spell's range (with the
   spell): if it walked, stores (2, 3). Otherwise, tries to cast on it: if it cast, stores (0, 5).
2. Trap: without traps (type 5), does nothing. Chooses a free cell around the target, outside the cells around
   the caster and outside the target's cell. The game chooses the cell by draw; the code would choose deterministically,
   marked as not in the reference. Casts the trap on it: if it cast, stores (2, 2).
3. Walks to the target (without spell) with MP > 0; walked and still has MP: stores (5, 2).

**Map for the code (for the next stage).** The current chain of `monster_turn` (`summon_step`, `monster_buff`,
`cast_without_moving`, `monster_heal`, `monster_spell` and the walk-to-range step) is not in the reference, not the game's: it goes out
whole when the new AI 2 comes in. AI 3 (§10) uses the same chain, and the phase 6 of AI 3 comes after (§14, §20). The
`ia1_turn` serves as a model: phase, count, stored target and repetition are the same.

**Pending items (not confirmed or without a defined rule; none of this was invented).**
1. Which fighters enter the enemy-buff set (living? summons? order?). Pending.
2. Effect 132: what it is and why the spell carries it. Pending: the rule of phase 6 depends on it.
3. Count of buffs and team of whoever cast the buff (the `Buff` has `caster`? check).
4. Free cell around (non-GA version) and maximum cell for teleport (pending 3 of §27): the summon (phase 1)
   and the attack's teleport (effect 4) depend on them.
5. Straight-line rule (line of sight of the attack with effect 6, phases 3 and 5): check whether it is the `sight_between`.
6. Attack: the range 0 spell attack only if the distance is 1 and the full casting check passes (not in the reference
   `ia1_attack_items` already does this); the special case of summons against summons (model 676) does not yet match
   anything of not in the reference.
7. Casting return (0 is success?) and full casting check with an empty cell (phases 2 and 5): check against
   the casting rule.
8. Draw of the trap cell: the choice when the code comes in.
9. Waits (1250 and others): not ported; the order comes from the action messages.

No game rule invented in this section: only rules and map. Tests: 589, no code change.

## 32. The new AI 2, by the six game phases (round 3, round 1)

Base: §31 (phases, counts, repetition, phase 6), §8 (attack without moving), §9 (summon) and §29 (buff lists and the
repetition of AI 1). No new rule in this section: what §31 left open stays out, as pending. AI 2
no longer uses the old chain (`summon_step`, `monster_buff`, `cast_without_moving`, `monster_heal`); AI 3 keeps using it
until its stage (§33).

**Step.** Starts with phase 0 (idle) and count 7. Each step: if there is a stored target with a cell, tries to repeat the same
cast on that cell (only in phases 2 to 5). Accepted, the step spends no phase or count. Refused, the target is forgotten
and the step ends without running a phase (phase and count stay as they were). Otherwise runs phase number k:
- if it acted, records phase k-1 and count 8-k: after adding 1 to the phase and dropping 1 from the count, phase k runs again
  in the next step (that is what the table in §31 says);
- if it did not act, the phase just advances.
After the step, the count drops 1; zero, the turn ends. The count has no cap on repetitions: the step cap
(`IA1_STEP_CAP`, 64) stays as a loop guard, as in AI 1 (§30).

**Phases (`ia2_turn`).**
1. **Summon.** Only with AP > 0. One summon by the summon step (`summon_step`, which now returns whether it acted). Targets:
   living enemies by the shortest path (§9; before it was grid distance, corrected in this section). If it acted, records (0, 7).
2. **Buff.** Only with AP > 0. Buff list same as AI 1's (§29): high, otherwise low. If it acted, records the target and the spell,
   (1, 6).
3. **Attack without moving (high only).** Only with AP > 0. Targets: living enemies by the shortest path (§8). For each one, the
   type 0 spells that reach the cell where the monster is and fit the AP and the casting rule (`may_cast_at`).
   If it acted, records the target and the spell, (2, 5).
4. **Heal: out.** Pending (below). This phase does not act, and the phase advances.
5. **Attack (high, otherwise low).** With AP > 0 or MP > 0. High: the same as phase 3. Without high, low: for each enemy and
   type 0 spell, if the casting rule passes and there is a path to a cell from which the spell reaches, walks and then casts
   (§8). If it acted, records the target and the spell, (4, 3).
6. **Walk to the nearest enemy.** Only with MP > 0. Target: the nearest living enemy (`nearest_foe`, with
   summons). Walks until beside it or spending the MP (`move_near`). If it walked and MP still remains, records (5, 2): the
   phase 6 runs again. Enemy buff and trap, which come before the walk in the game, stay out (pending).

**The choices (marked).**
- Summon cell: the game chooses a free cell at random (§22: the order of directions is drawn). The code choose the
  first valid cell in that fixed order. It is the choice, not a game rule.
- Tie of targets: the order of the fighter list (as in §29, pending 3).
- The `friend` signal does not enter AI 2: the attack rule (§8) does not cite it. It stays as pending.
- The teleport (effect 4) and the line attack (effect 6) of the attack without moving are not ported (§8).

**Out of AI 2 in this section (pending, not invented).**
1. Heal (phase 4): §31 says "high list, otherwise low, spell of type 3", but the candidates and the order of the heal
   rule were not noted. Without them, phase 4 does not act. Next step: confirm the heal rule of AI 2.
2. Enemy buff (effect 132, phase 6): depends on the fighter set and on effect 132 (§31, pending 1 and 2),
   not confirmed.
3. Trap (type 5, phase 6): no traps in the data, and the choice of cell is drawn in the game.
4. Waits (`time`) and the `stop` state: not ported (§31, pending 7 and 9).

**Behaviour change.** AI 2 stops healing and casting the damage spell without moving through the old chain; it now
follows the phases above. The old heal spell (effect 108) is no longer chosen by AI 2: it was the choice (§6).

**Tests.** Fight-level by phase: summon (one at a time, by the path), buff, attack without moving before the heal of anyone,
attack with walking, walk to the nearest with repetition of phase 6 while MP remains. Old AI 2 tests that asserted the heal and the old chain
are adapted and say so in the note of the stage.

## 33. The new AI 3, by the six game phases (round 3, round 2)

This section confirms §10 (phases 1 to 5 the same as AI 2's), closes pending 4 of §25 (phases 4 and 5) and phase 6, which
§10 left out.

**Step and repetition.** Same as §32, with one more reading: the repetition first records phase-1 and count+1 (undoes the
step) and only then tries the cast. Accepted, the step is undone and the target stays stored. Refused, the target is
forgotten and the step ends without running a phase. The count starts at 7.

**Phases 1 to 5.** The same as AI 2's (§32): summon (0, 7), buff (1, 6), attack without moving only with the high (2, 5), heal
(3, 4), attack high-or-low with AP or MP (4, 3). The recording of the target applies to every cast: in the game, only the action of
casting records; walking does not record. The heal stays out, by the same pending as §32 (candidates and order of the heal rule).

**Phase 6 (different from AI 2).** Target: the nearest living enemy, with summons.
- With a target: first the enemy buff and the trap, which stay out (pending 1 to 3 of §31 and the choice of the trap cell,
  drawn in the game). If neither of them acts and there is MP, **walks away** (rule of §14, `far_from_foes`, one step at a time,
  at most MP). If it walked and MP remains, records (5, 2).
- No target: walks away, which does nothing, since without an enemy the count of §14 gives zero.
The wait of 1250 ms (and 1000 ms without a target) is not ported, as in all of §31.

**Difference that matters:** AI 2 of §32 goes to the nearest enemy in phase 6; AI 3 moves away from it. That is why
AI 3 reuses the same loop as AI 2, with the phase 6 of retreat.

**The choices and what is out (marked).**
- Phase 4 (heal) out, as in AI 2. Pending: confirm the heal rule (one stage just for that).
- Enemy buff and trap out (§31, pending 1 to 3 and 8).
- Waits (1250, 1000 ms) not ported.

**Cleanup this section does.** With AI 3 in the new loop, the old chain of `monster_turn` (`monster_buff`,
`cast_without_moving`, `monster_heal`, `monster_spell`, the retreat and the walk of the chain) no longer has anyone who calls it, and goes out.
`summon_step` stays, since it is phase 1 of the new loop. The tests that asserted the old chain are adapted and say so
in the note of the stage.

**Tests.** Fight-level: AI 3 attacks without moving before any other step; phase 6 of AI 3 moves away from the enemy
(distance grows) and that of AI 2 approaches. The heal test of the previous stage now asserts that AI 3 also does not heal
(phase 4 is out for both): it is an adaptation, stated in the note of the stage.

## 34. The monster of AI 102 by the lists by type (round 3, round 3)

Base: §18 (rule of the monster of AI 102), §15 (rule of healing with a limit and heal influence) and §28 (types).

**What changes.** The choice of the spells of the monster of AI 102 stops guessing from the effect and follows the type in the data:
- **Ally buff** (phase 0): only type 1 spells (ally buff), in the monster's order, the first one that the AP
  pays and that the ally does not yet carry. Before: `is_buff_level`, a guess from the effects (duration and no damage,
  heal or summon).
- **Heal** (phases 1 and 2, `best_heal` and the rule of healing with a limit): only type 3 spells (heal). The order among them
  follows the influence of §15 (`heal_influence`), and a spell whose influence is zero (an effect that is not pure heal, by the
  rule of §15) stays out. Before: "all effects are heal (108)".

**What does not change.** Count of 4 per turn, `flag` and `stop` in the fighter, the escape of phase 3 (§18). The choice of which buff
among the type 1 ones (the first) stays not in the reference and marked as the doubt of §18: the game chooses by the best buff, which is not
confirmed. The cell and the range are those of `monster_may_launch` and `reach_ok`.

**Spell without a type.** Without a line in `feiticos-tipos.txt`, the spell does not enter any list of the monster of AI 102: the monster of AI 102
does not cast it nor heal with it. This follows the rule of §28.

**Cleanup.** `is_buff_level` loses its last production use (the monster of AI 102). If there is no more call, it goes out together with the
classification test by effect (`a_buff_level_is_a_timed_effect...`), which asserted the guess; the type test of the
monster of AI 102 covers its place.

**Tests.** Monster of AI 102 with types: buffs the ally with a type 1 spell and not with one of a similar effect of another type; heals
with a type 3 spell and not with an effect 108 spell without a type. Heal tests of the rule of healing with a limit get type 3 in the
table (the old guess went out). Fight tests of the monster of AI 102 receive the types in the table.

## 35. The phase 4 (heal) of AI 2 and AI 3 (round 4, round 1)

This section closes pending 1 of §32 and the phase 4 that §33 left out.

**Who is a candidate.** The fighters of the monster's team, living and not hidden, and the monster itself enters (it is in the
team). Only those below maximum life enter (`pdv * 100 / pdvMax < 100`, with integer division).

**Order of the candidates.** The game sorts by the length of the shortest path (A*) from the monster to the candidate; the monster
itself has a path of length zero and comes first. Tie: the order of the game's set, which is not deterministic; the code
use the order of the fighter list (by id), marked as the choice.

**Spells.** Those of type 3 (heal, §28 and §34), in the monster's order.

**High list (with AP > 0).** For each candidate, in order, each heal spell that the monster can cast on it now
(the full casting check = range, AP and the casting rule of §17). A range 0 spell cast on the monster itself
goes to the start of the list; the others go to the end.

**Low list (only if the high is empty).** For each candidate, in order, each heal spell that the casting rule
accepts on the candidate's cell and that a walk brings into range: the walk and then the cast (walk to range, without the
count of §17). It is the same assembly as phase 5 (§32), with type 3 in place of type 0.

**Effect on the phase.** Phase 4 acts with AP > 0. If it acts, it records (3, 4) (phase 3, count 4). It does not record a target: the game stores the
target only for attack and buff (§31, repetition). If it does not act, the phase advances, as in the others.

**The choices (marked).** Tie of candidates (order by id). The "hidden" rule does not exist in the fighter:
every living fighter counts as visible until there is the field (pending). The buff of the heal after the walk stays as in phase 5.

**Repetition (found when testing).** Like phase 1 (summon), the heal repeats while the ally is wounded and the AP pays:
the step that heals records (3, 4), and phase 4 runs again in the next step. With 6 AP and a 2 AP spell, there are three heals.
This follows the structure of the game (the list is rebuilt at each step); it is not a choice of not in the reference.

**Tests (fight-level).** (a) AI 2 and AI 3 heal the wounded ally in range until the AP ends (20 to 50); (b) the wounded monster
heals itself and life never goes above the maximum (55 to 60); (c) a full ally is not a candidate and the wounded one receives the heal,
the full monster does not change; (d) a wounded ally 5 cells away with 6 MP: walks and heals in the same turn. (e) The tests of §33
that asserted "no heal" were adapted (stated in the note of the stage).

## 36. The `friend` signal in the attack rule of AI 2 and AI 3 (round 4, round 2: rules only)

This section closes item 2 of the stage list.

**Result: the attack rule has no `friend` signal.** Targets are the living enemies (hidden included) and, only for the
monster of model 676, the enemy summons. There is no ally as a target, so AI 2 and AI 3 already attack only enemies,
as in `ia2_reach_items`. No code change.

**Differences that the rule shows (and that stay as pending, not changed in this section):**
1. Order of the targets: the shortest path plus the monster's MP value when the target is hidden. The `path_length`
   adds nothing. For AI 2 and AI 3 the hidden one does not exist in the fighter (pending of §35); it stays for when the field
   exists.
2. Hidden target: the enemy list includes hidden ones; the `ia1_ranked` does not know what is hidden, so it counts all.
3. Model 676 (summon against summon): the game swaps the target list. The `ia2_reach_items` does not yet have that
   swap (it was already pending in §31, item 6). It needs the monster's model in the data.
4. Range 0 spell (maximum range zero): the game casts it only at distance 1 and from the monster's own cell (full casting
   check on the monster's cell). The `may_cast_at` tests the target's cell with range 0 up to 0, which never
   passes for an enemy at distance 1. This is a difference of range rule: it stays as pending for the stage on
   range-0 spells (not done here).
5. Spells with effect 6 (line) and 4 (teleport) are not ported in the targets of AI 2 and 3 (§31, item 5).

**The `friend` that exists in the code is AI 1's** (`ia1_turn`, §29). §27 says the signal is permanent in the fight;
§29 recorded that not in the reference is per turn and marked "to check". It stays as pending (see the list of "For the next
stage"): the duration (turn or fight) has not yet been confirmed. The rule itself is not the invention, but the project's rule
requires leaving the uncertain part out when there is no confirmation.

## 37. The summon cell is drawn among the free ones (round 4, round 3)

Base: §9 (the rule of summon) and §22 (the rule of free cell around draws the order of directions and returns the first
free and walkable cell in fight).

**What the game does.** For each enemy, in path order, and each summon spell that the casting rule accepts on the
target:
- the anchor cell is the monster's cell, if the spell's maximum range is 1 or less; otherwise, the enemy's cell;
- the summon cell is the first free and walkable one around the anchor, in drawn order. In practice, each free cell
  has the same chance: it is a uniform draw among the free cells around the anchor;
- the cell drawn still passes the full casting check (range and AP from the monster). If it does not pass, that
  enemy-spell pair gives no item, and the list goes on to the next pair.
- the items of range 1 or less enter at the start of the list; the others at the end. The first item is the one that runs.

**What changes in the code.** Today `summon_step` chooses the first valid cell in a fixed order of the 8 directions. It goes to:
1. assemble the item list in the game's order (`summon_items`): enemy in path order, spell of effect 181 that
   `monster_may_launch` and the range accept on the enemy's cell, anchor as above;
2. draw the cell among the free ones around the anchor with a seeded draw (`spells::pick`, a uniform choice;
   the seed is an implementation detail, marked as not in the reference) and require `may_cast_at` on the drawn cell;
3. use the first valid item; an item without a summon effect (failure or critical without 181) follows the loop as before.

**Free** means: within the fight grid and walkable, without a living fighter, and different from the monster's own cell.

**The choices (marked).** The seed of the draw (it is the only point where the game draws with its own random; the
result with the same seed is fixed). The order of enemies with equal path follows the order by cell, as before.

**Tests.** (a) With a range 2 to 3 spell and a hero at distance 4 from the monster, the cells that come out in 300 turns
(different turn numbers) are exactly the free ones around the hero that are in range; none outside the range
comes out, and all the valid ones come out. (b) An occupied cell never comes out. (c) The existing summon tests stay green.

## 38. The best buff of the monster of AI 102 by influence (round 4, round 4)

This section confirms the rule of the best buff and that of the influence of effects. There is no other form of the rule of the average value of the dice.

**Best buff.** Starts with influence -1500000. Goes through the monster's spells (the game's map order, not confirmed:
the order is that of the monster's spell list, marked). For each one, computes the influence; keeps the spell if the
current influence is less than its own (strict: the first with the greatest influence wins) **and** it is of type 1.

**Influence of a spell (`ss` is the spell, `C` who casts, `T` the target).** Sum over the spell's effects. The value
`inf` of each effect is:
- 5: 500 x half; 77 and 84: 1500 x half; 89: 200 x half; 91 to 95: 150 x half; 96 to 100: 100 x half; 101: 1000 x half;
- 106: -900; 111: -1000 x half; 121: -100 x half; 127: 1000 x half; 128: -1000 x half; 131: 300 x half; 132: 2000;
- 138: -50 x half; 150: -2000; 168 and 169: 1000 x half; 210 to 214: -300 x half; 215 to 219: 300 x half;
- 265: does not stop and falls into the case 765 (the 265 branch would compute -250 x half, but 765 then puts -1000): it is **-1000**;
- 765: -1000; 786: -1000; any other effect: 0.
Afterwards, if `C` and `T` are of the same team, subtracts `inf`; otherwise adds. The total is the influence.

**Average value of the dice (jet).** With the jet `<des>d<faces>+<add>`: `(1 + faces) / 2 * des + add` (integer division before the
product). If the jet does not read, it is 0 (the game returns 0). The `Dice` has `count`, `faces` and `add`.

**Marked assumption.** The code uses the jet field of `feiticos.txt` (the sixth field of the effect, e.g. `0d0+0`) as the game's jet.
With `0d0+0` the half is worth 0: the influence is 0 for the effect, and the tie leaves the first type 1 (as before). This
assumption was not checked in the loading of the spell effects; it stays as pending.

**What changes for the monster of AI 102 (phase 0, §18 and §34).** The choice among the type 1 buffs that pass the filters (AP pays,
the ally does not yet carry the spell, range and casting rule) becomes the one with the greatest influence, by the rule of the best
buff above. The filters remain not in the reference (the game chooses among all type 1 and then tries to cast; the fallback path is
not confirmed). The heal of §15 does not change: the heal influence is still not in the reference (average of min and max), pending.

**Tests.** (a) Unit: 96 with jet `0d0+1` (half 1) is worth 100 for an ally and -100 for the own team; 265 is worth -1000
with any jet; the half of `2d6+1` is 7; an unreadable jet is worth 0. (b) monster of AI 102 with two buffs: the first in order (132, -2000
on the ally) and the one with the greatest influence (96 with `0d0+1`, -100): it chooses the second. (c) The tests of the monster of AI 102 of §34 stay green.

## 39. The monster of AI 100 (AI 100) and the monster of AI 107 (AI 107) in this round: blocked (round 4, round 5, no code)

In this section there was no new rule for the monster of AI 100: §23 already says what the game does, and what blocks the full port remains the
same. So as not to repeat the error of stage (code that had unconfirmed rules), nothing was ported.

**Blocks, in the order they appear in the step of the monster of AI 100:**
1. Phases 1 to 3: the best spell for the target (AI 110 to 121 version) not confirmed. Without it, the choice of the damage spell has no
   rule (the first that fits was the error of stage).
2. Phase 0 with an enemy around the cell: the rule of walking around, which depends on the rule of the cell around (§22, not
   confirmed) and on the rule of enemy around (not confirmed).
3. Phase -1 (model 1108) and the self buff: the rule of self buff not confirmed in this section.
4. Nearest ally and nearest enemy: not confirmed; the rule of the ally's summon stays open.
5. Initial `count` and the limit of casts per target (field of the spell that the `feiticos.txt` does not carry).

**What is already settled and can be used when the code comes:** the 1-in-3 draw for the ally (when there is no target,
at the start of the step; otherwise the enemy), `flag++` at every step with a target, the rule "target becomes enemy" by the ally, and the
stop with AP and MP at zero (§23).

**monster of AI 107 (AI 107).** Depends on the summon effects of the monster of AI 107, not confirmed in this section; stays pending (§24).

**Pending for the next stage:** confirm the best spell for the target (AI 110 to 121 version), the rule of self buff, that of
nearest ally and enemy, and the rules of enemy around and of cell around (see §22).

## 40. The "ours" in `fight/` that are game rules (round 4, round 6)

List of the comments with the origin mark used in the code, in `crates/game-server/src/fight/` (33 marks), with the class of each one.
None was switched off in this section: the current behaviour is what the fight tests cover, and switching it off without the rule
would change the whole AI. It stays recorded as pending; whoever takes the stage decides each item.

| Line (approx.) | What it is | Class | State |
|---|---|---|---|
| 1973 | AI 1, second decision: allies are never hit (`friend` mode not ported) | game rule | pending: §27 and §29 (friend) |
| 1447 | "hidden" state (not confirmed) | game rule | pending |
| 1820 | order of the fighters by id, not by life (the game uses a map) | order that changes the choice | pending |
| 1833 | tie of the nearest target by the lowest id | order | pending (§13) |
| 1900 and 2836 | heal influence by the average of min and max (the game uses the jet, §42) | game rule (heal influence) | pending: the dice average rule now confirmed (§38), but with the jet `0d0+0` of the heal the half is worth 0; check the jet of 108 before switching |
| 2467 | AI 1 state is valid only for the turn | game rule | pending (§27, pending 6) |
| 2658 | filters of the buff of the monster of AI 102 (AP, ally without the buff, range) | the filters; the game's fallback not confirmed | pending (§38) |
| 2700 | range without line of sight in the monster of AI 102 | game rule | pending |
| 1426 | `setCurPm` only for the caster | game rule | pending |
| 1503 and 1504 | duration of an effect and gain message | game rule (duration) and message | pending |
| 1279 | direction between two cells | geometry | pending (doubts of spec 43) |
| 2859 | order of the entry checks into the fight | game rule | pending |
| 143 | start-of-turn buff data for the list | format | implementation |
| 345, 687, 1597, 1656 | messages, sheet format and armour | implementation or pending | pending for armour (265) |
| 63, 2373, 2576, 3813 | step cap, loop, zero time | implementation | not a rule |
| 2751, 2727 | diagonals, edge, walking cell | geometry and implementation | pending together with §43 |
| 2040, 1978 | summon cell: seeded draw | implementation of the draw (§37) | done in this section |
| 2338 | tie of heal candidates | order | pending (game set order) |
| 9, 1924 | value table and best heal | implementation and heal choice | pending (heal of §35 and §15) |

**A rule error to fix before everything (found when reviewing the attack rule, §36).** The range 0 (maximum range zero)
of the attacks of AI 2 and AI 3 is not cast from the monster's cell, as the game does; the `may_cast_at` tests the
enemy's cell with range 0 up to 0, which never passes at distance 1. Fixed in stage (§41).

## 41. Range 0 of AI 2 and AI 3: cast from the monster's own cell (round 5, round 1)

**Rule confirmed in this section** (attack rule of AI 2 and AI 3). For each enemy target and each spell that has no
effect 6 nor 4 (the line and teleport branches are not ported in this section), the range 0 block is this:

1. if the maximum range is zero, the distance between the monster's cell and the target's cell is computed;
2. if that distance is exactly 1 **and** the full casting check passes with the monster's own cell as the target, an attack whose cell is the monster's
   enters the high-priority list, and the loop goes to the next spell;
3. otherwise, it falls to the common test: the full casting check on the target's cell. With range 0 this only passes for the
   monster itself, so a target at another cell does not enter by this path.

**Rule that stays:** a range 0 spell against an enemy is only cast when the enemy is stuck to the monster, and the
cast is made from the monster's cell. There is no range 0 cast against an enemy at distance 2 or
more.

**Not in the reference (before this section):** `may_cast_at` tested the target's cell with range 0, which never passes for an enemy
stuck (distance 1). So the range 0 spell was never cast against an enemy.

**How it is in the code:** a function `attack_cell` decides the cast cell of an attack item. For range 0 against a
target that is not the monster itself: if the distance is 1 and the casting check passes from the monster's cell, the
cell is the monster's; otherwise, there is no cell (the item does not enter). For the other cases the target's cell applies, as before. The list
of attack of AI 2 and AI 3 (`ia2_reach_items`) and the execution (`Ia1Item::Cast`) use the same function, so what enters the
list is what is cast.

**Does not change:** AI 1 does not generate range 0 items against an enemy (its range tests the target's cell), so its execution
stays the same. The range 0 buffs on itself do not change.

**Pending of this section:**
- The definition of the full casting check and of "can be cast" is not confirmed. The range 0 check
  follows the attack rule (§36); the AP and limit check follows `monster_may_launch`, as before.
- Spells with effect 6 (line) and 4 (teleport) stay out of the list of AI 2 and AI 3 (§31, item 5).

## 42. Monster of AI 100 (AI 100), heal jet and traps: rules of round 5, round 2 (no code)

No new code: the three parts still missing depend on rules not yet confirmed.

**Monster of AI 100, confirmed pieces.**
- The influence of a damage spell: effects 91 to 100 are worth 500 x half of the jet; 101 is worth 1000 x maximum of the jet; 168 is worth
  1500 x maximum; 950 is worth 2500; any other effect is worth the half of the jet (without the fixed weight). The sum is the
  influence of the spell. Different from the buff influence (§38): here there is no sign per team, and effects 101 and 168 use the maximum.
- The best spell for the target (AI 110 to 121 version): only type 0 spell that passes the full casting check up to the
  target's cell. It chooses the best combination of up to three damage spells within the AP. Point to note: when the
  combination wins, the game stores the first spell of the outer loop, not the one of the combination. Copy that exactly, with a
  note, when the code comes.
- Nearest ally (with summon rule): living ally, not hidden, different from who asks; a summon enters only if
  who asks is a summon. It is not the same as the `nearest_friend_no_summon` (which always excludes summons): a difference to
  fix in the monster of AI 100, not before.
- Nearest enemy: living enemy, not hidden, of another team; a summon enters with the flag. Distance by the path, with
  tie-break of the first of the list (strict `<`).
- Self buff: for the monster, goes through the mob's spells and chooses the type 1 of greatest influence that passes the full
  casting check from itself (target: `T`). Strict `>`, starts at -1500000 and does not require a
  positive influence. The collector (who sees the guild's spells) is not the case yet.

**Monster of AI 100, not yet confirmed.**
1. Limit of casts per target (spell field): the data does not carry it; without it the rule "another enemy around" has no
   way to run. Pending.
2. Rule of enemy around and rule of cell around (GA version): pending; see §43.
3. The full casting check: the definition is not confirmed (see §41). Without it, phases 1 to 3 use the
   check (`reach_ok` and `monster_may_launch`) and this stays as a marked assumption.

**Heal jet (item 4 of stage): wrong formula, switch postponed.**
- The game computes the heal influence with 100 times the average value of the effect's jet. The jet is the sixth field of the effect
  (`value` is the first field, `turns` the fourth, `chance` the fifth, `jet` the sixth; default `"0d0+0"`).
- The `heal_influence` uses `(min + max) / 2`, which is not the jet. It is wrong by the game's rule.
- It is not switch now: by what is in §35 and §38, the jet of the heal spells in the data is `0d0+0`, and the switch would zero
  the influence of all heals, and with it `best_heal` (which requires influence > 0). First, it is necessary to check in the generated
  data the jet of effect 108 (the sixth field). Pending, with this note.
- `Dice::range` and `middle_jet` (formula `(1 + faces) / 2 * count + add`) match the rule of the dice average value. An effect
  without data uses the first value (`value`), as the game does; this is already not in the reference.

**Traps and glyphs.** See §43 (`43-efeitos-de-feitico.md`, section "Traps and glyphs") for the placement, the trigger
and the display.

**Pending of this section, in order.**
1. Confirm the rule of enemy around and that of cell around (GA version).
2. Confirm the full casting check and that of "can be cast".
3. Limit of casts per target: where it sits in the spell data.
4. Check the jet of effect 108 in the generated data before switching `heal_influence`.
5. Confirm the trap trigger on movement and the rest of the glyph rules.

## 43. Cell-around rule (GA version) ported (round 6, round 1)

Rule confirmed in this section.

Body, in the own words: starts with distance 1000 and cell equal to the start; a null forbidden-list becomes an empty list.
Goes through the eight directions `a` to `h`, in that order, with the neighbouring cell in the direction (fight mode). A cell `c` counts only if:
it exists; `dis < dist`, where `dis` is the distance from `endCell` to `c`; it is walkable in fight; it has no fighter; and it is not in the
forbidden ones. When it counts, it stores `dist` and `cellID`. At the end it returns -1 if `cellID == startCell`, otherwise `cellID`. There is no
draw: a tie stays with the first direction in the a-h order, because the comparison is strict.

Not in the reference: `Fight::nearest_cell_around_ga` in `fight/`, with the grid passed as a parameter (as `nearest_foe`). It uses
`Grid::neighbor(c, d, true)` with `d` = the letter's index (a=0 ... h=7), which already returns -1 for the even directions in fight (the
letters a, c, e, g), and `Grid::walkable(c, true)`. Forbidden becomes a slice of cell ids.

Deliberate difference: the game removes the dead from the cell; the code keep the fighter with `life` zero in the list, so the cell only counts as
occupied with life above zero. The same as `nearest_foe` already does.

Pending items of this section:
1. Rule of enemy around (called inside the function that checks each step of the path in fight; §23 says the monster of AI 100
   also uses it): not confirmed. Until it is, nothing of it is ported. The note "first living enemy around, by id"
   does not match any Rust function the code found (`nearest_foe` sorts by distance); the note stays as it is
   until the rule is confirmed.
2. No caller of the cell-around rule exists yet (the rule of walking around of the monster of AI 100, §21/§25), so it comes in
   with `#[allow(dead_code)]` and fight tests.

## 44. Nearest ally, with the summon rule (round 6, round 2)

Rule confirmed in this section:
- counts the `f` if: it is not dead; `f` is not a summon, or who asks is a summon; `f` is not hidden; `f` is not who asks;
  and `f` has the same team as who asks;
- the distance is the path's; the first of smallest distance wins (strict comparison, `d < dist`), so the tie stays
  with whoever comes first in the game's fighter list.

Difference from the rule of §13 (not in the reference, `nearest_friend_no_summon`): that one always excludes summons; this one only excludes
summons when who asks is not a summon. That is why the `nearest_friend_no_summon` stays as it is (it is the right one for the
monster of AI 102) and the new rule goes into another function.

Not in the reference: `Fight::nearest_friend` in `fight/`, with `summoner.is_some` as "is a summon", `life > 0` as "is not
dead", `team` as the team. There is no hidden fighter in the game, so that condition does not enter. Tie: the game uses the
order of the fighter list; the order is that of the `fighters` vector, and it is not know whether the two match. So the tie
keeps the first of the vector, and the note stays pending (below).

Pending:
1. The order of the game's fighter list against that of the `fighters` vector: it only affects a tie. Not confirmed.
2. No caller yet: the monster of AI 100 (AI 100) comes later, with `#[allow(dead_code)]`.

## 45. Monster of AI 100 (AI 100): full rule, no code (round 6, round 3)

Rule confirmed in this section. The code does not come in this section because the pieces it calls do not exist on the side.
The order of the logic, in the game:

- Constructor: if the monster's model is 1108, `flag = -1`; otherwise `flag = 0`.
- Step only if it is not stopped, can play and has a count greater than 0. `friend` = nearest ally (§44); `enemy` =
  nearest enemy (with summons). If there is no target: with `friend` not null and a draw from 1 to 3 giving 1 (one chance
  in three), the target is `friend`; otherwise it is `enemy`.
- No target: walks away (§14), and that gives the time.
- With a target, by the `flag`:
  - `-1`: self buff; if there is a spell, the "can be cast" rule on its own cell and the cast works, time 1500.
  - `0`: stores the cell. If the rule of enemy around finds an enemy, walks around, time 1500. Otherwise, if the rule of
    walking beside walks, time 1500. Otherwise, if it did not leave the cell, time 0 and, if `friend` exists and the distance between the cell
    and the ally is more than 1, the target becomes `enemy`, `count = 4` and `flag = -1`.
  - `1`, `2`, `3`: the best spell for the target (AI 110 to 121 version) with the list of the mob's spells. If the spell exists and the
    cast works: if the limit per target is 1, lists the enemies around (version without summons), removes the target from the
    list if it is in it, and draws one of the remaining as target (uniform); if the list is empty, the target becomes `friend`
    when it was `enemy`, otherwise `enemy`. Then `count = 4`, `flag = -1`. If the limit per target is not 1: `count = 4`,
    `flag = -1`, null target, time 1000. If the spell does not come out and the walk beside walks, time 2000; otherwise `stop = true`,
    time 1000.
- After the phase: `flag++`. With AP and MP at zero, `stop = true`, time 1000. Finally, the count drops.

Two points for the port, with the rule of not inventing:
1. State without phase: after phase 3, `flag` goes from 3 and reaches 4. No phase acts with 4, so the AI only does `flag++` and
   discounts `count` each turn. This path also comes out when the walk beside walks (phases 1 to 3 without casting),
   because in that branch `flag` does not return to -1. It is worth copying like this, with a note.
2. In phase 0 the distance comparison uses the distance between two cells, not the distance between fighters (§44 uses the
   second). It has not confirmed whether the two give the same number for neighbouring cells; copy what is confirmed.

Blocks (each one without code today):
- Rule of enemy around: not confirmed (§43, pending 1). It appears in phases 0 and 1 to 3, in both forms (with and without
  summons).
- Rule of walking around: depends on that of enemy around and on that of cell around (this one already ported in §43).
- Walking away: not ported (the helper of §14 exists, with no caller).
- Best spell for the target (AI 110 to 121 version, §39): not ported.
- Self buff: confirmed only in part.
- Limit of casts per target: the `per_target` (`spells.rs`, field read from `feiticos-alvos.txt`) is the candidate. Not
  confirmed that it is the same number as the game's; `fight/` already uses it as the per-target limit. It stays pending to confirm the
  mapping.

**Heal jet (item 4, §42): not switched, pending on the data.** In this section the code checked what there is: `spells.rs` reads the sixth
field of the effect as `Dice` (`Dice::parse`, `draw` by the seed); the rule of the dice average value (§38) exists. The generated
data (`feiticos.txt`, with the line of each spell) is not in this repository; the generator is external. The fight tests
use `108,10,10,0,100,0d0+0`, and only one test uses data with a jet (`1d1+5`). That is, the `0d0+0` there is comes from a fixture.
Switching `heal_influence` to `100 × middle_jet` with the current data zeroes the influence of every heal and, with it, `best_heal`
(which requires influence above zero). So the switch stays pending until the real jet of effect 108 is checked in the
generated `feiticos.txt`.

## 46. Damage influence, best spell for the target and self buff: confirmed rules (round 7, round 1, no code)

Confirmed in this section. There is no change in Rust.

**Damage influence (`getInfluence`, to check).** Without the fight as an argument, it returns 0. Sums per effect: ids 91 to 100
are worth 500 times the average jet; 101 is worth 1000 times the maximum jet; 168 is worth 1500 times the maximum jet; 950 is worth 2500 fixed;
any other id is worth the average jet. That table is different from §38's (the effects table in `fight/`, `effect_influence`). Do not confuse the two.

**Best spell for the target (AI 110 to 121 version), damage spell.**
- Only considers type 0 spells (damage). Without the fight, returns null.
- A spell enters if the full casting check accepts and the influence is not zero.
- The first chosen is the one with the greatest influence. Then, for each of the others, the code tries to add a second and a
  third spell within the monster's AP, and updates the maximum without changing the returned spell.
- **Copy point (written as the game does):** the return is always the first spell (`ss = SS`), even when the sum with a
  second or third one wins. Spells 2 and 3 only change the maximum value, not what comes out.
- **AP detail:** `usedPA[1]` only receives the cost of the second spell when the sum with it wins. The third is checked
  with `PA - usedPA[0] - usedPA[1]`, so, if the second did not win, it is checked with `usedPA[1] = 0`. Copy like this.

**Self or ally buff (the self buff).**
- Collector branch: goes through the guild's spells. Out of scope, because it is not have a collector; it stays in the list of left-out items.
- Monster branch: goes through the monster's spells. For each type 1 spell, computes the influence (§38, `buff_influence`)
  and requires the full casting check (the target's cell, with `-1`). The cut is strict (`infl < inf`), so a tie
  keeps the first.
- The initial value is -1500000, so a spell of negative influence can still be chosen in the monster branch. Only the
  collector branch requires influence above zero.

**Blocks (no code):**
1. The full casting check: it is the function that decides whether the spell can be cast from the given cell. It was not located
   in the functions file; next stage: search the fight file, as item 2 of the queue asks.
2. Maximum jet and average value of the dice (used by the damage influence): there is the average (`middle_jet`, §38). Missing: confirm the
   maximum jet in the `Dice` before porting the maximum part.
3. Rule of enemy around: still not confirmed. The fight part and the traps part still need to be seen.
4. Collector (self buff branch): left out, no collector in the game.

**Decision for the next stage:** port the damage influence as a pure function (table above), with a unit test of the
five branches, if the maximum jet can be confirmed in the data. The best spell for the target and the self buff stay for later,
after the full casting check.

## 47. Full casting check: rule confirmed, no code (round 7, round 2)

Confirmed in this section. The function was not in the functions file; it lives in the fight file. Signature: who casts,
the spell, the cell and the target cell (with -1 for "the cell itself").

Order of the checks, in the own words (the monster's path; the player's class branches are left out, see below):
1. No current fight: false.
2. The casting cell is the target cell, or the caster's own cell if the target cell is -1 or less.
3. Null spell: false. Fighter whose turn it is different from the caster: false.
4. With a cell: if the spell has effect 400 and there is a trap on the cell, false.
5. States: false if the spell has a state invalid for the caster, or if it does not have the needed state.
6. AP cost. If the current AP is less, false.
7. Null cell: false.
8. Line: false if the two cells are not on the same line (parameters `'z'` and 70).
9. Sight: for spell 67, checks the line of sight from the neighbouring cell in the direction of the target; otherwise, if the spell requires
   line of sight and there is no line of sight between the cells, false.
10. Range: distance between the cells; maximum and minimum range of the spell. In the monster branch, if the range can be
    modified, adds the caster's effect 117 to the maximum; if the maximum becomes less than the minimum, the maximum becomes minimum + 1
    (strict comparison). Then, maximum less than minimum makes maximum = minimum, which can no longer fire after the previous line.
    (The class branch uses a non-strict comparison and is left out.) If the distance falls outside the interval, false.
11. Cooldown: false if the spell is not yet ready.
12. Limit per turn: false if `limit - casts_made <= 0` and `limit > 0`.
13. Special kraken state: false if it does not pass.
14. Limit per target: the spell's limit against the casts made on the first fighter's cell. True if
    `limit - made > 0` or if `limit <= 0`. A limit of zero or negative means no limit.

**Player class branches (left out):** fighter type 1 with class objects (values 281, 282, 285, 288, 289, 290,
291). The monsters have no class objects, so this port covers only the monster. The spell image messages
are only for the player; the boolean return is what the monster uses.

**Mapping to the code (for the next stage):**
- Range: `spell_range` already does step 10 with the range effect (`RANGE`). The same as the game for the monster, with the
  difference of the comparison of the class branch, which does not apply.
- Line and sight: `SpellLevel` has `line_only` and `sight` (`spells.rs`). The line function of the grid has not been checked yet.
- Cooldown, limit per turn and per target: `launches`, `per_turn` and `per_target` in `fight/`. The `launches` is the count of
  casts of this fight.
- States and kraken check: it is not have them. They stay out, and the pending list records this.

**Blocks for the port of the damage influence, of the best spell for the target and of the self buff (§46):**
1. Maximum jet: not yet confirmed (confirmed later, §48). Without it, the damage influence does not come out whole (effects
   101 and 168 use the maximum jet).
2. States and krakens: it is not have them. They stay out of the port, listed.
3. Line of sight and straight-line rule: check whether the grid has the same rule before saying that steps 8 and 9
   are the same.

## 48. Damage influence ported (round 7, round 3)

Rule of the maximum and average jet confirmed in this section (see §46). Result:
- `getMaxJet(jet)` = `des` times `faces`, plus `add`. Without the special case of `0d0` (that case is only for the draw of the jet).
- The middle of the die = `(1 + faces) / 2 * des + add`, the same as the `middle_jet` (§38).

Port, in the own words, `get_influence(effects)` in `fight/`, per effect, sums:
- ids 91 to 100: 500 times the average jet;
- id 101: 1000 times the maximum jet;
- id 168: 1500 times the maximum jet;
- id 950: 2500 fixed;
- any other id: the average jet.

Effect without jet data (`dice` null) is worth 0 in both jets, as already in §38. Pure function, no draw.

**Out of this port:** in the game, the influence returns 0 without the fight as an argument. Here the function receives only the effects, so
that branch does not exist.

**Not wired yet:** no caller. The best spell for the target (§46) and the self buff (§46) are still blocked on the side of the full
casting check (states and krakens, §47). So `get_influence` comes in with `#[allow(dead_code)]`
and unit tests, like `nearest_cell_around_ga` in §43.

**Tests:** five branches (91 to 100, 101, 168, 950, default) plus a case with an effect without data.

## 55. The `friend` signal of AI 1: what the game does and how long it lasts (round c, round 1)

Rule confirmed in this section.

**What the game does with `friend`:**
- `friend` is a field of AI 1 itself, starts false, and is the only signal that phase 2 keeps between steps.
- In phase 2 the attack list is rebuilt at each step with the current value of `friend`. With it on, the random attack rule
  skips the fighters of the monster's team, both in the high list and in the low one.
- After an attack is executed, `friend` turns on if the target is null or of the same team as the monster. In practice the attack list
  only has fighters, so the null target does not enter, and `friend` turns on when the monster hits an ally.
- The repetition of the stored target does not look at `friend`: while the cast is accepted, it repeats on the ally. AI 1 tries the
  stored cast before any phase.

**How long it lasts.** At each AI selection call, the game creates a new AI 1, with phase 0 and count 4, and schedules the
step with 250 ms. So `friend`, `last`, the phase and the count belong to one object only, and that object lives once per
selection call. The code conclude that the state lasts the monster's turn, and not the fight. Partial: the selection call in the fight
(one per turn of the monster) is not confirmed; the drawing above is what is seen in the selection. It stays as pending 1 (§58).

**What was already in the code.** `ia1_turn` stores `friend` in the turn (the same as the game), and
`ia1_attack_items(…, friend)` skips the allies with `friend` on, so the rule was already ported. There was an orphan comment in `fight/` (before `summon_step`)
saying that "allies are never hit (the friend mode is not ported)".
It described a function that went out with the new AI 1; it was removed in this section, with no effect on the behaviour.

**Detail difference, not in the reference and with no effect today.** The game tests the null target with the first fighter of the cell, alive or
dead. The test checks only the living. The attack list never has a dead target, so the result is the same.

**Tests of this section:** `ia_1_friend_flag_skips_allies_in_its_attack_list` (with `friend` false the list has the ally
and the enemy, with `friend` on only the enemy; both at 1 cell from the monster). No existing test changed.

## 60. Line spell (effect 6) in phase 3 of AI 2 and AI 3 (round 8, round 1)

**Rule of the line branch (already confirmed in §41; only the line branch).** A spell enters the monster's attack list by
two filters of the assembly. The first: if the spell has exactly one effect 6, it only enters when the monster's path to the
enemy has more steps than the current MP, that is, when the enemy is outside walking range. The second: the spell has
to pass the casting rule with the enemy's cell (AP, wait, limit per turn and per target). In the assembly, the line branch
tests the straight-line rule (monster's cell, enemy's cell and maximum range); if it passes, the attack action on the enemy's cell
enters the high-priority list at the start, in front of the others. The line branch does not call the
full casting check.

**Not in the reference (before this section):** `ia2_reach_items` only looked at type 0 with `attack_cell`; a line spell never entered the
attack list without moving, nor in phase 3 of AI 2 and AI 3.

**How it is now:** for each enemy and each type 0 spell with exactly one effect 6:

1. the monster's path to the enemy must have more steps than the current MP (no path, it does not enter: the game would give size -1);
2. the enemy's cell is on the same straight line from the monster's cell (`sight::straight_direction`, the four diagonals) and the
   distance is at most the level's maximum range. This is the reading of the straight-line rule, which has not been confirmed in the
   game (see pending items);
3. `monster_may_launch` on the enemy's cell, and `may_cast_at` on the same cell (the range, the sight and the line check of §62).
   Passing, the list gets the attack on the enemy's cell. As the execution (`ia1_do`) tests `may_cast_at` on the same cell, what is in the
   list is what is cast.

The position in the list follows the start: each line attack enters in front of those already listed.

**Does not change:** AI 1 (attack list of §29 and §30) and the range 0 attack of §41. The line spell that is not on the
straight line stays out.

**Pending of this section:**
- The game's straight-line rule is not confirmed; the one used is not in the reference (the four diagonals and the maximum range). Check when
  it is confirmed.
- The position at the start is confirmed, but the order among the enemies follows `ia1_ranked`, not the game's (which breaks ties
  in another way when there are equal paths).

## 61. Teleport (effect 4) in phase 3 of AI 2 and AI 3 (round 8, round 2)

**Rule of the teleport (same file).** A spell with exactly one effect 4 enters the assembly with no other path test beyond the casting rule
with the enemy's cell. The assembly of the teleport branch only acts when the monster's path to the enemy has more steps than the current MP.
In that case the destination cell is the one of the maximum-cell rule for teleport, and the action enters the high-priority list at the end
if the casting rule passes with that cell.

**Maximum cell for teleport (game rule).** Without the enemy's cell next to the monster's, it takes the A* path from the
monster to the enemy, goes through the path's cells while the index is less than the distance, and keeps the last cell
without a fighter and different from the enemy's cell. Returns that cell, or -1 when there is no path or no free cell (also
-1 when the distance is less than 1 or the enemy's cell is adjacent). Since the game's path includes the monster's own cell
(which holds the monster, and so does not count), the count applies only to the path cells that come after the first,
up to the distance-th one.

**Not in the reference (before this section):** teleport did not enter the attack list of AI 2 and AI 3.

**How it is now:** for each enemy and each type 0 spell with exactly one effect 4, with the path to the enemy greater than the
current MP:

1. `tp_cell` computes the cell as the game does (maximum-cell rule for teleport): the first `maxPO - 1` cells of the path
   (not counting the monster's), the last free and different from the enemy's; without a cell, the item does not enter;
2. `monster_may_launch` on the cell, and `may_cast_at` on the cell (the range and the sight of §62 also hold here: the cell is at
   at most `maxPO` from the monster, but the minimum range may exclude it; this is not in the reference, so that the list and the execution match);
3. the item is `Ia1Item::TeleportCast` with the cell. It enters the attack list at the end (`addLast`). The execution (`ia1_do`)
   tests `may_cast_at` again and casts on the stored cell. The repetition of phase 3 stores the spell and the cell, like the common attack.

**Does not change:** AI 1's teleport (outside the list of AI 2 and AI 3 and outside §29).

**Pending of this section:**
- Does the game's A* path treat the fighters as obstacles? Only the use was confirmed; the path uses `occupied`, as the
  rest of the module.
- Whether the teleport fits when the cell is outside the minimum range: the game does not test the range here; the test checks it, for
  consistency with the execution. Pending to check in the game.

## 62. Spell 67 and the spell's straight line (messages 1173 and 1174), for the monster's choice (round 8, round 3)

**Rule confirmed.** The full casting check (the place of the casting checks in the game) is not confirmed,
not even in this section (see §41 and §43). What there is from §43 is the refusal order of the character: straight line (message 1173), spell 67
without sight from the neighbouring cell of the caster (message 1174), sight (message 1174), range (message 1171). These checks
apply to the character in `Fight::cast`, but the monster's choice (`may_cast_at`) did not have them: a monster could choose
a line spell off the straight line, or a spell 67 whose sight the rule would refuse. That is pending 2 of §43 and 1 of §43
for 67.

**How it is now:** the straight-line check and the one for 67 become a single function (`direction_rules`), in the same order. `Fight::cast` uses it
for the character (same messages 1173 and 1174), and `may_cast_at` uses it for the monster. The check for 67 only acts when the
target is in one of the four diagonals (`sight::straight_direction`), as before: without a straight line, the "target's direction" is not
defined for us, and it is not invent it.

**Pending of this section:**
- Direction of 67 off the straight line: the game uses the direction between two cells, which has not been confirmed. Without it, 67 off the line
  is checked neither for the character nor for the monster.
- Message 1174 is only checked when the neighbouring cell exists on the map; a neighbour off the map is not handled separately.

## 63. Tests of this round (round 8)

- `a_line_spell_on_a_foe_out_of_walking_reach_is_listed_and_launched_from_the_foe_cell`: monster with the effect 6 spell two cells from the hero, in line, with MP 0:
  the attack is in the list and is cast; spends the AP.
- `a_line_spell_is_not_listed_while_the_foe_is_within_walking_reach`: with MP 2 (the path has 2 steps), it does not enter.
- `a_line_spell_off_the_diagonals_is_not_listed`: cell off the diagonals, does not enter.
- `a_teleport_is_listed_on_the_cell_next_to_the_foe_and_lands_there`: monster three cells away, in line; the teleport enters
  with the cell next to the hero (the last free one of the path within range) and takes the monster to it.
- `a_teleport_is_not_listed_for_a_foe_next_to_the_monster`: no destination cell, no teleport.
- `a_monster_does_not_choose_a_line_only_spell_off_a_diagonal`: spell with `line` 1 off the diagonal is not chosen; on the
  diagonal, it is (control).
- `a_monster_does_not_choose_spell_67_without_the_sight_from_its_neighbour`: with free sight, it enters; with the neighbouring cell
  blocked in the direction of the hero, it does not enter (control with the same cell free).

The tests use a grid with free sight (`free_sight`), because the default test grid blocks sight at some
points: a test without that care would pass for the wrong reason.

## 64. State at the end of this round (round 8)

Done: §60 (line, code and tests), §61 (teleport, code and tests), §62 (straight line and 67 for the monster, code and
tests). Pending: the straight-line rule and the direction of 67 off the line, not confirmed; the full casting check and
"can be cast" remain unconfirmed (see §41); the exact position of the game's A* path (§61).

### Addendum (round 8, round 4): full casting check (§47) compared with `may_cast_at`

Request from the coordination: check, point by point, the order of §47 against the monster's casting checks. Result:

| §47 step | not in the reference | situation |
|---|---|---|
| 1-3 (no fight, cell, null spell, turn) | there is always a cell and a spell | same for the monster |
| 4 (effect 400 and trap) | there is no trap in the fight | pending: without the trap data, the check is empty |
| 5 (states) | it is not have them | pending (§47, block 2) |
| 6 (AP) | `monster_may_launch` | same |
| 8 (line) | `direction_rules`, message 1173 | same (the line is not in the reference, see §60) |
| 9 (sight) | **difference**: the game treats 67 and common sight as branches of an if/else; 67 only does the neighbouring-cell check | corrected in this section |
| 10 (range) | `spell_range` | same (`max.max(min)`) |
| 11-12 (cooldown, per turn) | `on_cooldown`, `launches` | same |
| 13 (kraken) | it is not have it | pending |
| 14 (per target) | `monster_may_launch` with the fighter of the cell | same |

**Difference corrected (step 9).** Before, spell 67 with the sight signal on did the common sight (the caster's cell up to the target)
in addition to the neighbour check. The game does one or the other. As the sight signal of 67 in the data was not checked,
the rule is now this: the sight signal of 67 is turned off when reading `feiticos-alvos`, and the neighbour check
(`direction_rules`) is the only one for it. Effect: a 67 with sight on passes when the neighbour sees the target, even if the
middle cell between the caster and the target blocks the sight.

**Pending of this addendum:** the effect 400 (trap) and the states (step 5) and the kraken (step 13) stay out,
because the fight does not yet have traps or states; step 8 stays with the straight line (§60).

## 56. Order of the enemies by PDV: selection is by life, output follows the map's order (round c, round 2)

Rule confirmed in this section. Closes the doubt of §21: the return is a hash map, now decided by the game.

**What the rule does, step by step:**
1. The set of enemies is a hash map by id with the fighters of the fight who are alive, not hidden, different from who asks, and of
   another team. They enter in the order of the fighter list.
2. Selection: repeats while there are enemies in the map. At each step it goes through the map in its order and swaps the chosen one only when it
   finds a **strictly** lower PDV (`<`). So, on a PDV tie, the first one the map goes through wins. The chosen one goes
   to the output list and leaves the set.
3. Returns the output list, a hash map that received the chosen ones **in the order of selection** (increasing PDV).

**What the consumer sees.** The intent of the name is increasing PDV, but the return is a hash map. Whoever goes through the output
list (the loop of the rule of walking around and that of walking beside, §21) gets the order of the map itself: by bucket,
and within a bucket by the order of entry. The bucket is `hash & (capacity - 1)`, with `hash = h ^ (h >>> 16)` and `h` the id
as an integer (`Integer.hashCode`). The capacity starts at 16 and doubles when the number of entries passes 75% of it (12
entries fit in 16; the 13th leads to 32). Negative ids (the monsters, `FIRST_MONSTER_ID = -2000`) enter the same calculation.

Count with id -2000 (bucket 15 in capacity 16) and -2001 (bucket 0): the consumer sees -2001 before -2000, even if the one of
-2000 has the lower PDV. This is the game's observable order, and not the PDV's.

**The version so far** (`Fight::foes_low_life_first`, marked `dead_code`): sorts by (PDV, id). The intent of the name
is right for the selection, but the output is not the game's; and the comment said that the game uses "order by id", which only holds
for the consumer and not for the selection.

**Decision of this section (game rule, no draw):** port both parts. The selection is by PDV, with the tie going to the first
in the input map. The output follows the bucket order of the hash map with the capacity that the number of entries gives. The
calculation is deterministic and has no choice of not in the reference beyond reading the map in the entry order of the fighter list
(pending 3 of §27: the order of the teams in the game has not been checked; it stays).

**Limits that stay out of this section:**
- Bucket trees of the hash map (a bucket with 8 or more entries and capacity 64 or more) are not simulated. With the
  fighter counts one does not get there; it stays as pending 2 (§58).
- The hidden filter does not enter (the fight has no hidden ones, §57).
- No consumer uses `foes_low_life_first` yet: the rule of walking around is not ported. So the effect of this
  stage is only that of the test.

**Tests of this section:** `hash_bucket_order` with the ids -2000 and -2001 (buckets 15 and 0), with a case of 13 entries that leads to
capacity 32; and `foes_low_life_first` in the test fight with the two monsters, PDV 10 and 30: the selection puts the one with PDV 10
first, and the output puts -2001 before -2000 (the bucket order).

## 57. "Hidden" state as the AI's target: pending (round c, round 3, no code)

**Where the game tests hidden (rules of §27, §44 and §56).** The hidden state appears in four target filters:
- buff: candidates of the buff are the living, non-hidden allies (§27);
- random attack: candidates of the attack are the living, non-hidden allies and enemies (§27);
- enemy of lowest PDV: living, non-hidden enemies, of another team (§56);
- nearest ally and enemy (§44): living and non-hidden.

**Where the game puts the state.** Not confirmed. The effect that turns hidden on and off was not confirmed in this section, and the filters
above only show the use.

**What there is.** The fight has no hidden state: a search for "invisib" and "oculto" in `crates/retro-game` and in the
`crates/game-server/src/fight/` finds nothing, and the comment in `fight/` about the hidden state already says that it is not
read. So the game's hidden filters are not ported: none of the fighters can be hidden, and the empty filter
would be a rule of not in the reference, with no effect.

**Decision of this section.** Nothing ported. In the project's rule, the filter only comes in with the effect that sets it (the source of the
state change). Pending: confirm the effect that turns hidden on in the game, and only then decide the state and the filters. The target list
of AI 1 (§55, §29) and the order by PDV (§56) are already ready for the filter: when the state exists, the filter enters at the
same points.

## 58. Pending items of this round (c)

1. `friend` signal and stored target: the AI selection call in the fight (one per turn of the monster) is not confirmed. Today the
   state lasts the turn (§55); the check closes the doubt of pending 6 of §27.
2. Bucket trees of the hash map (bucket with 8 or more entries, capacity 64 or more): not simulated in `hash_bucket_order`
   (§56). It does not come up with the fighter counts today.
3. Order of the teams in the game for the tie of the enemy of lowest PDV and of the candidates of AI 1 (§27, pending 3): not
   checked; the order is that of the fighter list.
4. Hidden state: the effect that turns hidden on (§57).
5. The rule of walking around (§21): not yet ported; it is the first consumer of `foes_low_life_first`, and its order
   (§56) is already ready.
6. Filter of the random attack rule with a null target: the game tests the first fighter of the cell, alive or dead (§55);
   the test checks the living. No effect today.

## 59. Closing of round c (25/11/2026)

- Stage (§55): `friend` signal of AI 1 confirmed as already ported; orphan comment removed; new test.
- Stage (§56): order of the enemies by PDV: selection by PDV and output by the bucket order of the game's hash map
  (`hash_bucket_order`). The test `the_foes_come_lowest_life_first...` adapted (it asserted the output sorted by PDV, which the
  game does not give).
- Stage (§57): hidden state pending; no code.
- Tests: 612 in `cargo test --workspace` after the rebase of stage; 614 after stage (two new tests:
  `java_map_order_walks...` and `the_low_life_helper...`). A test of `retro-game/tests/character_windows.rs` (swap) failed
  once under load and passed in three consecutive re-runs; outside the area, not touched.

## 50. Self buff and best spell for the target, on top of `get_influence` (round 1)

Rules re-read in this section. Both depend on the full casting check (§47); in the code, the equivalent check is
`may_cast_at` (range, line of sight, AP, wait, limit per turn and per target), which already exists and was not
changed here.

**The self buff (monster branch, the only one ported).** Goes through the monster's spells in list order. Only a type 1 spell
that can be cast on the target's cell now enters. The influence is the buff one (`buff_influence`, with the sign by the team of
the caster and the target). The comparison is strict and starts at -1 500 000: a negative influence can still be chosen, and
among equals the first stays. The collector branch is left out (it is not have a collector).

**The best spell for the target (damage branch).** Only type 0, which can be cast on the target's cell and has a damage influence
different from zero. The outer loop and the two inner ones are copied as in the game, with the variables `Infl1`, `Infl2` and
`usedPA` in the same way. Two points copied on purpose:
1. The return is always the spell of the outer loop that changed the maximum (`ss = SS`), even when the best is a sum with a
   second or a third one. With a list in which the sum of two spells wins, the return can be the one of lower isolated influence.
   It is a game behaviour, not an error of not in the reference to fix.
2. The AP used stay as in the game: `usedPA[1]` only receives the cost of the second when the sum with it wins.

**Differences and assumptions, noted.**
- The monster's AP in the game is the model's AP. The code uses the fighter's `max_ap` (the model's AP at creation). I have not checked whether the two
  values are always equal; it is an assumption.
- The game's `launch` is the casting cell (-1 means the cell itself). In this port, the target is always given by its cell:
  the range and line check uses the target's cell, as the game does with the target's cell. For the buff branch, the
  game also checks the target's cell with `-1`; the casting itself comes out of the monster's cell. The same for range; the difference
  stays only in what `may_cast_at` sees as the casting.
- No production caller yet: the first is the monster of AI 100 (§45), which is blocked by the rule of enemy around (§51).
  So the two new functions have `#[allow(dead_code)]` with the reason, and `get_influence` too, because it is only reached by
  the best spell for the target.

**Planned tests (in this section).** `get_influence` in the five branches and the case without jet; `get_buff_spell` with the choice by the
greatest influence, the choice of a negative influence when it is the only one, and the spell without AP that is skipped;
`best_spell_for_target` with a single spell, with the sum of two, and the return rule of the outer loop (§50, point 1).

## 65. Monster of AI 102's buff by the game's rule: choice without our filters (round i, round 1)

**Rules re-read in this section:** the whole monster of AI 102, the best buff rule, the monster's casting rule and the final part of the
casting check (AP, cooldown, limit per turn and per target). The name of the function that contains that part
was not confirmed, so it is not the whole casting rule.

**Game rule, phase 0 (buff).**
- Best buff for the ally: goes through **all** the monster's spells, without an AP filter, range filter or buff-already-on-the-ally filter.
  Keeps the one of greatest influence among type 1, starting at -1500000 (strict: the first wins). If none is
  type 1, returns null.
- Then: the casting rule with the ally's cell. If false (including when the spell is null), the phase does nothing in this
  step. **There is no attempt with another buff**: the game does not fall to the second best.
- If it passes: walks until it can cast (§17). If it walked, `count = 4`, `flag = -1`. If it did not walk, casts on the ally and, with result
  0, waits. In any case the phase adds 1 after the step.

**Not in the reference, before this section.** `ia102_buff` filtered before choosing: buff AP, an ally that already carries the spell, and range
(`monster_may_launch`). Thus the monster of AI 102 switched to a weaker buff when the best did not fit, and stopped
buffing an ally that already had the best buff. None of these filters exists in the game at the point of choice.

**What changes in this section.**
- `ia102_buff` now chooses by the best buff rule: among the monster's type 1 spells, the one of greatest influence,
  without AP, without a buff already on the ally and without range. Only the influence (with the same team or not) decides.
- The step still goes through the casting checks that already exist (`move_to_cast` and `reaches_from`, which ask for AP and
  range). When the best buff does not fit, the step ends without casting anything and without switching buff. That is the game's rule above.
- The "ally already carries the buff" check leaves the choice. The game does not check it in the monster of AI 102 nor in the choice of the best buff.

**Checked again.** The same state machine and the same casting check before walking; the start at -1500000 and the lack of filters are the same.
Nothing differs from what was ported here.

**Pending (not ported).**
1. The casting rule (the full name and body) is not fully confirmed. The test remains the AP and the
   range. The game also checks cooldown and the limit of casts per turn and per target. These limits stay out until the
   confirmation.
2. The casting check of the fight (what it checks before casting, including whether a repeated buff is refused by the
   casting itself) is not confirmed. If the game refuses the repeated buff there, the monster of AI 102 does not repeat the buff for that reason; if
   it does not refuse, it repeats the buff each turn. In this section not in the reference stays without the filter, and it is not known which of the two happens.
3. Range without line of sight (mark "range without line of sight", §40, old 2700): the game checks sight in the monster's casting, and
   the `reach_ok` does not check it. It did not change in this section, because it depends on the fight's casting check
   (pending 2).

**Tests.**
- `the_ia102_buffs_its_ally_with_the_best_influence_not_the_first_buff` (§38): stays green, with the same choice.
- New: the best buff without AP is not swapped for a weaker one that fits; the monster of AI 102 casts nothing in that step.
- New: the ally that already carries the best buff still receives the choice (the game's rule); the fight test
  `a_ia102_buffs_its_hurt_ally...` stays green.

## 51. Enemy around: rule not confirmed, no code (round 2)

The rule appears in the reading of the monster of AI 100: the rule of enemy around a cell, with the flag of summons. The call is of
paths, so the expected place is the paths file. Places searched:
- Paths file: no declaration with that name in the windows read in stage and 7 (almost the whole file, §43 and the
  note of stage, step 4). In this section the gaps the note recorded were read.
  None has the function. Some loose lines, which the note of stage already said were few, stay unread.
- AI functions file: outside the index (§12) and outside the rule of self buff and the best spell for the target (§50).
- Formula file: only lines 71-143 were read (§48).
- Fight file: not swept for this name.

**Stop of this item (queue rule, item 2).** Without the name in the paths file, there is no port. Blocked by it are: the
rule of walking around (§21), phase 0 of the monster of AI 100, and the rule "other enemy around" of phases 1-3 (with the summon flag
turned off). Pending: find the declaration elsewhere (or confirm that it does not exist) before porting anything.

## 52. Traps and glyphs: pending items for the port (round 3, no code)

Goal of the queue: place a trap and trigger it when a fighter enters the zone, with the packages of §43. Not ported,
because these points are missing, and none can be closed with what there is:
1. **Placement effect.** The effect that places the trap, by the casting check (§47, step 4), is 400. `spells.rs` does not
   handle 400 (there is no constant or branch for it; type 5 of spell appears only in a comment). By the rule "only effect
   that `spells.rs` already reads", it does not enter. Pending: confirm the id 400 in the game (effect fields).
2. **Trap colour.** The colour comes from a server table (§43), which is not in the data. Pending.
3. **Zone geometry.** The trigger adds neighbours in the directions `b`, `d`, `f`, `h` (§43). The correspondence with the cell
   directions has not been checked. Pending.
4. **Trigger point.** The trigger comes after each movement step (§43, pending 5), and this point has not been confirmed.
   Without it there is no trigger to turn on.
5. **Glyph.** The glyph rule is confirmed only in part (§43); the trigger rule with spells 1072 and 1073 has not been confirmed.
6. **Clone caster.** The trap's effect is applied with a clone of the caster on the trap's cell (§43), and this depends on the
   application of effects in the fight, which is not ported.

No trap code in this section. The packages `999` (`GDZ+`, `GDZ-`, `GDC`) and `307` stay for the stage in which points 1 to 4
are closed.

## 53. Monster of AI 100 (AI 100): state at this stage (no new code)

- Ported in this section: the self buff rule (phase -1) and the best spell for the target rule (phases 1 to 3), in §50, with
  `#[allow(dead_code)]` because there is no production caller yet.
- Blocked: phase 0 and phases 1 to 3 by the rule of enemy around (§51); walking away (not ported); limit of casts per
  target (spell field: the game uses it to choose the target of the list, §45, and the `per_target` is only a
  candidate, not confirmed); and the full casting check without states and without krakens (§47).
- Without the monster of AI 100, the self buff rule and the best spell for the target rule have no caller; phase -1 and phases 1 to 3
  only come in when phase 0 and the target of the monster of AI 100 exist.

## 54. Closing of the stage (round 4, stop)

Rounds of this section: stage (§50, code and tests, on main); stage (§51, rule not confirmed, no code); stage
(§52, trap pending items, no code). The queue was done up to the point where each item has a closed and recorded block.
Stop by block, not by time: the next code stage depends on the rule of enemy around (§51) or on the points of
§52 that are open. The two queue items that depended on them (the monster of AI 100 and traps) have no possible port today.

## 66. Direction between two cells and edge: game rule (round i, round 2)

Checked in this section. Where the check differs from the earlier reading, the check holds. The line numbers below
are not cited: the rule is described in the own words.
- Cell path: neighbouring cell in the direction, direction between two cells, opposite direction, push in the two variants,
  straight line between two cells and direction between cells.
- Orthogonal projection: edge and coordinates.

**Game rule: letters and offsets.** The neighbouring cell gives, in fight, the letters `a` to `h` for `+1`, `+w`, `+2w-1`,
`+w-1`, `-1`, `-w`, `-(2w-1)`, `-w+1`. In fight, `a`, `c`, `e` and `g` (the straight ones) give -1. This is the same table as
`Grid::neighbor` with the indices 0 to 7. Checked with the coordinates of `Grid::x` and `Grid::y`: `b`, `d`, `f`, `h` are the
diagonals of index 1, 3, 5 and 7 in not in the reference.

**Game rule: direction between two cells.** In fight, tries `b`, `d`, `f`, `h`, in that order; in each one walks up to 65 cells
from `c1` and returns the first direction whose line passes through `c2`. If no line passes through `c2`, returns 0. That is:
it is the diagonal line that contains the target, not "the nearest diagonal". Outside those lines there is no direction.

**Game rule: push (5-argument variant).** The direction is the direction between two cells (origin, target); in the pull the
direction is the opposite. With direction 0, the neighbouring cell gives -1, which is not walkable, so the target does not move and the function returns a
negative value. A target off a diagonal line, therefore, is not pushed.

**Edge.** The edge rule (orthogonal projection) computes `y = (c % t) % w - c / t` (with `t = 2w-1`), `x = (c + y(w-1)) / w`,
and tests `x-y == 0`, `x+y == 2(w-1)`, `x-y == 2(h-1)` and `x+y == 0`. The `Grid::on_edge` does the same calculation, with the same
`y`. Checked: the edge is the same. Nothing to change in the edge.

**Not in the reference, before this section.** `diagonal_towards` (`fight/`) took the diagonal whose step most follows the vector between origin
and target, and always returned one. Thus it pushed (and pulled) a target that is not on a diagonal line of the origin, which the game
move. This is question 1 of §43, now answered by the check.

**What changes in this section.**
- `Fight::displace_target` (push and pull, effects 5 and 6) uses `sight::straight_direction` (crate `retro-game`), which is the
  same rule of direction between two cells for the fight: the diagonals `1, 3, 5, 7` in that order, 65 steps. Without a line, nothing
  moves and nothing is sent.
- `diagonal_towards` goes out (it had only this caller).

**Outside this section (pending).**
1. The direction between cells is another function: it always gives one of the four letters by the larger axis between the coordinates. It has no
   caller in the push. It was not ported; where the game uses it (not confirmed in this section), it stays to be confirmed.
2. The straight line between two cells uses the direction between two cells and walks up to `max` cells. The equivalent is
   `sight::straight_direction` plus the distance; the comparison with `max` was not checked in this section.
3. The `Function` functions that call the direction between two cells use the same rule; none is ported, so nothing changes in them.

**Tests.**
- Unit (`sight.rs`, crate `retro-game`): `straight_direction` finds each of the four diagonals at three cells;
  a cell off the lines (two steps in different diagonals) gives no direction; the same cell gives no direction.
- Fight: the push of a target off the origin's line does not move the target and does not send `GA;5`. The existing push and pull
  tests (diagonal) stay green.

## 67. "Turn" MP gain only for the caster (round i, round 3)

**Rule confirmed in this section.** `setCurPm` adds to the fight's MP; `canPlay` is a field of the fighter, turned on at the start of the turn and
off at the end. The MP effects are: the caster's own gain in the act, effect 115 and the other MP gains, and
effect 233, in a special-effects switch.

**Game rule.**
- MP gain with a buff (effects 115, 128 and the caster's total): only raises the turn's MP if `target == caster` and `canPlay`.
  Whoever is not the caster only receives the buff, and the MP rises in the next turn.
- Effect 233: adds the buff of 128 to the target and calls `setCurPm(1)` on the target **without** the `canPlay` check and without
  `target == caster`. It is an exception to the rule above, in the game. It is not ported (there is no 233 branch in `fight/`).

**Not in the reference.** `Fight::gain_mp` (`fight/`) raises the caster's MP in the act if `target == caster` and `is_active(caster)`. The
`is_active` is "it is his turn in the order", and the game uses the `canPlay` field; for the caster who casts on his turn, the two give the
same. The caster's death in the middle of the turn does not appear in the test of `is_active` (not in the reference); he does not cast dead, so the case
does not occur through the flow. Conclusion: the "caster only" marker is the game's rule for 128 and 115, and not in the reference already follows it.
Nothing changes in the production code.

**Pending.**
1. Effect 233: stays out (not ported). When it is ported, the exception (without the `canPlay` check nor the `caster` one) has to
   come in with its own test.
2. The game's `canPlay` is a field (turned on at the start and off at the end of the turn); not in the reference is the fight's order. There is no
   known case where they differ for the caster; the end of turn of someone who dies was not checked.

**Tests.**
- `an_mp_gain_on_oneself_is_a_buff_and_raises_the_mp_of_the_turn_at_once` (already existed, stays green).
- New: an MP gain given to an ally (`target != caster`) does not raise the ally's MP in the act; the ally only gets the buff.

## 75. Enemy-around rule ported, and confirmed (round 1)

**Finding.** The rule is in the paths part of the check, in a passage that the earlier readings did not cover. §51
said that it did not exist in the file; that was wrong. The pending item of §51 and §43 is closed by this section.

**What the game does, in the own words.** It looks only at the four directions `b`, `d`, `f` and `h`, in that order. In each one it takes the
neighbour of the cell; if the neighbour exists and has a fighter (the first of the cell), it keeps that fighter when it is of the same
fight, is not hidden and is of a team different from the fighter whose turn it is. With the null flag on, it returns null when the list
is empty or when it has four enemies; without the flag, it returns the list (which may be empty). A null map returns an empty list.

**Mapping to the code.** The directions `b`, `d`, `f`, `h` are the indices 1, 3, 5 and 7 of `Grid::neighbor` (`+w`,
`+w-1`, `-w`, `-w+1`), the same arithmetic of the neighbouring cell. The `fight` flag of the call is `false`, but only these four letters
are used, and they do not depend on it. Not in the reference: a cell has at most one living fighter; so the "first fighter of the cell"
is the only living fighter on that cell. There is no hidden fighter in the fight, so that filter does not come in. The team is that of the
monster that plays.

**Port.** `enemy_fighter_around(grid, cell, team, return_null) -> Option<Vec<i64>>` in `fight/`, with the tests of the stage.
The function is read-only, with no draw.

**Pending of this piece:** none on the data side. The order of the list (b, d, f, h) matters for the random choice of §77
(the target drawn among the remaining enemies), and so it is fixed.

## 76. Walking-around rule ported (round 1)

Rule checked in this section. Caller: phase 0 of the monster of AI 100 (§77).

**Order of the game.**
1. No fight, no `F`, no `T`, no map or no cell: does nothing. MP of `F` zero or less: does nothing.
2. If `F` is already next to `T` (next-to rule): does nothing.
3. Asks for the free cell next to `T` nearest to `F` (cell-around rule, GA version, §43).
4. If that search gives -1, goes through the enemies of `F` in the list of lowest life (lowest-PDV rule, §56) and uses the first cell
   that the search finds next to the enemy. The first that works stays.
5. Shortest path from `F` to that cell (A* path). With no path, or an empty path, does nothing.
6. Walks along the first `MP of F` steps of the path; never stops before the end of the MP, even if it reaches the side of `T`.
7. Sends the movement. If the fight refuses, returns 0. Otherwise returns `steps * 500`, which is the waiting time.

**Copy points and differences.**
- The game's next-to rule only looks at the offsets of ±(w-1) and ±w, that is, the four diagonal directions of the screen. Not in the reference:
  `is_next_to` looks at the neighbours `1, 3, 5, 7` of the `Grid`. Same set.
- The returned time (`steps * 500`) does not come into the port: the AI has no delay between steps, as the AI 102 does (§18). The
  monster of AI 100 ignores the value in any case (it always sets 1500 after the call). Not in the reference returns only if it walked.
- The game's A* path treats living fighters as obstacles in the steps, except the destination cell. The `find_path` with
  `occupied` = all the living, except who walks, gives the same path. Pending: the game swaps the destination cell when it has no free
  cell around it (free cells around empty), and that detour was not ported. It stays pending: the code did not measure
  how often the destination cell falls in that case.

**Tests of this section:** the destination cell is the first that the search finds; without a free cell around `T`, it falls to the enemy of
lowest life; it walks only the MP; it does not walk when it is next to `T`, without MP or without a path.

## 70. Teleport without the minimum of range, and the check cell (round k, round 1)

**Check.** In this section the rule was checked in an open copy; where it differs from the earlier reading, the copy holds.
Checked: the maximum-cell rule for teleport, the constructor and the assembly of the attack AI, and the A* path rule.

**Differences found and ported.**
1. The game's A* path **does not include the monster's cell** (the search stops before the start). So the loop looks at the first
   `dist` cells after the monster's. The `tp_cell` looked at `dist - 1` (an assumption of the old reading, which counted the monster's
   cell); now it looks at `dist`.
2. The path condition: in the constructor (spell of effect 6) and in the assembly (teleport), the game compares the size of the
   path minus 1 with the MP. The `path_steps` is the size of the path without the starting cell, so the test becomes
   `steps - 1 > MP`. Before it was `steps > MP`, one cell more of reach.
3. In the choice of the cell, the game skips the cell with a fighter and the cell whose number is equal to the id of the target fighter (comparison
   of the target's id with the cell number, which it does between different types). The port keeps both, as they are.

**How it stands.** The minimum of range leaves the choice and the execution of the teleport. The function `teleport_may_cast_at` tests,
at the destination cell: (a) the distance from the monster to the cell is at most the level's range (`spell_range`, maximum side);
(b) the sight from the monster's cell, only when the level asks for sight; (c) `direction_rules` (line and spell 67, §62);
(d) `monster_may_launch` (AP, wait, per turn and per target; the casting rule of §60). Items (b) and (c) stay because they are
the casting checks (§47, steps 8 and 9; §43) that the game does not test in the teleport branch: pending of §73.
`ia2_reach_items` (teleport and line branch) and `ia1_do` (`TeleportCast` item) use the new rules.

**Tests that changed.** None of the tests asserted the exclusion by the minimum nor the old cell of `dist - 1`; none was
adapted. Three new tests come in (§72).

## 71. Direction between two cells: game rule (round k, round 2)

**Finding.** The rule of direction between two cells is confirmed in the check: it tests the directions `b`, `d`, `f`, `h`,
in that order, walking up to 65 steps in each (`i <= 64`), and returns the first that reaches the second cell; 0 when none
reaches it. The complete casting check uses this direction for spell 67, and the line check with the parameters `'z'`
and 70 (with `'z'` = the four diagonals) is that of the line spell.

**Equivalence with not in the reference.** `sight::straight_direction` (crate `retro-game`) already does this search: the directions 1, 3, 5, 7
(= the game's `b`, `d`, `f`, `h`), in the same order, up to 65 steps. So `direction_rules` was already the port of the rule of direction
between two cells for cells on the diagonal; no new code was needed in this section. The limit of 70 of the line check
does not change the result: the map is smaller than 70 steps on any diagonal.

**Pending left over from §62.** With direction 0 (target off the diagonals), the game checks the line of sight from a
nonexistent neighbouring cell (-1). The result depends on how the game treats the cell -1 (coordinate arithmetic with a
negative value, 300 steps). It is not replicate this without inventing, so spell 67 off the diagonal stays without a check (§73).

## 72. Tests of this round (round k, rounds 1 and 2)

- `a_teleport_with_a_minimum_range_is_listed_on_its_landing_cell`: minimum 3, maximum 4, monster three cells away with MP 0; the
  landing cell (two cells from the monster, below the minimum) is listed and executed.
- `the_teleport_landing_is_the_last_free_cell_among_the_first_reach_cells`: reach 2, monster three cells away; the
  landing cell is the one next to the hero (the last free of the first two of the path), not the first.
- `a_line_spell_is_not_listed_when_the_monster_can_walk_next_to_the_foe`: path of two steps with MP 1; `steps - 1`
  is 1, not above the MP, and the line spell does not come in (before it came in).

## 73. Pending items of this round (k)

- Spell 67 with a target off the diagonals: depends on the line of sight with the cell -1 (§71). It stays without a check.
- In the teleport branch, the game does not test sight or direction (§70, items 'a' and 'b' of the rules). The code kept both as the
  checks; to decide at the next reading of the complete casting check.
- The game calls the casting rule even when the maximum-cell rule for teleport returns -1 (null cell). It is not cast
  in that case (the item does not come in); the game is not clear about the effect.
- If the search for the first fighter counts dead fighters, the `life > 0` diverges. Not checked.
- The game's A* path treats fighters as obstacles with the path occupation test; not in the reference uses `occupied`. Not checked
  in the details.

## 74. State at the end of round k

Done: §70 (rule of teleport without minimum; cell and path condition ported from the check; code and tests).
§71 checked: the direction between two cells is `straight_direction`, with no new code. Pending items of §73.

## 77. Monster of AI 100 (AI 100) ported (round 2)

Rule checked in this section. The order is that of §45. This text notes only what changed and what the check showed differently.

**State per turn (difference from §45, which did not say it).** The AI selection creates the AI of the monster of AI 100 with count 4 at each turn of the
creature. So `flag`, target and count start from zero at every turn: `flag` 0 (or -1 in model 1108), null target, count 4.
There is no state kept between turns, unlike the monster of AI 102 (§18). In the port, the state is local to the turn.

**Order of the port (each game step, once):**
1. `friend` = nearest ally (rule of §44, `nearest_friend`); `enemy` = nearest enemy with summons (`nearest_foe`).
2. No target: `friend` not null and a draw 1 in 3 gives 1 → target is `friend`; otherwise target is `enemy`. The draw only happens if
   `friend` exists (short circuit, as in the game).
3. No target after that: rule of walking away (`far_from_foes`) and nothing else. It does not enter the `flag++` (the game only adds `flag` in the
   branch with a target). The test of AP and MP runs anyway.
4. With a target, by the `flag`:
   - `-1`: self buff rule (`get_buff_spell`). If it finds one, casts on its own cell.
   - `0`: if the enemy-around rule finds an enemy (one to three, not four, §75), walks around (§76). Otherwise walks beside.
     If it did not walk, and `friend` exists and the distance by diagonal to it is more than 1, the target becomes `enemy`, the count goes to 4 and the
     `flag` to -1. See point 3 below about the distance.
   - `1`, `2`, `3`: the best spell for the target rule (`best_spell_for_target`, with the target's cell). If it finds one and the casting
     worked: if the limit per target is 1, lists the enemies around (version without summons), removes the current target from the list and draws
     one of those left (uniform); if the list is empty, the target becomes `friend` when it was `enemy`, and in the other cases it becomes
     `friend` (see point 4). Count 4, `flag` -1, without zeroing the target. If the limit is not 1: count 4, `flag` -1, null target.
     If it did not find one or did not cast: walks beside; if it walked, continues; otherwise stops.
5. `flag++` (only after the branch with a target).
6. AP and MP at zero: stops.
7. The rule of discounting the count (§44): the count falls at each step, and the AI stops when it reaches 0 or when it stops.

**Differences from §45, noted:**
1. The `flag` 4 (state without phase, §45 point 1) is only the effect of the `flag++` without a phase; in the port the `flag` never goes past 4 in a
   turn, because the count already ends. No correction.
2. The enemy-around rule of phase 0 returns null also with **four** enemies around. With four, phase 0 does not walk around;
   it falls to walking beside. §45 did not have this case.
3. The distance of phase 0 is the distance between two cells by the game's rule, not the Manhattan one (§44). Checked: it walks the
   directions 2, 4, 6 and 8 (in the sense of the diagonals, in code: `b`, `d`, `f`, `h`) and counts the steps until it reaches the other
   cell; it returns **0** when the other cell is not on one of these diagonals. So the swap to `enemy` only happens when the `friend`
   is on a diagonal of the monster of AI 100's cell, more than one step away. Not in the reference: `diagonal_steps`, with the same neighbours of
   `Grid::neighbor` (1, 3, 5, 7).
4. Target swap when the list is empty: the game does `target == friend ? enemy : friend`. §45 said "otherwise enemy", which gives the
   same result for a target equal to `friend` or to `enemy`. The difference is only when the target is a drawn one from the list (neither `friend`
   nor `enemy`): the game gives `friend`; §45 gave `enemy`. The port copies the game's expression.
5. Case `-1`: the game uses the fight's casting check (not the spell's). Not in the reference is `may_cast_at` (range, line, AP, wait,
   limits), the same that the AI 1 and the monster of AI 102 use. For the monster's own cell the only difference is the AP check, which `may_cast_at` already does.
6. Walking around in phase 0: the return is not used in the flow; the time is 1500 even if it did not walk. Not in the reference: the return does not change the flow.
7. `flag++` stays inside the branch with a target; the test of AP and MP stays outside (and applies to the branch without a target too).
8. The search for fighters in line, the casting and the spell search follow the same path as §45 (the spell function only finds the
   spell and calls the fight's one). Not in the reference: `try_cast_at` calls `launch_at`, which already has the failure (`GA302`) and the critical.
9. The test of non-null list in phases 1 to 3 is never false (with the null flag off the game never returns null, §75).
   No port.

**Not ported in this section (pending):**
- Model 1108 (`Ia100fu lanceiro`): the game starts with `flag = -1`. The `Fighter` does not keep the creature's model; the AI
  arrives only by number. Pending: keep the model in the fighter (outside the area of this section: actor and summon).
- "Uniform" draw of the choice among the enemies of the list: not in the reference uses `roll(seed, k) % n`, an index with minimal bias in
  small lists. The game uses its own random draw. It is not the same number, but the same choice distribution; noted.
- Target limit per target (see §78).

**Tests of this section.** Four fight tests: the monster of AI 100 next to the target casts without walking and ends with the AP spent (phase 0 that does not
walk, then phase 1 that casts); the monster of AI 100 three cells away walks two steps with the MP and then casts; with a limit of one cast
per target it moves on to the other enemy around (both are hit); without the limit, the second cast goes back to the
nearer enemy (the other is not hit). One test of `diagonal_steps` (aligned, off the diagonals, same cell). The
path of phase 0 with four enemies and the 1-in-3 draw of the ally have no fight test: the draw is covered only by
code. Adjustment of the port to the fixture: the table of the monster of AI 100 takes jet data (`1d1+0`), otherwise the influence would be 0 and phase 1
would not choose a spell (the old fixture, without data, belongs to other tests and does not change).

## 78. Limit of casts per target (round 2)

- Game rule: the limit of casts on the same target is the statistics field that keeps the maximum per target (14th column of the spell's
  statistics line). Zero means no limit.
- Not in the reference: `per_target` (`spells.rs`), read from the 8th field of the range and target line (the order is the same: per turn, per target,
  wait). Zero means no limit, the same as the game.
- Mapping confirmed by its meaning. **The column's position in the raw file was not checked**: the generated data file
  is not in the repository, so the position stays as an assumption.
- Use by the monster of AI 100: only the comparison with 1 (§77, point 4 of step 4). The other limits are already used by `monster_may_launch`.

## 79. Monster of AI 107 (AI 107): known rule, no code; pending items (round 3)

Not ported: what it needs does not exist on the side, and the rule says to leave out what has no data.

**Order of the game.** With the target loaded (carrying field not null), casts spell 1675 on itself; if it cast, time
2500. Without a load: searches, with the line-of-fighters search for spell 1674, the fighters of another team (or with the soul state) who are not next to the barrel, are on the
same straight line (distance 666) and whom the complete casting check accepts with 1674. Removes those already in the barrel's own list.
If any is left, casts 1674 at the first and keeps it in the list.
The count falls at each step (four).

**Blocks (one per item):**
1. "Hold" effect (carrying): does not exist on the server. There is no field for the holder, nor the carrying state. Without it,
   the branch with a load has nothing to test.
2. Spells 1674 and 1675: are not in the repository's data (search in `crates/` and in the `.txt` finds nothing).
3. Soul state: it is not have states (also pending in §47 and §52).
4. Straight-line rule of the barrel and the direction between two cells (fight mode): not checked in this section; the line of sight
   exists in `retro-game/src/sight.rs`, but the barrel's straight-line rule was not checked.

**Future port, when 1 to 3 exist:** the same form as the monster of AI 100 (§77): count 4 per turn, state per turn.

## 80. Closing of the round (25/11/2026)

- Stage (§75, §76): enemy-around rule ported; walking around ported.
- Stage (§77, §78): monster of AI 100 ported, with the self buff rule, the best spell for the target rule and the influence linked, without
  dead code.
- Stage (§79): monster of AI 107 pending, no code.

Open pending items linked to this section (each with its section):
- Model 1108 (flag -1 at the start of the monster of AI 100): the fighter does not keep the model (§77).
- States and krakens in the complete casting check (§47), and soul state (§79).
- "Hold" effect and spells 1674 and 1675 (§79).
- Column position of the limit per target in the raw file, not checked (§78).
- A* path that swaps the destination without a free cell around (§76).

## 81. AI of the clone (effect 180): `Blocker` (round 1)

**Rule checked.** The AI selection gives `Blocker` (count 4) to every fighter without a creature model that is a clone, before
looking at the AI number. A clone has no creature model (the returned model is null). The AI is born each time the
turn starts, so the phase and the count reset each turn. At each step:
- Finds the nearest living enemy, with summons. Without an enemy, the step does not change the phase and only spends the count.
- With an enemy, in phase 0: if it manages to walk until it is next to it, the phase moves to 1; otherwise, if it manages to walk around
  it (with a result above 0), the count goes back to 4 and the phase to -1. If neither walks, the phase also advances to 1.
- In phases 1, 2 and 3 the AI tries to cast a spell of the monster's model. For the clone there is no model, so the null-model check exits without
  casting anything. The clone never casts.
- Each step takes 1 from the count; with the count at 0 the turn ends.

In practice: the clone walks to the nearest enemy, or walks around it while it has MP and the count goes back to 4; without anything to walk, it
spends the 4 steps and ends the turn. It casts nothing.

**What the port does.** The clone (the fighter's `clone` field, created by `clone_hero`) plays through `blocker_turn`, chosen before
the AI number in `monster_turn`, as the game chooses by the fighter's class and not by the number. The AI 0 of a common monster
stays the blank AI. There is no time delay (`time`): the convention, as in the other AIs.

**Pending of this section.**
- The branch in which the fighter cannot play (`canPlay` false) only sets `stop` and does not end the turn by the AI itself. In the port the
  clone's turn always ends at the end of the steps; there is no test case for this branch.
- Phase 4 or more (after the `-1` plus the advances) has no case: nothing happens. The port copies that.

## 82. `blocker_turn` ported and the clone's tests (round 1)

**Done.** `blocker_turn` in `crates/game-server/src/fight/`, called by `monster_turn` before the AI number for every
fighter `clone`. The phase and the count start at 0 and 4 at each turn. With no living enemy, the step only spends the count. In phases
1 to 3 nothing happens (the clone has no model). When it walks around the enemy, the count goes back to 4 and the phase to -1, as the
game does.

**Tests (fight level).**
- `a_clone_walks_next_to_its_nearest_foe_and_never_casts`: the clone walks until it is next to the monster, even with AI number
  1 (the number does not matter for the clone), spends no AP, casts nothing and ends the turn.
- `a_clone_with_no_move_points_stays_where_it_is_and_its_turn_ends`: with no maximum MP, it does not walk and the turn ends.
  The MP goes back to the maximum at the start of the turn, so the test zeroes the maximum, not only the current value.

**Not covered yet.** The path "walks around the enemy" (walking around) only has a unit test (`move_autour_*`),
not a clone turn test. Pending for a next stage.

## 83. Casting limits (wait, per turn, per target) (round 2)

**Rule checked.** The clone's complete casting check checks, in this order: invalid and needed states, AP
(current AP less than the cost), wait, limit per turn and, if there is a cell, limit per target with the fighter of the cell. The monsters
cast through another function, which has the same three limit checks and adds line, sight, range, the
Kraken state check and the requirement that the caster be the fighter whose turn it is.

**What the game does with the records.**
- Wait: blocks if there is a record of the spell with a wait above 0.
- Limit per turn: counts the records of the caster's spell, without looking at the target. Limit per target: counts the records whose
  target is the fighter of the cell, and returns 0 when the cell has no fighter. So, on an empty cell, the limit per target does not block.
- The record keeps the target as the fighter of the cell at the moment of the cast, and the level's wait. A cast with a critical
  failure does not write a record.

**Time difference from §43.** §43 says that the countdown is done at the end of the fighter's turn, together with the
end-of-turn effects. In the game it is done at the **start** of the caster's own turn: there the records have their wait reduced and the
ones that reach 0 or less disappear. The time difference does not change any check, because the three queries only look at the records of the
caster, and he only acts on his own turn. A record of wait 1 blocks the rest of the turn and disappears before the next turn,
in both cases. A record of wait 2 blocks the next turn, in both cases, and disappears in the turn after it. A record of
wait 0 counts for the per-turn limit until the end of the caster's turn, in both cases.

**Other differences, with no effect on the port.** The game's complete casting check has the state check that
§43 does not list. The fighter has no state model (there is no `haveState` in the port), so that check is not ported:
it is pending. The Kraken (state check, spells 1097 to 1099 and 1106) is also pending for the same reason. The class
wait reduction (object 286) applies only to players (type 1), so it does not come into the AI.

**The side.** `Fight::monster_may_launch` (`fight/`) checks AP (`f.ap < l.ap`), wait (`on_cooldown`), per turn and per target,
as the game's casting check does. There is no rule difference to correct: the comparison showed that the three limits match
the game. No limit code changes in this section.

## 84. Tests of the monster's casting limits (round 2)

**Done.** No limit changed its rule; this section locks in with tests what the game does, seen through the three checks of the caster:
- `a_monster_wait_of_one_blocks_its_turn_and_frees_it_at_the_next`: wait 1 blocks the turn in which it cast and is free
  after the end of the turn.
- `a_monster_wait_of_two_blocks_the_next_turn_too_and_frees_it_after_it`: wait 2 blocks the next turn and is free
  only after it.
- `a_monster_per_turn_limit_counts_the_casts_that_still_wait_across_turns`: with per-turn limit 1 and wait 2, the cast
  of the previous turn still counts in the next turn; it only stops counting after that.
- `a_monster_cast_with_no_wait_counts_for_the_rest_of_its_turn_only`: wait 0 counts for the per-turn limit until the end of
  the caster's own turn, and then disappears.

**Pending.**
- States (invalid and needed states) and the Kraken (state check): no state model in the port.
- The check of the limit per target with the cell occupied by a dead fighter: the game uses the fighter of the cell and does not show whether a dead one
  leaves the cell; the port requires a living fighter. Not tested.
- The summon still has no limit per target (pending of §43, not changed).

## Pending items of the previous rounds

List of the pending items left by the previous rounds, without the file path or the history of each stage. Some
have already been handled in sections 77 to 84; each one says where.

- Complete casting check (§47): the monster branches, states and krakens; the count of casts, range and
  line of sight of the grid. Pending: states and krakens (see §83).
- Self buff and best spell for the target (§46) with the influence (§48): ported in §77. Pending: buff not put on whoever already
  carries it (check the complete casting check, §47).
- Traps (item 3 of the plan): not started. Pending: effect 400 and the trap and glyph rules (§52).
- AI 3, phases 4 and 5 (for phase 6): candidates and the order of the heal, and the list of type 3 (§33). Pending: effect 132 and the list of
  fighters for the enemy buff of phase 6 (§31, pending 1 and 2).
- Trap (type 5) and drawn cell: the choice for now (§37).
- `friend` of the `AttackFighterMind` (§32) and `friend` and stored target only in the turn (confirm the AI selection, §55 and §58).
- Monster of AI 102 (§18): `count` 4 and `stop` per turn not yet checked (see §24).
- Harvest (handling of GA500, gathering action): not found in the game; pending.
- Repetition of a cost-0 spell not done; limit of 64 steps (§29, §30).
- Order of the teams for ties (§27, pending 3; §56).
- Heal jet (effect 108) in the generated data, before switching the heal influence (§42, §45).
- Order of the actions of AI 2 and AI 3 (six-phase loop) (§32, §33).

## Review of the invented rules (25/11/2026, afternoon)

Author's rule: only the rules of Dofus Retro; nothing invented. When the rule is not confirmed, the behaviour stays out and
the item goes to the pending list. Checked in this review:

| Rule | Game rule | Now |
|---|---|---|
| Summon dies with the one who summoned it | game rule confirmed by the project owner: the summons die with the summoner; the summoner does not die with them | same; "the" mark removed |
| Summon limit | character: effect 182 with base 1 (base values of the statistics); monster: the 182 of the grade, fourth number of the grade's statistics | character 1 plus buffs of 182; monster by the 182 of the fight sheet (`i4`, read from `monstros-fichas.txt` with the optional fields of stage afternoon), and without it 0 (it does not summon) |
| Actions per turn | AI selection: AI 1 with 4, AI 2 and AI 3 with 7, monster of AI 100 4, monster of AI 102 4, monster of AI 107 4, bosses by the number | monster of AI 102 4 confirmed; AI 1 with 4 steps; AI 2 and AI 3 with 7 steps and the six-phase loop (§32 and §33) |
| Monster without a ported AI | the selection gives "no AI" to the numbers it does not know; without AI, the turn ends | the monster does nothing in the turn (the fallback behaviour went out) |
| Blow without a spell | does not exist: a monster only hurts with a spell | the fixed blow of 5 went out |
| Nearest enemy | nearest enemy with summons in AI 1: goes through the fighters of the fight and only switches when it finds one strictly nearer, so on a tie the first of the list wins | same, by the order of the fighter list (the order of the teams in the game was not checked) |
| Effect without data | the game uses the first value of the effect and does not draw | same (the uniform draw went out) |
| Heal and damage in the same spell | each effect hits the fighters of its area (two letters per effect), filtered by the spell's target mask (bits: 1 non-allies, 2 not the caster, 4 only allies, 8 only summons, 16 not summons, 32 only the caster and adds the caster, 64 allies minus the caster, 1024 nobody) | same, by `Fight::apply_spell` and `Fight::effect_targets` (stage and 3 afternoon), with the optional `feiticos-alvos.txt`; the refusals went out. Pending: teleport and summon (181) still act once, on the caster and the cell; their cell rule was not checked; target bits other than 0, 1, 2, 3, 4, 5, 6 and 10 are not read |
| Joining a fight in progress | only at positioning (known behaviour of Dofus) | same; the entry passage was not confirmed |

Pending of this review: the data generator exporting the fields `c1..c5` and `i1..i4` (the reading already exists); cell rule of
teleport and of summon (181); unread target bits; the action loop of AIs 2 and 3. The monster's choice of spell and cell
stays not in the reference (the AI applies the spell by the target rule).

Update: no choice of not in the reference was turned off. The rule of the cell around (§43) and that of the nearest ally
(§44) are confirmed rules, with no new draw. The heal influence line stays pending on the generated data (§45). The
rule of enemy around (§43, pending 1) stays unconfirmed in the game: the behaviour of enemy around in phase 0 is that of §75,
and the rule of the first living enemy around was not confirmed. Next step: confirm the rule in the game.

## R9-OURS — Teleport of AI 2 and AI 3: our sight and direction go (round 9, round 2)

This section takes out of the teleport branch two checks that are not the game's. The other items of the list of invented rules
are in §42.

**1. What the game does in the teleport branch.** With a spell of exactly one effect 4 and the path to the enemy
greater than the current MP, the game takes the cell of the maximum-cell rule for teleport (§61) and puts it in the high-priority list
if the game's casting check passes with that cell. That check is only the casting one: AP available, needed and forbidden
state, wait time, limit per turn and limit per target. There is no sight test, no line nor direction test, and no range test
(the cell already comes from the search limited to the maximum range).

**2. What was not in the reference.** `teleport_may_cast_at` required, besides the range and the casting check (`monster_may_launch`):
- the sight of the landing cell, when the level asks for sight (`line_of_sight`);
- `direction_rules` (the level's line that only walks in a line, and the rule of spell 67, §62).

These two were the casting checks (§70, pending of §73). They go out. As before, the execution (`ia1_do`, item
`TeleportCast`) uses the same function, so the listed item and the executed one stay the same.

**3. How it stands.**
- `teleport_may_cast_at`: (a) the distance to the landing cell does not pass the maximum range; (b) `monster_may_launch`
  on the cell (AP, wait, per turn, per target). Check (a) is a guard of not in the reference: the cell comes from `tp_cell`, which is already within
  range, so it does not refuse anything the game accepts.
- No sight and no direction.

**4. Search in community sources.** The search about the teleport's sight brought only spell guides, without the
passage that treats the subject; no community source confirms or denies the check. So the reference code holds, which does not test
sight in this branch, and the rule stays as it is.

**5. Tests.**
- New: a level teleport that requires sight, with a fighter between the monster and the landing cell (the sight is
  blocked, the test confirms that before acting). The cell comes into the list and the execution takes the monster to it. In the old code
  the cell did not come in, because of the sight; this test fails in the old code.
- The direction check went out together; there is no new test for it, because with spell 67 only the line with the blocked
  neighbour refused it, and the scenario asks for a map with obstacles that the fight tests do not build.
- The existing teleport tests (§70, §72) did not assert the exclusion by sight nor by direction; none was adapted.

**6. Pending.**
- The minimum range stays out (stage of §70, same as the game).
- Check (a) of maximum distance is not in the reference, but never refuses a cell that `tp_cell` returns; it stays in the code until someone
  decides to remove it, with no effect on the result.
- The rule of needed and forbidden state (`hasInvalidState` / `hasNeededState` of the game) does not come into the teleport
  branch; pending, as the rest of §60.

## R9-OURS (round 3) — Heal influence: the middle of the game's die, not the average of minimum and maximum

**1. What the game does.** The influence of a heal is 100 times the middle of the jet of each effect 108. The middle of a jet
`n d f + a` is `((1 + f) / 2) * n + a`, with integer division at the middle of the die (the game treats `(1 + f) / 2` as an integer).
An effect 108 without a jet (`0d0+0`) is worth 0 in the game.

**2. What was not in the reference.** `heal_influence` used `(minimum + maximum) / 2` on every effect. That only matches the game when
the jet has one die (`1d5+6`: 9 in both). With two dice, `2d6+0`, the count gave 7 and the game's gives 6. The average
of minimum and maximum was the rule, not the game's.

**3. How it stands.**
- Effect with a jet (`dice` present): the middle is `((1 + faces) / 2) * count + add`, as in the game.
- Effect without a jet (`dice` absent): the data package does not bring the jet of effect 108 with certainty (see pending 1). Until
  it is checked, the code keep the average of minimum and maximum in that case. This branch is not in the reference and is marked as pending, not as
  a game rule.

**4. Search in community sources.** The search about the cure of monsters did not bring any text that describes the count of
influence; there is nothing to confirm outside the reference code. The count of the reference code holds.

**5. Tests.**
- New: effect 108 with `2d6+0` (minimum 2, maximum 12): the influence is 600 (middle 6), and the old code gave 700.
  This test fails in the old code.
- New: effect 108 with `1d5+6` stays at 900 (middle 9, the same in both codes): it protects the case that already matched.

**6. Pending.**
- The jet of effect 108 in the data package: confirm whether the generator exports the jet of the heal (the current `0d0+0` makes the branch
  without jet take the average). When the package brings the jet of every heal, the branch without jet goes out.
- The tie-break of the best heal spell (§15) and the order of the game's set stay as they are.

## R10 — Entry into the fight, monster of AI 102, hidden, `friend` and order of iteration (round ours2, single round)

This section closes the five items of `fight/` that were still marked as the choices (§40). For each one: what the
game does, what was not in the reference, how it stands, what the community research brought and what stayed pending. Research: the community's
articles on states and combat do not describe any of these points in detail; the rule comes from the reference code.

**1. Order of the checks for entering a fight.**
- *What the game does.* A request to enter is refused, in this order: if who enters is already in a fight or is dead; if the fight
  has already started (with a notice to who enters); in attack and conquest fights, if there is another fighter of the same IP; if the team already has
  eight fighters or there is no free positioning cell (silent refusal).
- *What was not in the reference.* `join_refusal` tested the map first, then the start, and the full team last.
- *How it stands.* The start and the full team keep the game's order. The map check moves to the end and stays not in the reference: the game's
  entry request does not bring a map, and the code did not find a map check on that path. When the request comes from another map, the
  response to the client is the same (`GA;0`); only the reason the function returns changes.
- *Pending.* The IP check and the alignment check are not ported (the character does not have that data in the fight). There is no
  dead state for the character, so the refusal for dead does not exist. If the game accepts entry from another map, the guard
  is wrong; not confirmed.

**2. Monster of AI 102: buff filters and range without line of sight.**
- *Buff filters.* The game does not filter the choice of the buff by AP, by an ally who already has the buff, nor by range; the casting check
  comes later, at the cast. This was already so (§65). Nothing changes.
- *Range and sight.* In the casting of the buff and of the heal, the game checks the minimum and maximum range and the line of sight when the
  level requires it (the same casting check of §43). The range check already uses the level's sight signal. The comments that said "no line of
  sight" were wrong; the behaviour already matched the game.
- *How it stands.* No rule change. A new test fixes the case: a buff that requires sight, with a fighter between the monster of AI 102 and the
  ally, is not cast without MP to walk; without the fighter in the middle, it is cast.

**3. Hidden state as an AI target filter.**
- *What the game does.* A fighter is hidden when it has the invisibility buff (buff 150). Effect 150 puts this buff on the
  target for the spell's duration, and does not put it on someone already hidden or held; spells 525, 546, 547 and 548 put the
  buff on the caster himself for three turns.
- *Where the game excludes the hidden.* Buff candidates of AI 1 (living allies) and attack of AI 1 (living allies and enemies);
  nearest enemy; nearest ally (except summons); lowest-PDV enemy (§56). It does not exclude the nearest ally of the monster of AI 102: its
  search does not look at the hidden one.
- *What was not in the reference.* No filter; the comment said that the fight had no hidden ones.
- *How it stands.* The filters come in, with the hidden read as the fighter's buff 150. Effect 150 is still not applied by the spell
  engine; so, in today's fight, the filters change nothing. The tests put the buff by hand.
- *Pending.* Effect 150 in the spell engine (§43 and spec 43). The cell-around check (§75) stays without hidden.

**4. `friend` mode of AI 1 over allies.**
- *What the game does.* Already confirmed in §55: with the signal on, the attack list skips the allies; the signal turns on when the target
  is null or of the same team. The repetition of the stored target does not look at the signal.
- *How it stands.* The same as what was already ported. The orphan comment that spoke of the `friend` mode went out in §55. Nothing changes.
- *Pending.* Only the duration of the signal (turn or fight), which is pending 1 of §58.

**5. Order of the spells and of the fighters where the AI walks.**
- *5a. Spells.* The game keeps the monster's spells in a hash map keyed by the spell's id. The choices of buff, of
  heal, the list of types of AI 1 and the choice of the spell per target walk that map; with equal influence, the first wins.
  The order of the map follows the buckets: 16 at the start, doubles when it passes 12 entries; each spell goes to the bucket of its id
  (with the high bit mixed in), and inside the bucket it is the insertion order. This resolves pending 2 of §29.
- *5b. Fighters in the nearest searches.* The game walks the fight's list with the monsters (team 1) first and then
  those of team 0, each team in the order of the hash map by id. In the searches for nearest enemy, nearest ally and
  ally without summon, the first of smallest distance wins (strict comparison). The search now follows this order.
- *5c. Tie of the candidates of AI 1.* The game builds the attack and buff candidates in a set without a reproducible order
  (the order depends on the object's identity). There is no rule to copy; the order of the fighter list stays. This is pending 3
  of §29, now with the reason.
- *5d. Lowest-PDV enemies.* They already use the map's order (§56); they now build the map in the order of the game's fight, which changes only
  the tie inside the same bucket.

**Tests of this section.**
- Entry: with the fight started and the fighter from another map, the reason is `Started`, not `OtherMap` (fails in the old code).
- Monster of AI 102 with a buff that requires sight: a case with free sight and a case with a fighter in the middle (they pass in both codes: they fix the
  behaviour that already matched).
- Hidden: an ally with buff 150 leaves the search for nearest ally, for nearest enemy, for lowest-PDV enemy and
  the list of candidates of AI 1 (they fail in the old code). The hidden ally stays in the search of the monster of AI 102 (a test that passes in
  both codes).
- Order of the spells: the monster of AI 102 with two buffs of equal influence, `42` before `40` in the monster's list, chooses `40`
  (fails in the old code, which chooses `42`).
- Order of the fighters: three monsters, `-2000` (monster of AI 102), `-2001` and `-2002` at the same distance; the monster of AI 102 chooses `-2001` (fails
  in the old code, which chooses `-2002` by the smaller id). With the list swapped, the nearest ally search also chooses `-2001`.

**Pending of this section.**
1. Effect 150 (invisibility) in the spell engine: without it, the hidden is never true in the fight.
2. The duration of the `friend` signal (§58, pending 1).
3. The tie of the candidates of AI 1 (set without a reproducible order): the order of the list stays.
4. The fighters' ids: it is assumed that, for the map's order, the ids are the game's (negative monsters); not checked
   with the data package.
5. The size of the team's map: the code uses the fighters of the team that the fight has now (with the dead); not checked whether the game
   removes the dead one from the map.
6. The map check on entry (the guard, at the end), and the IP and alignment checks, not ported.
7. Outside this section: the hidden check in the cell around (§75) and the order of the attack candidates (item 3 above).

## 85. Tackle of the monster that walks (round TK2)

Rule of the game: every movement of the monster, of any AI, goes through the tackle check that the character also suffers
(spec 47 §16 and §21). The monster that leaves a cell next to living enemies is drawn against them, in the order `b`, `d`,
`f`, `h`, with the chance of the agility of the two. When the tackle happens, the monster does not walk, its MP goes to zero and
the loss of AP goes out with the tackle packets (without an action number, as with the character). Without a tackle, the path walks
as before.

What changes for the AI: the routine that asked for the path receives "did not walk", as it receives when the path is refused. The
following effects hold for the turns of all the ported AIs:

- zero MP refuses any new attempt to walk in the turn, before the draw: the approach and the walk around
  check the MP before building the path, and the escape without a path returns an empty path. So a tackle does not repeat
  in the same turn;
- the turn follows the monster's next option, with the count it already had (the step of the tackle counts);
- the walk around the target, when the approach fails, tries with zero MP and refuses: no second draw.

The draw is seeded (spec 47 §21): the seed is the fight's, the monster's action number and a counter of the fight's checks.
So two checks of the same turn use different numbers, and the first check of the fight is the same as the character's.

Not ported: the stop in the middle of the path next to an enemy and the traps (spec 47 §18.2 and §23.4), which hold
also for the monster; and the challenges after a tackle (spec 47 §23.5).

**Tests of this section.** In `crates/game-server/src/fight/`:

- a monster next to the character, with a chance that always tackles: does not walk, `GA;104`, `GA;129` and `GA;102` come out, and its MP
  stays zero; in the turn of the monster of AI 102 (which tries to walk in all the steps) there is only one draw and only one `GA;104` packet;
- with a chance that never tackles, the monster walks and no tackle packet comes out;
- with a seeded draw, the monster's tackle happens exactly when the draw passes the chance (same count as §16);
- two checks at the same action number do not repeat the draw;
- the rooted monster walks without a draw; a rooted or carried enemy is not drawn.

**Pending of this section.**
1. The draw (reference code) against the deterministic tackle that the community describes (devblog of 2011, from a version
   later than the reference one). This is followed: the code. To confirm with a real client.
2. The action number of the monster's tackle packets: the reference code writes it as zero for the AI; the protocol does not have that
   form. It comes out without a number. To confirm with a real client.
3. The tackle of the invisible monster: the community says the invisible one does not get tackled; the code does not have that exception. Not
   ported (effect 150 is from another stage).

## 86. Monster of AI 107 (AI 107) and the boss helper (AI 23) ported (round l, round 1)

**Queue of models.** Of the 25 AI models of the game, 1, 2, 3, 100, 102 and the clone's are ported. Count of monsters per
model in the game's data (what is still missing, from the most used to the least): 11 (6 monsters), 18, 20 and 112, 114 (4, 4, 2, 2), 107 and 23
(2 each), and those of a single monster (10, 17, 22, 110, 111, 113, 115 to 121). This section ports the 107 (requested) and the 23,
which has two lines and the same size.

**Review of §79.** Blocks 1 and 3 fell: the holder's field (`carried_by`) and the fighter's states now exist, and
spells 1674 and 1675 come from the spell table at run time, as any other (the test uses a synthetic table).
Block 4 too: the straight-line rule is that of §71 (`sight::straight_direction`).

**Game rule, monster of AI 107 (count 4 per turn, a new AI each turn, so the barrel's list starts empty again).** Each
step:
1. If the barrel is loaded by someone: casts 1675 on its own cell (spell of the monster's list; without it, nothing).
2. Otherwise: goes through the fighters in the game's order and keeps the living ones that are of another team or have state 1 (soul), that
   are not next to the barrel (none of the four diagonal neighbours), are on one of the four diagonal lines of the barrel
   (the direction is measured from the target to the barrel; the distance 666 never limits) and that the complete casting check of 1674
   accepts (range, line, direction and the monster's limits). Removes those already in the barrel's list. If any is left, casts
   1674 at the first and puts it in the list, whether the cast happened or not.
3. The count falls by one per step, casting or not (the game's waiting time does not exist here).

**Game rule, AI 23 (count 3).** Each step: the nearest friend that is not a summon (the same rule as §41 without
summons, `nearest_friend_no_summon`); if it does not walk to it (no friend, no MP or already next to it), it tries to heal (the ally heal
of §15 with limit 100, the choice of the ally with less life; the caster heals only allies, as in the game). The count falls by one per
step.

**Not in the reference.** No waiting times. The two models enter `monster_turn`.

**Tests.** Monster of AI 107: loaded, casts 1675 on itself; without a load, casts 1674 at the enemy in line and does not repeat on the same target in the
turn; does not cast at the enemy next to it, nor off the lines, nor at the ally without state; with state 1, casts at the ally.
AI 23: walks up to the friend; next to it, heals the wounded one.

**Pending.**
1. The soul state (1) only counts if some effect puts it; the effect that puts it is not from this area.
2. The loaded barrel and the cell of the load: 1675 comes out of the barrel's own cell; what it does comes from the effects.
3. The other models (11, 18, 20, 22, 110 to 121, 10, 17) stay without code.

## 87. Kraken tentacle (AI 11) ported (round l, round 2)

Second of the queue (6 monsters). Count 2 per turn, a new AI each turn, step without the waiting time.

**Game rule, step.**
1. The Kraken's lance (below).
2. Finds the nearest enemy with distance from 0 to 10; without it, from 0 to 50. The search walks the fighters in the game's order, ignores
   the dead and the hidden, and first tries without the summons (if the monster is not a summon); only if it finds nothing does it try again
   with them. A fighter of another team comes in when the distance is less than or equal to the best so far: on a tie the last of the
   walk wins (different from the search of §2, which keeps the first).
3. If there is no enemy in one of the four neighbouring cells, walks up to the enemy found (when there is one). With a neighbouring enemy, does not walk.
4. The Kraken's lance again, and then the other spell (below).

**Kraken's lance.** In order, the first that exists in the monster's list: spell 1096 (no state), 1097 (state 31), 1098 (state 32), 1099 (state 33). For one with a state: without the state, passes to the next; with the next state (32, 33, 34)
already put, the lance ends without casting. In 1096, with exactly 4 AP, first casts 261 on its own cell.
Then draws one of the
enemies in the four neighbouring cells (the rule of §75 with the flag) and casts the spell on it, if there was a draw; and always casts the
same spell on its own cell. The lance ends (with or without actually casting).

**Other spell.** The first that exists among 261, 1100, 1101, 1102. Looks for the best zone (below) from its own
cell; without a zone, draws a neighbouring enemy; with a zone, uses its cell. Casts on that cell if it is not 0.

**Best zone.** Without a spell zone, or with a zone that starts with "Pa", nothing. The casting cells are its own cell, or, with
a maximum range different from 0, the circle of radius equal to that range (at most 20) around it. For each one that the complete
casting check accepts, counts the fighters of another team in the spell's zone centred on it; keeps the first that beats the
previous count (strictly greater), and ignores the one that has an ally on top. The zone is the game's for this search:
circle (from inside out, directions `b`, `d`, `f`, `h`), cross, line (in the direction from the caster to the cell) and, for the other
letters, only the cell itself. Returns the cell plus a thousand times the count, or 0.

**Not in the reference.** The zone of this search is not `sight::zone` (which has the complete forms): it is its own function, as the game's one.
The draw is seeded.

**Pending.**
1. Without any of the spells 261, 1100, 1101, 1102, the game fails; here the step does nothing.
2. The "static" information of the fighter exists only in a special fight of the game; not ported.
3. The "first fighter of the cell" does not have the rule of the hidden ones (outside this section).

## 88. Missing models and what each one asks for (round l, round 3, no code)

Ported: 1, 2, 3, 10 (see item 3), 11, 23, 100, 102, 107 and the clone's. This section's reading of the remaining ones shows, for each group, what is
missing before porting (nothing was invented; no new code):

1. **Models 18 (4 monsters) and 20 (4):** depend on the fighter's glyphs (glyph cell, size and spell of each one, and effect 128 put on a glyph's
   cell). They wait for the port of the glyphs.
2. **Models 110 to 121 (AI 110 to 121, 1 to 2 monsters each):** state machines of variable count (next phase, count and wait
   per phase). They ask for the search for a cell in line with the target (walk in front) and the rule to move to cast with the
   minimum distance; they also use the fighter's summoner, which the normal AI 110 to 121 does not have: the game reads a null value in several steps
   (class 2 phase 0, class 5 phase 1), and the result there is not a rule. Pending: decide that case.
3. **Models 10 (1 monster), 17 (1) and 22 (1):** the 10 is ported (below); the 17 and the 22 still ask for their own pieces (the
   jump and the circle around, and the summons far from the 17; the vulnerability, the teleport and the summon of the 22).
   None of the three appears in the Incarnam houses nor in the four rooms of the dungeon (10360 to 10363).

   **Game rule, model 10 (giant AI 10 monster, count 4 per turn, a new AI each turn, initial phase 0).** Each
   step runs the state's phase and then adds 1 to the phase and takes 1 from the count; phase 0 and those above 4 do nothing. It never
   walks and does not repeat the last cast. Phase 1 (needs AP): the buff list of model 1 (high priority, otherwise
   low); if it acted, goes back to phase 0 with count 5. Phase 2 (needs AP): the summon of model 2, but without the spells
   1107, 1108, 1109 and 1110 whose monster (424, 1092, 1091 and 1090, in this order) is already alive in the fight; if it summoned, removes the
   state of the first of those monsters that is alive (38 for the 1092, 37 for the 1091, 36 for the 1090, 35 for the 424, in this
   search order) and goes back to phase 1 with count 4. Phase 3 (needs AP): the attack without walking of model 2 (first
   item); if it acted, goes back to phase 2 with count 3. Phase 4 (needs AP): the buff of phase 1; if it acted, goes back to phase 3 with
   count 2. Not in the reference: the state is valid only in the turn. The search for a living monster reads the monster number recorded on the summoned fighter. The monster 422 (the only one of the model) does not have the spells 1107 to 1110 on its sheet: in practice it
   only attacks and buffs.
4. **Models 15, 16, 30 and 52 (1 to 2 monsters each):** they are in the data, but the game does not have them in the model selection; they get the
   empty model (the monster does nothing), as the unknown ones already get (§80).
5. **Model 0 (84 monsters):** the same, no model in the game; it keeps the empty model.
6. **Hidden target in the choice** (§57, §79): pending, not of this section.

## 89. Hidden target in the choice of target (round m, round 1)

**Review.** The hidden filters of the fighter searches (nearest enemy and ally, lowest-PDV enemy, candidates of AI
1, cell around of §75, Kraken's lance) have been in since a later note and the previous stage, read as the invisibility buff
(`is_fighter_hidden`). Checked again: the monster of AI 107 (AI 107) does not look at the hidden one in the game, and so it does not
filter here. Only the point where the game **includes** the hidden on purpose is missing: the attack list of AI 2 and AI 3.

**Game rule, attack of AI 2 and AI 3 on the hidden.**
1. The target list is that of all living enemies, hidden ones included (not that of AI 1).
2. The order is by the size of the shortest path to the target's cell, plus the target's MP when it is hidden; without a path,
   999. Tie: the order in which the list is built.
3. The hidden one's cell is not its own: the game draws a cell around. With the target's MP equal to 1, the four neighbours (in the four fight
   directions, without checking anything); with another MP, the free neighbours (no fighter, walkable, no trap) plus the
   free neighbours of those neighbours. The draw chooses an index between 0 and (list size minus 2): the last cell of the
   list never comes out. Empty list, or cell outside the map: the target's real cell holds.
4. The draw is made again each time the game reads the hidden one's cell: one for the path of the sorting, another for the
   high-priority casts.
5. The spell comes in for the hidden one if the casting check accepts the target's **real** cell and the casting check
   accepts the drawn cell; the cast comes out on the drawn cell (it may not hit anyone).

**Not in the reference.** The draw is seeded (monster's id, cells and the monster's state). Instead of the game's decision tree, the list has a new
item, `CastAt`, which carries the drawn cell.

**Pending.**
1. List with exactly one cell: the game takes the index between 0 and -1 and fails (undefined value); here that hidden target leaves the
   list, without inventing a cell.
2. For the hidden one, the line spells (effect 6), the teleport ones (4) and the range 0 ones have their own rules in the game; they stay out.
3. The low priority (walk up to the hidden one and cast) also draws the cell; it stays out (only the visible enemies walk).
4. The MP used in the sum is the target's current one (the game reads the fighter's MP field; not checked whether it is the base).

## 90. Disciple (AI 18) and monster of AI 20 (AI 20) ported (round m, round 2)

Both use the fighter's glyph (`glyphs`, already ported) and the cast with a result (the cast "worked" or "did not
work"). A cast that the check refuses, or of a spell the monster does not have, counts as "did not work".

**Game rule, AI 18 (count 4 per turn, a new AI each turn; the three marks `par`, `ímpar` and `ok` and the stop
start again each turn).** Each step:
1. Looks for monster 1045: the first fighter of the monster's team whose monster is 1045 (the team's map order). If it has state
   30, removes its state, turns on `par` and puts state 30 (1 turn) on the disciple; if it has 29, the same with `ímpar` and 29.
   The two states are read in this order, and the search runs again at each step (the state already removed does not come back).
2. If `ok` and the disciple has MP: walks up to monster 1045 (without monster 1045, or next to it, does not walk); if it walked, the turn ends.
3. Otherwise, with `par` casts 1072 on its own cell; with `ímpar` (and without `par`), 1073. **The game turns on `ok` when the
   cast did not work** (the cast's result is zero when it works). When turning on `ok`, for each glyph on the disciple's cell, puts on it
   the buff 128 (value 1, 1 turn, spell 1072) and sends the action packet 78.
4. The count falls by one.

**Game rule, AI 20 (count 2 per turn, a new AI each turn; the mark `coop` starts again as false).** Each step:
1. Finds the nearest enemy from 0 to 10 cells; without it, from 0 to 60 (the search of §87).
2. Walks up to it if it can (the rule of `move_near`).
3. Without `coop`: if the monster's cell is that of one of its glyphs, redoes the search from 0 to 10 and tries to cast 445 on the
   enemy's cell. Without an enemy it counts as a good result. If it did not work: walks up to the enemy, tries 445 again and `coop` takes the result
   of that second attempt. If it worked, `coop` turns on.
4. Attack with 949: enemy up to 1 cell away: draws an order of the enemy's four neighbours (directions `f`, `d`, `b`, `h`) and
   keeps the first without a fighter and walkable (none: cell 0); without a fighter on the cell, casts 949 on it. Without an enemy, nothing.
5. The count falls by one.

**Not in the reference.** The state 30 or 29 put on the disciple uses 1 turn, as the game does. The draw is seeded.

**Pending.**
1. AI 20, attack on an enemy more than 1 cell away: the game uses its own path search (with a distance limit of 3), the distance between cells by
   direction steps and the list of cells in line that repeats the same neighbour;
   the result is not a clear rule. Left out: no attack in that case.
2. The action packet 78 of step 3 of AI 18: the format (`id,,1`) is not that of the other MP packets; not ported (the buff comes in).
3. The effect of buff 128 put this way does not give MP at once (it only marks); as in the game.
4. The game's `par` and `ímpar` stay as the AI's state, and only the state 29/30 of monster 1045 turns them on; who puts the states on monster 1045 is not
   from this area.

## 91. AI 110 to 121 (AI 110 to 121) ported (round m, round 3)

**The common machine.** The 12 models are the same phase machine, with its own initial count (110 and 115: 5; the others: 4;
a new AI each turn, phase 0, time 0). Each step, while the AI has not stopped and the count is greater than zero:
1. If the saved time is 0 and the monster has no AP and no MP, the AI stops (but the step runs one last time).
2. Runs the current phase (below); it may set the next phase, the count and the time (`próxima(fase, contagem, tempo)`); the phase
   set is the one before the desired one, because right after the phase goes up by one.
3. The phase goes up by one; the count falls by one. A phase outside the listed ones does nothing. The saved time is NOT zeroed at each step.
Not in the reference: no waiting (only the time equal to zero or not matters), and a guard of 64 steps per turn (the game only stops for AP and MP).

**Pieces used (all already existing).** "Target" is the nearest enemy (summons included, the same as AI 1). "Cast at X"
is the cast with a result (lack of spell, of target or refusal by the check counts as did not work). "Walk until cast" is
the rule of §17; "walk away" is that of §14; "walk near" is that of the monster of AI 100. "Summoner" is the fighter who summoned the AI 110 to 121.
When the cast worked one says "ok".

**Rules per model** (phase: effect).
- class 12 (110): 0 walks until it can cast 1677 on the summoner, if it walked next(-1,6); otherwise casts on it (no summoner, nothing). 1: walks until it can
  cast 1678 on the target. 2: casts 1676 on itself. 3: casts 1678 on the target. 4: casts 687 on the target; ok: next(3,2); otherwise walks
  away.
- class 1 (111): 0: 4 on the summoner (walks: next(-1,5)). 1: 16 on the summoner. 2: 2 on the target (walks: next(1,3)). 3: 3 on the target; ok
  next(2,2); otherwise walks away.
- class 11 (112): 0: 437 on itself. 1: 434 on the target; ok next(1,3); otherwise, the step of staying in front is not ported. 2: 432 on the
  target, ok next(1,3). 3: 442 on the target: walks until it can cast (next(2,2)), otherwise casts (next(2,2)), otherwise walks away.
- class 10 (113): 0: 199 on itself. 1: if 193 or 182 pass the limit checks (no target), walks near the target. 3: 183 on the target:
  walks until it can cast or casts, next(1,2); otherwise walks away. Phase 2 (summon) is not ported.
- class 2 (114): 1: 22 on the summoner (walks: next(0,4); ok: next(1,3)). 2: 29 on the summoner (walks: next(1,3); ok:
  next(2,2)). 3: 24 on the target: walks or casts, next(2,2); otherwise walks away. Phase 0 is not ported.
- class 3 (115): the time becomes 200 at each step. 0: 55 on the summoner (walks: next(-1,5)). 1: 52 on itself. 2: 54 on itself. 3 and 4: the
  "list" target is the nearest enemy at 0 to 666 cells outside the list of those already cast on (empties the list and searches again if
  there is none); if the nearest target passes the limit checks and 51 on it worked: next(2,2) and it enters the list; otherwise: walks until
  it can cast 51 on the list target, next(2,2); or casts on it, next(2,2) and it enters the list; otherwise walks away. The list
  holds for the turn.
- class 4 (116): 0: 62 on itself. 1: walks near the target. 2: if there is an enemy in one of the four neighbours (hidden included), casts 68 on
  itself and, if ok, next(1,3); without a neighbouring enemy, without MP the time becomes 500, with MP next(0,4). 3: the free cells around the
  target (the list of §89, two rings), without the monster's four neighbours; draws one (all with the same chance, the whole list)
  and casts 65 on it; ok: next(2,2); otherwise, or empty list: walks away. Without a target the game fails: left out.
- class 5 (117): 2: walks until it can cast 87 on the target (next(1,3)), otherwise casts (ok: time). 3: 83 on the target, the same as class 1 3
  with next(2,2). 0 (summon) not ported; 1 (reads the summoner) only with a summoner.
- class 6 (118): 2: 101 on itself. 3: 109 on the target: walks or casts, next(2,2); otherwise walks away. 0 and 1 only with a summoner.
- class 7 (119): 1: 2021 on itself. 2: 123 on the target (walks: next(1,3)). 3: 122 on the target (walks or casts: next(2,2); otherwise
  away). 0 only with a summoner.
- class 8 (120): 0: 147 on itself. 2: 148 on itself. 3: if it has 150, AP for it and there is a target: casts on it, ok next(2,2); otherwise, if the target
  is not on a diagonal line at the distance of the maximum range, walks until it can cast (next(2,2)); the line branch uses the step of
  staying in front (not ported). With none of that, walks away (the time becomes the result). 1 only with a summoner.
- class 9 (121): 0: if 172 passes the limit checks on its own cell, walks near the summoner (without a summoner: does not walk),
  and if it walked next(-1,5); otherwise casts 172 on itself. 2: if it has 177, AP for it and there is a target: casts on it (ok: next(1,3));
  otherwise walks until it can cast (next(1,3)). 3: 173 on the target: walks or casts, next(2,2); otherwise walks away. 1 only with a
  summoner.
"Only with a summoner": the game reads the summoner's cell without checking; without a summoner it fails (undefined value), so these steps stay
out for the common AI 110 to 121 (which has no summoner). With a summoner: the spell's limit check on his cell and then walk until
it can cast or cast on him, as in the phases above.

**Pending.**
1. Steps that the game fails without a summoner: class 2 0, class 5 1, class 6 0 and 1, class 7 0, class 8 1, class 9 1 (undefined).
2. Summon (class 10 2, class 5 0): the game's summon rule is different from that of AI 2 (chooses a cell among enemies); not ported.
3. The step of staying in front of the target (class 11 1 and class 8 3 in line): not ported (it needs the search for a cell in line).
4. The walk until cast has no step back (distance less than the minimum range) nor the line adjustment (§17).
5. Class 4 3 without an enemy, and phases without the spell in AI 110 to 121: the game fails; here the step does nothing.
6. Class 12 4 and other "walk away": the simplified rule of §14.

## 92. Monster of AI 22 (AI 22) ported and survey of the models of the playable path (T191)

**Survey (`monstros.txt` package, AI column, cross-checked with `grupos-mapas.txt` and `grupos-fixos.txt`).** The monsters of the maps of
Incarnam (10240 to 10370, including the rooms 10360 to 10364), of the rooms 2073 to 2083 and of the surroundings of Astrub (7300 to 8000) use only
AI 2 (aggressive), 3 (distance) and 0 (blank; monsters 999 and 1003 of Incarnam). All three are ported. The package has
30 AI numbers in the monsters: 0, 1, 2, 3, 10, 11, 15, 16, 17, 18, 20, 22, 23, 30, 52, 100, 102, 107 and 110 to 121. The game only handles
1, 2, 3, 10, 11, 17, 18, 20, 22, 23, 100, 102, 107 and 110 to 121; the numbers 15, 16, 30 and 52 (one or two monsters each) fall to the
blank AI of the game, which does nothing and ends the turn, the same as the port.

**Game rule, AI 22 (monster 1071, count 4, no state).** Each step: (1) the vulnerability: if the base AP is less than 14,
it counts as done; otherwise casts 1039 on itself and counts as done if the cast worked. (2) Done: casts 1041 (teleport) on the
nearest enemy's cell; if it cast, walks away; if it did not cast, walks up to it, tries 1041 again and, if it cast,
walks away; then tries to summon. (3) Not done (AP 14 or more and 1039 failed): casts the best buff on itself and walks up to the enemy. Without
an enemy, 1041 is not cast. The grades of the package have 8 AP, so with today's data only branch (2) is worth something.

**What the port does.** `ia22_turn` (`crates/game-server/src/fight/ai/monstro da IA 22.rs`), chosen by `monster_turn` for AI 22,
with the blocks that already exist (`try_cast_at`, `nearest_foe`, `move_near`, `far_from_foes`, `summon_step`, `get_buff_spell`).
The base AP is the
fighter's `max_ap`. Not in the reference: no time delays and no extra action packet that the game sends when the vulnerability fails. Tests in `ai/ia22_tests.rs`: teleport and flight, walking up to the far enemy and then the teleport, the vulnerability branch with 14 base AP, the buff branch without 1039,
and no living enemy.

**Missing.** AI 17 (monster 1045): ported in the next stage (§93).

## 93. Monster of AI 17 (monster 1045) ported; all the game's models are ported (T193)

**Final survey.** Of the 30 AI numbers of the package's monsters, the game handles 1, 2, 3, 10, 11, 17, 18, 20, 22, 23, 100, 102, 107 and 110 to
121; with 17, all are ported. The numbers 0, 15, 16, 30 and 52 fall to the blank AI (nothing to port). Only monster 1045 uses AI 17.

**Game rule, AI 17 (count 6, no state).** The lists come from the monster's spells, in the game's order: summons (effect 181); melee (type 0, without effect 4 nor 6, maximum range less than 3); far (type 0, maximum range greater than 1, without effect 4 nor 6, except
spell 805); jump (the last spell with effect 4 or 6). Each step, with `target` = the visible enemy at 0 to 2 cells (the search of §87,
which now
also leaves out the static summons on the first pass):
1. with AP, tries to summon, and again if it did not act. The game's search for the cell nearest the enemy only accepts edge cells, which the game's own neighbour function
   never returns; so it only looks at the cell where it stands: the first spell of the list that the rules accept there is cast there. A spell of range 4 to 4 (the one of monster 1045)
   is never cast.
2. with MP and no target, walks around the nearest enemy (`move_autour`, §76); if it walked, the step counts as done and the target is read again.
3. with AP and no target, the jump onto the nearest enemy: on its cell if the spell pulls (effect 6); otherwise on the first free and walkable cell beside
   it in the order `f`, `d`, `b`, `h` (none: cell 0).
4. still without acting, with AP and no target, the far attack; with a target, the melee attack. The attack casts on the zone with the most enemies (first
   spell of the list with the maximum, `best_target_zone`, §87, cell from 15 to 463); without a zone, the best spell (`best_spell_for_target`, §50) on the
   first enemy by life, the weakest first, for which there is one.
5. still without acting and with MP, walks around the nearest enemy. Without AP and without MP, the turn ends.

**Quirk kept.** The game's cast returns 0 when it worked and another code when the rules refuse; the jump and the attack return the duration
of the spell (300 in the table, never zero) in that second case. So a cast that worked does NOT count as "acted" and the step goes on, and one that the
rules refuse does count. The port keeps this (`ia17_cast` returns true when it refuses). Not in the reference: no time delays; "static" is the
list of monsters that the game never loads (§43 a later note), because the game reads a marker of the fighter that the port does not have.

**Today's data.** Monster 1045 has spell 1071 (buff), 1074 (summon, range 4), 1118 (jump, range 1 to 8, effect 4) and 1115 (melee). Lists: summons [1074], melee [1115], far empty, jump 1118.
In practice: walks around, jumps to the enemy's side, and
hits in melee; the buff 1071 and the summon are never cast by AI 17.

**Tests** (`ai/ia17_tests.rs`, 9): lists by effect and range; walking around the far enemy; jump onto the first free cell beside the enemy
without MP; melee attack with a target less than 2 cells away and without a jump; far attack without a jump; summon of range 4 never cast;
summon of range 0 cast on its own cell; search for the enemy (summon only when it is all that is left); no living enemy and nothing happens.

**Missing.** Nothing of the 25 models. The points of §88 to §91 remain (AI 110 to 121 with null summoner, staying in front of the target, back-off by minimum range;
AI 20 with a far enemy).

## 94. AI 110 to 121: staying in front of the target and back-off by minimum range (T270)

- **Staying in front (`move_in_front`, closes pending 3 of §91).** The monster with MP and outside the cell next to the target chooses,
  on the four lines that pass through the target, up to the spell's range, the free cell nearest to itself (the first wins the tie;
  a line stops at the first non-walkable or occupied cell) and walks the shortest path to it, counting the MP, stopping at the
  first cell in line with the target. Not in the reference: there is no glyph check of the game on the cells.
- **Where it comes in.** Class 11, phase 1: 434 was not cast, the target is not in line within the range and the step walked:
  `próxima(0,4,1500)`. Class 8, phase 3: 150 was not cast and the target is already in line: if the step walked, `próxima(2,2,2000)`.
- **Back-off (`retreat_for_min_range`, closes pending 4 of §91, only for AI 110 to 121).** The target nearer than the spell's minimum range
  (and not a neighbour, and without being able to cast from the current cell): up to 30 times the monster looks for a neighbour farther from the target
  from where the spell reaches, and walks to the cell found (fitting the MP), without following the common walk. Not in the reference: the neighbour must be
  walkable and free. The common walk of §17 for the other models (AI 102) stays without back-off.
- **Missing (closed, §95):** steps that read the null summoner, summons of classes 10 and 5, AI 20 with a far enemy and
  the step that avoids a trap.
- **Tests** (`ai/ia110_121_tests.rs`): step to the line, no step next to the target or without MP, back-off to the minimum range.

## 95. What was left of S9 (T290, 18/12/2026)

- **Null summoner (AI 110 to 121).** The game treats the summoner in two ways. The helper functions (`moveToAttack`, `tryCastSpell`) accept a null target and do nothing: those steps stay without effect and the machine keeps counting. The steps that read the summoner's cell before looking at the spell (`canLaunchSpell(..., invocador.getCell)`) fail: the machine stops there and the turn is left to the clock. In the port, `friend_phase` and phase 1 of class 5 stop the machine (`Machine::stop`) when there is no summoner; phase 0 of class 2 (spell 23) is the version that does not read the cell and stays without effect. Phase 3 of class 4 without an enemy also fails (cell of nothing) and stops the machine.
- **Summon of classes 10 and 5.** Phase 2 of class 10 (`(113, 2)`) and phase 0 of class 5 (`(117, 0)`) call `summon_step` (the game's `invocIfPossible`); that of class 10 records `(1, 3, 1500)` if it summoned, that of class 5 only the time 1500.
- **AI 20 with a far enemy.** When the enemy is not next to it after walking, the attack (spell 949) goes to a cell of the path to it: of the first two cells of the greedy path (the one of least distance to the enemy at each step), the last one that is neither the enemy's nor a glyph of the monster; without any, the neighbouring cell in the direction of the enemy (nothing if occupied). **Not in the reference:** the path is the greedy one of four directions, not the game's `getShortestPathBetween`.
- **Trap step (AI 2 and AI 3, phase 6).** With a trap spell (type 5) and an enemy, the cells that the game lists around the enemy (free, walkable, without a trap, and the free neighbours of those) minus the monster's neighbours and the enemy's; one is drawn and each trap is tried on it; if one was cast, records `(2, 2)`. The cells with a trap already stay out of the list (`cells_around`). The enemy buff (132) stays out.
- Tests: `ai/ia110_121_tests.rs`, `ai/glyphs_tests.rs` and `ai/tests.rs`.

## 96. Enemy buff in phase 6 (T297, 18/12/2026)

- The collector's AI (model 7) was already done in `fight/ai/ia7.rs`; what was missing from S9 was only the enemy buff.
- **Phase 6 (AI 2 and AI 3), before the trap.** With a type 2 spell and a living enemy: for each enemy (in the order of the fighters) and each type 2 spell, the spell with effect 132 skips the enemy that has more than 2 buffs put by the monster's team or at most 1 put by another. Otherwise walks up to the range (`move_to_cast`; state phase 2, count 3), or, if it already reaches, casts (phase 0, count 5) and the phase ends. With nothing, the trap follows and then the walk (§95). `Fight::ia2_enemy_buff`.
- **Not in the reference.** The waiting time that the game keeps in the state (`pm * 200` and others) does not count, as in the other phases. Tests: `ai/tests.rs` (casts before the trap; 132 skips with 1 buff and with more than 2 from the monster's team).
