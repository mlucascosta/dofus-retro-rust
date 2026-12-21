# 43 — Spell effects

This file gives the rules of the spell effects, in the project's own words. The code is in `crates/game-server/src/fight/effects.rs` (`Fight::cast`, `apply_effect`), `spells.rs` and `formulas.rs`.

**Status: the rules are not yet checked against the running reference server.**

Effects are applied in the order they appear in the spell level (`feiticos.txt`), one `GA` message per change, as the reference does. Each effect uses the first two values of the packet (minimum and maximum of the roll). Rules that are project decisions, not reference behaviour, are marked "project rule".

## Group 1 — life: steal (91 to 95) and heal (108)

### Life steal (91 to 95)

Each effect is the direct damage of the same place (91 with 96 water, 92 with 97 earth, 93 with 98 air, 94 with 99 fire, 95 with 100
neutral): the element and the roll are the same.

1. The damage is calculated with the direct damage formulas (`formulas::damage`, `spec 42` §2).
2. The damage is capped at the life the target had (the reference caps it before sending the message).
3. The target loses that damage. As with direct damage, a character hit also loses a tenth of the max-life damage
   (erosion). The erosion uses the full damage, not the capped one: the reference computes it before the cap.
4. The caster recovers half of the cut damage (integer division), without going above its max life.
5. Messages, in this order: `GA;100;<lançador>;<alvo>,-<dano>` and, after, `GA;100;<alvo>;<lançador>,+<cura>` (the actor of the
   heal is the target, as in the reference). The heal is sent even when it is zero.

It only works against a living enemy in range. A spell that mixes life steal with healing is refused (project rule, see the open questions of this group).

### Heal (108)

The heal is the reference's spell heal formula, not the item one:

- `cura = sorteio × (100 + inteligência) / 100 + curas / 2`, with negative intelligence counting as 0, half of the
  heals (178) taken before the sum (integer division), and the total truncated to an integer.

The item heal is `sorteio × (100 + inteligência) / 100 + curas`, which is the table in spec 42 §3. It is not used by spells.

- Target: a living ally (the character itself counts) in range; any ally may be the target, not a monster.
- Does not exceed max life: the missing amount is the cap. Below 1 it does not heal (the reference applies nothing).
- Message: `GA;108;<lançador>;<alvo>,<cura>`, without sign, even when it is zero.

## Group 2 — AP and MP: steal and removal (84, 77, 101)

Lost points (the same rule for PA and PM): for each point, a roll from 0 to 100 is compared
with `arredondar(pontos que restam do alvo / pontos do turno × esquiva do lançador / esquiva do alvo × 0,5 × 100)`; the point is lost
if the chance is greater than or equal to the roll (`formulas::points_lost`, `spec 42` §3). The dodge is that of PA (160) for
PA and that of PM (161) for PM. Never more is lost than the target has (project rule, which covers the case of zero chance with zero roll).

- **Removal of PA (101)**: the target loses the points. Messages: `GA;308;<lançador>;<alvo>,<não perdidos>`, if any point
  was dodged, and `GA;101;<alvo>;<alvo>,-<perdidos>`. The actor of the loss line is the target itself, as in the reference.
- **Steal of PA (84)**: the target loses the points as in removal, and the caster gains the same total. Messages:
  `GA;308;<lançador>;<alvo>,<não perdidos>` if there was a dodge; `GA;101;<lançador>;<alvo>,-<perdidos>,<duração>` (the actor is the
  caster, as in the reference); and, for the caster, `GA;111;<lançador>;<lançador>,+<perdidos>` (not in the reference; see the open questions).
- **Steal of PM (77)**: as for PA, with `GA;309` for the dodge, `GA;127;<lançador>;<alvo>,-<perdidos>,<duração>` for the loss and
  `GA;128;<lançador>;<lançador>,+<perdidos>` for the gain (not in the reference). It costs only PA, like the other spells.

The `GA` duration (third field) comes from the packet's `turns` in the reference. The table does not carry the duration, so
`1` is sent (the value the reference stores when the duration is zero; not in the reference). The effect is immediate: the target loses and the caster
gains now, in the current turn. Buffs with a duration, which would continue in the following turns, are not yet stored.

### Left out of this group

- **Gain of PA or PM (111, 128, 78)**: the reference stores a buff with a duration (111 with spell 115 repeats; in the
  caster's case, PA goes up at once). The effect lands on a chosen target (the caster itself or an ally), and the
  ally targeting serves only healing, so it waits for the buffs.
- **Removal of PM (127)**: for each target, the effect's roll is given to it; the lost points come
  from the points count with the MP dodge (161). What is left of the roll goes out as `GA;309` from the caster. What was lost
  becomes a buff of 127 with the lost value and the effect's turns (through the buff function, with no message when set). The message
  `GA;127;<alvo>;<alvo>,-<perdidos>` only goes out when the turns are 0 or 1 (the reference's condition). The current MP does not change
  at once (the reference does not call the MP swap for 127): the loss takes effect from the start of the target's next turn, read from the
  buff. Open: without the immediate change, the MP shown in the turn itself may differ from the client.
- **Effects 168 and 169** (PA/PM): not read yet.
- A target with zero dodge counts as 1, as in the reference's lost-points count (the same for both dodges).
- Buffs 788 (with value 101: the loss becomes a gain for the target) and 106 (redirection to the caster).

## Group 3 — teleport and push/pull (4, 5, 6)

- **Teleport (4)**: the caster goes to the spell's cell, if it is walkable in the fight and no living fighter is there. If
  not, nothing happens (the PA is spent). Message `GA;4;<lançador>;<lançador>,<casa>`. Project rule: the aim is a free cell in range,
  not a fighter; the teleport spell does not mix with healing or with damage (refused).
- **Push (5)**: the target, on the spell's cell, moves `distância` cells in the direction that goes from the origin (the caster's cell,
  because the target is on the spell's cell) to the target. It stops before a cell that is not walkable in the fight or that a living
  fighter occupies. If it did not move, nothing is sent. Message `GA;5;<alvo>;<alvo>,<casa nova>`.
- **Pull (6)**: the same, in the opposite direction (toward the origin). Message `GA;5;<lançador>;<alvo>,<casa nova>`: the reference
  sends type 5 for the pull too, with the caster as actor.
- **Distance**: the first value of the effect (`args[0]`, the minimum of the packet), fixed, as in the reference; the roll is not
  used.
- Target: a living enemy on the cell (as in damage). The reference pushes any fighter in the area; here the aim is a cell.

### Left out of this group

- **Push damage against an obstacle**: in the reference, when the target hits a wall or a fighter with distance
  remaining, it takes `(8 + 1d8 × nível / 50) × distância restante`, and whoever is behind it also takes half. Not done:
  the caster's level in the fight is missing (the `Hero` does not store a level), and the `1d8` die is not in the reference table.
- Traps on the path: the push stops at a trap; the reference's trap call does not exist in the fight yet.
- Held target (state 6, which the reference treats as immune to push) and the "hold" state.
- Turn condition (`turns <= 1`) of the teleport: the table does not carry the duration.

### Open questions

1. The direction between two cells of the reference was not read; the code uses the diagonal that follows the vector between the
   cells (`diagonal_towards`, not in the reference). For targets off a line, it may differ from the reference.
2. When the push hits and the reference makes the second push from the caster's cell with the distance moved,
   the project rule (move what fits, stop before the obstacle) gives the same result for a lone target. Not confirmed.

## Summary of the IDs in this group

| Id | Effect | Messages |
|---|---|---|
| 91 to 95 | life steal (water, earth, air, fire, neutral) | `GA;100` damage from the caster to the target, then `GA;100` heal from the target to the caster |
| 108 | heal | `GA;108` caster to target |
| 101 | removal of PA | `GA;308` dodge, `GA;101` loss (actor is the target) |
| 84 | steal of PA | `GA;308`, `GA;101` loss (actor is the caster), `GA;111` gain of the caster (not in the reference) |
| 4 | caster teleport | `GA;4;<lançador>;<lançador>,<casa>` |
| 5 | push | `GA;5;<alvo>;<alvo>,<casa>` |
| 6 | pull | `GA;5;<lançador>;<alvo>,<casa>` (the reference sends type 5) |
| 77 | steal of PM | `GA;309`, `GA;127` loss (actor is the caster), `GA;128` gain of the caster (not in the reference) |

## Not ported in group 1

- Melee attack path: the server only casts spells; no weapon strike goes through here.
- Per-spell item bonuses (ids 283 and 284) added to the roll.
- The caster's own buffs that change damage or healing: the heal of 178 and 179 (which enter before the formula in
  the reference), 781 and 782 (minimum and maximum of the roll), 106 (redirection to the caster), 87 with spell 1009
  (absorption), 107, 114, 79, 9, 138, and reflection on trigger when receiving damage. The buffs are not yet stored.
- `XdY+Z` dice of the packet: the table carries only minimum and maximum, so the roll is uniform between the two (as for damage,
  `spec 42` §4).
- Colour number of the damage `GA` (the element, after the comma): the reference sends it; it is sent without, as for direct damage.
- Monster checks (a death that ends the turn) and the life tree.
- Spells with a duration (turns greater than zero): the reference stores a buff; the table does not carry the duration, so
  every effect here is immediate.

### Open questions (group 1)

0. Does the reference send `GA` for the caster's gain in 84 and 77? No explicit message appears in the excerpt read
   (the gain goes through the buff function); `GA;111` and `GA;128` are sent so the client follows along. To be checked.
   The duration numbers and the `+` on the gain are also not in the reference.
1. The heal from steal (`GA;100` from the target) is sent with a `+` sign; the reference sends the number without a sign. The
   client accepts `+` as far as is known, but it has not been verified against the original client.
2. A spell that mixes steal with healing is refused: the reference was not read for that case.
3. The target of the heal is an ally on the cell; the reference may use the spell's area (not read in this section).
## Group 4 — effects with duration and armour

Covers the buff function, the renewal of shield and buff at the end of the turn, the reading of stat effects, and effects 122 to 126, 265 and 266 to 271.
The spell table carries turns, chance and the data of each effect (format `efeito,min,max,turnos,chance,dados`); the reader also accepts the older format.

- **Value**: the roll of the effect's dice (`XdY+Z`, as in the reference; `nd0+0` gives from 0 to n). With no dice on the line, the
  value is the uniform roll between the minimum and the maximum.
- **Which effects become buffs**: stats, stat losses, damage, damage %, resistances and their losses,
  dodges, heals, and armour 265 (the stat buff list); the reduction 105; and the stat steals
  266 to 271 (the target gains the loss 152 to 157, the caster gains the stat 123, 125, 119, 126, 124 or 118). The ids
  122 to 126 and 265 to 271 are confirmed against the reference; the others on the list use the same template and are to be checked one by one.
- **Message**: `GA;<efeito>;<lançador>;<portador>,<valor>,<turnos>`, with the turns already counted as below. Effect 105
  sends no message. The buff display packet (`GIE`) is not sent yet.
- **Turn count** (buff function): a shield spell (1, 4, 5, 6, 7, 14, 18, 20) cast by someone else gains 1 turn;
  a buff the caster puts on itself gains 1 turn, except effects 84 and 950, spell 446, and spells 114, 138 and 170,
  which do not gain. A monster buff with 0 turns becomes -1 and lasts the whole fight.
- **End of turn** of a fighter: the shield-spell buffs it cast, on any fighter, lose 1 turn; then
  its buffs that are not shields lose 1 turn; whatever reaches 0, or whose caster died, goes out. This is called when passing the
  character's turn and at the end of each monster's turn. The reference does this at the end of the owner's turn (to be checked in the fight).
- **Sheet with buffs**: the base sheet plus the sum of the buffs; each number is read as the reference reads it: strength minus 157,
  intelligence minus 155, luck minus 152, agility minus 154, vitality minus 153, wisdom minus 156, damage minus 145,
  range minus 116, PA plus 120 minus 101 and 168, PM plus 78 minus 127 and 169, each resistance minus its loss, and a
  quarter of wisdom added to the two dodges. Id 112 is stored as 121.
- **Armour**: in damage, after the % resistance and before the flat one. Each 265 counts for the spell that
  put it: 1/452 only against fire, 6/453 against earth and neutral, 14/454 against air, 18/451 against water, with the stats
  of whoever cast it. Any other counts against everything, with the target's stats. Each 105 counts against everything with the target's stats.
  The value is `valor × (100 + inteligência/2 + característica do elemento/2) / 100`. When it is above 0, `GA;105;<quem bate>;
  <alvo>,<armadura>` goes out before the life change.

Out of scope here: PA and PM gains with a duration (111, 120, 78) and losses with a duration (168, 169), which are described in Group 4b; poison (damage with turns)
is covered in Group 4f; removal of buffs (`debuff`) is covered in Group 4e; the melee
strike of the monster does not go through armour.

## Group 4b — PA and PM with duration

- **Loss of PA (101)**: for each target, roll, and count the lost points with the PA dodge (160). What is left goes out as
  `GA;308` from the caster. The lost amount becomes buff 101 with the effect's turns. `GA;101;<alvo>;<alvo>,-<perdidos>` goes out **always**
  (no turns on the line). The target's current PA drops at once only if it is the fighter whose turn it is (the reference removes the current PA only for
  that fighter). For the others, the loss takes effect at the start of the next turn.
- **Loss of PM (127)**: as for PA, but without an immediate MP drop; the message goes out only with turns 0 or 1 (see Group 2).
- **Gain of PM (128)**: buff 128 with the effect's roll and the turns; `GA;128;<lançador>;<alvo>,<valor>,<turnos>` (the
  message from the buff function, with the turns already counted). If the target is the caster itself and it is playing, the PM goes up at once
  (the reference does this; the code applies the same rule only for the caster). Effect 115 (PM repeated among targets) is not read and stays a plain 128 (not in the reference; to be checked).
- **Start of turn**: the fighter's PA and PM are the sheet (`max_ap`, `max_mp`) plus what the PA and PM buffs give, read
  as the effect reading over the buffs alone: PA = 111 + 120 - 101 - 168; PM = 128 + 78 - 127 - 169. The sheet already
  includes the worn items (the `Hero` adds them), so the delta comes only from the buffs, with no double count.
- **Monster**: the choice of damage spell checks the current PA (`f.ap`), not the sheet's.

Not done: the PA gains 111 and 120 and the PM gain 78 (no spell read), the losses 168 and 169, the steal of PA and PM (84,
77), which still changes the points at once without a buff (to be checked), and effect 115.

Open question: a PA loss with 0 turns on a monster becomes a buff of -1 (it lasts the fight). That is what the reference does; it has not been confirmed that the real table carries 0 turns for 101.

## Group 4c — vitality (125 and 153)

Max life is the max base plus buff 125, minus erosion. Read life is the raw life plus buff 125. Erosion lowers max life.

- **When buff 125 is put** with value `v`: life and max life go up by `v` (in the reference the read life is the raw life plus the buff,
  and the max is the base plus the buff; putting the buff changes both).
- **When it ends** (turns reset to zero, or the caster dies, in the end-of-turn count): life and max life go down by `v`. The
  raw life stays the same, so the read life goes back to being the raw life.
- **Damage**: the reference takes damage from the raw life; since the life already includes the buff, the effect is the same.
- **Life stored after the fight**: the raw life, that is, life minus the buffs 125 still active (`hero_life`).
- **Loss 153**: does not change life or max; it only lowers the vitality stat, as read
  by the effect reading. It has no effect on life.
- Message: buff 125 goes out like the other stat buffs (`GA;125;<lançador>;<alvo>,<valor>,<turnos>`).

Open questions: (1) when the buff ends and the raw life falls below zero, the reference does not check death at that moment, and neither does the code (to be checked); (2) healing has no cap by max with buff: the reference uses the max life with buff, which covers it.

## Group 4e — undo spell (132)

- For each target: if it is hidden, it leaves the hiding place (hiding is not handled here); then `debuff`; at
  the end, `GA;132;<lançador>;<alvo>`, after everything else.
- `debuff` walks the target's buffs, in this rule order:
  - buff 293 stays;
  - buffs from spells 52, 197 and 228 go out, with no message;
  - buffs from spells 431, 433, 437, 441, 443, 1104 and 1105 stay;
  - the others go out if they are dispellable.
- With the caster equal to the target, each undone PA or PM buff is also undone in the current score, with a message:
  78 and 128 (PM gain): `GA;127` with `-valor` and the PM goes down; 111 and 120 (PA gain): `GA;101` with `-valor` and the PA goes down;
  168 (PA loss): `GA;111` with `valor` and the PA goes up; 169 (PM loss): `GA;128` with `valor` and the PM goes up.
- Dispellable: the reference sets `debuff = true` for the spells on its list (1, 4 to 7, 14, 18, 20, 45, 89, 99, 115, 126,
  127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701, 704) and for effects 606 to 611,
  125 and 114. The 101 and 127 put by another spell do not go out. The 293 never goes out. The field `Buff.debuffable` follows
  this (the spell list is in `DEBUFF_SPELLS`). The other effects with `debuff = false` in the call were not checked.
- After removing the buffs, the reference puts back the ones that stayed (by timer, with sending off). By the count of the
  buff function, the turns stay the same, so they are not recounted. The `GIE` is not sent back.

Open questions: (1) the hidden state does not exist on the server; (2) the reference uses the current PM and PA without a floor of
zero; here the value is cut at zero.

## Group 4d — effect chance

- One roll from 0 to 99 serves the whole cast, not one roll per effect.
- An effect with chance 0 or 100 always applies and does not take a band.
- The others split the roll into bands, in list order: an effect applies when the roll is greater than the start of its band and
  less than its end (`jet <= curMin || jet >= chance + curMin` skips it). The band moves with the effect's chance, whether or not it applied.
- Project rule: the roll comes from `roll(seed, 0)`; it is not the reference's roll. Function `spells::chance_bands`.
- Open question: the reference uses another roll for spell 101 (odd from 1 to 75) and for 574 (0 to 96), which was not read
  carefully; here they use the common roll. The application chain with the area is also not read (the cell index).

## Group 5 — blocked

**Summons 180 and 181**: blocked until the summon model exists in the Rust server (a new fighter with its own sheet,
owned by its owner, with its own turn and death). Today `Fight` holds only characters and group monsters, and the reference's fighter
is a class with several subclasses (monster, summon, clone). Only the buff function above was read for these.

## Group 4f — poison and heal over time

- **Rule**: a damage (96 to 100), life steal (91 to 95) or heal (108) with turns greater than zero does not act on the
  cast. It stays as a buff on the target, with the cast's roll value and the effect stored to be rolled again.
  Confirmed in the reference: at the cast there is no action, only the buff function with the effect, value 0 and the turns.
- **At the start of each turn of the target** (after PA and PM, before the fighter's turn start): for each effect in the list
  of time effects (91 to 100 and 108, in that order; to be checked), each buff of that effect is applied again as an immediate effect of
  the caster, by the same path as the cast (`apply_effect` with 0 turns). The roll uses a new seed.
- **Death**: if the target dies, its turn does not happen (no turn start and no monster play), and the fight goes on
  with the next living fighter. If the fight ends, it stops.
- **End of turn**: the buff counts the turns with the others (`end_turn_buffs`).
- **Messages**: the cast sends nothing; on the turn, the same messages as direct damage or heal.
- **Project rule**: the order within the turn start; `TurnFinished` is not sent for whoever died before playing. The
  removal by undo spell (132) removes the poison, because it is dispellable (to be confirmed).
- **Open questions**: whether the reference sends a buff packet at the cast (the ninth argument of the buff function), not confirmed;
  the exact order of the turn start relative to the state packet (`states`).
- **Tests**: `a_poison_does_nothing_at_the_cast_and_takes_life_at_each_turn_of_the_holder`,
  `a_poison_that_kills_the_holder_ends_its_turn_before_it_plays`, `a_heal_over_time_heals_at_each_turn_of_the_character_and_not_at_the_cast`.
## Group 4g — summons

- **What it is**: a fighter created in the middle of the fight by a fighter (a summon). It keeps the summoner, has the sheet
  of a monster and, if the summoner is a character, raises stats 118, 119,
  123, 124, 125 and 126 by its level over 100. The level bonus is not yet wired (see the open questions).
- **Rules in force**:
  - `Fight::summon(owner, sheet, cell)` puts the fighter on the same team as the summoner, with an id below the monster ids
    (the smallest id in the fight minus 1), in the turn order right after the summoner, and returns the id. A cell occupied by a
    living fighter is refused (None).
  - It plays like a monster (`monster_turn`), against the first living fighter of the other team (`foe_of`). A group monster
    keeps playing against the first living character.
  - It does not count toward the end of the fight: `outcome` looks only at fighters without a summoner. So a dead character loses the
    fight even with the summon alive.
  - Death: when the fighter dies (damage, life steal), its summons die at once, without a turn of their own
    (`kill_summons`). They give no XP and no drop (they are left out of `foes`).
  - Damage and erosion: the summon is not a character, so it does not lose max life through erosion.
- **Not done**: the message to the client (the summon's `GM|+` and the new turn order). `summon`
  sends nothing itself; the caller sends those messages. Summons 181 (monster grade) and 180 (caster's
  clone) require this message.
- **Open questions**: the level bonus of the sheet for a character summoner is not wired; whether the reference sends
  the new fighter in `GM|+` with the sheet already set, and the exact order of the messages; whether group monsters attack the summons
  (here no: they attack only characters, per the current rule of `target`).
- **Tests**: `a_summon_takes_the_turn_after_its_summoner_on_a_free_cell_and_a_taken_cell_is_refused`,
  `a_summon_plays_like_a_monster_against_the_other_team`, `a_summon_dies_with_its_summoner`.

## Group 4h — summon messages

- **What it is**: when `Fight::summon` puts the summon in the fight, the client must be told. The server sends two messages, in order.
- **Rules and messages**:
  1. `GA;181;<lançador>;<corpo>`: the body is the actor line of a monster fighter, without the `GM|` prefix. Format:
     `+<célula>;1;0;<id>;<monstro>;-2;<figura>^<tamanho>;<grau>;`
     `<cor1>;<cor2>;<cor3>;0,0,0,0;<vida máxima>;<PA>;<PM>;<equipe>`. The body comes from the grade's `Look` (the monster,
     the grade, figure, size and colours from `monstros.txt`) and from the stats of the fighter already created.
  2. `GA;999;<lançador>;GTL|<ordem de turnos>`: the new order, with the summon right after the caster.
- **Project rule**: the format is the one the reference builds (see above), but it has not been checked against the reference client. The
  order of the two messages is also an open question (below). No actor line of a fighter was written in the
  server before this one (`GIC` sends only the cell).
- **Done**: `Sheet` has `look` (`monsters::Look`, read from the grade's model in `with_sheets`); `Fight::summon_messages`
  builds the two messages.
- **Not done**: nothing calls `summon_messages` yet (effect 181 will call it); the level bonus
  (`getBaseStats`) does not enter the stats of the line.
- **Open questions**: whether the reference's summon actor line carries the team at the end (here it does); whether the client accepts `GA;181`
  without the `GM|` message before it.

## Group 4i — effect 181 (monster summon)

- **What it is**: effect 181 of the spell summons a fighter for the caster.
- **Rules**: it acts only if the target cell has no fighter and if the caster's living summons are fewer than the
  limit (set by effect 182; for a character the base is 1).
- **Arguments**: the first is the monster id, or several separated by `:` (one is rolled); the second is the grade, or several
  (one is rolled). A grade the monster does not have: any grade of the rolled monster. No monster: nothing.
- **Project rule**:
  - `feiticos.txt` accepts a list with `:` in the first two arguments (`Effect::min_list`/`max_list`; `min`/`max`
    still give the first value). The line is split only at the first six `:`, because the last field (effects) may have
    lists. `Effect` is no longer `Copy` because it holds vectors.
  - The target of a summon spell is the caster itself (the cell is what matters). A summon spell does not mix with healing, damage or
    teleport.
  - The limit is 1 plus the sum of the values of the effect-182 buffs. No spell gives those buffs yet, so the limit is 1.
  - `Fight::with_summon_sheets` receives the sheets of all the grades of `monstros.txt` (`Monsters::sheets`, a copy per fight;
    this has a cost). A fight without sheets: effect 181 does nothing.
  - The grade roll uses the spell's seed (`spells::pick`), as for damage.
- **Done**: `Fight::summon_effect` (effect 181 in `apply_effect`), `Fight::summon_limit`, `Fight::summon_messages`,
  `spells::pick`, `SUMMON_EFFECT`. The messages `GA;181` and `GA;999` go out through `summon_messages`.
- **Tests**: `an_effect_argument_may_be_a_colon_list...` (reading), `a_summon_spell_adds_one_summon_on_a_free_cell_up_to_the_limit`
  (through `Fight::cast`: one summon, the limit, an occupied cell, no sheets), `a_summon_sends_its_actor_line_and_the_new_turn_order`.
- **Open questions**: whether the reference places the summon on the target cell and not on the caster (here the target is the caster, and the cell is taken separately); whether
  the character limit is 1 even without effect 182 (not in the reference); the grade roll's seed is not the reference's.

## R7-B3 — Critical summon (181)

Effect 181 has no critical branch of its own. The critical changes only the effect list of the level (`feiticos-criticos.txt`), and the same summon is made. The character's `Fight::cast` swaps the level for the critical level (`critical_level`) and goes through `apply_spell` and `summon_effect`. A test is still missing that proves that the critical 181 summons and the normal one does not, and that the critical summon appears after `GA;300`/`GA;301`: `a_critical_summon_spell_summons_only_on_a_critical_through_effect_181`, in `fight/`.

## Not ported: poison, summons and monster AI

- **Poison**: implemented. Poison is effect 96 to 100 with turns greater than zero (the cast puts the buff with value 0). The poison spells are 66, 164, 71, 196, 219, 181 and 200.
  The start-of-turn trigger walks the list of start-of-turn ids in list order and, for each buff with that id, applies the effect as direct (turns at -1), with the original caster as the cause, through the direct damage path.
  - Not yet: the list of start-of-turn ids is not copied in full; only the ids are used.
  - Not yet: `fight/` needs the point where the start of turn applies the buffs from the list (after PA and PM are set, near `next_turn`).
- **Buff display (`GIE`)**: the packet for spell buffs is not written.
- **Summons 180 and 181**: parts a and b are done (the fighter and its messages); the message wiring and effects 180 and 181 are not done. The fighter created in the middle of the
  fight is a large item: a new fighter type with its own turn and death, which leaves with the summoner.
- **Summons, next steps**: (1) the summon's `GM|+` message and the new turn order, tied to
  `Fight::summon` (see `session/` and `retro-protocol/src/map.rs`, `ActorChange`); (2) effect 181 (read, done) and effect 180 (open); (3) the death of
  the summons follows the rule above, without a reading of the reference's fighter death; to be checked.
- **Effect 180 (caster's clone)**: needs the actor line of a character, which the server does not have yet. Start with the monster case
  (it exists in `summon_messages`), then the character case with its sheet.
- **Effect 182 (summon limit)**: does not yet give a buff, so the limit is always 1.
- **Monster AI**: not started. It depends on reading the reference's whole AI, in parts of about 80 lines; only AI 1 (random) and 2 (aggressive) are to be ported.
  The current `monster_turn` already has the grade's range and damage spell.
- **Points to check**: the format of the summon actor line against the client; whether `GA;181`
  needs `GM|` before it; and the copy of `monsters.sheets` per fight, which should become `Arc` if it weighs too much.
- **Starting point**: `Fight::summon_effect` and `Fight::summon_messages` in `crates/game-server/src/fight/summons.rs`.

## Tests of the groups above

- `formulas::tests`: heal by the spell formula (`heal_rides_on_intelligence_and_adds_half_the_heals`) and the element
  of the steal equal to that of the damage in the same order (`steal_effects_keep_the_element_of_the_damage_in_the_same_order`).
- `retro-protocol` (`fight.rs`): the `GA;108`, `GA;101`/`111`/`127`/`128` and `GA;308`/`309` round trip (`life_heal_and_ap_actions_round_trip...`); `GA;108` without sign.
- Buff tests (`fight/`): `an_ap_steal_moves...`, `a_target_with_no_ap_loses_none...`, `an_mp_steal_moves...`, `an_ap_removal_takes_points...`. The conservation rule (what the target loses is what the caster gains) does not depend on the roll.
- Movement tests (`fight/`): `a_push_moves_the_target_one_cell_away_from_the_caster`, `a_push_into_a_fighter_or_a_wall...`, `a_pull_moves_the_target_one_cell_towards_the_caster`, `a_teleport_moves_the_caster...`; protocol round trips for `GA;4` and `GA;5`.
- `game-server` (`fight/effects.rs`), through `Fight::cast`:
  - `a_life_steal_takes_the_damage_and_gives_the_caster_half_of_it`;
  - `a_life_steal_is_cut_at_the_life_the_target_had_and_heals_no_more_than_the_missing_life`;
  - `a_heal_gives_an_ally_or_the_character_life_up_to_its_maximum`;
  - `a_spell_that_mixes_a_heal_with_a_hit_is_refused`.
## Monster sheet stats

The monster sheet (`monstros-fichas.txt`) may carry two more fields after
the spells: `c1,...,c5` and `i1,...,i4`. The 9-field sheet remains valid (without stats). A line with 11 fields
must have exactly 5 stats and 4 numbers; otherwise it is refused with the line number.

Link to the grade's stats (`FightStats::of_monster_grade`):

- c1→118 (strength), c2→124 (wisdom), c3→126 (intelligence), c4→123 (luck), c5→119 (agility);
- i1→121 (damage), i2→138 (% damage), i3→178 (heals), i4→182 (summons);
- then, as the reference does for a grade with more than five resistances, wisdom 124 is
  replaced by three times the sixth resistance (the PA dodge). This is a grade rule that also applies to the
  9-field sheet (without stats). It is the reading adopted here. The number of resistances in the reference note is to be checked.

The monster summon limit (182) comes from the fourth number `i4`. Tests in `monsters.rs`: the sheet with the two
fields, the sheet without them, and the bad lines.

## Targets by area (`feiticos-alvos.txt`)

Each spell level may have a line in `feiticos-alvos.txt`: `feitico:nivel:area:alvos`.

- `area`: two letters per effect, in the order of the effects (the shape and size of the zone, read by `sight::read_zone`);
  `-` when there is no area. An effect without an area, or without the level's line, hits only the target cell (shape `P`).
- `alvos`: one number per effect, separated by `,` (the effect's target number, `TE`); `-` when there is none. A missing number
  counts as 0.

Refused with the line number: a level not in `feiticos.txt`, an area with a size other than two letters per
effect, more targets than effects, and a number that is not a number. The file is optional: without it, each effect has a one-cell
area and `TE` 0. The loader (`spells::load`) reads the file only when it exists.

Not yet wired to the cast: `SpellLevel::zone(num)` and `SpellLevel::target(num)` are the reading; the choice of targets in
`Fight::cast` is described in the next section. Tests in `spells.rs`: reading with area and targets, a level without area, bad lines, and the loader
with and without the file.

## Choice of targets by area and by target number

Reference rule. For the effect with number `num` (in the level's order):

- the cells are the effect's area around the chosen cell (`sight::zone`, the shape and size of `num*2`), with the
  caster as the origin of the direction. Bit 5 of the target number (`TE`) puts the caster's cell among the cells;
- it hits the living fighter who is on one of these cells and passes all the bits set in `TE`: 1 not ally; 2 not the
  caster; 4 ally; 8 summon; 16 not summon; 32 the caster; 64 ally and not the caster; 1024 nobody. `TE` 0
  hits everyone in the area, allies and the caster included;
- the list of each effect is applied in the order of the fighters in the fight; an empty list does nothing. Each target receives the seed of the
  cast, and the following ones a seed shifted by their number (the first keeps the same seed as before).

Code changes (`fight/`):

- `Fight::cast`: the cell must exist on the map and be in range; there need not be a fighter on it. The refusals that the reference does not have were removed:
  "the damage spell only goes to an enemy", "the heal only goes to an ally", "a benefit spell only to a living one", "heal with damage", "teleport
  mixed" and "summon mixed". The PA and range checks stay.
- `Fight::apply_spell` (new): the chance roll once, then the loop over the effects with `effect_targets`.
- `Fight::effect_targets` and the function `passes` (the bits of `TE`).
- The teleport and the summon (181) still act once, on the caster and the cell, as before. Their cell rule
  has not been checked against the reference and is not yet done.
- The monster AI (`cast_without_moving`) chooses the same spell and the same cell as before (the nearest enemy) and
  applies the spell by the same rule. The AI's choice is not from the reference until the reference is checked.

Behaviour fixed by tests in `fight/`:

- a damage and a heal in one cast hit the enemy (target 1) and heal the caster (target 32) (`a_damage_and_a_heal_in_one_cast_hit_the_enemy_and_heal_the_caster`);
- an area effect hits every enemy of its zone (`an_area_effect_hits_every_enemy_of_its_zone`);
- target 0 hits an allied summon standing in the area and the enemy in the area (`target_zero_hits_an_ally_standing_in_the_area`);
- an empty cell in range is already a valid target; a heal on a monster with target 4 does not heal it; a teleport mixed with damage is not refused.

## Launch rules: level fields

Launch rules come from the reference. The table generator writes the line of `feiticos-alvos.txt` with ten fields:
`spell:level:area:targets:line:empty:per_turn:per_target:cooldown:modifiable_range`.

New fields of each level (`SpellLevel`):

- `line_only` (`line`): 1 = the spell only casts in a straight line;
- `needs_empty` (`empty`): 1 = requires an empty cell; the value is stored, but the cast check does not use it;
- `per_turn`: times per turn the caster can cast the spell (0 = no limit);
- `per_target`: times per turn on the same target (0 = no limit);
- `cooldown`: turns until it can be cast again (0 = no wait);
- `modifiable_range` (`modifiable_range`): 1 = the caster's range (effect 117) adds to the maximum range.

Reading rules:

- a line has 4 fields (the old format, `spell:level:area:targets`; the six new ones are 0/false) or 10 fields;
  any other number is refused with the line number;
- the new fields are numbers: `line`, `empty` and `modifiable_range` accept only 0 or 1; `per_turn`, `per_target` and
  `cooldown` accept non-negative integers;
- a level that is not in `feiticos.txt` is refused.

The cast check and the record of casts are described in the next two sections.

Tests (in `spells.rs`): a 10-field level reads the six values; a 4-field one keeps them at zero; a binary field
with another value, a 10-field line with a wrong number, and a negative number are refused with the line.

## Launch rules: record of casts

Each successful cast by a fighter (character or monster) becomes a record with: the spell, the target (the living fighter on the target cell, or none)
and the level's wait (`cooldown`).

- `Fight::cast` writes the record after paying the PA and before applying the effects; the record's wait is the level's.
- The countdown runs once per turn of the fighter, at the end of the turn, together with `end_turn_buffs`: each record
  of the fighter loses 1, and those that reach 0 or less leave the list. So a record with wait 2 blocks the caster's next turn
  and disappears at its end; with wait 0 it disappears at the end of the turn itself.
- Queries, used by the character check and by the monster AI: how many records of a spell the caster has
  (`per_turn`), how many of those are on the same target (`per_target`), and whether any still has a wait above 0 (`cooldown`).

Code (`fight/effects.rs`): field `launched` in `Fighter` (a list of `Launch`), written in `Fight::cast`, counted in
`end_turn_buffs`, with the queries `Fight::launches` and `Fight::on_cooldown`.

Tests: a cast records the target and the wait; wait 2 blocks the next turn and leaves at its end; wait 0 leaves at the end
of the caster's turn and does not block; an empty target records none; the count does not touch the records of another fighter.

## Launch rules: character check

The reference's order of checks. Items 2 (traps) and 3 (states) are left out, since they
do not exist here. The order, and what each refusal sends to the client:

1. not the character's turn: refused with no message;
4. turn PA less than the cost: `Im1170;<PA do turno>~<custo>`;
5. the target cell does not exist on the map: `Im1172`;
6. spell with `line` 1 and a target outside the four diagonals from the caster's cell (any distance):
   `Im1173`;
7. spell 67: no sight from the caster's neighbouring cell, in the direction of the target, up to the target: `Im1174`;
8. spell that requires sight: the sight from the caster's cell to the target must pass, and no living fighter may be on a
   middle cell (the reference's sight check; the caster and the target do not count): `Im1174`;
9. range: the distance from the caster's cell must lie between the level's minimum and maximum. Maximum: the level's; if
   `modifiable_range` is 1, the caster's effect 117 is added (with the buffs) and, if it falls below the minimum, it becomes minimum + 1;
   finally, below the minimum it becomes the minimum. Out of range: `Im1171;<mínimo>~<máximo>~<distância>`;
10. the caster has a record of the spell with wait above 0: refused with no message;
11. `per_turn` > 0 and the caster already has `per_turn` records of the spell: refused with no message;
12. `per_target` > 0, there is a living fighter on the target cell, and the caster already has `per_target` records of the spell on it:
    refused with no message.

A refusal with `Im` sends that message and then the action refusal (`ActionRefused`), which the other
refusals already send, so the client unlocks the action. This has not been checked against the reference.

Not done: spell 67 uses the "direction of the target" from the caster. There is a direction only when the target is on a
diagonal (`sight::straight_direction`). Without a straight line, this section does not check 67, and the direction rule is not yet checked against the reference.

Changes (`fight/effects.rs`): `Fight::cast` now runs these checks and writes the record after the PA. Before this,
the refusals were all silent, and the range check had no maximum rule with effect 117.

Tests: one refusal per case (turn, PA, cell, line, 67, sight, range, wait, per turn, per target), and the message of
each of the four `Im` refusals (1170, 1171, 1172, 1173, 1174); a cast that passes writes the record.

## Launch rules: monster check

Short check for monsters: PA, wait, the per-turn limit and the per-target limit (on the fighter of the target cell).
When choosing where to cast from, the range and sight of the character check also count (with `modifiable_range` and the caster's
effect 117; sight from `line_of_sight` from the chosen cell, with fighters in the middle blocking).

Changes:

- `Fight::monster_may_launch` (PA, wait, per turn, per target) and `Fight::reach_ok` (range and sight from a
  cell) are used by **all** the AI's spell choices: the damage one (`monster_spell` and `monster_turn`), the
  heals (`monster_heal`, `best_heal`), the buffs (`monster_buff`), the summons (`summon_step`), the
  one of `cast_without_moving`, and the one of the monster of AI 102 (`ia102_buff`, `reaches_from`). A spell that fails leaves the choice; the AI goes on
  with the next one.
- Every monster cast writes the record: damage, heal, buff and summon. The record's target is the living fighter
  on the cast cell, and the wait is that of the monster's own level.

Not done:

- The diagonal line check (`line`, `Im1173`) does not enter the AI, because `canLaunchSpell` in the reference does not list it; a monster may choose a line spell outside the diagonal. To be checked whether the reference applies it
  in the cell choice.
- The summon uses the monster's own cell as the target for the per-target limit (the summon's cell is not
  in the choice), so it has no per-target limit.

Tests: a choice that fails by wait is not cast, and the AI chooses another spell; the per-turn limit of a monster;
the spell range with `modifiable_range` in the AI; a monster cast writes the record.
## Launch rules: summary

What `Fight` does for each spell, following the reference's rules (the character check order and the monster checks):

- **New fields**: `feiticos-alvos.txt` accepts the 4-field line or the 10-field one (`line`, `empty`, `per_turn`,
  `per_target`, `cooldown`, `modifiable_range`). `empty` is stored and not checked.
- **Record**: each character or monster cast writes `(feitiço, alvo ou nenhum, espera)`. The wait
  drops 1 at the end of the caster's turn; whatever reaches 0 disappears.
- **Character check**, in the reference's order: turn; PA (`Im1170`); cell (`Im1172`); line (`Im1173`);
  spell 67 (`Im1174`); sight with fighters in the middle (`Im1174`); range with effect 117 when `modifiable_range`
  (`Im1171`); wait; per-turn limit; per-target limit. The refusals with no message send only the action refusal.
- **Monster AI**: the short check (PA, wait, per turn, per target) and the range and sight from the chosen
  cell, in all spell choices (damage, heal, buff, summon, the AI 102 monster, and `move_to_cast`).

Open items of this section (not yet checked against the reference):

1. Spell 67 checks sight only when the target is on a diagonal (`sight::straight_direction`). Without a straight line,
   the "direction of the target" is not defined here.
2. The line check (`line`) does not enter the AI's choice: a monster may choose a line spell outside the
   diagonal. The reference may apply it in the cell choice.
3. The summon (181) has no target cell for the per-target limit, so it has only the per-turn limit and the wait.
4. The refusal with `Im` also sends `ActionRefused` (see the refusal section below).
5. The ten-field format is proven only by the reading tests. A real `feiticos-alvos.txt` file written by the
   table generator has not yet been read.

## Critical and failure (reader of `feiticos-criticos.txt`)

The table generator writes this table next to `feiticos.txt` (optional). It has one line per spell and
level, with nine fields separated by `:`: `spell:level:critical_rate:failure_rate:failure_ends_turn:sprite:sprite_infos:critical_targets:critical_effects`.

- Split only at the first eight `:` (`splitn(9, ':')`), because the critical effects, at the end, may contain `:` (lists of effect 181).
- `critical_rate` and `failure_rate`: numbers; 0 means there is no roll.
- `failure_ends_turn`: 1 or 0.
- `sprite`: a number; `sprite_infos`: text (`-` when there is none).
- `critical_targets`: one target mask per critical effect, separated by `,` (`-` when there is none).
- `critical_effects`: the format of the effects in `feiticos.txt` (`-` when there is none).
- Without the file: rates 0, no critical effect, sprite 0 and empty information. A level with no line in the file has these values.
- The area of `feiticos-alvos.txt` has two characters per normal effect and two more per critical effect (the critical `num`
  is at position `(normais + num) × 2`). The critical file is read before the targets file, for that count.

Not yet wired to the launch: the failure, the critical and the refusal message are described in the next sections.

## Spell failure (`GA;302`)

Reference rule, after the check and after taking the PA:

- The failure roll happens only when the failure rate is not 0. Failure happens when a roll from 1 to the rate gives the rate itself.
- On failure, the server sends `GA;302;<lançador>;<feitiço>` in place of `GA;300`. No effect is applied. The cast is not recorded
  (neither the wait nor the limit counts). Then the PA message comes (`GA;102`).
- If the flag `failure_ends_turn` is 1, the caster's turn ends (the normal turn pass, `Fight::pass`).

Implementation: the roll uses the cast's seed with another salt. Monsters are covered in the monster section below.

## Critical hit (`GA;300`, `GA;301`, critical effects)

Reference rule, after the failure and before the effects:

- **Character's rate**: `rate' = critical_rate − efeito 115` (critical bonus, with buffs); then
  `rate' = trunc(rate' × 2,9901 / ln(agilidade + 12))`, with agility = effect 119 (negative counts as 0); finally
  `rate' ≥ 2`. A roll from 1 to `rate'` is critical when it gives `rate'`.
- **Monster's rate**: `rate' = critical_rate`, without the calculations above.
- **Messages**: `GA;300;<lançador>;<feitiço>,<célula>,<sprite>,<nível>,<informações>` and, on a critical, right after,
  `GA;301` with the same text. The sprite and the information come from `feiticos-criticos.txt` (0 and empty when there is none).
- **Effects**: on a critical, the critical effects with the critical target masks; without a critical, the normal ones. The area of the
  critical effect `num` is at position `(normais + num) × 2` (`SpellLevel::critical_level`).
- The cast (wait, limit) is recorded as before; only a failure is not recorded.

Implementation: the critical roll has a different seed from the failure roll. The 115 bonus and the agility come from
`total_stats` (with buffs). The calculation is `formulas::critical_rate`.

## Refusal with message (`Im` and `GA;102 … -0`)

Reference rule: when the check refuses the cast and there is an `Im` message (PA, cell, line, sight, range), the reference sends the message and then `GA;102;<lançador>;<lançador>,-0` with nothing else. This replaces the `GA;0`
(`ActionRefused`) that is sent after the message. The refusals with no message (turn, wait, limit, spell not
known) keep `GA;0`: the reference does not send the `GA;102` line for them.

Implementation: `refusal(caster, info)` sends `Im` and the `GA;102 … -0` line (without an action number, as in the refusal).

## Criticals, failure and refusal: summary

What the character's `Fight::cast` does now, after the check and after taking the PA (reference rule):

- **Failure**: a roll from 1 to `failure_rate` that gives the rate itself (0: no failure). Sends `GA;302;<lançador>;<feitiço>`,
  no effect, no cast recorded; then the `GA;102` of the PA. With `failure_ends_turn` = 1, the turn ends.
- **Critical**: rate `critical_rate` − effect 115, then `trunc(taxa × 2,9901 / ln(agilidade + 12))` with
  agility = effect 119 (negative as 0), minimum 2; a roll from 1 to that rate. Sends `GA;300` (with sprite and information) and
  `GA;301` with the same text; applies the critical effects with the critical target masks and the area `(normais + num) × 2`.
- **Refusal with `Im`**: `Im` and then `GA;102;<lançador>;<lançador>,-0`, in place of `GA;0`. The refusals without
  a message keep `GA;0`.
- **Reader**: `feiticos-criticos.txt`, nine fields, `splitn(9)`, optional.

Open items (not yet checked against the reference):

1. The failure and the critical of monsters are wired into all the monster cast paths (damage, heal,
   buff and summon), but only a check against the reference closes the case.
2. The 115 bonus with buffs is tested in the fight. The calculation has not been checked against the reference in a real match.
3. The real format of `feiticos-criticos.txt` (the table generator) has not yet been read from a real file.
4. The seed of the rolls (the salts of the failure and the critical) is the project's choice, not the reference's roll order.

## Monster failure and critical

The damage spell that the AI (`monster_turn`) chooses goes through the same reference rule.

- **Failure**: the roll from 1 to `failure_rate` also applies to the monster. On failure it sends `GA;302;<monstro>;<feitiço>` and
  does not apply the damage nor record the cast. The monster's PA goes out as before (`GA;102`). There is no extra turn end: the
  monster's action already ends there.
- **Critical**: the monster's rate is `critical_rate`, without the character's calculations (the reference does not apply them to it). Roll
  from 1 to that rate. On a critical it sends `GA;300` and `GA;301` with the sprite and the information of the level. On both monster
  damage paths (`cast_without_moving`, which applies the whole level with `apply_spell`, and the strike of `monster_turn`, which
  takes only the damage), the critical uses the critical effects. On the strike, without a critical damage effect, the critical only sends the
  messages and takes no life (`SpellLevel::critical_level.damage`).
- **Heal** (`cast_heal`, used by `monster_heal` and by the heal of AI 1 and 2): the same rule. The failure sends `GA;302` and does not heal, without recording
  the cast. The critical sends `GA;300` and `GA;301` and applies the critical effects.
- **Buff** (`monster_buff`, the buff of an ally or of itself, AI 1 and 2): the failure sends `GA;302`, does not apply the buff
  and does not record the cast. The critical sends `GA;300` and `GA;301` and applies the critical effects.
- **Summon** (`summon_step`, effect 181 by AI 2 and 3): the failure comes before the creature is
  summoned. It sends `GA;302`, spends the PA, does not summon and does not record the cast. On a critical, the summon uses effect 181 from the
  critical effects when the level has it. Without it, the critical sends the messages (`GA;300` and `GA;301`) and does not summon.
  This case has not been checked against the reference.

With this, every monster cast path (damage, heal, buff and summon) goes through the failure and the critical. What is missing is the check against the reference of the cases cited above.

## Caster's critical bonus (effect 115)

The caster's effect 115 (with buffs) takes from the spell's critical rate before the
calculation with agility. With rate 10 and agility 0, the character's rate is 12 without the bonus (about 1 in 12), and with a bonus of 8
the rate becomes 2 (half of the casts). Test: the bonus increases the criticals over 200 casts in a row.

## Traps and glyphs: rules read from the reference (not implemented)

The trap and glyph rules below come from the reference. The server
has no trap or glyph in the fight yet (spell type 5 exists only as a number in `spells.rs`).

**Placement.** A trap keeps the caster, the cell, the size (how many expansions the zone makes), the trap's spell
and the colour. The colour comes from the reference's own table, which the data does not carry. Not done.

**Display.** Appearing, disappearing and updating send the action packet `999` with `GDZ+`/`GDZ-` (colour and size) and
`GDC` (erase), to the caster's team. A hidden trap shows only to the team that revealed it.
Whoever joins the fight receives the trap with `GDZ+` and `GDC ... Haaaaaaaaz3005`. The exact texts of the packets
are kept in the implementation, since they are packet formats, not rules.

**Trigger (when the target steps on it).** Only if the target is alive: the trap leaves the fight's list and disappears.
It sends the action `307` with `"<spell>,<cell>,0,1,1,<caster id>"` to the target (team 7). The zone grows `size` times: from the
cells already in the list, it adds the neighbours in directions `b`, `d`, `f` and `h` (the directions the reference uses; their
match with the cell directions is not checked, see open item 1 of the diagonal rules above). The fighters on the
cells of the zone are marked as held by the trap (they do not trigger again) while the trap's spell is applied,
with a clone of the caster placed on the trap's cell as the caster, and the target cell is the trap's
one. At the end, the fight checks whether any team died.

**Glyph.** The same shape, with `duration` (decreases each turn) and its own table colour.
The glyph trigger is different when the spell is 1072 or 1073 (not read).

**Open:** the point of the fighter's movement that triggers the trap (after the step), the rule of who may place it
(type 5 and a free cell), and the rest of the glyph.
## Undo spell: removal order and the debuff mark

The removal order of the undo effect (132) is given in Group 4e. This section adds the rule of the `debuff` mark of a buff in the buff function:

- The mark is `true` if the spell is on the list 1, 4 to 7, 14, 18, 20, 45, 89, 99, 115, 126, 127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701 and 704, or if the
  effect is 606, 607, 608, 609, 611, 125 or 114. It is `false` for effect 293, which always wins. Outside those cases, the argument the caller passes applies.
  The list of the buff function names 606 to 609 and 611; 610 is not in it. To be checked.
- `Buff.debuffable` is `true` for every effect other than 293, 101 or 127. For 101 and 127 it requires the spell list. The reference uses the caller's argument for the others.
  The callers that pass `false` are checked only for 101 and 127 (the PA and PM losses). Those from 177 to 179 pass `true`.
- Not done: the step that puts back the buffs that stayed (by timer), and the hidden state.
- Not done, buff-function differences found in the reference: the reference does not set the buff when effect 1099 is on the monster model 423 (it leaves before adding), and the
  reference adds the caster's turn only when the caster is not held (the reference always adds it here).

## R7-J2 — effect 180: the character caster's clone

Reference order for effect 180 (read in the reference). Effect 180:

1. leaves if the cell has a fighter;
2. leaves if the caster is not a character;
3. takes the next id below the fight's smallest id;
4. creates the clone with internal id `-id - 10000`;
5. sets full life (`fullPdv`);
6. sets the caster's team;
7. puts the clone on the cell;
8. puts it in the turn order right after the caster (`indexOf(caster) + 1`);
9. joins the team;
10. sends `GA;180` with the caster's id and the body: the `+` line of the clone without `GM|` (see R8-O3);
11. sends `GA;999` with the `GTL`;
12. runs the trap check.

The effect does **not** count toward the summon limit and does not check the limit.

Rules of the clone:

- The clone is a fighter of the clone type (type 10). Its level, max life, stats, graphic, name, team and
  mount come from the caster, its summoner. It does not cast spells. It is a summon, and the summoner is the caster.
- Caster's death: each living fighter whose summoner is the dead one dies with it, in its
  team (team 0 or 1). Without a character (the clone case), it leaves the turn order and the team
  maps, and the server sends `GA;999`. The clone is handled as the other summons.
- Clone AI: the clone plays by the AI the server selects. That is the blocking AI, with 4 steps,
  without a monster. The blocking AI walks to the nearest enemy (phase 0). If it does not reach it, it may walk around (with 4 steps).
  Phases 1 to 3 cast only with a monster, so the clone stands still.

Current code:

- `Fight::clone_hero` (`crates/game-server/src/fight/summons.rs`) creates the clone. It does not check the limit and is not counted by the summon limit of effect 181 (the `clone` field marks the fighter; the count of `summon_effect` leaves it out).
- The clone has the caster's max life, the caster's max PA and PM, a copy of the caster's stats, and no
  spell. Its id follows the summon scheme (one less than the smallest id), not the reference's internal id.
- Death: `kill_summons` kills the clone along with the caster, by the same summon rule.
- Dispatch: `Fight::apply_effect` has the branch `180`, next to `181`. It calls `clone_hero` on the caster and on the target
  cell and, if the clone is born, sends `clone_messages` (the two messages). If the cell is occupied or the caster is not a
  character, nothing goes out. Effect 180 does not take zone targets: like 181, it acts once, from the caster and on the cast cell.
  Test: `casting_effect_180_on_a_character_makes_its_clone_and_sends_both_messages`, through `Fight::cast` (spell 7 of level 1 with the effect `180,1,1`), checking the clone on the cell and the `GA;180` and `GA;999` in the reply.

Not done:

- The clone's mount (`Hero` has no mount; the line goes out without it).
- The clone's blocking AI. Until it is ported, the clone enters the
  turn order and falls into the empty turn of the AI (`monster_turn`, AI 0). This is a gap, not a reference rule.
- The trap check call after the clone.
- The order of `GA;180` relative to the turn's `GA;999`.

## R7-J1 — Character actor line in fight

The reference builds the character's actor line as `[GM|]<c><célula>;1;0;<id>;<nome>;<partes>;<equipe>[;<cor da montaria>]`.
`c` is `+` (entry) or `~` (update). `withGm` adds the `GM|` prefix. The cell is the current cell; the name is the display name.
The 19 parts, in this order:

1. class;
2. `gfx^tamanho`;
3. sex;
4. level;
5. faction: `alinhamento,0,<grau se mostra asas senão 0>,<nível + id>`, plus a fifth part `1` only when it shows wings and there is
   dishonour (greater than 0). The sum `nível + id` is literal in the reference, and is copied as it is;
6. to 8. three colours, each in lowercase hexadecimal, or `-1` when the colour is `-1`;
9. equipment text (format not read yet);
10. current life;
11. to 19. stats by effect, in this order: 111, 128, 214, 210, 213, 211, 212, 160, 161 (of the total stats,
    with the equipment bonus).

The team comes after the parts. If the character has a mount, the mount's colour comes last.

## R8-O1 — `Hero` with the character's actor line data

Source of each part in the current code:

- class (part 1): `Character.breed`;
- appearance (part 2): `session::figure(c)` (the character's sprite figure on screen) and size `100`, the same size the map actor line already sends;
- sex (part 3): `Character.gender`;
- level (part 4): `Character.level`;
- colours (parts 6 to 8): `Character.colors` (`Color(Option<u32>)`, `-1` when there is no colour);
- current life (part 10): `Hero.life`;
- stats (parts 11 to 19): the nine values by effect. `Hero` has only what the worn items give (`worn`). The character's stat base is not stored by the server, so only the items' bonus reaches the line.

Not stored by the character record, so these parts use defaults:

- alignment and grade (part 5): they go out as `0`, without wings;
- wings and dishonour (part 5, fifth part): not stored, so the fifth part does not go out;
- equipment text (part 9): it goes out empty, since its format is not read;
- mount: not stored, so there is no mount.

Decision: `Hero` stores the character's actor line already assembled as `HeroLine` (without cell, id or
team, which depend on the fight). `hero_of` fills it from the character's record. The defaults above are not a reference rule.

Encoder: `HeroLine` with the fields above, `write_hero_line` and `read_hero_line` (round trip), in `crates/retro-protocol/src/fight.rs`, with tests.
The equipment text is written as it came and read by splitting on `;`, so a text with `;` would fail. Nothing builds it yet.

Checked against the reference: the character actor line matches the reference order of the 19 parts, the same constants (PA 111, PM 128, neutral 214, earth 210, fire 213, water 211, air 212,
PA dodge 160, PM dodge 161) and the same format.

Open items: alignment, grade, wings and dishonour (not stored); the equipment text format; the character's stat base; the mount colour.

## R8-O2 — fighter list (`GM`) on entry and at the start of a fight

The reference assembles the fighter list once and sends it to each character fighter of the fight that is online and has not left.
The list is `GM` followed, for each map cell in order, by `|` and the `+` line (without `GM|`) of each fighter of the fight in that cell.
So the list goes out in cell order, and each item does not carry `GM|`; there is one `GM` at the start.
It is sent at the start of the fight and at each entry of a character into an existing fight.

Current code and decision:

- `Fight` stores the character line of each hero (`hero_lines`, from `Hero.line`) and the appearance (`Look`) of each group monster (`monster_looks`, taken from the `Sheet` in `Fight::new`).
- `Fight::gm_packet` assembles the message `GM|+...|+...` with the line of each living fighter, in cell order. The character line
  has the cell, the team and the fighter's current life. The monster line is the same as the summon's (`GA;181`),
  with the max life, as the summon already does (the reference uses the current life; at the start of the fight they are equal).
- The start sends `GM` to the character who started the fight. The entry sends it to the one who entered and, through each one's channel, to
  the other characters of the fight.

Not done:

- The exact order of `GM` relative to `GJK`, `GP` and `GIC` in the constructor and in the entry. The current order (`start_fight` and `join_fight` in
  `session/`) is kept until the reference's order is read.
- A fighter that leaves its cell (death, leaving the fight) stops entering the list: the reference removes the cell, and `gm_packet`
  filters by life. The update (`GM|~`) of a fighter already in the fight is not ported.
- A monster summon never enters the start list, because the summon sends its own line (`GA;181`).

## R8-O3 — `GA;180` with the clone's actor line

Reference rule for effect 180 (steps 10 and 11 above): the clone sends `GA;180` with the caster's id and, as the body, the `+` line of the clone without `GM|`; then it sends `GA;999` with the `GTL`. The clone's line uses the caster's parts (see R8-O1), with the clone's cell, id and team, and full life (`fullPdv`).

Current code:

- `Fight::clone_hero` stores the line for the clone as well (`hero_lines`), so the fighter list and the message use the same line.
- `Fight::clone_messages(caster, id)` assembles `GA;180;<lançador>;<linha +>` and `GA;999;<lançador>;GTL|...` with the new turn
  order, as `summon_messages` does for the summon. It is empty when `id` is not a clone of the fight.
- Effect 180 calls it through the dispatch described in R7-J2.
## Effects 606 to 611: buff placement and the trigger on receiving damage

The reference applies the trigger rule at each damage point, right after the final damage is calculated and before the life is taken,
with no test on the damage value. The branches of 606 to 611 stay out of the common application.
The die roll follows the reference's rule: with the caster under effect 781 the result is the minimum
of the die; with the target under effect 782, the maximum; without them, it rolls.

**Placement (on cast).** Each of effects 606, 607, 608, 609 and 611 on the line puts a buff on the target with:

- value = the first value of the line (the number of the stat that will be added on the trigger);
- turns = the line's turns;
- the line's die (sixth field), stored in the buff for the trigger to read later;
- caster = the spell's caster;
- only the `GIE` packet, no `GA`: the reference puts the buff with the `GIE` send flag and no `GA`.

**Trigger (on receiving damage).** For each buff of 606, 607, 608, 609 or 611 that the target carries, in the order they are:

1. roll a value with the die stored in the buff (rule above);
2. add to the target the stat stored in the buff, with the rolled value, with turns -1 (no end by count), having
   as caster the attacker who caused the damage and as spell the buff's spell;
3. send the `GA` packet of type 7: stat, attacker's id, and `alvo,valor sorteado,-1`.

The trigger happens even when the damage is zero, because the reference does not test the value before calling.
The reference runs the trigger before taking the life; the Rust server follows the same order.

**Dispellable flag.** The `debuff` flag that the reference passes when adding the stat is false, but the buff function
sets it to true for the spells on the dispellable list and for effects 606 to 609, 611,
125 and 114, and to false for 293 (see the debuff mark in the undo section). The added buff follows this rule, not the argument.

**Current code.** The damage goes through `Fight::hit`, which is the point where the target loses life. The trigger
is a separate call, made before `hit` in the damage branches of `apply_effect`, because `hit` already calculates the final damage
and the armour. The buff keeps the effect's line in an optional field (`on_hit`), which carries the die.

Open items:

1. The order between the armour `GA` packet (105) and the trigger's `GA` 7 packet is not checked against the reference's send order;
   the Rust server sends the trigger before the armour message.
2. Only the damage branches 91 to 100 call `hit` today. The other damage points of the reference enter when they are ported.

Tests: in fight, `a_chatiment_put_on_a_fighter_adds_its_characteristic_when_the_fighter_takes_damage` (606 and damage of 10 in the same cast: the stat is added at 6, turns -1, and the `GA` 7 comes before the loss of life), and
`the_roll_of_a_chatiment_is_the_maximum_with_782_on_the_target_and_the_minimum_with_781_on_the_caster` (the die roll with 782 on the target and with 781 on the caster). The `Buff` literals carry the field `on_hit`.

## Effect 79: heal by chance or multiplied damage

**Reference rule.** Effect 79 has three numbers on the line: the damage factor (1st), the heal factor (2nd) and the chance,
in percentage, that the damage received becomes a heal (3rd).

- **Application (on cast).** With turns less than 1, nothing happens. With turns of 1 or more, the target receives a
  buff of effect 79, with value -1 and the line's turns. The packet is only the `GIE`, with no `GA`.
- **Trigger (on receiving damage).** The trigger happens at the same damage point as effect 606 (after the calculation of the
  final damage, before the life is taken), for each buff of 79 that the target carries, in the order they are. The reference rolls a
  number from 0 to 99:
  - if the roll is less than the chance, the damage becomes a heal: the heal is the damage times the heal factor, with the sign changed,
    and never goes above the life the target lacks;
  - otherwise, the damage becomes the damage times the damage factor.
- **Order.** The 79 buffs act before those of 788 and those of 606, 607, 608, 609 and 611. Each 79 buff works on the
  value the previous one left. A damage of zero also triggers.
- **Roll.** A uniform roll from 0 to 99, taken from the fight's seed. There is no die on this line.

**Current code.** The damage is calculated by `Fight::damage_before_hit` (resistances and armour, as
before). Then `Fight::on_hit_buffs` runs the triggers in the order above and returns the already altered damage. Then
`Fight::take_life` applies erosion, the cut by life and the cap by max life. A negative heal follows the same path:
the life goes up and stays at most at the max. The buff's line stays in the `on_hit` field, which also stores the line of 79
and that of 788. Only the damage branches 91 to 100 call the trigger, as for 606.

Open items:

1. Damage branches other than 91 to 100 (for example the water and earth ones of the common application) do not call the trigger.
   They enter when they are ported.
2. Life steal (91 to 95) with a heal coming from 79: the caster's gain is zero here. The reference's exact rule
   for steal with a heal has not been checked.
3. The chance and the order between the buffs follow the reference code only. They are not confirmed by any other source.
4. The dispellable flag of the 79 buff follows the buff function's rule, already in use, and has not been checked again.

Tests: in fight, with the trigger called directly: chance 0 (multiplied damage), chance 100 (heal
capped at the missing life), damage factor with the cap at the current life, and the distribution of the roll over many
seeds (near the chance). Application: turns 0 puts no buff; turns 3 puts a buff of value -1.

## R9-788 — Effect 788: punishment that gives a stat by the damage received

**Reference rule.** The line has the stat (1st number, for example 125 for life), the cap per stat
and per fight (2nd number), and the third number (used only by the message packet).

- **Application (on cast).** The target receives a buff of effect 788 with value = stat and with the turns of the
  line, with only the `GIE` packet. The caster of this buff is the target itself.
- **Trigger (on receiving damage).** After 79 and before 606 to 611, for each buff of 788 that the target carries.
  It does not trigger when the spell that caused the damage is one of these: 66, 71, 196, 213, 181 or 200.
- **Gain.** The final damage is divided by 2 when the attacker is a character or a character's summon, and by
  1 when it is a monster. The division cuts the fractional part.
- **Cap.** What the target has already gained of that stat in this fight is added; the gain is cut at the cap. If the
  gain reaches zero, nothing happens.
- **Life (stat 125).** The gain is added to the target's life, without a buff. The packet is `GA;110`, with the attacker as
  origin and `alvo,ganho`.
- **Other stats.** A buff is put with value = gain and 5 turns, with the attacker as caster, and `GA;7` is sent with the stat, the attacker,
  and `alvo,ganho,5`.
- **Accumulation.** The total gained per stat stays in the fighter until the end of the fight (it does not reset with the turns).

**Current code.** `Fighter` has `punishments`, the list of (stat, total) of the fighter.
The trigger is `Fight::on_hit_buffs`, after 79 and before 606. The application is the same path as 79 (`put_reacting`),
with the caster the reference uses.

Open items:

1. Life above the maximum: the reference code, as written, would add the gain without a cap. Under the rule that life is
   limited to the maximum, the server cuts at the maximum. When no life is missing, the server does not send the packet
   `GA;110` (the accumulation still rises). To be confirmed in the client.
2. Negative gain (a 79 that became a heal before 788): the reference code would leave the gain negative and take the
   value from the accumulation. The rule is not clear; the server does nothing in that case.
3. The 125 packet goes out as `GA;110` with a `+` sign (the point action type); the reference code writes the number
   without a sign. To be confirmed in the client, or the packet adjusted.
4. Damage branches outside 91 to 100 do not call the trigger (as for 606).
5. The cap per fight and the list of spells that do not trigger come only from the reference code.
6. The order between `GA;105` (armour) and the trigger packets stays as it is.

Tests: in fight, the gain with the division (character = half), the cap in two hits (the second
gain is cut), the accumulation stored in the fighter, the life with the cap at the max, and spells 213 and 66, which do not
trigger. The tests of 79 and 788 that do not change the behaviour of 606 stay green.
## R11 — Invisibility (effect 150): buff, hidden state and reveal

This section covers effect 150 and the reference's behaviour of a hidden fighter. The charges (effects 50 and 51) are described in R12; the invisibility refusal by a charge comes with them.

**Effect 150 (cast).**

1. With turns 0 on the line, nothing happens. With turns above 0, the effect puts buff 150 (value 0) on the target for the line's turns.
   The packet is `GA;150;<lançador>;<alvo>,<turnos-1>`, sent to everyone in the fight.
2. A target that is already hidden is skipped, with no packet. A held target (carried by another fighter) is also skipped,
   with no packet and no buff (spec 44).
3. Spells 525, 546, 547 and 548 do not aim at a target: they put the buff on the caster itself for 3 turns, with the packet
   `GA;150;<lançador>;<lançador>,2`.
4. A fighter is hidden while it has buff 150. The buff is itself the state: effect 951 (spec 47) does not remove it.

**When the hidden fighter acts (reference code).**

- *Common cast (any spell other than 0, the melee strike).* The cast goes out as always (`GA;300`). After
  the cast, the reference shows the caster's cell to everyone with `Gf<lançador>|<célula>`, and the fighter stays hidden.
  No other reveal effect runs here.
- *Melee strike (spell 0).* The fighter appears: the reference removes the buff and sends `GA;150;<lutador>;<lutador>,0` and
  its real position (`GIC`). This is the only case in which the cast itself removes the hidden state.
- *Instant damage effects (91 to 100).* When one of these, with turns 0, is applied by the hidden caster, the
  reference removes the buff before handling the targets, once per effect applied (even with no target). Spells 66, 71, 181, 196,
  200 and 219 do not reveal: the reveal routine exits early for them. Effects with turns above 0 (damage over
  time) do not reveal, because they are not cast right away.
- *Undo (132) on a hidden target.* The target is revealed before the undo, with the same packet as a fighter that appears on its own.
- *Damage received does not reveal.* A fighter that is hit stays hidden.

**When the buff ends.** At the end of the buff owner's turn, the normal buff count runs. When the
buff reaches 0, or when whoever put it died, the reference removes the buff and sends `GA;150;<lançador do buff>;<lutador>,0` with the
real position of the fighter (`GIC`). Here the packet's actor is the buff's caster; in the melee strike reveal the
actor is the fighter itself.

**What the other fighters see.**

- The fight's state list (`GTM`) sends cell `-1` for the hidden fighter. The entry's `GM` does not hide the fighter (the reference does not hide it there either).
- Walk of a hidden fighter: the reference sends the path only to whoever moves. When the hidden fighter is a monster, no path
  goes out (the MP gain goes out normally). The server sends a character's path only in the reply to whoever moves; the
  delivery to the other players of the fight does not yet distinguish recipients.

**Current code.** `Fight::put_invisibility` puts the buff with the existing `add_buff` (the turn count is the
same as for the other buffs). A fighter that is held (`carried_by`) receives neither the buff nor the packet. `Fight::reveal` removes buff 150, sends `GA;150` (actor = the fighter itself) and `GIC`. The reveal runs at four points: the cast (`cast`), the instant damage effect (`apply_spell`), the
undo (`unbewitch`) and the end of the buff (`end_turn_buffs`). The state list (`states`) puts cell `None` for the hidden fighter.
The targets of spells 525, 546, 547 and 548 are the caster itself, as for 180 and 181.

Not done:

1. Effect 202 (spells 113 and 64, which reveal a hidden target): effect 202 is not ported. Without it, these spells do not
   remove the hidden state.
2. Spell 686 (removes the hidden state from a target): left for later, as in spec 47 §4.
3. Spectator entry into a fight: the reference sends `GA;150;<lutador>;<lutador>,4` for each hidden fighter. This fight has no spectators, so it is not ported.
4. Path of the hidden fighter to the other players of the fight (see above): the fight's routing does not separate recipients.
5. The format `GA;150;<lançador>;...,0` on expiry (the actor is the buff's caster) and the `GIC` with the real cell
   at the moment of appearing have not been seen in a reference client. The rules come from the reference code.

Tests: in `crates/game-server/src/fight/`, see the tests listed in section 20 of spec 47.

## R12 — Effects 50 (carry) and 51 (throw): target and packets

Effect 50 puts a fighter on the caster (the caster carries the target). Effect 51 drops the carried fighter on a free cell.
Both are cell effects: the reference does not use the spell zone's target list, only the cast's cell. The rules for the state, the bond, the
walk, death and teleport are in spec 47 §24 and §25.

**Effect 50.**

1. The target is the first living fighter on the cast's cell who is not the caster. No target, nothing goes out.
2. A target with state 6 (rooted) is not carried. A target that is a static summon is not carried: the reference's static summon
   models are 282, 556, 2750 and 7000. In both cases nothing goes out.
3. If it passes, the target goes to the caster's cell. The caster gains state 3 and the target gains state 8, and the two
   stay linked (spec 47 §24).
4. Packets, in this order: `GA;950;<lançador>;<lançador>,3,1`, `GA;950;<alvo>;<alvo>,8,1` and `GA;50;<lançador>;<alvo>`.
5. Carry states do not become a buff: they have no turns and do not expire on their own.

**Effect 51.**

1. The cast's cell must be walkable in the fight and have no living fighter lying on the ground (the carried fighter does not count;
   the caster counts if it is on the cell). Without that, nothing goes out.
2. Without a carried fighter, nothing goes out; the cell check comes first.
3. If it passes, the carried fighter goes to the cell, loses states 3 and 8 and the bond. Packets, in this order:
   `GA;950;<lançador>;<lançador>,3,0`, `GA;950;<alvo>;<alvo>,8,0` and `GA;51;<lançador>;<célula>` (the cell as a number).
4. Effect 51 does not check the carried fighter's state 6: this check is turned off in the reference code. A note from outside the
   reference says the "heavy" state prevents being carried; the code checks state 6 only in effect 50. The note stays
   (spec 47 §26).

**Current code.** `Fight::apply_spell` sends effect 50 to the first fighter of the cell (without the
zone) and effect 51 to the caster itself, and the cast's cell is valid for both. `Fight::carry` and `Fight::throw`
implement the rules above. A linked fighter does not appear in the cell searches (spell target, zone and the free-cell check
of 51); the rule comes from spec 47 §24.

Open items:

1. Traps when falling: the reference checks traps at the place where the carried fighter falls. Effect 51 already checks them. The
   push and pull of a carrier, which drop the carried fighter on the old cell (spec 47 §27), check in the same way:
   after `GA;51`, the traps of the fall cell trigger on the carried fighter.
2. A carrier that already carries: the reference code does not check whether the caster is already linked when casting 50. A literal port:
   the new bond replaces the old one, and the old carried fighter keeps state 8 and the bond to the caster. To be checked.
3. The caster as the first fighter of its own cell: the reference code links the caster to itself. Not ported:
   the server leaves the cast without effect in that case.
4. A carried fighter that dies: the reference code does not undo the bond (only the death of the carrier
   releases it). Open in spec 47 §25.

The walk, death and teleport points of the bond are in spec 47 §25; the note on the
"heavy" state is in spec 47 §26.

## R12 (continued) — push, pull, swap and AI searches with the carried fighter

The rules are in spec 47 §27.

**Effects 5 (push) and 6 (pull) on a carrier.** If the target moves, the carried fighter drops on the carrier's old cell,
and the packets go out after the movement: `GA;950` of the carrier with 0 (state 3), `GA;950` of the carried fighter with 0 (state 8) and
`GA;51` of the carrier with the old cell. If the target does not move (rooted, no direction, or cell occupied), nothing goes out.
The sender of `GA;5` is unchanged: the target in the push and the caster in the pull.

**Effect 8 (swap).** Refused when the target has state 3 or 8, or when the caster or the target is linked to another
fighter (carrying or carried). The check by the bond applies even after a 951 that removed the state.

**Effects 50 and 51 in the AI search.** The AI's cell searches skip the carried fighter, as the reference's cell fighter list does
(spec 47 §27, rule 3).

Open items:

1. The choice of enemy and target by the AI's distance is unchanged. It is not clear whether the carried fighter enters this list in the reference
   (spec 47 §27, open item 1).
2. A caster that already carries, a caster as the first fighter of its own cell, and a carried fighter
   that dies: open, because the code's rule is not clear enough to port.
## R13 — Hidden fighter as a target, effect 202 and spell 686

**Hidden fighter as a target.** The reference does not remove a hidden fighter from an effect's target list: the zone and the target number choose the
fighters as always, and a hidden fighter that is hit stays hidden (damage does not reveal it; see R11). The reference differs
for a hidden fighter in only these points: (a) it does not block the line of sight of a cast (a cell with a fighter blocks only if some
fighter on it is not hidden); (b) the AI does not aim at it in the common target searches; (c) the state list shows cell `-1` (see R11).
The server implements (a) and (c). (b) belongs to the AI (open item 2).

**Effect 202 (perception).** It acts only for spells 113 and 64. Each target that is hidden and is not the caster itself is revealed:
buff 150 goes out, and `GA;150;<alvo>;<alvo>,0` and the real cell (`GIC`) are sent, the same packets as a fighter that appears on its own. A target that
is not hidden generates no packet. Other spells with effect 202 do nothing. The same effect also reveals the traps to the
caster's team.

**Spell 686.** It is an effect 950 (state). The state is put as in spec 47 §4. For each target, the reference calls the
reveal with the number 686 without checking whether the target is hidden: buff 150 goes out if it exists, and the packets `GA;150;<alvo>;<alvo>,0`
and `GIC` always go out. If the line does not name a state (value -1), the effect leaves first and nothing is revealed. Spell 686 is not among
the spells that do not reveal (see R11).

**Current code.** `Fight::is_fighter_hidden(id)` says whether the fighter carries buff 150; the AI can use it. `sight_clear_from` does not count hidden fighters as a block. `reveal` uses
`reveal_always`, which sends the packets without checking. Effects 202 and 686 are in `apply_effect`.

Open items:

1. Traps revealed by 202: see R14, open item 5.
2. `enemy_fighter_around` (used by the grab on leaving a cell and by the AI, in `fight/ai.rs`) still counts hidden fighters as
   enemies, and the reference ignores them. The AI should also filter hidden fighters in the common target
   searches, with `is_fighter_hidden`.

## R14 — Traps and glyphs: placement, trigger, duration and removal

The spell data of the trap or glyph spell (the spell inside the line) is stored on placement, as the reference does.

**Placement (effects 400, 401 and 402).** The line carries the spell inside (first value), its level (second value) and,
for a glyph, the duration (the line's turns). The size is the measure of the first zone of the spell itself that places it (always the
first, whatever the effect's number). The effects act once, on the cast's cell, and not per target.

- 400 (trap): exits without doing anything if the cell is not walkable and has a fighter who is not hidden, or if a trap is already on that cell. Otherwise it places the trap and sends the caster's team `GA;999;<lançador>;GDZ+<célula>;<tamanho>;<cor>`
  and `GA;999;<lançador>;GDC<célula>;Haaaaaaaaz3005;`. The other team sees nothing.
- 401 (glyph): exits with nothing if the cell is not walkable and has a fighter. Otherwise it places the glyph and sends everyone the same two packets, with
  the text `Haaaaaaaaa3005;` in the second.
- 402 (glyph of effect 402): exits with nothing if the cell is not walkable (with or without a fighter). Otherwise it is the same as 401.
- A cast of a spell with effect 400 on a cell that already has a trap is refused with the message `Im1229`.
- Trap colour: 65 → 7, 69 → 10, 71 and 2068 → 9, 73 → 12, 77 and 2071 → 11, 79 and 2072 → 8, 80 → 13, other → 7.
  Glyph colour: 10 and 2033 → 4; 12 and 2034 → 3; 13 and 2035 → 6; 15 and 2036 → 5; 17 and 2037 → 2; 1072, 1073, 949 and 476 → 0;
  other → 4.

**When a trap triggers.** It triggers on whoever is within a distance of its cell less than or equal to the size (not only on
whoever steps on the cell). The reference checks the traps after: the end of a walk (of the character and of the monster, on the
final cell), a push, pull, swap, teleport, throw (effect 51), summon (180 and 181) and effect 783 (see the open items).
Before checking, the order of the traps puts those with spell number 73 last. A walk of the
character also stops early: at the start of each stretch of the path (except the first), if the fighter is already in the zone of
any trap, the path ends there, and MP is spent only up to there (see R16). A dead fighter does not trigger the trap.

**Effect of the trigger.** The trap leaves the list. It shows the end to the caster's team (`GDZ-` and `GDC`) and to the team that revealed it
(if any). It sends everyone `GA;307;<alvo>;<feitiço>,<célula>,0,1,1,<lançador>`. The zone is the trap's cell plus, `tamanho`
times, the neighbours in the four fight directions (`b`, `d`, `f`, `h`), in the order they enter. Each effect of the spell inside
(with the chance roll as in a cast) acts, from a clone of the caster placed on the trap's cell, on the first
fighter of each cell of the zone (without looking at the target flag), with the target cell being that of the fighter that triggered it.
On the server the clone is the caster itself, with the cell swapped only during the trigger.

**Glyph.** It lasts the line's turns. The count drops at the start of each turn of the caster, and when it reaches 0 the glyph disappears
(`GDZ-` and `GDC` packets to everyone). At the start of each fighter's turn, after announcing the turn start, the reference goes through each glyph. If the
glyph's caster is the fighter itself, the duration drops and, when it reaches 0, the glyph disappears (without triggering). Then the
glyph that remains triggers on the fighter if this one is at a distance less than or equal to the size, except for 476, which triggers at the end of the turn. The glyph does not trigger on its caster when some target of the spell that
placed it has bit 2 (not the caster). The trigger sends `GA;307;<alvo>;<feitiço>,<célula>, 0, 1, 1,<lançador>` (the reference writes
spaces after the commas in this packet), and the spell inside is really cast by the caster on the target's cell.
Spells 1072 and 1073 (even and odd glyph) have their own rule (see R17).

**Removal.** When the caster dies, its glyphs and traps disappear (`GDZ-` and `GDC` to everyone for the glyph; to the caster's
team for the trap). Entering the fight after the start (as a spectator, or a fighter who left and came back) is not handled.

**Current code.** `fight/traps.rs` keeps the lists in the fight (`Fight::traps` and `Fight::glyphs`). The spell inside comes from the
`SpellTable` and is stored by the cast (`remember_zone_levels`, called in `cast`). Only team 0 receives messages, so the
trap packets of a monster do not go out.

Open items:

1. AI cast: `fight/ai.rs` must call `remember_zone_levels(table, nivel)` before `apply_spell`. Otherwise a
   monster that casts 400 to 402 places nothing.
2. Effects 4 (teleport), 783 and 1002: the order in which they check traps is to be confirmed. Of the movement effects, 4, 5, 6, 8 and 51 are
   linked. 1002 is covered in R17. 783 pushes and checks the traps.
3. The monster's walk does not stop early for traps. The reference cuts the character's path; the monster's path was not read.
4. The trigger on whoever is carried, and glyphs 1072 and 1073 (even and odd), are not ported. Glyphs 1072 and 1073 are in R17.
5. The reveal of a trap to the caster's team by effect 202: the reference keeps the team that revealed it and sends it the
   appearing packets. The server keeps the team and sends the appearing packets; there is no delivery by team (only team 0 receives).
6. The disappearance of a glyph at the end of its duration uses the simple packets `GDZ-` and `GDC` in the reference. Here it goes out as action 999, because
   the protocol has no loose packet.
7. Damage effects in a trap trigger do not reveal the hidden caster (the clone has its own buffs in the reference; not read).
8. No packet of this section has been seen in a reference client.

## R15 — Other damage branches that trigger the received-damage buffs

The reference calls the trigger of the received-damage buffs (79, 788 and 606 to 611, in this order) in every branch that takes life from a
target by damage, not only in effects 91 to 100. The other branches are effects 82, 85 to 90, 109, 671 and 672. The server implements those that
did not yet exist, with the trigger, for turns 0 (direct effect):

- **82 (neutral life steal).** Same as 95: the neutral damage goes through the trigger, the life goes out of the target (at most what it
  has), `GA;100` goes out, and the caster gains half (capped at max life).
- **85 to 89 (damage as % of the caster's life: 85 water, 86 earth, 87 air, 88 fire, 89 neutral) and 671 (neutral).** The line's roll
  is the percentage damage. The reference uses the maximum if the target has 782, and the minimum if the caster has 781. The value is the current life
  of the caster divided by 100, as an integer, times that roll. It removes the element's fixed resistance (and the character's one, if the
  target is a character), then removes the percentage resistance, calculated on the value divided by 100 as an integer and multiplied
  by the resistance; below 0 it is 0. Then the trigger runs, and the life goes out (at most what the target has), with `GA;100;<lançador>;<alvo>,-<dano>`.
  671 sends one more field, the neutral element number (0). There is no armour. The resistance numbers per element: percentage
  earth 210, water 211, air 212, fire 213, neutral 214; fixed fire 240, neutral 241, earth 242, water 243, air 244. The character ones
  are 40 more (percentage) and 20 more (fixed).
- **90 (donates life).** Acts once, even without a target. The value is the roll times the caster's current life divided by 100.
  The caster receives this damage as the trigger's target (`GA;100;<lançador>;<lançador>,-<dano>,0`). Then each target receives the value
  whole (not the damage after the trigger), cut by the life it lacks (`GA;100;<lançador>;<alvo>,+<valor>`). The cut of
  one target also applies to the following ones. If the caster dies, it dies by itself.
- **109 (fixed damage on the caster).** The roll becomes neutral damage with the caster's numbers on itself. It goes through the trigger,
  the life goes out, and `GA;100;<lançador>;<lançador>,-<dano>,0` is sent.

Not done:

1. The same effects with turns above 0 (the reference puts a buff, and the buff acts at the start of the turn): see R18.
2. Effect 672 (punishment): see R17.
3. Effect 671 limits the roll by a spell function that has not been read, so it stays without the limit. With turns above 0, 671 puts the buff
   on the caster.
4. The sacrifice diversion (765) and the spell return (106) are checked in these branches; see R18.
5. Healing (108) does not call the trigger, and the reference does not call it there either.

**Current code.** `fight/life.rs` has `percent_life_damage` (85 to 89 and 671), `donate_life` (90) and `self_damage` (109); 82
enters the branch of life steals. All of them call `on_hit_buffs`.
## R16 — Traps seen by both teams, the monster's path and push near a trap

**Who receives the packets.** The reference sends the trap packets only to players. A trap appears (`GDZ+`/`GDC...z3005`) to the
caster's team when it is placed; to the team of whoever reveals it by effect 202 (the stored team) when it is revealed; and it disappears (`GDZ-`/`GDC`)
to the caster's team and, if there was a reveal, to the team that revealed it. The trigger (`GA;307`) and the glyph go to everyone. In this version only
team 0 has players (team 1 is of monsters and receives nothing), so the reference's rule reduces to: team 0 receives
when it is the caster's team or the one that revealed. The rule is written as a team function (`Trap::visible_to`) instead
of a fixed test on team 0, with a test for both teams. A fighter who enters the fight after the placement is not handled here. The reference
resends the traps to the entering team's side; this stays open for when late entry exists.

**Path that stops in a trap's zone.** The reference validates every fight path (the character's and the monster's) with the same
search. In each straight stretch of the path, except the first, if the cell where the stretch begins (the end of the previous one) is at a distance
less than or equal to the size of some trap (of any team), the path ends there, and only the MP up to there is spent. The monster uses the same
rule. The character already had it; now the monster's walk (`walk_steps`, used by all the AI) cuts the path in the same
way. The cut comes after the exit strike (grab) and before MP is spent. The stretches are those of the compressed path, as the reference
writes the monster's path (one stretch per direction). The same validation also ends the path at the first cell of the middle of a
straight stretch (a cell of the stretch that is not its end) that is at that distance from some trap. The announced path ends
at that cell, and MP drops by the number of cells walked. The stretch's end is still stepped on: the trap triggers after the
movement. A one-cell stretch has no middle cell. The negative-signed cost that the reference returns, which would make MP go up,
is left out.

**Push and pull near a trap.** At each step of a push (5) or a pull (6), after entering a free and walkable cell,
if this cell is in the zone of some trap (distance less than or equal to the size), the displacement ends there, even with steps
left. The trap triggers afterwards. If the trap's cell and the step's cell are not on the same line of the four
fight directions (up to 15 steps), the reference walks one more cell in the push direction. The stop is implemented.
About the extra cell: the reference uses it without checking whether it is walkable or has a fighter, and what happens when it does not exist depends on the caller.
So the code walks the extra cell only when it is free and walkable; otherwise the fighter stays on the zone's cell (open).
The zone count uses the same traps in the fight's list.

The earlier comment of `slide` said the push ignores traps. That is superseded by the stop above.

Open items:

1. The stop at the first middle cell of a stretch that is in a trap's zone is implemented: the announced path
   ends there and MP drops by the cells walked. The reference returns that cost with a negative sign, and the caller subtracts it, which would make
   MP go up; this sign is left out. The stop next to an enemy in the middle of the stretch is also left out.
2. The AI's path search (choice of steps, in `fight/ai.rs`) also avoids cells with traps and looks at glyphs. That belongs to the AI;
   the change here is only the cut of the already chosen path.
3. The extra cell of the push (a cell the reference does not check) is used only when free and walkable. The reference walks at most one extra cell,
   whatever the number of traps in the zone.
4. The reference's `Trap` marks each fighter in the zone as "held" (`trapped`) during the trigger. This adds the trap damage to the damage and
   changes the end of turn for whoever dies. Not ported.

## R17 — Glyphs 1072 and 1073 (effects 1000 and 1001), effect 672 and effect 1002

**Placement (effects 1000 and 1001).** These are the effects of spells 1072 (even glyph, effect 1000) and 1073 (odd glyph, effect 1001). The line carries,
as for traps, the spell inside and its level. The die of the spell inside serves only the common glyph; for these two it is not
used. They act once per cast, not per target. Each one puts a glyph of size 0 and duration 1 turn on each walkable cell in the fight of a
group of cells, and sends everyone, for each cell, `GA;999;<lançador>;GDZ+<célula>;0;<cor>` and `GA;999;<lançador>;GDC<célula>;Haaaaaaaaa3005;`
(the colour of the two spells is 0).

The group is chosen by counting the map's cells in the order of their number. A counter `n` and a flag `curto` start at 0 and false. For each cell `n` goes up by 1. If `n` is 14 and `curto` is on, `curto` turns off and `n` returns to 0. If `n` is 15, `curto` turns on and `n` returns to 0.
The even glyph (1000) uses the cells for which `curto` is off in this count, and it also skips the cells 28, 57, 86, 115, 144, 173, 202, 231, 260, 289, 318, 347, 376, 405, 434 and 463.
The odd glyph (1001) uses the cells for which `curto` is on (without the exception list). The two lists complement each other. Neither checks for a fighter on the cell; being walkable in the fight is enough.
The glyph otherwise follows the common glyph's rules: the duration drops at the start of the caster's turn, the glyph disappears when it reaches 0, and it disappears with a dead caster.

**Trigger (spells 1072 and 1073).** It starts like the common glyph's (at the start of the fighter's turn, if this one is at a distance less than or equal to
size 0, that is, on the glyph's cell), but without `GA;307` and without casting the spell inside.

- (a) If the target is monster number 1045: on 1072 it receives buffs 217 and 218; on 1073, buffs 215 and 216. All have value 400, 2 turns, and spell 1077, and are put by itself
  (the turn count of whoever puts a buff on itself counts, as in `add_buff`). Each buff goes with its `GIE`. Then `GA;1077;<lançador>;<alvo>,,1` goes out,
  and for each buff `GA;<efeito>;-100;<alvo>,400,1` (in the order 217, 218 for the even glyph; 216, 215 for the odd one).
- (b) Any other target (character, other monster, summon) dies at once, by itself, with no damage packet.

The caster is treated the same way: the glyph also kills the caster if the caster stays on a cell of the group during another fighter's turn. In the caster's own turn the
glyph of duration 1 has already ended before it triggers.

**Effect 672 (punishment).** It acts once per target, without looking at `turnos` (it does not become a buff). The count, once per cast:

- `val` is the roll of the line divided by 100 (as `f64`; the minimum if the caster has 781; the target's 782 does not apply, because no target is passed);
- `base` is the caster's base max life (the max life without the vitality buffs, adding back what the erosion already took; for the clone, that of its
  caster);
- `p` is the current life divided by the caster's current max life;
- `taxa = ((cos(2π(p - 0,5)) + 1)^2) / 4`;
- the damage is `(taxa * val * base)`, truncated to an integer.

The cosine is 1 at half life and -1 at the extremes, so the rate is 1 at half of the caster's life and 0 at full life or near 0.

Per target: the damage goes through the received-damage buffs (effects 79 and 788, 606 to 611, as in branches 85 to 89). Then the target's neutral percentage resistance comes out (only 214, without the character one and without fixed resistance): if it is greater
than 2, the damage loses `dano*res/100` (integer division); if it is less than -2, it gains `dano*(-res)/100`. If the target has buff 105 and the spell is not
66, 71, 196, 213, 181 or 200, `GA;105;<lançador>;<alvo>,<valor do 105>` goes out and the damage loses the value of the first buff 105 (minimum 0). The damage is cut
at the target's life, takes life (with the character's erosion, as in 91 to 100), and `GA;100;<lançador>;<alvo>,-<dano>,0` goes out. There is no armour
(the 265 buffs do not enter). The sacrifice diversion (765) and the return (106) are applied as in R18. For the base max life count, the fight keeps the erosion already suffered per fighter (`Fight::eroded`).
A caster with no max life (division by 0) gives damage 0, as the reference's conversion does.

**Effect 1002 (monster glyph of AI 20).** It acts once per cast, on the cast's cell.

- A cell that is not walkable in the fight: nothing happens.
- A walkable cell: the caster teleports with `GA;4` on the cast's action number and, if its cell changed, the traps are checked.
- A cell with a living fighter: the teleport does not go out and the traps are not checked; the glyph is still placed.
- A fighter that carries or is carried does not teleport (spec 47 §25); the glyph is still placed.
- If the caster is still alive, it places a glyph of size 0 and duration 100 (fixed, not the line's turns) of the spell cast, with the colour from `glyph_color` (949, 1072, 1073 and 476 are worth 0), sending `GDZ+<célula>;0;<cor>` and
  `GDC<célula>;Haaaaaaaaa3005;`. The spell inside is empty: a later trigger sends `GA;307` and applies no effect. A caster killed by the
  traps leaves no glyph.
- The dispatch is `place_ia20`.

Open items:

1. The spells 1072 and 1073 come from a boss with its own AI in the reference. That boss's AI and the spell inside (1077) do not exist here. Only
   what the glyph does has been ported.
2. The number 1045 is that of a monster whose name is not in the monster table; only the number is used (`Fighter::template`).
3. The count of 672 and the even and odd glyph rules are not confirmed outside the reference code.

## R18 — Damage branches with turns above 0, sacrifice (765) and spell return (106)

**Turns above 0.** In effects 82, 85 to 88, 89, 90, 109 and 671, a line with turns above 0 does not do the damage now. It puts a buff of the same
effect (value 0, the line's turns; only 89 stores the first value of the line), with `GIE` and no `GA`. The buff of 82, 85 to 88 and 90 stays
on each target. The buff of 109 and of 671 stays on the caster itself, once per cast (109 and 671 act once, not per target; 90 acts
on the targets that are there). The list of effects that act at the start of the turn of whoever has the buff is, in order: 91 to 99, 89, 100 and 108. So only the
buff of 89 triggers at the start of the turn (as a direct effect of the caster on the buff's owner, with the turns at 0 and the same
diversions of 765 and 106). The buffs of 82, 85 to 88, 90, 109 and 671 stay as a parked buff that goes away only by duration. The turn count is that of
`add_buff` (whoever puts a buff on itself gains one more turn). Effect 672 does not look at turns.

**Sacrifice (765).** Before any damage of branches 82, 85 to 89, 91 to 100, 671 and 672, for each target: if the target has a buff 765 with turns
above 0 and the fighter who put it (the sacrificed one) is not dead, the two swap cells (`GA;4;<alvo>;<alvo>,<célula do sacrificado>`, then
`GA;4;<sacrificado>;<sacrificado>,<célula do alvo>`), and the target becomes the sacrificed one. The swap does not happen (but the target still becomes the sacrificed one)
if either of the two is carrying or being carried. No trap is checked by the swap.

**Spell return (106).** After 765, and only in the spell branches (not the weapon) of 82, 85 to 89, 91 to 100, 671 and 672: if the target has a buff 106 with
turns above 0, the sum of the values of its buffs 106 is greater than or equal to the level of the spell being cast, and the spell
is not one of 66, 71, 164, 181, 196, 200 and 219 (the poison ones), `GA;106;<alvo>;<alvo>,1` goes out and the target becomes the caster. The rest of the branch
(resistances, armour, life) uses the final target. The level of a trap or glyph spell is that of the spell inside.

**Current code.** `apply_effect` sends the target through `redirect_target` (765, then 106) when the effect is one of these branches with turns up to
0. `Fight::cast_level` stores the level of the spell being cast (the character's `cast` sets it; the trap and glyph triggers take it
from the spell inside). The buff that acts at the start of the turn stores this level (`Buff::spell_level`), and the trigger puts it back in `cast_level`
before applying the effect, so that the return (106) compares with the level of the spell that put the buff. Without a stored level (0), the count treats it as 1.
`OVER_TIME_EFFECTS` stays as the list of those that become a buff with data; the start-of-turn order includes 89.
`Fight::dormant_buff` puts the buffs with turns above 0 of the effects above. Effect 82 rolls after 765 and before 106
(`roll_of_82`: the target's 782 at that moment asks for the maximum, and the caster's 781 asks for the minimum). Branches 85 to 89 roll
after both diversions, on the final target.

Open items:

1. The AI (`fight/ai.rs`) must set `cast_level` before `apply_spell`, as it already does with `remember_zone_levels`. Without it the level stays
   0, treated as 1, so a buff 106 of any value returns the monster's spell.
2. The roll limit of 671 by a spell function has not been read.
3. In 82 and 91 to 95, the caster gains half of the damage. With the 106 diversion the caster is the target and is also the one healed, as in the reference.
## Stat buffs, heals and reactions: effects 9, 81, 107, 115 to 145

- 115, 116, 117, 122 and 145 are stat buffs. 145 lowers the damage (121) of whoever carries it; 116 lowers the range (117); 115 enters the critical rate. 117 does not add again outside the buff.
- 144 records two buffs 145 on the target. The first has its value adjusted by the target's buffs 782 and 781; the second gets a new roll. The second is recorded even if the first roll is invalid.
  The two rolls are drawn once per effect and apply to all targets in the zone, as in the reference.
- 81 and 143 heal at once: the spell heal count over the caster's total stats, capped at the missing life. Effect 81 sends `GA;108` with the third colour field 2
  (`alvo,cura,2`); effect 143 and the heal 108 send it without colour. With turns above 0 they become a parked buff (value 0), outside the start-of-turn list. 521 (in 81) and 470 (in 143) heal only the same team; 470 heals at once even with turns.
  450 (in 143) uses the raw value. Effect 143, if the target has buff 87 from spell 1009, applies that buff's percentage damage instead of healing.
- 9 stores a buff. When the target receives melee damage and the chance passes, it pushes the attacker away and the damage of that strike becomes 0. Poison and the self-strike do not push. Without a grid (percentage damage, self damage, punishment, gift) it does not push.
  Collision: if the push does not move even one cell (another fighter or a wall right behind, and the target is not rooted), the strike stops being 0: the target takes 28 to 33 life, and the displacement packet (`GA;5`) goes to cell 0. If it moves one or more cells, the damage is 0, as before. The push that continues after the hit moves only as far as it can.
- Effects 85 to 89, 671 (without turns) and 672 call the reaction hook with the grid and with the effect's element (neutral for 672). So 9 pushes for real, and 107 returns damage with the strike element's resistance. Life gift (90), self damage (109) and `heal_as_percent` stay without grid, because they have no strike to react to, or buff 87 already acts from inside.
- 107 stores a buff with the line. On the strike, it returns damage to the attacker (capped at the damage that came in), with resistances, flat armour 265, morph 149 of spell 197 and reduction 105. The owner loses a tenth of what was returned, in max life. Spells 66, 71, 196, 181 and 200 and the self-strike send the packets with total 0. The sacrifice 765 on the attacker diverts the return.
- 130 takes kamas from a character (floor 0), and the caster receives the whole rolled value. Against a monster the value goes to 0. With turns, it is a parked buff.
- 131 acts at the end of the turn: damage = line value × (PA spent in the turn / step). The PA spent is `Fighter::ap_used` (the cost of each spell and of each weapon strike, reset when the turn opens), not the difference from the opening PA. So PA gained in the middle of the turn does not reduce the damage. Reductions 184 and 105 come out first. Spell 200 raises the damage with intelligence and percentage damage, with integer division first.
- 140 skips the turn (no start packet) if the buff's turns are above 0. The morph 149 of spell 197 also skips the opening of the turn.
- 141 kills with the remaining life, except the monster of sheet 1088. Buff 765 diverts the target.

## Heals, parked buffs and reactions: effects 164 to 423

- 164: buff on the target with the line's first value (no roll; -1 does nothing). The damage that comes in goes down by this percentage (integer division), after the formula, never below 0. It applies to direct damage and percentage life damage. Turns of -1 also count.
- 165: buff only on the caster, once. The value is the second field, and the spell is the spell cast. The weapon strike adds the buffs whose spell is the type's mastery one.
- 171: buff on the target with the roll. The critical rate reads 115 minus 171 (spell and weapon).
- 179: buff on the target with the roll adjusted by 781 and 782. The spell heal (81, 108, 143) takes this value from the roll before the formula, with a floor of 0. The half of the life steal heal does not enter.
- 183 and 184: buff with the roll. The formula already takes 183 from magic damage and 184 from physical damage.
- 185: parked summon. It does not check the limit nor the occupied cell, does not enter the turn order, does not count toward the limit of 181, and stays in state 6 for 9999 turns. Message `GA` 185, and no `GA;999`.
- 186: buff on the target with the roll adjusted by 781 and 782. The formula already takes this value from the damage factor of whoever receives. Each target adjusts its own roll.
- 220: with turns below 1 it does nothing. With turns, the buff stores the first value (it does not read the equipment). In direct damage and steal, after 107 and after the formula, this value comes out of the damage already calculated, capped at the damage, and the caster loses that life (`GA` 107 with origin -1, and `GA` 100). It does not apply to percentage life damage. The life lost by the caster also takes the tenth, as any loss does.
- 320: the first value becomes buff 116 on each target, and a buff 117 on the caster with the sum (once per line, not per target).
- 232, 233 and 423 are not spell lines. They are reactions of a fighter whose sheet has that number, after 91 to 100, 101 (without turns, with loss), 127 (with loss), 168 and 169. Sheet 1045 is described below.
  - 232: if the fighter already has buff 112, it gets another 112 of 5 for -1 turn (only `GA`).
  - 233: 168 or 101 give 1 PM to the fighter itself (buff 128, 2 turns, the caster is whoever cast the spell), already in this turn; 169 or 127 give 1 PA; 100 or 97 take life from the caster (up to 200, capped at the missing life; 0 if full), and the packet is `GA` 108 on the sheet's fighter. The packet is a heal; the count takes life, without erosion.
  - 423: the strike's element puts a state and removes the other three: 99 or 94 put 37; 98 or 93 put 35; 97 or 92 put 38; 96 or 91 put 36. `GA` 950 goes out only for the state that was on and the new one. The states are written directly.
- Sheet 1045: after a damage or a steal, the even line (93, 94, 98, 99) turns on state 30 and turns off state 29; the odd line (91, 92, 96, 97) turns on 29 and turns off 30. The new state goes first (`GA;950`), then the one that leaves.
- A character on team 1 (no monster sheet, no summoner, not a copy) counts as a character: erosion, resistance cap, and a 0-turn buff that does not become permanent. A monster on team 1 stays a monster. A summon and a copy do not count as characters.

## Other effects: 666, 776, 780, 783, 784, 786, 787 and 1071

- 666: an empty arm. It does not change life and does not store a buff.
- 776: one roll for all targets, stored as a buff. It is not spent on the strike.
- 780: the last dead fighter of the same team returns on the cast cell (a character wins over a monster). The life is the maximum minus the percentage that is missing up to 100 in the first field. The summoner becomes the caster. It enters the order right after the caster. There is no sheet packet. The monster line shows the max life.
- 783: pushes the living fighter on the next diagonal (`GA;5`, the author is the caster). Skips state 6 and the parked summons 282, 556, 2750 and 7000. An occupied cell (a dead body counts) or a cell that is not walkable stops the push at the previous one. A trap stops it on the trap's cell. The movement settles right after.
- 784: returns to the fight's starting cells, in several passes, with `GA;4`. A dead body occupies its cell. The cells are those of the start of the fight.
- 786: only `GIE`. In damage 96 to 100, in steal and in percentage damage 85 to 89 and 671, whoever strikes recovers the life taken (capped at the missing life), with `GA;100` before the damage packet.
- 787: only `GIE`. At the end of the turn, if the inner level was in the table at the cast, effect 89 of that level hits the four fight diagonals (the buff's owner is the caster), and the whole level is cast by whoever plays now, on the owner's cell.
- 1071: the element's reaction works only with buff 214 whose value is not 100 or 95. It gives four buffs of 50 for 4 turns (5 stored, spell 1039, not removed) and a `GA;1039`. The 101 without turns becomes buff 111 of the first field for 1 turn. With turns, buff 111 of the roll is given, and the PA is not given at once.

## Weapon strike zones

The multiplier (type mastery and class factor) is already counted. The zone by weapon type and the rest come next:

- type 4 also hits the first fighter beside the caster (or the cell before the target, if it is far), in the two neighbouring directions;
- type 7 hits the fighter two cells away, the two neighbours and the target;
- types 2, 3, 5, 6, 8 and 19 to 22 hit only the first fighter of the cell; off a straight line, only the first fighter of the cell is hit;
- a fighter that falls twice is hit twice.

Type 83 always fails (`GA;305`, and the turn ends without spending PA). The weapons that heal (models from the reference's list, 1355 to 8118) heal each target hit, from 1 up to the model's max heal, by intelligence and by the healing of whoever strikes, plus the critical bonus, with a positive `GA;100`. The reflection (107) and the other reactions go through the same path as the spell.

## Class initiative in the fight

`hero_of` puts stat 174 in the `Hero`, with the function `breeds::initiative` (life now and max, items and stats). A fighter who enters the fight (`join_hero_in`) takes the turn before the characters with less initiative; a tie goes after those already there.

Not in the reference: characters still come before monsters (the fight's opening assumes a character the first time). The mixed order with monsters is left for the playing phase.

Tests: each rule above has a unit test in `fight/effects/tests.rs`, `fight/strike/tests.rs` and `fight/ai/*_tests.rs` (no socket).
