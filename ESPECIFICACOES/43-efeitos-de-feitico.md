# 43 — Spell effects (S7)

Rules described in our own words; the code is in `crates/game-server/src/fight/effects.rs` (`Fight::cast`, `apply_effect`), `spells.rs` and `formulas.rs`.
**Status: rules not yet proven against the real running server.**

Effects are applied in the order they appear in the spell level (`feiticos.txt`), one `GA` message per change, as
the game does. Each effect uses the first two values of the packet (minimum and maximum of the roll). Numbers that are
ours are marked "ours".

## Group 1 — life: steal (91 to 95) and heal (108)

### Life steal (91 to 95)

Each effect is the direct damage of the same place (91 with 96 water, 92 with 97 earth, 93 with 98 air, 94 with 99 fire, 95 with 100
neutral): the element and the roll are the same.

1. The damage is calculated with the direct damage formulas (`formulas::damage`, `spec 42` §2).
2. The damage is capped at the life the target had (the game caps it before sending the message).
3. The target loses that damage. As with direct damage, a character hit also loses a tenth of the max-life damage
   (erosion).
4. The caster recovers half of the cut damage (integer division), without going above its max life.
5. Messages, in this order: `GA;100;<lançador>;<alvo>,-<dano>` and, after, `GA;100;<alvo>;<lançador>,+<cura>` (the actor of the
   heal is the target, as in the game). The heal is sent even when it is zero.

Only works against a living enemy in range. A spell that mixes life steal with healing is refused (our rule, see §4).

### Heal (108)

The heal is the game's spell heal formula (not the item one):

- `cura = sorteio × (100 + inteligência) / 100 + curas / 2`, with negative intelligence counting as 0, half of the
  heals (178) taken before the sum (integer division), and the total truncated to an integer.

> **Correction to spec 42 §3.** The table in spec 42 said `sorteio × (100 + inteligência) / 100 + curas`. That is the formula
> for items. The spell heal uses half of the heals. The code (`formulas::heal`) follows the spell formula since this iteration.

- Target: a living ally (the character itself counts) in range; any ally may be the target, not a monster.
- Does not exceed max life: the missing amount is the cap. Below 1 it does not heal (the game applies nothing).
- Message: `GA;108;<lançador>;<alvo>,<cura>`, without sign, even when it is zero.

## Group 2 — AP and MP: steal and removal (84, 77, 101)

Lost points (the same rule for PA and PM): for each point, a roll from 0 to 100 is compared
with `arredondar(pontos que restam do alvo / pontos do turno × esquiva do lançador / esquiva do alvo × 0,5 × 100)`; loses the
point if the chance is greater than or equal to the roll (`formulas::points_lost`, `spec 42` §3). The dodge is the one of PA (160) for
PA and of PM (161) for PM. Never more is lost than the target has (our rule, covers the case of zero chance with zero roll in the
game).

- **Removal of PA (101)**: the target loses the points. Messages: `GA;308;<lançador>;<alvo>,<não perdidos>`, if any point
  was dodged, and `GA;101;<alvo>;<alvo>,-<perdidos>`. The actor of the loss line is the target itself, as in the game.
- **Steal of PA (84)**: the target loses the points as in removal, and the caster gains the same total. Messages:
  `GA;308;<lançador>;<alvo>,<não perdidos>` if there was a dodge; `GA;101;<lançador>;<alvo>,-<perdidos>,<duração>` (actor is the
  caster, as in the game); and, for the caster, `GA;111;<lançador>;<lançador>,+<perdidos>` (ours, see Open questions).
- **Steal of PM (77)**: same as PA, with `GA;309` for the dodge, `GA;127;<lançador>;<alvo>,-<perdidos>,<duração>` and the
  gain `GA;128;<lançador>;<lançador>,+<perdidos>` (ours). It costs only PA, like the other spells.

The `GA` duration (third field) comes from the packet's `turns` in the game; the table does not carry the duration, so
we send `1` (the value the game stores when the duration is zero; ours). Immediate effect: the target loses and the caster
gains now, in the current turn. Buffs with duration (which would continue in the following turns) are not yet stored.

### Left out of this group

- **Gain of PA or PM (111, 128, 78)**: the game stores a buff with duration (111 with spell 115 repeats; in the
  caster's case, PA goes up at once). As the effect lands on a chosen target (the caster itself or an ally), and the
  ally targeting serves only healing, it was left for group 4, together with the buffs.
- **Removal of PM (127)**: for each target, the effect's roll is given to it; the lost points come
  from the points count with the MP dodge (161). What is left of the roll goes out as `GA;309` from the caster. What was lost
  becomes a buff of 127 with the lost value and the effect's turns (through the buff function, with no message when set). The message
  `GA;127;<alvo>;<alvo>,-<perdidos>` only goes out when the turns are 0 or 1 (game condition). The current MP does not change
  at once (the game does not call the MP swap in 127): the loss takes effect from the start of the target's next turn, read from the
  buff (iteration 2). Question: without the immediate change, the MP shown in the turn itself may differ from the client.
- **Effects 168 and 169** (PA/PM): not read in this iteration.
- Target with zero dodge counts as 1 (what the game does in the lost-points count; the same for both dodges).
- Buffs 788 (with value 101: the loss becomes a gain for the target) and 106 (redirection to the caster).

## Group 3 — teleport and push/pull (4, 5, 6)

- **Teleport (4)**: the caster goes to the spell's cell, if it is walkable in the fight and no living fighter is there. If
  not, nothing happens (the PA is spent). Message `GA;4;<lançador>;<lançador>,<casa>`. Ours: the aim is a free cell in range,
  not a fighter; the teleport spell does not mix with healing or with damage (refused).
- **Push (5)**: the target, on the spell's cell, moves `distância` cells in the direction that goes from the origin (the caster's cell,
  because the target is on the spell's cell) to the target. Stops before a cell that is not walkable in the fight or that a living
  fighter occupies. If it did not move, nothing is sent. Message `GA;5;<alvo>;<alvo>,<casa nova>`.
- **Pull (6)**: the same, in the opposite direction (toward the origin). Message `GA;5;<lançador>;<alvo>,<casa nova>`: the game
  sends type 5 for the pull too, with the caster as actor.
- **Distance**: the first value of the effect (`args[0]`, the minimum of our packet), fixed, as in the game (the roll is not
  used).
- Target: a living enemy on the cell (as in damage). The game pushes any fighter in the area; our aim is a cell.

### Left out of this group

- **Push damage against an obstacle**: in the game, when the target hits a wall or a fighter with distance left,
  remaining, it takes `(8 + 1d8 × nível / 50) × distância restante`, and whoever is behind it also takes half. Not done:
  missing the caster's level in the fight (the `Hero` does not store a level) and the `1d8` die (ours; the table does not carry it).
- Traps on the path (the push stops at a trap; the game's trap call does not exist in the fight yet).
- Held target (state 6, which the game treats as immune to push) and the "hold" state.
- Turn condition (`turns <= 1`) of the teleport: the table does not carry the duration.

### Open questions

1. The direction between two cells of the game was not read; we use the diagonal that follows the vector between the
   cells (`diagonal_towards`, ours). For targets off a line, it may differ from the game.
2. When the push hits and the game makes the second push from the caster's cell with the distance moved,
   our rule (move what fits, stop before the obstacle) gives the same result for a lone target; not confirmed.

## Summary of the IDs in this group

| Id | Effect | Messages |
|---|---|---|
| 91 to 95 | life steal (water, earth, air, fire, neutral) | `GA;100` damage from the caster to the target, then `GA;100` heal from the target to the caster |
| 108 | heal | `GA;108` caster to target |
| 101 | removal of PA | `GA;308` dodge, `GA;101` loss (actor is the target) |
| 84 | steal of PA | `GA;308`, `GA;101` loss (actor is the caster), `GA;111` gain of the caster (ours) |
| 4 | caster teleport | `GA;4;<lançador>;<lançador>,<casa>` |
| 5 | push | `GA;5;<alvo>;<alvo>,<casa>` |
| 6 | pull | `GA;5;<lançador>;<alvo>,<casa>` (the game sends type 5) |
| 77 | steal of PM | `GA;309`, `GA;127` loss (actor is the caster), `GA;128` gain of the caster (ours) |

## What was left out (group 1)

- Melee attack path: the server only casts spells; no weapon strike goes through here.
- Per-spell item bonuses (ids 283 and 284) added to the roll.
- Caster's own buffs that change damage or healing: the heal of 178 and 179 (which enter before the formula in
  the game), 781 and 782 (minimum and maximum of the roll), 106 (redirection to the caster), 87 with spell 1009
  (absorption), 107, 114, 79, 9, 138 and reflection on trigger when receiving damage. The buffs are not yet stored (they arrive in group 4).
- `XdY+Z` dice of the packet: the table carries only minimum and maximum, so the roll is uniform between the two (as for damage,
  `spec 42` §4).
- Color number of the damage `GA` (the element, after the comma): the game sends it; we send it without, as for direct damage.
- Monster checks (death that ends the turn) and the life tree.
- Spell with duration (turns greater than zero): the game stores a buff; the table does not carry the duration, so
  every effect here is immediate.

## Open questions

0. Group 2: does the game send `GA` for the caster's gain in 84 and 77? There is no explicit message in the excerpt read
   (the gain goes through the buff function); we send `GA;111`/`GA;128` so the client follows along. To be checked.
   The duration numbers and the `+` on the gain are also ours.
1. The heal from steal (`GA;100` from the target) goes out with a `+` sign in our code; the game sends the number without a sign. The
   client accepts `+` as far as we know, but it was not proven against the original client.
2. ~~Does erosion use the cut damage or the full damage?~~ Resolved on 25/11: the full damage. The game calculates the erosion
   before cutting the damage at the target's life.
3. A spell that mixes steal with healing is refused by us: the game was not read for that case.
4. The target of the heal is an ally on the cell; the game may use the spell's area (not read in this iteration).

## Group 4 — effects with duration and armors (25/11, review by the session's author)

Rules read: the buff function, the renewal of shield and buff at the end of the turn, the reading of stat effects,
and effects 122 to 126, 265 and 266 to 271.
The spell table now carries turns, chance and the data of each effect (table generator, format
`efeito,min,max,turnos,chance,dados`); the reader accepts the old format.

- **Value**: the roll of the effect's dice (`XdY+Z`, as in the game; `nd0+0` gives from 0 to n). With no dice on the line, the
  uniform roll between the minimum and maximum from before.
- **Which effects become buffs**: stats, stat losses, damage, damage %, resistances and their losses,
  dodges, heals, and armor 265 (the stat buff list); the reduction 105; the stat steals
  266 to 271 (the target gains the loss 152 to 157, the caster gains the stat 123, 125, 119, 126, 124, 118). The ids
  122 to 126 and 265 to 271 were read; the others on the list were assumed with the same template (to be checked one by one).
- **Message**: `GA;<efeito>;<lançador>;<portador>,<valor>,<turnos>`, with the turns already counted as below; 105
  sends no message. The buff display packet (`GIE`) is not sent yet.
- **Turn count** (buff function): a shield spell (1, 4, 5, 6, 7, 14, 18, 20) cast by someone else gains 1 turn;
  a buff the caster puts on itself gains 1 turn (except effects 84 and 950, spell 446, and spells 114, 138 and 170,
  which do not gain); a monster buff with 0 turns becomes -1 and lasts the whole fight.
- **End of turn** of a fighter: the shield-spell buffs it cast, on any fighter, lose 1 turn; then
  its buffs that are not shields lose 1 turn; whatever reaches 0 or whose caster died goes out. Called when passing the
  character's turn and at the end of each monster's turn. The game does this at the end of the owner's turn (to be checked in the fight,
  which was not read).
- **Sheet with buffs**: the base sheet plus the sum of the buffs; each number is read as the game reads it: strength minus 157,
  intelligence minus 155, luck minus 152, agility minus 154, vitality minus 153, wisdom minus 156, damage minus 145,
  range minus 116, PA plus 120 minus 101 and 168, PM plus 78 minus 127 and 169, each resistance minus its loss, and a
  quarter of wisdom added to the two dodges; 112 is stored as 121.
- **Armor**: in damage, after the % resistance, before the flat one. Each 265 counts for the spell that
  put it: 1/452 only against fire, 6/453 against earth and neutral, 14/454 against air, 18/451 against water, with the stats
  of whoever cast it; any other counts against everything, with the target's stats. Each 105 counts against everything with the target's stats.
  `valor × (100 + inteligência/2 + característica do elemento/2) / 100`. When it is above 0, `GA;105;<quem bate>;
  <alvo>,<armadura>` goes out before the life change.

Out of scope: PA/PM gains with
duration (111, 120, 78) and losses with duration (168, 169) remain unread (see group 4b); poison (damage with turns)
stays immediate; removal of buffs (`debuff`); the melee
strike of the monster does not go through armor.

## Group 4b — PA and PM with duration (iteration 2 of 25/11)

Rules read: loss of PA (101), loss of PM (127) and gain of PM (128).

- **Loss of PA (101)**: for each target, roll, lost-points count with the PA dodge (160). What is left goes out as
  `GA;308` from the caster. The lost amount becomes buff 101 with the effect's turns; `GA;101;<alvo>;<alvo>,-<perdidos>` goes out **always**
  (no turns on the line). The target's current PA drops at once only if it is the one playing (the game removes the current PA only for
  the fighter whose turn it is). For the others, the loss takes effect at the start of the next turn.
- **Loss of PM (127)**: like PA's, but without an immediate MP drop; message only with turns 0 or 1 (see group 2).
- **Gain of PM (128)**: buff 128 with the effect's roll and the turns; `GA;128;<lançador>;<alvo>,<valor>,<turnos>` (the
  message from the buff function, with the turns already counted). If the target is the caster itself and it is playing, the PM goes up at once
  (the game does this; ours: the same rule only for the caster). 115 (PM repeated among targets) was not read and stays as a plain 128
  (ours, to be checked).
- **Start of turn**: the fighter's PA and PM are the sheet (`max_ap`, `max_mp`) plus what the PA and PM buffs give, read
  as the effect reading over the buffs alone: PA = 111 + 120 - 101 - 168; PM = 128 + 78 - 127 - 169. The sheet already
  includes the worn items (the `Hero` adds them), so the delta comes only from the buffs, without counting twice.
- **Monster**: the choice of damage spell checks the current PA (`f.ap`), not the sheet's.

Left out: the PA gains 111 and 120 and the PM gain 78 (no spell read), the losses 168 and 169, the steal of PA and PM (84,
77) which still changes the points at once without a buff (to be checked), and 115.

Question: a PA loss with 0 turns on a monster becomes a buff of -1 (lasts the fight). That is what the game does; we do not
prove that the real table carries 0 turns for 101.

## Group 4c — vitality (125 and 153), iteration 3 of 25/11

Rules read: max life is the max base plus buffs 125, minus erosion; read life is the raw life plus buffs
125; and the loss of max life through erosion.

- **When buff 125 is put** with value `v`: life and max life go up by `v` (in the game the read life is the raw life plus the buff,
  and the max is the base plus the buff; putting the buff changes both).
- **When it ends** (turns reset to zero or caster dead, in the end-of-turn count): life and max life go down by `v`. The
  raw life stays the same, so the read life goes back to being the raw life.
- **Damage**: the game takes damage from the raw life; since our life already includes the buff, the effect is the same.
- **Life stored after the fight**: the raw life, that is, life minus the buffs 125 still active (`hero_life`).
- **Loss 153**: does not change life or max; it only lowers the vitality stat (read
  by the effect reading). It was left like that, with no effect on life.
- Message: buff 125 goes out like the other stat buffs (`GA;125;<lançador>;<alvo>,<valor>,<turnos>`).

Questions: (1) when the buff ends and the raw life falls below zero, the game does not check death at that moment; we
also do not (to be checked); (2) healing has no cap by max with buff: the game uses the max life with buff, which covers it.

## Group 4e — undo spell (132), iteration 6 of 25/11

Rule read in effect 132 and in the undo function.

- For each target: if it is hidden, it leaves the hiding place (we have no hiding: ours, not handled); then `debuff`; at
  the end `GA;132;<lançador>;<alvo>`, after everything.
- `debuff` walks the target's buffs, in this rule order:
  - buff 293 stays;
  - buffs from spells 52, 197 and 228 go out, with no message;
  - buffs from spells 431, 433, 437, 441, 443, 1104 and 1105 stay;
  - the others go out if they are dispellable.
- With the caster equal to the target, each undone PA or PM buff is also undone in the current score, with a message:
  78 and 128 (PM gain): `GA;127` with `-valor` and the PM goes down; 111 and 120 (PA gain): `GA;101` with `-valor` and the PA goes down;
  168 (PA loss): `GA;111` with `valor` and the PA goes up; 169 (PM loss): `GA;128` with `valor` and the PM goes up.
- Dispellable: the game sets `debuff = true` for the spells on its list (1, 4 to 7, 14, 18, 20, 45, 89, 99, 115, 126,
  127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701, 704) and for effects 606 to 611,
  125 and 114. The 101 and 127 put by another spell do not go out. The 293 never goes out. Our field `Buff.debuffable` follows
  this (the spell list is in `DEBUFF_SPELLS`); the other effects with `debuff = false` in the call were not checked.
- After removing the buffs, the game puts back the ones that stayed (by timer, with sending off). By the count of the
  buff function, the turns stay the same; so we do not redo it (ours). We do not send the `GIE` back.

Questions: (1) the hidden state does not exist on our server; (2) the game uses the current PM/PA without the floor of
zero (we cut at zero).

## Group 4d — effect chance (iteration 5 of 25/11)

Rule read in the application of the spell's effects.

- One roll from 0 to 99 serves the whole cast (not one per effect).
- Effect with chance 0 or 100: always applies and does not take a band.
- The others split the roll into bands, in list order: applies when the roll is greater than the start of the band and
  less than its end (`jet <= curMin || jet >= chance + curMin` skips). The band moves with the effect's chance, applied
  or not.
- Ours: the roll comes from `roll(seed, 0)`; it is not the game's roll. Function `spells::chance_bands`.
- Question: the game uses another roll for spell 101 (odd from 1 to 75) and for 574 (0 to 96), which we did not read
  carefully; they kept the common roll (ours). We also did not read the application chain with the area (the
  cell index).

## Group 5 — blocked

**Group 5 (summons 180, 181)**: blocked. It needs the summon model in the Rust server (a new fighter with its own sheet,
owned by the owner, with its own turn and death). Today `Fight` only has characters and group monsters, and the game's fighter
is a class with several subclasses (monster, summon, clone). Not read in this
iteration beyond the buff function above.


## Group 4f — poison and heal over time (iteration of 25/11, afternoon)

- **Rule**: a damage (96 to 100), life steal (91 to 95) or heal (108) with turns greater than zero does not act on the
  cast. It stays as a buff on the target, with the cast's roll value and the effect stored to be rolled again.
  Confirmed in the game: at the cast there is no action, only the buff function with the effect, value 0 and the turns.
- **At the start of each turn of the target** (after PA and PM, before the fighter's turn start): for each effect in the list
  of time effects (91 to 100 and 108, in that order; to be checked), each buff of that effect is applied again as an immediate effect of
  the caster, by the same path as the cast (`apply_effect` with 0 turns). Roll with a new seed.
- **Death**: if the target dies, its turn does not happen (no turn start and no monster play) and the fight goes on
  with the next living fighter. If the fight ends, it stops.
- **End of turn**: the buff counts the turns with the others (`end_turn_buffs`).
- **Messages**: the cast sends nothing; on the turn, the same messages as direct damage or heal.
- **Ours**: the order within the turn start; not sending `TurnFinished` for whoever died before playing; the
  removal by undo spell (132) removes the poison, because it is dispellable (question).
- **Questions**: whether the game sends a buff packet at the cast (the ninth argument of the buff function), not confirmed;
  the exact order of the turn start relative to the state packet (`states`).
- **Tests**: `a_poison_does_nothing_at_the_cast_and_takes_life_at_each_turn_of_the_holder`,
  `a_poison_that_kills_the_holder_ends_its_turn_before_it_plays`, `a_heal_over_time_heals_at_each_turn_of_the_character_and_not_at_the_cast`.

## Group 4g — summons (parts a and b), iteration of 25/11, afternoon

- **What it is**: a fighter created in the middle of the fight by a fighter (summon fighter: keeps the summoner, has the sheet
  of a monster and, if the summoner is a character, raises stats 118, 119,
  123, 124, 125 and 126 by its level over 100). We have not yet wired the level bonus (see questions).
- **Our rules that apply today**:
  - `Fight::summon(owner, sheet, cell)` puts the fighter on the same team as the summoner, with an id below the monster ids
    (smallest id in the fight minus 1), in the turn order right after the summoner, and returns the id. Cell occupied by a
    living fighter: refused (None).
  - It plays like a monster (`monster_turn`), against the first living fighter of the other team (`foe_of`). A group monster
    keeps playing against the first living character.
  - It does not count toward the end of the fight: `outcome` only looks at fighters without a summoner. That is why a dead character loses
    fight even with the summon alive.
  - Death: when the fighter dies (damage, life steal), its summons die at once, without a turn of their own
    (`kill_summons`). No XP or drop (they are left out of `foes`).
  - Damage and erosion: the summon is not a character, so it does not lose max life through erosion.
- **Not done (next iteration)**: the message to the client (the summon's `GM|+` and the new turn order) — `summon`
  still sends nothing; whoever calls it has to send those messages. Summons 181 (monster grade) and 180 (caster's
  clone) require this message.
- **Questions**: the sheet's level bonus (character summoner) is not wired; whether the game sends
  the new fighter in `GM|+` with the sheet already set, and the exact order of the messages; whether the group monsters attack the summons
  (here no: they only attack characters, per the current rule of `target`).
- **Tests**: `a_summon_takes_the_turn_after_its_summoner_on_a_free_cell_and_a_taken_cell_is_refused`,
  `a_summon_plays_like_a_monster_against_the_other_team`, `a_summon_dies_with_its_summoner`.

## Group 4h — summon messages (iteration of 25/11, night)

- **What it is**: when `Fight::summon` puts the summon in the fight, the client needs to know about it: the two messages that
  the server sends for the fight, in order.
- **Rules and messages**:
  1. `GA;181;<lançador>;<corpo>`: the body is the actor line of a monster-fighter, without the `GM|` prefix. Format:
     `+<célula>;1;0;<id>;<monstro>;-2;<figura>^<tamanho>;<grau>;`
     `<cor1>;<cor2>;<cor3>;0,0,0,0;<vida máxima>;<PA>;<PM>;<equipe>`. That is, the body comes from the grade's `Look` (the monster,
     the grade, figure, size and colors from `monstros.txt`) and from the stats of the fighter already created.
  2. `GA;999;<lançador>;GTL|<ordem de turnos>`: the new order, with the summon right after the caster.
- **Ours**: the format is what the game builds (see above), but it was not checked against the game's client; the order of
  the two messages is also the one the question below leaves open. There is no actor line of a fighter already written in the
  server (`GIC` only sends the cell), so this is the first one.
- **Done**: `Sheet` gained `look` (`monsters::Look`, read from the grade's model in `with_sheets`); `Fight::summon_messages`
  builds the two messages; test `a_summon_sends_its_actor_line_and_the_new_turn_order` (writes both with `write`).
- **Not done**: nobody calls `summon_messages` yet (the next iteration, effect 181, calls it); the level bonus
  (`getBaseStats`) does not enter the stats of the line.
- **Questions**: whether the game's summon actor line carries the team at the end (here it does); whether the client accepts `GA;181`
  without the `GM|` message before it.

## Group 4i — effect 181 (monster summon), iteration of 25/11, night

- **What it is**: effect 181 of the spell summons a fighter for the caster (read earlier).
- **Rules (read)**: it acts only if the target cell has no fighter and if the caster's living summons are fewer than the
  limit (effect 182; character: base 1).
- **Arguments**: the first is the monster id, or several separated by `:` (rolls one); the second is the grade, or several
  (rolls one). A grade the monster does not have: any grade of the rolled monster. No monster: nothing.
- **Ours**:
  - `feiticos.txt` now accepts a list with `:` in the first two arguments (`Effect::min_list`/`max_list`; `min`/`max`
    still are the first value). The line is split only at the first six `:`, because the last field (effects) may have
    lists. `Effect` is no longer `Copy` (it has vectors); no change of rule.
  - The target of a summon spell is the caster itself (the cell is what matters); it does not mix with healing, damage or
    teleport (our rule).
  - The limit: 1 + sum of the values of the effect-182 buffs; nothing gives those buffs yet. So without 182 the limit is 1.
  - `Fight::with_summon_sheets` receives the sheets of all the grades of `monstros.txt` (`Monsters::sheets`, a copy per fight;
    our cost). A fight without sheets: effect 181 does nothing.
  - Roll with the spell's seed (`spells::pick`), as for damage.
- **Done**: `Fight::summon_effect` (effect 181 in `apply_effect`), `Fight::summon_limit`, `Fight::summon_messages`
  (group 4h), `spells::pick`, `SUMMON_EFFECT`. Messages `GA;181` and `GA;999` go out through `summon_messages`.
- **Tests**: `an_effect_argument_may_be_a_colon_list...` (reading), `a_summon_spell_adds_one_summon_on_a_free_cell_up_to_the_limit`
  (through `Fight::cast`: one summon, the limit, occupied cell, no sheets), `a_summon_sends_its_actor_line_and_the_new_turn_order`.
- **Questions**: whether the game places the target on the cell and not on the caster (here it is the caster; the cell goes separately); whether the
  character limit is 1 even without 182 (ours); the seed of the grade roll is not the game's.

## Pending items of this round (25/11, iterations 4 to 9 of the queue)

- **Poison (iteration 4)**: done in the 25/11 afternoon iteration (group 4f). Recorded rules: poison is effect 96 to 100
  with turns greater than zero (the cast puts the buff with value 0); the poison spells are 66, 164, 71, 196, 219, 181 and 200.
  The start-of-turn trigger walks the list of start-of-turn ids in list order and, for each buff with that
  id, applies the effect as direct (turns at -1), with the original caster as the cause, through the direct damage path.
  - pending: the list of start-of-turn ids has not yet been located; only the ids, without copying the list.
  - pending: `fight/` needs a point where the start of turn applies the buffs from the list (after PA and PM are set, near `next_turn`).
- **GIE (iteration 7), not done**: pending: the GIE packet for spell buffs, to be written.
- **Summons 180 and 181 (iteration 8), parts a and b done (group 4g); message and 180/181 not done**: the fighter created in the middle of the
  fight is big work (a new type in the fight, its own turn and death, leaving with the summoner); not started in this round.
- **For the next round (25/11, end of afternoon)**: (1) the summon's `GM|+` message and the new turn order, tied to
  `Fight::summon` (see `session/` and `retro-protocol/src/map.rs`, `ActorChange`); (2) effects 181 and 180 (the reading
  of 181 was done later, in group 4i; 180 remains in R7-B2); (3) the death
  of the summons was done as our rule, without reading the game's fighter death: to be checked.
- **Monster AI (iteration 9), not done**: pending: depends on reading the monsters' whole AI; not started.

## For the next round (25/11, night)

- **Done tonight**: summon messages (group 4h, `Fight::summon_messages`) and effect 181 (group 4i,
  `Fight::summon_effect`, through `Fight::cast`, with `Fight::with_summon_sheets` and reading of `:` lists).
- **Not done**: (a) effect 180 (caster's clone): requires the actor line of a character, which does not exist on the server
  (the monster one exists, in `summon_messages`); start with the monster case, then the character one with its sheet;
  (b) effect 182 (summon limit) does not yet give a buff, so the limit is always 1; (c) monster AI (S9), not
  started: read the game's AI in windows of 80 lines, port only AI 1 (random) or 2 (aggressive);
  the current `monster_turn` already has the grade's range and damage spell.
- **Points to check**: the format of the summon actor line (see group 4h) against the client; whether `GA;181`
  needs `GM|` before it; the copy of `monsters.sheets()` per fight (cost) should become `Arc` if it weighs.
- **Starting point**: `Fight::summon_effect` and `Fight::summon_messages` in `crates/game-server/src/fight/summons.rs`.

## Tests

- `formulas::tests`: heal by the spell formula (`heal_rides_on_intelligence_and_adds_half_the_heals`) and the element
  of the steal equal to that of the damage in the same order (`steal_effects_keep_the_element_of_the_damage_in_the_same_order`).
- `retro-protocol` (`fight.rs`): `GA;108`, `GA;101`/`111`/`127`/`128` and `GA;308`/`309` round trip (`life_heal_and_ap_actions_round_trip...`); `GA;108` without sign.
- Group 2 (`fight/`): `an_ap_steal_moves...`, `a_target_with_no_ap_loses_none...`, `an_mp_steal_moves...`, `an_ap_removal_takes_points...`; the conservation proofs (what the target loses is what the caster gains) do not depend on the roll.
- Group 3 (`fight/`): `a_push_moves_the_target_one_cell_away_from_the_caster`, `a_push_into_a_fighter_or_a_wall...`, `a_pull_moves_the_target_one_cell_towards_the_caster`, `a_teleport_moves_the_caster...`; protocol `GA;4` and `GA;5` round trip.
- `game-server` (`fight/effects.rs`), through `Fight::cast`:
  - `a_life_steal_takes_the_damage_and_gives_the_caster_half_of_it`;
  - `a_life_steal_is_cut_at_the_life_the_target_had_and_heals_no_more_than_the_missing_life`;
  - `a_heal_gives_an_ally_or_the_character_life_up_to_its_maximum`;
  - `a_spell_that_mixes_a_heal_with_a_hit_is_refused`.

## Iteration 1 of 25/11, afternoon — stats and numbers of the monster sheet

The monster sheet (`monstros-fichas.txt`) may carry two more fields after
the spells: `c1,...,c5` and `i1,...,i4`. The 9-field sheet remains valid (without stats). The line with 11 fields
must have exactly 5 stats and 4 numbers; otherwise it is refused with the line number.

Link to the grade's stats (`FightStats::of_monster_grade`):

- c1→118 (strength), c2→124 (wisdom), c3→126 (intelligence), c4→123 (luck), c5→119 (agility);
- i1→121 (damage), i2→138 (% damage), i3→178 (heals), i4→182 (summons);
- then, as the game does for a grade with more than five resistances (ours has seven), wisdom 124 is
  replaced by (sixth resistance, the PA dodge) × 3. We read this as a grade rule, also valid for the
  9-field sheet (without stats); it is the reading adopted here and is recorded.

The monster summon limit (182) now comes from the fourth number `i4`. Tests in `monsters.rs`: the sheet with the two
fields, the sheet without them, and the bad lines.

## Iteration 2 of 25/11, afternoon — targets by area (`feiticos-alvos.txt`)

Each spell level may have a line in `feiticos-alvos.txt`: `feitico:nivel:area:alvos`.

- `area`: two letters per effect, in the order of the effects (the shape and size of the zone, read by `sight::read_zone`);
  `-` when there is no area. An effect without an area, or without the level's line, hits only the target cell (shape `P`).
- `alvos`: one number per effect, separated by `,` (the effect's target number, `TE`); `-` when there is none. A missing number
  counts as 0.

Refused with the line number: a level not in `feiticos.txt`, an area with a size other than two letters per
effect, more targets than effects, a number that is not a number. The file is optional: without it, each effect has a one-cell
area and `TE` 0. The loader (`spells::load`) reads the file only when it exists.

Not yet wired to the cast: `SpellLevel::zone(num)` and `SpellLevel::target(num)` are the reading; the choice of targets in
`Fight::cast` comes in iteration 3. Tests in `spells.rs`: reading with area and targets, level without area, bad lines, and the loader
with and without the file.

## Iteration 3 of 25/11, afternoon — the cast chooses targets by area and by target number

Game rule. For the effect with number `num` (in the level's order):

- the cells are the effect's area around the chosen cell (`sight::zone`, the shape and size of `num*2`), with the
  caster as the origin of the direction; bit 5 of the target number (`TE`) puts the caster's cell among the cells;
- it hits the living fighter who is on one of these cells and passes all the bits set in `TE`: 1 not ally; 2 not the
  caster; 4 ally; 8 summon; 16 not summon; 32 the caster; 64 ally and not the caster; 1024 nobody. `TE` 0
  hits everyone in the area, allies and the caster included;
- the list of each effect is applied in the order of the fighters in the fight; empty list, nothing. Each target receives the seed of the
  cast, and the following ones a seed shifted by their number (the first stays the same as before).

Code changes (`fight/`):

- `Fight::cast`: the cell must exist on the map and be in range; there need not be a fighter on it. Removed were the refusals
  "the damage spell only goes to an enemy", "the heal only goes to an ally", "benefit spell only to a living one", "heal with damage", "teleport
  mixed" and "summon mixed" (the game has no such refusals). The PA and range checks stay.
- `Fight::apply_spell` (new): chance roll once, then the loop of the effects with `effect_targets`.
- `Fight::effect_targets` and the function `passes` (the bits of `TE`).
- the teleport and the summon (181) still act once, on the caster and the cell, as before: their cell rule
  was not checked against the game and stays in the pending items.
- the monster AI (`cast_without_moving`) chooses the same spell and the same cell as before (the nearest enemy) and
  applies the spell by the same rule; the AI's choice remains ours until the game is checked.

Tests in `fight/`:
- `a_damage_and_a_heal_in_one_cast_hit_the_enemy_and_heal_the_caster` (damage with target 1 and heal with target 32 in one cast);
- `an_area_effect_hits_every_enemy_of_its_zone` (two victims in the area);
- `target_zero_hits_an_ally_standing_in_the_area` (target 0 hits the allied summon and the enemy in the area);
- the tests with invented rules were adapted (they say so in the name): an empty cell in range is already a valid target;
  a heal on a monster with target 4 does not heal it; the mix of teleport with damage is not refused.

## Launch rules — iteration 1 of 25/11, night (reader of the new fields)

Launch rules come from the game, and the table generator, which now writes the line of `feiticos-alvos.txt` with ten fields:
`spell:level:area:targets:line:empty:per_turn:per_target:cooldown:modifiable_range`.

New fields of each level (`SpellLevel`):

- `line_only` (`line`): 1 = the spell only casts in a straight line;
- `needs_empty` (`empty`): 1 = requires an empty cell; the value is stored, but the cast check does not use it;
- `per_turn`: times per turn the caster can cast the spell (0 = no limit);
- `per_target`: times per turn on the same target (0 = no limit);
- `cooldown`: turns until it can be cast again (0 = no wait);
- `modifiable_range` (`modifiable_range`): 1 = the caster's range (effect 117) adds to the maximum range.

Reading rules:

- a line has 4 fields (old format: `spell:level:area:targets`, the six new ones are 0/false) or 10 fields;
  any other number is refused with the line number;
- the new fields are numbers: `line`, `empty` and `modifiable_range` only accept 0 or 1; `per_turn`, `per_target` and
  `cooldown` accept non-negative integers;
- a level that is not in `feiticos.txt` remains refused.

Out of this iteration: the cast check (iteration 3) and the record of casts (iteration 2).

Tests (in `spells.rs`): a 10-field level reads the six values; a 4-field one keeps them at zero; a binary field
with another value, a 10-field line with a wrong number and a negative number are refused with the line.

## Launch rules — iteration 2 of 25/11, night (record of casts)

Each successful cast by a fighter (character or monster) becomes a record with: the spell, the target (the living fighter on the target cell, or none)
and the level's wait (`cooldown`).

Rules of this iteration:

- `Fight::cast` writes the record after paying the PA and before applying the effects; the record's wait is the level's;
- the countdown is done once per turn of the fighter, at the end of the turn, together with `end_turn_buffs`: each record
  of the fighter loses 1, and those that reach 0 or less leave the list. So a record with wait 2 blocks the next turn
  of the caster and disappears at its end; with wait 0 it disappears at the end of the turn itself;
- queries (used by the check of iteration 3 and by the AI of iteration 4): how many records of a spell the caster has
  (`per_turn`), how many of those are on the same target (`per_target`), and whether any still has a wait above 0 (`cooldown`).

Code changes (`fight/effects.rs`): field `launched` in `Fighter` (list of `Launch`), write in `Fight::cast`, count
in `end_turn_buffs`, queries `Fight::launches`, `Fight::on_cooldown`.

Tests: a cast records the target and the wait; wait 2 blocks the next turn and leaves at its end; wait 0 leaves at the end
of the caster's turn and does not block; the empty target records none; the count does not touch the records of another fighter.

## Launch rules — iteration 3 of 25/11, night (character check)

The game's order of checks. Items 2 (traps) and 3 (states) are left out, since they
do not exist here. The order, and what each refusal sends to the client:

1. not the character's turn: refused with no message;
4. turn PA less than the cost: `Im1170;<PA do turno>~<custo>`;
5. the target cell does not exist on the map: `Im1172`;
6. spell with `line` 1 and target outside one of the four diagonals from the caster's cell (any distance):
   `Im1173`;
7. spell 67: no sight of the caster's neighboring cell, in the direction of the target, up to the target: `Im1174`;
8. spell that requires sight: the sight from the caster's cell to the target must pass, and no living fighter may be on a
   middle cell (the game's sight check; the caster and the target do not count): `Im1174`;
9. range: the distance from the caster's cell must lie between the level's minimum and maximum. Maximum: the level's; if
   `modifiable_range` is 1, the caster's effect 117 is added (with the buffs) and, if it falls below the minimum, it becomes minimum + 1;
   finally, below the minimum it becomes the minimum. Out of range: `Im1171;<mínimo>~<máximo>~<distância>`;
10. the caster has a record of the spell with wait above 0: refused with no message;
11. `per_turn` > 0 and the caster already has `per_turn` records of the spell: refused with no message;
12. `per_target` > 0, there is a living fighter on the target cell and the caster already has `per_target` records of the spell on it:
    refused with no message.

Decision of this iteration: the refusal with `Im` sends the message and, right after, the action refusal (`ActionRefused`) that the other
refusals already send, so the client unlocks the action; this was not checked against the game and stays in the pending items.

Pending item: spell 67 uses the "direction of the target" from the caster. There is direction only when the target is on a
diagonal (`sight::straight_direction`); without a straight line, this iteration does not do the check for 67 and the direction rule stays pending
(not checked against the game).

Changes (`fight/effects.rs`): `Fight::cast` now does these checks and writes the record (iteration 2) after the PA. Before,
the refusals were all silent, and the range one did not have the maximum rule with effect 117. Refusals that the game
does not have are removed (the "damage spell only on an enemy" rule had already been removed in iteration 3 of 25/11).

Tests: one refusal per case (turn, PA, cell, line, 67, sight, range, wait, per turn, per target) and the message of
each of the four with `Im` (1170, 1171, 1172, 1173, 1174); a cast that passes writes the record.

## Launch rules — iteration 4 of 25/11, night (monster check)

Short check of the game for monsters: PA, wait, per-turn limit and per-target limit (on the fighter of the target cell).
When choosing where to cast from, the range and sight of iteration 3 also count (with `modifiable_range` and the caster's
effect 117; sight from `line_of_sight` from the chosen cell, with fighters in the middle blocking).

Changes:

- `Fight::monster_may_launch` (PA, wait, per turn, per target) and `Fight::reach_ok` (range and sight from a
  cell) are used by **all** the AI's spell choices: the damage one (`monster_spell` and `monster_turn`), the
  heals (`monster_heal`, `best_heal`), the buffs (`monster_buff`), the summons (`summon_step`), the
  one of `cast_without_moving` and the one of the monster of AI 102 (`ia102_buff`, `reaches_from`). A spell that fails leaves the choice; the AI goes on
  with the next one.
- Every monster cast writes the record (iteration 2): damage, heal, buff and summon. The record's target is the living fighter
  on the cast cell, and the wait is that of the monster's own level.
- Pending item: the diagonal line check (`line`, `Im1173`) does not enter the AI, because the `canLaunchSpell` we have to read
  does not list it; a monster may choose a line spell outside the diagonal. Check whether the game applies it
  in the cell choice.
- Pending item: the summon uses the monster's own cell as the target for the per-target limit (the summon's cell is not
  in the choice); it stays without a per-target limit.

Tests: a choice that fails by wait is not cast and the AI chooses another spell; the per-turn limit of a monster;
the spell range with `modifiable_range` in the AI; a monster cast writes the record.

## Launch rules — summary (25/11, night, iterations 1 to 5)

What the `Fight` does today, for each spell, following the game's rule (character check order and monster checks):

- **New fields** (iteration 1): `feiticos-alvos.txt` accepts the 4-field line or the 10-field one (`line`, `empty`, `per_turn`,
  `per_target`, `cooldown`, `modifiable_range`). `empty` is stored and not checked.
- **Record** (iteration 2): each character or monster cast writes `(feitiço, alvo ou nenhum, espera)`. The wait
  drops 1 at the end of the caster's turn; whatever reaches 0 disappears.
- **Character check** (iteration 3), in the game's order: turn; PA (`Im1170`); cell (`Im1172`); line (`Im1173`);
  spell 67 (`Im1174`); sight with fighters in the middle (`Im1174`); range with effect 117 when `modifiable_range`
  (`Im1171`); wait; per-turn limit; per-target limit. The refusals with no message send only the action refusal.
- **Monster AI** (iteration 4): the short check (PA, wait, per turn, per target) and the range and sight from the chosen
  cell, in all spell choices (damage, heal, buff, summon, AI 102 monster, `move_to_cast`).

Pending items of this round (not checked against the game, so not invented):

1. spell 67 checks sight only when the target is on a diagonal (`sight::straight_direction`); without a straight line,
   the "direction of the target" is not defined for us;
2. the line check (`line`) does not enter the AI's choice: a monster may choose a line spell outside the
   diagonal; the game perhaps applies it in the cell choice;
3. the summon (181) has no target cell for the per-target limit, so it only has the per-turn limit and the wait;
4. the refusal with `Im` also sends `ActionRefused` (see the decision of iteration 3);
5. the ten-field format was proven only by the reading tests; a real `feiticos-alvos.txt` file, written by the
   table generator, has not yet been read.

## Criticals and failure — iteration 1 of 25/11, afternoon (reader of `feiticos-criticos.txt`)

New table that the table generator writes, next to `feiticos.txt` (optional). One line per spell and
level, with nine fields separated by `:`: `spell:level:critical_rate:failure_rate:failure_ends_turn:sprite:sprite_infos:critical_targets:critical_effects`.

- Split only at the first eight `:` (`splitn(9, ':')`), because the critical effects, at the end, may have `:` (lists of effect 181).
- `critical_rate` and `failure_rate`: numbers; 0 means there is no roll.
- `failure_ends_turn`: 1 or 0.
- `sprite`: number; `sprite_infos`: text (`-` when there is none).
- `critical_targets`: one target mask per critical effect, separated by `,` (`-` when there is none).
- `critical_effects`: the format of the effects in `feiticos.txt` (`-` when there is none).
- Without the file: rates 0, no critical effect, sprite 0 and empty information. A level with no line in the file has these values.
- The area of `feiticos-alvos.txt` now has two characters per normal effect and two more per critical effect (the critical `num`
  in position `(normais + num) × 2`). The critical file is read before the targets one, for that count.

Not yet wired to the launch (iterations 2 to 4): the failure, the critical and the refusal message.

## Spell failure — iteration 2 of 25/11, afternoon (`GA;302`)

Game rule, after the check and after taking the PA:

- failure roll only when the failure rate is not 0: failure happens when a roll from 1 to the rate gives the rate itself;
- on failure: sends `GA;302;<lançador>;<feitiço>` in place of `GA;300`; no effect is applied; the cast is not recorded
  (neither the wait nor the limit counts); then the PA message comes (`GA;102`);
- if the flag `failure_ends_turn` is 1, the caster's turn ends (the normal turn pass, `Fight::pass`).

Our implementation: the roll uses the cast's seed with another salt (the path of the rolls is our detail); the
refusal with `Im` does not change here (iteration 4). Monsters are left for later: their AI calls other cast paths
(`cast_heal`, `cast_without_moving`, summon), and each one gets the failure in its own iteration.

## Critical hit — iteration 3 of 25/11, afternoon (`GA;300`, `GA;301`, critical effects)

Game rule, after the failure and before the effects:

- **Character's rate**: `rate' = critical_rate − efeito 115` (critical bonus, with buffs); then
  `rate' = trunc(rate' × 2,9901 / ln(agilidade + 12))`, with agility = effect 119 (negative counts as 0); finally
  `rate' ≥ 2`. Roll from 1 to `rate'`: critical when it gives `rate'`.
- **Monster's rate**: `rate' = critical_rate`, without the calculations above (this iteration does not wire the monster; left for later).
- **Messages**: `GA;300;<lançador>;<feitiço>,<célula>,<sprite>,<nível>,<informações>` and, on a critical, right after,
  `GA;301` with the same text. The sprite and the information come from `feiticos-criticos.txt` (0 and empty when there is none).
- **Effects**: on a critical, the critical effects with the critical target masks; without a critical, the normal ones. The area of the
  critical effect `num` is at position `(normais + num) × 2` (`SpellLevel::critical_level`).
- The cast (wait, limit) is recorded as before; only the failure does not record.

Our implementation: the critical roll has a different seed from the failure one. The 115 bonus and the agility come from
`total_stats` (with buffs). The calculation is `formulas::critical_rate`. Monsters still have no critical.

## Refusal with message — iteration 4 of 25/11, afternoon (`Im` and `GA;102 … -0`)

Game rule: when the check refuses the cast and there is an `Im` message (PA, cell, line, sight, range), the game sends the message and then `GA;102;<lançador>;<lançador>,-0` (with nothing else). This replaces the `GA;0`
(`ActionRefused`) that we sent after the message. The refusals with no message (turn, wait, limit, spell not
known) stay as before, with `GA;0`: the game does not give the `GA;102` line for them, and the rule does not say to change that.

Our implementation: `refusal(caster, info)` sends `Im` and the `GA;102 … -0` line (without an action number, as in the refusal).
The tests that expected `ActionRefused` after an `Im` now expect the new line (we say so in the commit).

## Criticals, failure and refusal — summary (25/11, afternoon, iterations 1 to 4)

What the character's `Fight::cast` does now, after the check and after taking the PA (game rule):

- **Failure** (iteration 2): roll from 1 to `failure_rate` that gives the rate itself (0: no failure). Sends `GA;302;<lançador>;<feitiço>`,
  no effect, no cast recorded; then the `GA;102` of the PA; with `failure_ends_turn` = 1, the turn ends.
- **Critical** (iteration 3): rate `critical_rate` − effect 115, then `trunc(taxa × 2,9901 / ln(agilidade + 12))` with
  agility = effect 119 (negative as 0), minimum 2; roll from 1 to that rate. Sends `GA;300` (with sprite and information) and
  `GA;301` with the same text; applies the critical effects with the critical target masks and the area `(normais + num) × 2`.
- **Refusal with `Im`** (iteration 4): `Im` and then `GA;102;<lançador>;<lançador>,-0`, in place of `GA;0`. The refusals without
  message keep `GA;0`.
- **Reader** (iteration 1): `feiticos-criticos.txt`, nine fields, `splitn(9)`, optional.

Pending items (not checked against the game, so not invented):

1. the failure and the critical of monsters are in all the monster cast paths we have (damage, iteration 5; heal, iteration 6;
   buff, iteration 7; summon, iteration 8), but only checking against the game closes the case (see iterations 5 to 8);
2. the 115 bonus with buffs is tested in the fight (iteration 9); checking the calculation against the game in a real match is still missing;
3. the real format of `feiticos-criticos.txt` (the table generator) has not yet been read from a real file;
4. the seed of the rolls (salt of the failure and of the critical) is our detail, not the game's roll order.

## Monster failure and critical, in the damage spell — iteration 5 of 25/11, afternoon

Pending item 1 of the summary, in part: the damage spell that the AI (`monster_turn`) chooses goes through the same game rule.

- **Failure**: the roll from 1 to `failure_rate` also applies to the monster. On failure it sends `GA;302;<monstro>;<feitiço>` and
  does not apply the damage nor record the cast. The monster's PA go out as before (`GA;102`). There is no extra turn end: the
  monster's action already ends there.
- **Critical**: the monster's rate is `critical_rate` without the character's calculations (the game does not apply them to it). Roll
  from 1 to that rate. On a critical it sends `GA;300` and `GA;301` with the sprite and the information of the level. On both monster
  damage paths (`cast_without_moving`, which applies the whole level with `apply_spell`, and the strike of `monster_turn`, which
  only takes the damage), the critical uses the critical effects; on the strike, without a critical damage effect, the critical only sends the
  messages and does not take life (`SpellLevel::critical_level().damage()`).
- The other monster paths (heal, buff, summon, `cast_heal`) still have no roll: pending.

## Monster failure and critical in the heal — iteration 6 of 25/11, afternoon

Pending item 1 of the summary, in part: the monster's heal path (`cast_heal`, used by `monster_heal` and by the heal of
AI 1 and 2) goes through the same monster cast rule (iteration 5): the failure sends `GA;302` and does not heal, without recording
the cast; the critical sends `GA;300` and `GA;301` and applies the critical effects. Still without a roll: buff (`monster_buff`) and
summon (`summon_step`).

## Monster failure and critical in the buff — iteration 7 of 25/11, afternoon

`monster_buff` (the buff of an ally or of itself, AI 1 and 2) goes through the same rule: the failure sends `GA;302`, does not apply the buff
and does not record the cast; the critical sends `GA;300` and `GA;301` and applies the critical effects. Only the
summon (`summon_step`, effect 181 by AI 2 and 3) is left without a roll, a pending item of the summary.

## Monster failure and critical in the summon — iteration 8 of 25/11, afternoon

`summon_step` (summon of effect 181 by AI 2 and 3) goes through the same rule. The failure comes before the creature is
summoned: it sends `GA;302`, spends the PA, does not summon and does not record the cast. On a critical, the summon uses effect 181 from the
critical effects when the level has it; without it, the critical sends the messages (`GA;300` and `GA;301`) and does not summon
(pending: the game was not checked in this case). With this, the monster cast paths we have (damage, heal, buff and summon) go through the failure and the
critical; what is missing is the check against the game of the cases cited above.

## Launcher's critical bonus — iteration 9 of 25/11, afternoon (test of effect 115)

Pending item 2 of the summary, closed with a test: the caster's effect 115 (with buffs) takes from the spell's critical rate before the
calculation with agility. With rate 10 and agility 0, the character's rate is 12 without bonus (about 1 in 12), and with bonus 8
the rate becomes 2 (half of the casts). The test checks that the bonus increases the criticals over 200 casts in a row.

## Traps and glyphs — reading of round 5, iteration 2 (no code)

Trap and glyph rules read from the game. Our server
does not yet have a trap or glyph in the fight (spell type 5 exists only as a number in `spells.rs`).

**Placement.** Trap: keeps the caster, the cell, the size (how many expansions the zone makes), the trap's spell
and the color. The color comes from the game's own table, which our data does not carry: pending.

**Display.** Appearing, disappearing and updating send the action packet `999` with `GDZ+`/`GDZ-` (color and size) and
`GDC` (erase), to the caster's team. A hidden trap shows only to the team that revealed it.
Whoever joins the fight receives the trap with `GDZ+` and `GDC ... Haaaaaaaaz3005`. The exact texts of the packets
stay in the implementation (they are packet, not rule).

**Trigger (when the target steps on it).** Only if the target is alive: the trap leaves the fight's list and disappears;
it sends the action `307` with `"<spell>,<cell>,0,1,1,<caster id>"` to the target (team 7). The zone grows `size` times: from the
cells already in the list, it adds the neighbors in directions `b`, `d`, `f`, `h` (the directions the game uses; the
match with our cell directions is geometry, pending together with the direction question of this spec). The fighters on the
cells of the zone are marked as held by the trap (they do not trigger again) while the trap's spell is applied
with a clone of the caster placed on the trap's cell as the caster, and the target cell is the trap's
one. At the end, it checks whether any team died.

**Glyph.** Same shape, with `duration` (decreases each turn) and its own table color.
The glyph trigger is different when the spell is 1072 or 1073 (not read).

**Pending:** the point of the fighter's movement that triggers the trap (after the step), the rule of who may place it
(type 5 and free cell), and the rest of the glyph.

## R7-B1 — undo spell (132): what the game removes and what is already ported (iteration of 25/11, 15h40)

Rules read in the buff function and in the undo effect (section 4e). Not re-read in this iteration: the complete undo function.

- Already ported in section 4e: the removal order (293 stays; 52, 197 and 228 go out with no message; 431, 433, 437, 441, 443, 1104 and
  1105 stay; the others go out if dispellable), the PA and PM message when the caster is the target, and `GA;132;lançador;alvo`.
- Confirmed in this iteration, in the buff function: the `debuff` of a buff is `true` if the spell is on the list 1, 4 to 7, 14, 18, 20,
  45, 89, 99, 115, 126, 127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701 and 704, or if the
  effect is 606, 607, 608, 609, 611, 125 or 114; it is `false` for effect 293. Outside that it is what the caller passed.
- Difference on our side (pending): `Buff.debuffable` is `true` for every effect other than 293, 101 or 127; for
  101 and 127 it requires the spell list. The game uses the caller's argument for the others. The callers that pass
  `false` were not checked (those from 177 to 179 pass `true`). It stays pending, without changing the code.
- Pending, not touched: the iteration that puts back the buffs that stayed (by timer) and the hidden state.

## R7-B2 — summon 180 (character caster's clone): what is missing (iteration of 25/11, 15h45)

Game rule for effect 180 (read in the effect). It acts only if the cell
is free and the caster is a character. It creates a clone with a negative internal id (`-id - 10000`), sets the life to max,
the caster's team, the cell, the turn order right after the caster, sends `GA;180` with the character's actor line
without the `GM|` prefix, then `GA;999` with the `GTL`, and calls the trap check.

- Not ported. Missing on our server: a character's actor line (`GM|+`) and the creation of a clone fighter with the
  character's sheet (attributes, life, PA and PM). The monster summon already exists (`Fight::summon`, `summon_messages`).
- Pending: the clone does not count toward the caster's summon limit (the game does not count 180 in the summon limit);
  check the clone's death and exit along with the caster before porting.

## R7-B3 — critical summon (181): the path is already the same (iteration of 25/11, 15h50)

Rule read in effect 181. The game has no critical branch inside the effect: the critical changes only the level's effect list
(`feiticos-criticos.txt`), and the same summon is made.

- Our side: the character's `Fight::cast` already swaps the level for the critical level (`critical_level`) and goes through
  `apply_spell` and `summon_effect`. Only a test is missing that proves the critical 181 summons and the normal one does not,
  and that the critical summon appears after `GA;300`/`GA;301`.
- Test to add (`fight/`): `a_critical_summon_spell_summons_only_on_a_critical_through_effect_181`.

## Pending items of this round (R7-B)

- Undoable by the caller's argument (R7-B1), without checking the callers that pass `false`.
- Summon 180 for a character (R7-B2): missing the actor line and the character's clone.
- Death and exit of the clone (R7-B2): not read.

## R7-F1 — dispellable mark in the buff function (iteration of 25/11, 15h55)

Read: the buff function and a sample of the effects' callers (the rest was not read).

- Game rule, in order: the spell list (1, 4 to 7, 14, 18, 20, 45, 89, 99, 115, 126, 127, 159, 167, 168,
  171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701, 704) sets `debuff = true`; then, effects 606,
  607, 608, 609, 611, 125 and 114 set `true`; then, effect 293 sets `false` (it always wins). Outside that, the argument
  of the caller applies.
- Callers that pass `false` and were read: effect 101 (PA loss) and effect 127 (PM loss). The other read ones
  pass `true` (effects 98, 100, 106, 107, 112 to 115, 121 to 128, 130, 131,
  138, 140, 142 to 144, 149 to 156, 160 to 163, 165, 168, 171, 176 to 179, 214 to 219). 176 passes `true` in the
  dispellable argument (the `false` that appears is the one for sending the message).
- Our side: `Buff.debuffable` already gives the same result for every caller read: `false` for 293; `false` for 101 and
  127 without a spell from the list; `true` for the rest. This iteration's change is to leave the rule in the game's form (spell
  list, effects 606 to 611, 125 and 114, and `true` by default, except 101 and 127) and to put tests that fix each case.
- Pending: the effect callers that were not read (about 60% of the effects file). If any passes `false`
  other than 101 or 127, our field is wrong for it.
- Pending, another buff-function difference (outside this iteration, which changes only the mark): the game does not set the buff when the
  effect is 1099 and the monster is model 423 (it leaves before adding). Not ported.
- Pending, another buff-function difference (turn count): the game adds the caster's turn only when the caster
  is not held; ours always adds. Not ported.

## R7-F2 — summon 180 for a character (clone): no actor line in fight (iteration of 25/11, 16h00)

Checked on our side, without porting:
- `crates/retro-protocol/src/fight.rs` has only the fight entry packets (`FightJoin`, `FightPlaces`) and the end one
  (`FightEnd`). There is no writer of a character actor line in fight.
- `crates/retro-protocol/src/server.rs` has `ActorChange::write` (`GM|+`, `GM|-`) for the map, in `presence.rs`. That
  format is the map's, not the line of a character fighter in the game, and it is no shortcut.
- `Fight::summon_messages` (`fight/summons.rs`, near line 688) writes the `+` line only for a monster.
- So, summon 180 for a character depends first on a character actor line in fight, which does not yet exist. Not
  ported in this iteration: the rule to create the clone with the character's sheet cannot be tested without it.

Pending (not read in this iteration):
- Character actor line in fight: format and fields.
- Creation of the clone with the sheet (negative internal id, life at max, PA and PM).
- Death and exit of the clone: not read.
- Count against the summon limit: the game does not count 180 in the limit (read in R7-B2); our `summon_limit` is
  the same for any summon, so the clone should not enter it when ported. To check with the test.

## R7-J1 — character actor line in fight (iteration of 25/11, 16h40)

Game rule for the character actor line (read only):
- The fighter actor line builds `[GM|]<c><célula>;1;0;<id>;<nome>;<partes>;<equipe>[;<cor da montaria>]`. `c` is `+` (entry) or `~` (update);
  `withGm` puts the `GM|` prefix. The cell is the current cell; the name is the display name.
- The character's parts are 19, in this order:
  1. class; 2. `gfx^tamanho`; 3. sex; 4. level;
  5. faction: `alinhamento,0,<grau se mostra asas senão 0>,<nível + id>`, and a fifth part `1` only if it shows wings and there is
     dishonor (dishonor greater than 0);
  6 to 8. three colors, each in lowercase hexadecimal, or `-1` when the color is `-1`;
  9. equipment text (format not yet read);
  10. current life;
  11 to 19. stats by effect, in this order: 111, 128, 214, 210, 213, 211, 212, 160, 161 (of the total stats,
  with the equipment bonus).
- The team comes after; if the character has a mount, the mount's color comes last.
- List of fighters per map cell: `GM` followed by `|` and the `+` line (without `GM|`) of each
  fighter in the fight, per map cell. Sending this list to whoever is in a fight is done by the server; the update of a
  fighter only goes out as `GM|~`.
- The character's clone (effect 180) uses the same parts of the character, delegated to the summoner, with type 10.

Our side (checked, without porting):
- `crates/game-server/src/fight/`: a character's entry sends only `GJK` (`Fight::join`) and `GP`
  (`Fight::places`); no character actor line is sent in fight. Only the monster summon has the `+` line
  (`summon_messages`, `GA;181`).
- `Hero` (`fight/`, near line 42) has life, PA, PM, prospecting and stats; it has no class, appearance,
  sex, level, alignment, grade, wings, dishonor, colors or the equipment text. Without these the line does not go out complete.

Done this iteration (only the packet encoder, in `crates/retro-protocol/src/fight.rs`):
- `HeroLine` with the fields above and `write_hero_line` / `read_hero_line` (round trip), with tests. The link with
  `Hero` and with the entry into the fight is left for the next iteration, when `Hero` carries the data.

Pending items of this section:
- Equipment text (field 9): format not read. Until it is read, the encoder accepts the text as it came and the
  reader splits by `;`, so a text with `;` would fail; today nobody builds it.
- Mount color: not read; the `mount` field stays as ready text.
- Where the game sends the fight line on a character's entry (sending the fighter list to the fight): body not read.
  We did not change the entry sending in this iteration.
- Rule "nível + id" in the fifth part: copied as it is from the game (the sum is literal, it is not our error).

## R7-J1 (check, 25/11, 16h45)

After the R7-J1 iteration the check was made against the game's rule. The character actor line matches the one already ported:
same order of the 19 parts, same constants (PA 111, PM 128, neutral 214, earth 210, fire 213, water 211, air 212,
PA dodge 160, PM dodge 161), same format. Nothing to fix in the previous iteration's code.

What was missing from the previous check:
- On entry into a fight, the game sends everyone the `GM` list with the `+` line of each one. The callers are the fight
  constructors and the entry of a character into an existing fight (see R8-O2). Our server does not
  send this list; it stays pending (depends on the character's data in `Hero`, see R7-J1).

## R7-J2 — effect 180 (character caster's clone) (iteration of 25/11, 16h50)

Game rule for effect 180 (read only):
- Effect 180. Order: (1) leaves if the cell has a fighter;
  (2) leaves if the caster is not a character; (3) takes the next id below the fight's smallest id; (4) creates the clone with internal id
  `-id - 10000`; (5) full life (`fullPdv`); (6) the caster's team; (7) puts it on the cell; (8) turn order
  right after the caster (`indexOf(caster) + 1`); (9) joins the team; (10) `GA;180` with the caster's id and
  the body: the `+` line of the clone without `GM|`; (11) `GA;999` with the `GTL`; (12)
  trap check. **Does not count toward the summon limit and does not check the limit** (confirmed again).
- The clone is a fighter of the clone type: type 10, level, max life, stats, graphic, name, team and
  mount come from the caster (summoner); it does not cast spells; it is a summon and the summoner is the caster.
- Caster's death: each living fighter whose summoner is the dead one dies along with it, in its
  team (team 0 or 1); without a character (the clone case) it leaves the turn order and the team
  maps; it sends `GA;999`. It applies to the clone the same way as to the summons.
- Clone AI: the clone plays by the AI controlled by the server. The AI selection gives the clone the blocking AI, with 4 steps,
  without a monster. The blocking AI walks to the nearest enemy (phase 0); if it does not reach, it may walk around (with 4 steps);
  phases 1 to 3 cast only with a monster, so the clone stands still.

Checked against what was already on our side: no difference in effect 180 nor in the clone. What is new is the clone's
blocking AI, which was not recorded.

Our side:
- `Fight::summon` (`crates/game-server/src/fight/summons.rs`) is the path of monster summons (181, summon fighter), with
  the `summon_limit` limit. The character's clone uses another path: `Fight::clone_hero`, which does not check the limit and does not
  enter the count of 181 (the `clone` field marks the fighter; the count of `summon_effect` leaves it out).
- The clone has the caster's max life, the caster's max PA and PM, the caster's stats (copy) and no
  spell. The id follows our summon scheme (one less than the smallest id), not the game's internal id.
- Death: `kill_summons` (already existing) kills the clone along with the caster, by the same summon rule.

Pending items of this section:
- `GA;180` (the message with the clone's actor line): not sent. It needs the character's actor line with the data
  of `Hero` (class, appearance, sex, level, alignment, grade, wings, dishonor, colors, equipment text), see R7-J1.
- Clone blocking AI (movement to the nearest enemy, 4 steps, without casting): not ported. Until then the clone enters the
  turn order and falls into the blank turn of our AI (`monster_turn`, AI 0); that is a gap, not a game
  rule. Pending port.
- Clone's mount: not ported (`Hero` has no mount).

## R8-O1 — `Hero` with the character's actor line data (iteration of 25/11, 16h50 Brasília)

Game rule, read only: the character's 19 parts (see R7-J1). What the line asks of each character and where it comes from on our side:

- class (part 1): `Character.breed`;
- appearance `gfx^tamanho` (part 2): `session::figure(c)` (the character's sprite figure on screen) and size `100`,
  the same size the map actor line already sends;
- sex (part 3): `Character.gender`;
- level (part 4): `Character.level`;
- colors (parts 6 to 8): `Character.colors` (`Color(Option<u32>)`, `-1` when there is no color);
- stats (parts 11 to 19): the nine by effect. Today `Hero` only has what the worn items give (`worn`);
  the character's stat base is not stored by our server. It stays as it was (only the items' bonus)
  and what is missing stays in the pending item below;
- current life (part 10): `Hero.life`.

What the character record does not have, and therefore does not go out in this iteration:
- alignment and grade (part 5): not stored; they go out as `0` (alignment and grade), without wings;
- wings and dishonor (part 5, fifth part): not stored; without wings and without dishonor, so the fifth part does not go out;
- equipment text (part 9): format not yet read in the game; it goes out empty;
- stat base (see above);
- mount: not stored; without a mount.

Decision of this iteration: `Hero` stores the character's actor line already assembled as `HeroLine` (without cell, id or
team, which depend on the fight). `hero_of` fills it from the character's record. The values for alignment,
grade, wings, dishonor and equipment are the defaults above and are not a game rule: they stay as pending items.

Pending items of this section:
- character's alignment, grade, wings and dishonor (the record does not store them);
- equipment text (format not read);
- character's stat base (only the items' bonus reaches the line);
- mount (mount color not read).

## R8-O2 — fighter list (`GM`) on entry and at the start of a fight (iteration of 25/11, 16h58)

Game rule, read only:
- The fighter list is assembled once and sent to each fighter of the fight that is a character, online and not left.
- The list goes out with `GM` followed, for each map cell in order, by `|` and the `+` line (without `GM|`) of each fighter of the
  fight that is in that cell. So the list goes out in cell order, and each item does not carry `GM|` (the `GM` is only one, at the start).
- Who calls it: the fight constructors (start) and the entry of a character into an already existing fight (see R7-J1).
  That is: the list goes out at the start of the fight and at each entry.

Our side:
- The start (`session/combat.rs`, `start_fight`, with `Fight::new`) sends `GJK`, `GP` and `GIC`; the entry (`join_fight`) sends the
  same. Neither of them sends the list of `+` lines. Only the summon (`GA;181`) sends a fighter's line.

Decision of this iteration (port):
- `Fight` stores the character line of each hero (`hero_lines`, from `Hero.line`, R8-O1) and the appearance
  (`Look`) of each group monster (`monster_looks`, taken from the `Sheet` in `Fight::new`).
- `Fight::gm_packet` assembles the message `GM|+...|+...` with the line of each living fighter, in cell order. The character line
  has the cell, the team and the fighter's current life. The monster line is the same as the summon's (`GA;181`),
  with the max life as the summon already does (the game uses the current life; at the start of the fight they are equal).
- The start sends `GM` to the character who started the fight; the entry sends it to the one who entered and, through each one's channel, to
  the other characters of the fight. The order of the messages (`GJK`, `GP`, `GM`, `GIC`) is ours: the game was not read here
  for the order of sending inside the constructor.

Pending items of this section:
- Exact order of the `GM` relative to `GJK`, `GP` and `GIC` in the constructor and in the entry (not read in detail).
- A fighter that leaves its cell (death, leaving the fight) stops entering the list: the game removes the cell; our `gm_packet`
  filters by life. The update (`GM|~`) of a fighter already in the fight is not ported here.
- A monster summon never enters the start list: the summon already sends its own line (`GA;181`).

## R8-O3 — `GA;180` with the clone's actor line (iteration of 25/11, 17h10)

Game rule for effect 180 (steps 10 and 11, already read in R7-J2): the clone sends `GA;180` with the caster's id and the body
the `+` line of the clone without `GM|`; then sends `GA;999` with the `GTL`. The clone's line is the caster's (the clone uses the parts
of the summoner, R7-J2), with the clone's cell, id and team, and full life (`fullPdv`).

Our side:
- `Fight::clone_hero` (`crates/game-server/src/fight/summons.rs`) creates the clone with no message. It now stores the caster's line
  also for the clone (`hero_lines`), so that the fighter list (R8-O2) and the message use the same line.
- `Fight::clone_messages(caster, id)` assembles `GA;180;<lançador>;<linha +>` and `GA;999;<lançador>;GTL|...` with the new turn
  order, as `summon_messages` does for the summon. Empty when `id` is not a clone of the fight.
- The effect 180 itself (`spells.rs`) does not call this: that file is outside this iteration. Until it is wired, the clone
  still sends no message in practice, as it already did. Wiring pending.

Pending items of this section:
- Wiring of effect 180 to `clone_messages` (in `spells.rs`, outside this iteration).
- Clone's mount: not ported (`Hero` has no mount; the line goes out without it).
- Order of `GA;180` relative to the turn's `GA;999`, and the trap check call (not read here).

## R8-V1 — Effects 79, 606 to 611, 788 and 950: buff pendings (area v, iteration 1)

Checked this iteration: the application branch of each effect (79, 788 and 950) and the trigger block on buff.
Nothing was ported: no new branch entered `apply_effect`.

**Game rule, per effect:**
- 606, 607, 608, 609 and 611: they have no application branch (they stay out of the application branch). The real effect is
  a trigger: when the target that carries the buff is hit, the game adds a stat to the target, with the
  roll of the die stored in the buff and a GA packet of type 7. Today the Rust server has no buff trigger
  on receiving damage; `apply_effect` and `add_buff` only apply. Pending.
- 79: the application only puts the buff with the line's turns. The effect (chance over the damage received) comes from the trigger block.
  Pending for the same reason: it needs the trigger on receiving damage.
- 788: the application puts the buff with the value and the turns. The game treats the effect as a punishment (spell name:
  "Chatiment"); the exact trigger rule was not checked in this iteration. Pending.
- 950: the application reads the state identifier in the third argument of the line and puts the state. The Rust server
  has no states. Pending, with the exact reason: the states system is missing.

**What stays in the GIE packet (R8-N2):** the packets of 79, 606 to 611, 788 and 950 are already assembled and tested. They only
go out in the game when the buff is ported.

**Pending items of this area (iteration 1):**
1. Buff trigger on receiving damage (for 79, 606 to 611 and 788): system missing; outside this area.
2. States (for 950): system missing.
3. No code was changed in this iteration; therefore there are no new tests.

## R8-W1 — effect 180 wired to the launch (iteration of 25/11, 17h25 Brasília)

Game rule for effect 180 (steps 3 to 11, already described in R7-J2 and R8-O3). The order is: creates the clone; puts it on the cell;
puts it in the turn order right after the caster; sends `GA;180` with the clone's line; sends `GA;999` with the `GTL`.

Our side, before this iteration: `Fight::clone_hero` and `Fight::clone_messages` existed and were tested, but the dispatch
of effects (`Fight::apply_effect`) did not call either of them. A spell with effect 180 did not create a clone in practice.

Decision of this iteration: the dispatch gains the branch `180`, next to `181`. It calls `clone_hero` on the caster and on the target
cell and, if the clone is born, sends `clone_messages` (the two messages). If the cell is occupied or the caster is not a
character, nothing goes out. The branch is small on purpose: other branches enter the same dispatch.
Effect 180 does not receive zone targets: like 181, it acts once, from the caster and on the cast cell. The game
calls effect 180 without targets, and our targets path now treats 180 the same as 181.

Test: `casting_effect_180_on_a_character_makes_its_clone_and_sends_both_messages`, through the real path of `Fight::cast`
(spell 7 of level 1 with the effect `180,1,1`), checking the clone on the cell, the `GA;180` and the `GA;999` in the reply.

Pending items of this section:
- Clone's mount (`Hero` has no mount).
- Clone blocking AI (R7-J2).
- Trap check call after the clone (not ported).

## R8-W2 — order of the start and entry messages in a fight (iteration of 25/11, 17h30 Brasília)

Pending in this round: the iteration was not started for lack of time at the schedule limit. The order of `GJK`, `GP`, `GM`
and `GIC` in the game's constructor has not yet been checked; our `start_fight` and `join_fight` (in
`session/`) keep the current order until the next iteration.

## R8-X1 — Effects 606 to 611: buff placement and trigger on receiving damage (area x, iteration 1)

The game applies the trigger rule at each damage point, right after calculating the final damage and before taking the life,
with no test on the damage value. The branches of 606 to 611 stay out of the common application (commented branches).
The die roll follows the game's die roll rule: with the caster under effect 781 the result is the minimum
of the die; with the target under effect 782, the maximum; without them, it rolls.

**Placement (on cast).** Each of effects 606, 607, 608, 609 and 611 on the line puts a buff on the target with:
- value = first value of the line (the number of the stat that will be added on the trigger);
- turns = the line's turns;
- the line's die (sixth field) stored in the buff, for the trigger to read later;
- caster = the spell's caster;
- only the GIE packet, no GA: the game puts the buff with the GIE send flag and no GA.

**Trigger (on receiving damage).** For each buff of 606, 607, 608, 609 or 611 that the target carries, in the order they are:
1. roll a value with the die stored in the buff (die roll rule above);
2. add to the target the stat stored in the buff, with the rolled value, with turns -1 (no end by count), having
   as caster the attacker who caused the damage and as spell the buff's spell;
3. send the GA packet of type 7: stat, attacker's id, and `alvo,valor sorteado,-1`.
The trigger happens even when the damage is zero, because the game does not test the value before calling.
The game does the trigger before taking the life; the Rust server follows the same order.

**Dispellable flag.** The `debuff` flag that the game passes when adding the stat is false, but the buff function itself
sets the true sign for the spells on the dispellable list and for effects 606 to 609, 611,
125 and 114, and false for 293 (dispellable rule, signaling lines of the buff function). The added buff follows this rule, not the argument.

**How the Rust server stands.** The damage goes through `Fight::hit`, which is the point where the target loses life. The trigger
is a separate call, made before `hit` in the damage branches of `apply_effect`, because `hit` already calculates the final damage
and the armor. The buff keeps the effect's line in an optional field (`on_hit`), which carries the die.

**Pending items of this section:**
1. The order between the armor GA packet (105) and the trigger's GA 7 packet was not checked in the game's send;
   the Rust server sends the trigger before the armor message.
2. Only the damage branches 91 to 100 call `hit` today. The other damage points of the game enter when they are ported.

**Tests in this iteration:** two in fight (`a_chatiment_put_on_a_fighter_adds_its_characteristic_when_the_fighter_takes_damage`:
606 and damage of 10 in the same cast, with the stat added at 6, turns -1, and the GA 7 before the loss of life;
`the_roll_of_a_chatiment_is_the_maximum_with_782_on_the_target_and_the_minimum_with_781_on_the_caster`: the die roll
with 782 on the target and with 781 on the caster). No old test was changed; only the `Buff` literals gained the
field `on_hit`.

## R9-79 — Effect 79: heal by chance or multiplied damage (area e, iteration of 26/11)

**Game rule.** Effect 79 has three numbers on the line: the damage factor (1st), the heal factor (2nd) and the chance,
in percentage, that the damage received becomes a heal (3rd).

- **Application (on cast).** With turns less than 1, nothing happens. With turns of 1 or more, the target receives a
  buff of effect 79, with value -1 and the line's turns. The packet is only the `GIE`, with no `GA`.
- **Trigger (on receiving damage).** The trigger happens at the same damage point as effect 606 (after the calculation of the
  final damage, before taking the life), for each buff of 79 that the target carries, in the order they are. The game rolls a
  number from 0 to 99:
  - if the roll is less than the chance, the damage becomes a heal: the heal is the damage times the heal factor, with the sign changed,
    and never goes above the life the target lacks;
  - otherwise, the damage becomes the damage times the damage factor.
- **Order.** The 79 buffs act before those of 788 and those of 606/607/608/609/611. Each 79 buff works on the
  value the previous one left, and a damage of zero also triggers (the game does not test the value before).
- **Roll.** A uniform roll from 0 to 99, taken from the fight's seed. There is no die in this line.

**How the Rust server stands.** The damage is calculated by `Fight::damage_before_hit` (resistances and armor, as
before). Then, `Fight::on_hit_buffs` runs the triggers in the order above and returns the already altered damage. Then
`Fight::take_life` applies erosion, the cut by life and the cap by max life. A negative heal follows the same path:
the life goes up and stays at most at the max. The buff's line stays in the `on_hit` field, which now also stores the line of 79
and that of 788. Only the damage branches 91 to 100 call the trigger (as in 606).

**Pending items of this section:**
1. Damage branches that are not 91 to 100 (for example the water and earth ones of the common application) do not call the trigger.
   They enter when they are ported.
2. Life steal (91 to 95) with heal coming from 79: the caster's gain is zero in this iteration. The game's exact rule
   for steal with heal was not checked.
3. Community lookup (this iteration's search): the search returned only guide lists, and the spell reference page
   could not be read (blocked by the robots file). The rule above is the reference code's, without
   confirmation from an external source. Whoever has the effect's description in a Dofus Retro guide can confirm the
   chance and the order between the buffs.
4. The dispellable flag of the 79 buff follows the buff function's rule, already in use (R8-X1), and was not rechecked.

**Tests in this iteration:** in fight, with the trigger called directly: chance 0 (multiplied damage), chance 100 (heal
with cap at the missing life), damage factor with the cap at the current life, and the distribution of the roll over many
seeds (near the chance). Application: turns 0 does not put a buff; turns 3 puts a buff of value -1.

## R9-788 — Effect 788: punishment that gives a stat by the damage received (area e, iteration of 26/11)

**Game rule.** The line has the stat (1st number, for example 125 for life), the cap per stat
and per fight (2nd number) and the third number (used only by the message packet).

- **Application (on cast).** The target receives a buff of effect 788 with value = stat and with the turns of the
  line, only with the `GIE` packet. The caster of this buff is the target itself.
- **Trigger (on receiving damage).** After 79 and before 606 to 611, for each buff of 788 that the target carries.
  It does not trigger when the spell that caused the damage is one of these: 66, 71, 196, 213, 181 or 200.
- **Gain.** The final damage is divided by 2 when the attacker is a character or a character's summon, and by
  1 when it is a monster. The division cuts the fractional part.
- **Cap.** What the target has already gained of that stat in this fight is added; the gain is cut up to the cap. If the
  gain reaches zero, nothing happens.
- **Life (stat 125).** The gain is added to the target's life, without buff. The packet is `GA;110`, with the attacker as
  origin and `alvo,ganho`.
- **Other stats.** A buff is put with value = gain and 5 turns, with the attacker as caster, and `GA;7` is sent with the stat, the attacker,
  `alvo,ganho,5`.
- **Accumulation.** The total gained per stat stays in the fighter, until the end of the fight (it does not reset with the turns).

**How the Rust server stands.** `Fighter` gains `punishments`, the list of (stat, total) of the fighter.
The trigger is `Fight::on_hit_buffs`, after 79 and before 606. The application is the same path as 79 (`put_reacting`),
with the caster the game uses.

**Pending items of this section:**
1. Life above the maximum: the game, as the reference code describes it, would add the gain without a cap. By the criterion of
   life limited to the maximum, the server cuts at the maximum. When no life is missing, the server does not send the packet
   `GA;110` (the accumulation still rises). Confirm with the game.
2. Negative gain (a 79 that became a heal before 788): the reference code would leave the gain negative and take the
   value from the accumulation. The rule is not clear; the server does nothing in that case.
3. The 125 packet goes out as `GA;110` with a `+` sign (the point action type); the reference code writes the number
   without a sign. Confirm in the client, or adjust the packet.
4. Damage branches outside 91 to 100 do not call the trigger (as in 606).
5. Community lookup (this iteration's search): no readable source; the cap per fight and the list of spells that
   do not trigger come only from the reference code.
6. The order between `GA;105` (armor) and the trigger packets stays as before (R8-X1, pending item 1).

**Tests in this iteration:** in fight: the gain with the division (character = half), the cap in two hits (the second
gain is cut), the accumulation stored in the fighter, the life with the cap at the max, and spells 213 and 66 that do not
trigger. Tests of 79 and 788 that do not change the behavior of 606 remain green.

## R11 — Invisibility (effect 150): buff, hidden and when the fighter appears (round inv, iteration 1)

This iteration ports effect 150 and what the game does with a hidden fighter. The charges (effects 50 and 51) are left for iteration 2,
and the invisibility refusal by charge comes together with them.

**What the game does with effect 150 (cast).**

1. With turns 0 on the line, nothing happens. With turns above 0, the effect puts buff 150 (value 0) on the target for the line's turns.
   The packet is `GA;150;<lançador>;<alvo>,<turnos-1>`, sent to everyone in the fight.
2. A target that is already hidden is skipped, with no packet. A held target (carried by another fighter) is also skipped,
   with no packet and no buff (spec 44 R10).
3. Spells 525, 546, 547 and 548 do not aim at a target: they put the buff on the caster itself for 3 turns, with the packet
   `GA;150;<lançador>;<lançador>,2`.
4. Hidden is the fighter that has buff 150. The buff is itself the state: effect 951 (spec 47) does not remove it.

**What the game does when the hidden fighter acts.** This iteration confirms the rules below in the reference code:

- *Common cast (spell other than 0, the melee strike).* The cast goes out as always (`GA;300`). After
  the cast, the game shows the caster's cell to everyone with `Gf<lançador>|<célula>`, and the fighter stays hidden.
  No other reveal effect runs here.
- *Melee strike (spell 0).* The fighter appears: the game removes the buff and sends `GA;150;<lutador>;<lutador>,0` and
  its real position (`GIC`). This is the only case in which the cast itself removes the hidden state.
- *Instant damage effects (91 to 100).* When one of these, with turns 0, is applied by the hidden caster, the
  game removes the buff before handling the targets, once per effect applied (even with no target). Spells 66, 71, 181, 196,
  200 and 219 do not reveal: the reveal routine exits early for them. Effects with turns above 0 (damage over
  time) do not reveal, because they are not cast right away.
- *Undo (132) on a hidden target.* The target is revealed before the undo, with the same packet as whoever appears on their own.
- *Damage received does not reveal.* Whoever is hit stays hidden.

**What the game does when the buff ends.** At the end of the buff owner's turn, the normal buff count runs. When the
buff reaches 0, or when whoever put it died, the game removes the buff and sends `GA;150;<lançador do buff>;<lutador>,0` with the
real position of the fighter (`GIC`). Note that here the packet's actor is the buff's caster, and in the melee strike reveal the
actor is the fighter itself.

**What the other fighters see.**

- The fight's state list (`GTM`) sends cell `-1` for the hidden fighter. The entry's `GM` does not hide (the game
  also does not hide there).
- Walk of a hidden fighter: the game sends the path only to whoever moves. When it is a hidden monster, no path
  goes out (the MP gain goes out normally). Our server sends the character's path only in the reply to whoever moves; the
  delivery to the other players of the fight does not distinguish recipients and stays pending.

**How it stands on the server.** `Fight::put_invisibility` puts the buff with the `add_buff` that already exists (the turn count is the
same as for the other buffs). Whoever is held (`carried_by`) receives neither the buff nor the packet. `Fight::reveal` removes buff 150, sends `GA;150` (actor = the fighter itself) and `GIC`. In
this iteration, the reveal enters at four points: the cast (`cast`), the instant damage effect (`apply_spell`), the
undo (`unbewitch`) and the end of the buff (`end_turn_buffs`). The state list (`states`) puts cell `None` for the hidden one.
The targets of spells 525, 546, 547 and 548 are the caster itself (like 180 and 181).

**Pending items of this iteration (section 43 R11):**

1. Effect 202 (spells 113 and 64, which reveal the hidden target): effect 202 is not ported. Without it, these spells do not
   remove the hidden state.
2. Spell 686 (removes the hidden state from a target): left for later, as in spec 47 §4.
3. Spectator entry into a fight: the game sends `GA;150;<lutador>;<lutador>,4` for each hidden one. We have no spectators
   in this fight; not ported.
4. Path of the hidden one to the other players of the fight (see above): the fight's routing does not separate recipients.
5. Real client: the format `GA;150;<lançador>;...,0` on expiry (the actor is the buff's caster) and the `GIC` with the real cell
   on the moment of appearing were not seen in a Dofus Retro client. The rules are from the reference code.
6. Community search: the search for descriptions of invisibility in Retro combat did not bring the rule (the pages
   found are from other games or newer states). We follow only the reference code.

**Tests in this iteration (fight, in `crates/game-server/src/fight/`):** see section 20 of spec 47 and the tests listed there.

## R12 — Effects 50 (carry) and 51 (throw): target and packets (CA1 iteration)

Effect 50 puts a fighter on the caster (the caster carries the target). Effect 51 drops the carried one on a free cell.
Both are cell effects: the game does not use the spell zone's target list, only the cast's cell. The state, bond and
walk, death and teleport hook rules are in spec 47 §24 and §25.

**Effect 50.**

1. The target is the first living fighter on the cast's cell who is not the caster. No target, nothing goes out.
2. A target with state 6 (rooted) is not carried. A target that is a static summon is not carried: the game's static summon
   models are 282, 556, 2750 and 7000. In both cases nothing goes out.
3. If it passes, the target goes to the caster's cell. The caster gains state 3 and the target gains state 8, and the two
   stay linked (spec 47 §24).
4. Packets, in this order: `GA;950;<lançador>;<lançador>,3,1`, `GA;950;<alvo>;<alvo>,8,1` and `GA;50;<lançador>;<alvo>`.
5. Carry states do not become a buff: they have no turns and do not expire on their own.

**Effect 51.**

1. The cast's cell must be walkable in the fight and have no living fighter lying on the ground (the carried one does not count,
   the caster counts if it is on it). Without that, nothing goes out.
2. Without a carried one, nothing goes out, and the cell check comes first.
3. If it passes, the carried one goes to the cell, loses states 3 and 8 and the bond. Packets, in this order:
   `GA;950;<lançador>;<lançador>,3,0`, `GA;950;<alvo>;<alvo>,8,0` and `GA;51;<lançador>;<célula>` (the cell as a number).
4. Effect 51 does not check the carried one's state 6: this check is turned off in the reference code. The
   community says the "heavy" state prevents being carried; the code checks state 6 only in effect 50. The note stays
   (spec 47 §26).

**What the server does in this iteration.** `Fight::apply_spell` sends effect 50 to the first fighter of the cell (without the
zone) and effect 51 to the caster itself, and the cast's cell is valid for both. `Fight::carry` and `Fight::throw`
do the rules above. A linked fighter does not appear in the cell searches (spell target, zone and the free-cell check
of 51); the rule comes from spec 47 §24.

**Pending items of this section (R12):**

1. Traps when falling: the game checks traps at the place where the carried one falls. Effect 51 already checked them (R14). The
   push and pull of a carrier, which drop the carried one on the old cell (spec 47 §27), check in the same way:
   after `GA;51`, the traps of the fall cell trigger on the carried one.
2. Carrier that already carries: the reference code does not check whether the caster is already linked when casting 50. Literal port:
   the new bond replaces the old one, and the old carried one keeps state 8 and the bond to the caster. Left
   as a pending item to check.
3. Caster as the first fighter of its own cell: the reference code links the caster to itself. Not ported:
   the server leaves the cast without effect in that case; it stays as a pending item.
4. Carried one dead: the reference code does not undo the bond when the carried one dies (only the death of the carrier
   releases it). Stays as a pending item in spec 47 §25.

**Pending items of the CA2 iteration (R12):** the walk, death and teleport points of the bond are in spec 47 §25; the note on the
"heavy" state is in spec 47 §26.

## R12 (CA3 iteration) — push, pull, swap and AI searches with the carried one

This iteration covers what R12 left for the next iteration. The rules are in spec 47 §27.

**Effects 5 (push) and 6 (pull) on a carrier.** If the target moves, the carried one drops on the carrier's old cell,
and the packets go out after the movement: `GA;950` of the carrier with 0 (state 3), `GA;950` of the carried one with 0 (state 8) and
`GA;51` of the carrier with the old cell. If the target does not move (rooted, no direction or cell occupied), nothing goes out.
The emitter of `GA;5` stays as it was: the target in the push and the caster in the pull.

**Effect 8 (swap).** Refused when the target has state 3 or 8, or when the caster or the target is linked to another
fighter (carrying or carried). The check by the bond applies even after a 951 that removed the state.

**Effects 50 and 51 in the AI search.** The AI's cell searches skip the carried one, like the game's cell fighter list
(spec 47 §27, rule 3).

**Pending items of this round (R12, CA3 iteration):**

1. Enemy and target choice by the AI's distance: does not change; it is not clear whether the carried one enters this list of the game
   (spec 47 §27, pending item 1).
2. Caster that already carries (R12, pending item 2), caster as the first of its own cell (R12, pending item 3) and carried
   one dead (R12, pending item 4): remain pending, because the code's rule is not clear enough to port.

## R13 — Hidden as a target, effect 202 and spell 686 (resolves pending items 1 and 2 of R11; efx-1 iteration of 27/11)

**Hidden as a target.** The game does not remove the hidden one from an effect's target list: the zone and the target number choose the
fighters as always, and a hidden one hit stays hidden (damage does not reveal, see R11). What the game does differently with the
hidden one is only this: (a) it does not block the line of sight of a cast (a cell with a fighter blocks only if some
fighter on it is not hidden); (b) the AI does not aim at it in the common target searches; (c) the state list shows cell `-1`
(already done in R11). Our server ported (a) now; (b) belongs to the AI (see pending item 2).

**Effect 202 (perception).** It acts only on spells 113 and 64. Each target that is hidden and is not the caster itself is revealed:
the buff 150 goes out and `GA;150;<alvo>;<alvo>,0` and the real cell (`GIC`) are sent, the same packets as whoever appears on their own. A target that
is not hidden generates no packet. Other spells with effect 202 do nothing. The same effect also reveals the traps to the
caster's team (see R14).

**Spell 686.** It is an effect 950 (state). The state is put as in spec 47 §4 and, for each target, the game calls the
reveal with the number 686 without looking at whether the target is hidden: the buff 150 goes out if it exists and the packets `GA;150;<alvo>;<alvo>,0`
and `GIC` always go. If the line does not name a state (value -1), the effect leaves first and nothing is revealed. 686 is not among
the spells that do not reveal.

**How it stands on the server.** `Fight::is_fighter_hidden(id)` (read only; it is the test the AI can use) says whether the fighter
carries buff 150. `sight_clear_from` no longer counts hidden fighters as a block. `reveal` now uses
`reveal_always` (which sends the packets without checking). Effect 202 and 686 enter `apply_effect`.

**Pending items of this iteration (R13):**

1. Traps revealed by 202: see R14.
2. `enemy_fighter_around` (used by the grab on leaving a cell and by the AI, in `fight/ai.rs`) still counts hidden ones as
   enemies; the game ignores them. Left for whoever works on the AI. The AI should also filter hidden ones in the common target
   searches, with `is_fighter_hidden`.
3. Community search: the search did not bring a description of how the game treats the hidden one as a target, nor of effect 202 (the
   pages found are class guides). We follow only the reference code.

## R14 — Traps and glyphs: placement, trigger, duration and removal (efx-2 iteration of 27/11)

This iteration ports what the section "Traps and glyphs" (round 5) only described, with the code read again. The spell data
of the trap or glyph spell (the spell inside the line) is stored on placement, as the game does.

**Placement (effects 400, 401 and 402).** The line carries the spell inside (first value), its level (second value) and,
for glyph, the duration (the line's turns). The size is the measure of the first zone of the spell itself that places it (always the
first, whatever the effect's number). The effects act once, on the cast's cell, and not per target.
- 400 (trap): exits without doing anything if the cell is not walkable and has a fighter who is not hidden, or if there already is a
  trap on that cell. Places the trap and sends the caster's team `GA;999;<lançador>;GDZ+<célula>;<tamanho>;<cor>`
  and `GA;999;<lançador>;GDC<célula>;Haaaaaaaaz3005;`. The other team sees nothing.
- 401 (glyph): exits with nothing if the cell is not walkable and has a fighter. Places the glyph and sends everyone the same two packets, with
  the text `Haaaaaaaaa3005;` in the second.
- 402 (glyph of effect 402): exits with nothing if the cell is not walkable (with or without a fighter). Otherwise the same as 401.
- A cast of a spell with effect 400 on the cell that already has a trap is refused with the message `Im1229`.
- Trap color: 65 -> 7, 69 -> 10, 71 and 2068 -> 9, 73 -> 12, 77 and 2071 -> 11, 79 and 2072 -> 8, 80 -> 13, other -> 7.
  Glyph color: 10 and 2033 -> 4; 12 and 2034 -> 3; 13 and 2035 -> 6; 15 and 2036 -> 5; 17 and 2037 -> 2; 1072, 1073, 949 and 476 -> 0;
  other -> 4.

**When the trap triggers.** It triggers on whoever is within a distance of its cell less than or equal to the size (not only on
whoever steps on the cell). The game checks the traps after: the end of a walk (of the character and of the monster, on the
final cell), a push, pull, swap, teleport, throw (effect 51), summon (180 and 181) and effect 783 (see
pending items). Before checking, the order of the traps puts those with spell number 73 last. A walk of the
character also stops early: at the start of each stretch of the path (except the first), if the fighter is already in the zone of
any trap, the path ends there (MP is spent only up to there). A dead fighter does not trigger the trap.

**Effect of the trigger.** The trap leaves the list; it shows the end to the caster's team (`GDZ-` and `GDC`) and to the team that revealed it
(if any); it sends everyone `GA;307;<alvo>;<feitiço>,<célula>,0,1,1,<lançador>`. The zone is the trap's cell plus, `tamanho`
times, the neighbors in the four fight directions (`b`, `d`, `f`, `h`), in the order they enter. Each effect of the spell inside
(with the chance roll as in a cast) acts, from a clone of the caster placed on the trap's cell, on the first
fighter of each cell of the zone (without looking at the target flag), having as target cell the one of the fighter that triggered it.
On our server the clone is the caster itself with the cell swapped only during the trigger.

**Glyph.** It lasts the line's turns; the count drops at the start of each turn of the caster and, when it reaches 0, the glyph disappears
(`GDZ-` and `GDC` packets to everyone). At the start of each fighter's turn, after announcing the turn start, the game goes through each glyph: if the
glyph's caster is the fighter itself, the duration drops and, when it reaches 0, the glyph disappears (without triggering); then, the glyph
that remains triggers on the fighter if this one is at a distance less than or equal to the size, except 476, which triggers at the end of the turn. The glyph does not trigger on whoever is the caster when some target of the spell that
placed it is exactly 2 ("menos o lançador", minus the caster). Trigger: `GA;307;<alvo>;<feitiço>,<célula>, 0, 1, 1,<lançador>` (the game writes
spaces after the commas in this packet) and the spell inside is really cast by the caster on the target's cell.
Spells 1072 and 1073 (even and odd glyph) have their own rule, which stays pending.

**Removal.** When the caster dies, its glyphs and traps disappear (`GDZ-` and `GDC` to everyone for the glyph; to the caster's
team for the trap). Entering the fight after the start (spectator, iteration of whoever left) is not handled.

**How it stands on the server.** `fight/traps.rs` keeps the lists in the fight (`Fight::traps` and `Fight::glyphs`). The spell inside comes from the
`SpellTable` and is stored by the cast (`remember_zone_levels`, called in `cast`). Only team 0 receives messages, so the
trap packets of a monster do not go out.

**Pending items of this iteration (R14):**

1. AI cast: `fight/ai.rs` needs to call `remember_zone_levels(table, nivel)` before `apply_spell`, otherwise a
   monster that casts 400 to 402 places nothing.
2. Effects 4 (teleport), 783 and 1002 order traps to be checked; of the movement effects, our 4/5/6/8/51 are
   linked. 1002 is in R17. 783 pushes and checks the traps (batch C).
3. The monster's walk does not stop early for traps (the game cuts the character's path; the monster's was not read).
4. The trigger on whoever is carried and the glyph 1072/1073 (even and odd) were not ported.
5. The reveal of a trap to the caster's team of effect 202 (R13): the game keeps the team that revealed it and sends it the
   appearing packets. Ported: it keeps the team and sends the appearing; there is no delivery by team (only team 0 receives).
6. The disappearance of the glyph at the end of its duration uses the simple packet `GDZ-` and `GDC` in the game; here it goes out in the form of action 999, because
   the protocol has no loose packet.
7. Damage effects in a trap trigger do not reveal the hidden caster (the clone has its own buffs in the game; not read).
8. Real client: no packet of this section was seen in a Dofus Retro client.
9. Community search: the search brought only general trap descriptions (zone of size, triggers on stepping); the rule
   of trigger by distance up to the size and the path stop come from the reference code.

## R15 — Other damage branches that trigger the received-damage buffs (resolves pending item 1 of R9-79; efx-3 iteration of 27/11)

The game calls the trigger of the received-damage buffs (79, 788 and 606 to 611, in this order) in every branch that takes life from a
target by damage, not only in effects 91 to 100. The other branches are effects 82, 85 to 90, 109, 671 and 672. This iteration ports those that
did not yet exist on the server, already with the trigger, for turns 0 (direct effect):

- **82 (neutral life steal).** Same as 95: the neutral damage goes through the trigger, the life goes out of the target (at most what it
  has), goes `GA;100` and the caster gains half (capped at max life).
- **85 to 89 (damage as % of the caster's life: 85 water, 86 earth, 87 air, 88 fire, 89 neutral) and 671 (neutral).** The line's roll
  is the percentage damage (the game uses the maximum if the target has 782, the minimum if the caster has 781). The value is the current life
  of the caster divided by 100, as an integer, times that roll. It removes the element's fixed resistance (and the character's one, if the
  target is a character), then removes the percentage resistance, calculated on the value divided by 100 as an integer and multiplied
  by the resistance; below 0 it is 0. Then the trigger and the life goes out (at most what the target has), with `GA;100;<lançador>;<alvo>,-<dano>`;
  671 sends one more field, the neutral element number (0). No armor. The resistance numbers per element: percentage
  earth 210, water 211, air 212, fire 213, neutral 214; fixed fire 240, neutral 241, earth 242, water 243, air 244; the character ones
  are 40 more (percentage) and 20 more (fixed).
- **90 (donates life).** Acts once, even without a target. The value is the roll times the caster's current life divided by 100.
  The caster receives this damage as the trigger's target (`GA;100;<lançador>;<lançador>,-<dano>,0`), and then each target receives the value
  whole (not the damage after the trigger), cut by the life it lacks (`GA;100;<lançador>;<alvo>,+<valor>`); the cut of
  one target also applies to the following ones. If the caster dies, it dies by itself.
- **109 (fixed damage on the caster).** The roll becomes neutral damage with the caster's numbers on itself, goes through the trigger,
  the life goes out and goes `GA;100;<lançador>;<lançador>,-<dano>,0`.

**Outside this iteration (pending):**

1. The same effects with turns above 0 (the game puts a buff, and the buff acts at the start of the turn): not ported.
2. Effect 672 (punishment): the value uses the caster's base max life and a cosine curve, and passes through armor and percentage
   resistance after the trigger; the game reads "base max life" in a way our data does not have. Not ported.
3. 671 limits the roll by a spell function that was not read; it stays without the limit. 671 with turns above 0 puts the buff
   on the caster.
4. The sacrifice diversion (765) and the spell return (106) that the game checks in these branches no longer exist in the branches 91 to 100; they stay
   pending together. The max-life erosion of the hit character follows the same count as the branches 91 to 100.
5. Healing (108) does not call the trigger, and the game does not call it there either.
6. Community search: the search did not bring the description of effects 85 to 90 and 109 (only spell lists). We follow only the code.

**How it stands on the server.** `fight/life.rs` has `percent_life_damage` (85 to 89 and 671), `donate_life` (90) and `self_damage` (109); 82
enters the branch of life steals. All call `on_hit_buffs`.

## R16 — Traps seen by both teams, the monster's path and push near a trap (resolves pending items 2 and 3 of R14; efx2-1 iteration of 27/11)

**Who receives the packets.** The game sends the trap packets only to players. The trap appears (`GDZ+`/`GDC...z3005`) to the
caster's team when it is placed; to the team of whoever reveals it by effect 202 (the stored team) when it is revealed; and disappears (`GDZ-`/`GDC`)
to the caster's team and, if there was a reveal, to the team that revealed it. The trigger (`GA;307`) and the glyph go to everyone. In this version only
team 0 has players (team 1 is of monsters and receives nothing), so the game's rule reduces to what already went out: team 0 receives
when it is the caster's or the one that revealed. The iteration only leaves this rule written as a team function (`Trap::visible_to`), instead
of a fixed test on team 0, with a test for both teams. Whoever enters the fight after the placement does not exist here (only one enters
in the placement phase, when there is no trap yet); the game resends the traps to the entering team's side, and this stays
pending if one day there is late entry.

**Path that stops in a trap's zone.** The game validates every fight path (the character's and the monster's) with the same
search: in each straight stretch of the path, except the first, if the cell where the stretch begins (the end of the previous one) is at a distance
less than or equal to the size of some trap (of any team), the path ends there and only the MP up to there is spent. The monster uses the same
rule: the character already had it (R14); now the monster's walk (`walk_steps`, used by all the AI) cuts the path in the same
way. The cut comes after the exit strike (grab) and before spending MP. The stretches are those of the compressed path, as the game
writes the monster's path (one stretch per direction). The same validation also ends the path at the first cell of the middle of a
straight stretch (a cell of the stretch that is not its end) that is at that distance from some trap. The announced path ends
at that cell and the MP drops by the number of cells walked. The end of the stretch continues to be stepped on: the trap triggers after the
movement. A one-cell stretch has no middle cell. The negative-signed cost that the game returns, which would make the MP go up,
is left out.

**Push and pull near a trap.** At each step of a push (5) or pull (6), after entering a free and walkable cell,
if this cell is in the zone of some trap (distance less than or equal to the size), the displacement ends there, even with steps
left (the trap triggers afterwards, as already happened). If the trap's cell and the step's cell are not on the same line of the four
fight directions (up to 15 steps), the game walks one more cell in the push direction. This iteration ports the stop. About the extra cell:
the game uses it without checking whether it is walkable or has a fighter, and what happens when it does not exist depends on who called it; so we
only walk the extra cell when it is free and walkable, and otherwise we stay on the zone's cell (pending).
The zone count uses the same traps in the fight's list.

**Difference from the old reading.** The comment of `slide` said the game slides "without traps"; in the game version now used as
reference there is the stop above, so the new one applies.

**Pending items of this iteration (R16):**

1. The stop at the first middle cell of a stretch that is in a trap's zone is ported (29/11): the announced path
   ends there and the MP drops by the cells walked. The game returns that cost with a negative sign and the caller subtracts, which would make the
   MP go up; this sign is left out. The stop next to an enemy in the middle of the stretch is also left out.
2. The AI's path search (choice of steps, in `fight/ai.rs`) also avoids cells with traps and looks at glyphs; that belongs to the AI
   agent: what changed here is only the cut of the already chosen path.
3. The extra cell of the push (cell not checked by the game) is only used when free and walkable; the game walks at most one extra cell,
   whatever the number of traps in the zone.
4. The game's `Trap` marks each fighter in the zone as "held" (`trapped`) during the trigger, which adds the trap damages to the damage and
   changes the end-of-turn of whoever dies; not ported here.
5. Community search: the search did not bring the path stop rule nor the push-near-trap one (they only say that
   the trap triggers when one enters the zone). We follow only the code.

## R17 — Glyphs 1072 and 1073 (effects 1000 and 1001) and effect 672 (resolves pending item 4 of R14 and 2 of R15; efx2-2 iteration of 27/11)

**Placement (effects 1000 and 1001).** These are the effects of spells 1072 (even glyph, effect 1000) and 1073 (odd glyph, effect 1001). The line carries,
like that of traps, the spell inside and its level (the die of the spell inside only serves the common glyph; for these two it is not
used). They act once per cast, not per target. Each one puts a glyph of size 0 and duration 1 turn on each walkable cell in the fight of a
group of cells, and sends everyone, per cell, `GA;999;<lançador>;GDZ+<célula>;0;<cor>` and `GA;999;<lançador>;GDC<célula>;Haaaaaaaaa3005;`
(the color of the two spells is 0). The group is chosen by counting the map's cells in the order of the number, with a counter `n` and a mark
`curto` that start at 0 and false: at each cell `n` goes up 1; if `n` is 14 and `curto` is on, `curto` turns off and `n` returns to 0; if `n`
is 15, `curto` turns on and `n` returns to 0. The even glyph (1000) uses the cells in which `curto` is off at the end of this count and, besides that,
skips the cells 28, 57, 86, 115, 144, 173, 202, 231, 260, 289, 318, 347, 376, 405, 434 and 463. The odd glyph (1001) uses the cells in which
`curto` is on (without the exception list). The two lists complement each other. Neither checks a fighter on the cell; being walkable in the fight is enough.
The glyph is the same as R14's (duration that drops at the start of the caster's turn, disappears when it reaches 0, disappears with the dead caster).

**Trigger (spells 1072 and 1073).** It starts like the common glyph's (at the start of the fighter's turn, if this one is at a distance less than or equal to
size 0, that is, on the glyph's cell), but without the `GA;307` and without casting the spell inside. (a) If the target is monster number 1045: on 1072
it receives buffs 217 and 218, on 1073 buffs 215 and 216, all of value 400, 2 turns, of spell 1077, put by itself
(the turn count of whoever puts it on itself counts, as in `add_buff`); each buff goes with its `GIE`; then `GA;1077;<lançador>;<alvo>,,1` go
and, for each buff, `GA;<efeito>;-100;<alvo>,400,1` (in the order 217, 218 for the even; 216, 215 for the odd). (b) Any other target (character,
other monster, summon) dies at once, by itself, with no damage packet. Whoever the caster is changes nothing (the 2 of "minus the caster"
of R14 does not apply here: the glyph also kills the caster if it stays on a cell of the group during another fighter's turn; in the turn of the caster itself the
glyph of duration 1 has already ended before triggering).

**Effect 672 (punishment).** Acts once per target, without looking at `turnos` (it does not become a buff). The count, once per cast: `val` is the roll of the
line divided by 100 (as `f64`; the minimum if the caster has 781; the target's 782 does not apply because the game does not pass a target); `base` is the life
maximum of the caster's base (the max life without the vitality buffs, adding back what the erosion already took; for the clone, that of its
caster); `p` is the current life divided by the caster's current max life; `taxa = ((cos(2π(p - 0,5)) + 1)^2) / 4`; the damage is
`(taxa * val * base)` truncated to an integer. Per target: goes through the received-damage buffs (R9-79, R9-788, 606 to 611, as in branches
85 to 89), then the target's neutral percentage resistance comes out (only 214, without the character one and without fixed resistance): if it is greater
than 2, the damage loses `dano*res/100` (integer); if less than -2, it gains `dano*(-res)/100`. If the target has buff 105 and the spell is not
66, 71, 196, 213, 181 or 200: `GA;105;<lançador>;<alvo>,<valor do 105>` goes out and the damage loses the value of the first buff 105 (minimum 0). It is cut
at the target's life, takes life (with the character's erosion, as in 91 to 100) and goes `GA;100;<lançador>;<alvo>,-<dano>,0`. No armor
(the 265 buffs do not enter). The sacrifice diversion (765) and the return (106) that the game checks in 672 stay for the efx2-3 iteration, with the other branches.
For the base max life count, the fight keeps the erosion already suffered per fighter (`Fight::eroded`).

**Effect 1002 (monster glyph of AI 20).** Acts once per cast, on the cast's cell. A cell that is not walkable in the fight: does nothing.
Walkable cell: teleports the caster with `GA;4` on the cast's action number and, if its cell changed, checks the traps. Cell with a
living fighter: the teleport does not go out and the traps are not checked; the glyph is still placed. Whoever carries or is carried also does not
teleport (spec 47 §25); the glyph is still placed. If the caster is still alive, it places a glyph of size 0 and duration 100 (fixed, not the
line's turns), of the spell cast, color from `glyph_color` (949, 1072, 1073 and 476 are worth 0), with `GDZ+<célula>;0;<cor>` and
`GDC<célula>;Haaaaaaaaa3005;`. The spell inside is empty: a later trigger sends `GA;307` and applies no effect. A caster killed by the
traps: no glyph.

**Pending items of this iteration (R17):**

1. Spells 1072 and 1073 come from a boss with its own AI in the game; this boss's AI and the spells inside (1077) do not exist here. Only
   what the glyph does was ported.
2. Effect 1002 (glyph of AI 20's monster) was ported: see the section above.
3. Number 1045 is that of the monster whose name is not in our monster table; we use only the number (`Fighter::template`).
4. 672 with the caster having no max life (division by 0) gives damage 0, like the game's conversion.
5. Community search: the search did not bring the description of the even and odd glyph nor the count of 672 (only class guides). We follow only the
   code. Note on the count: the cosine of 2π(p - 0,5) is 1 at half life and -1 at the extremes, so the rate is 1 at half of the caster's life
   and 0 at full life or near 0.

## R18 — Damage branches with turns above 0, sacrifice (765) and spell return (106) (resolves pending items 1, 3 and 4 of R15; efx2-3 iteration of 27/11)

**Turns above 0.** In effects 82, 85 to 88, 89, 90, 109 and 671, a line with turns above 0 does not do the damage now: it puts a buff of the same
effect (value 0, the line's turns; only 89 stores the first value of the line), with `GIE` and no `GA`. The buff of 82, 85 to 88 and 90 stays
on each target; that of 109 and of 671 stays on the caster itself, once per cast (109 and 671 act once, not per target; 90 acts
on the targets there are). The list of effects that act at the start of the turn of whoever has the buff is, in order: 91 to 99, 89, 100, 108. So only the
buff of 89 triggers at the start of the turn (as a direct effect of the caster on the buff's owner, with the turns at 0 and the same
diversions of 765 and 106); those of 82, 85 to 88, 90, 109 and 671 stay as a parked buff that only goes away by duration. The turn count is that of
`add_buff` (whoever puts it on itself gains one more turn). Effect 672 does not look at turns (R17).

**Sacrifice (765).** Before any damage of branches 82, 85 to 89, 91 to 100, 671 and 672, and for each target: if the target has a buff 765 with turns
above 0 and the fighter who put it (the sacrificed one) is not dead, the two swap cells (`GA;4;<alvo>;<alvo>,<célula do sacrificado>` and then
`GA;4;<sacrificado>;<sacrificado>,<célula do alvo>`), and the target becomes the sacrificed one. The swap does not happen (but the target becomes the sacrificed one)
if either of the two is carrying or being carried. No trap is checked by the swap.

**Spell return (106).** After 765, and only in the spell branches (not the weapon) of 82, 85 to 89, 91 to 100, 671 and 672: if the target has a buff 106 with
turns above 0, the sum of the values of its buffs 106 is greater than or equal to the level of the spell being cast, and the spell
is not one of 66, 71, 164, 181, 196, 200 and 219 (the poison ones), `GA;106;<alvo>;<alvo>,1` goes out and the target becomes the caster. The rest of the branch
(resistances, armor, life) uses the final target. The level of the spell of a trap or a glyph is that of the spell inside.

**How it stands on the server.** `apply_effect` now sends the target through `redirect_target` (765, then 106) when the effect is one of these branches with turns up to
0; `Fight::cast_level` stores the level of the spell being cast (the character's `cast` sets it; the trap and glyph triggers take it
from the spell inside). The buff that acts at the start of the turn stores this level (`Buff::spell_level`) and the trigger puts it back in `cast_level`
before applying the effect, so that the return (106) compares with the level of the spell that put the buff. Without a stored level (0), the count still
treats it as 1. `OVER_TIME_EFFECTS` stays as the list of those that become a buff with data; the start-of-turn order gains 89.
`Fight::dormant_buff` puts the buffs with turns above 0 of the effects above. Effect 82 rolls after 765 and before 106
(`roll_of_82`: target's 782 at that moment asks for the maximum, the caster's 781 asks for the minimum); branches 85 to 89 roll
after both diversions, on the final target.

**Pending items of this iteration (R18):**

1. The AI (`fight/ai.rs`) needs to set `cast_level` before `apply_spell`, as it already does with `remember_zone_levels`; without it the level stays
   0, treated as 1 (a buff 106 of any value returns the monster's spell).
2. Done: the buff that triggers at the start of the turn stores the spell's level (`Buff::spell_level`) and the trigger uses it in the return count (106). A buff without a stored level (0) stays treated as 1.
3. Done: 82 rolls with the target from before 106 (after 765) and branches 85 to 89 roll with the target from after. The difference
   only appears with buffs 781 (minimum, on the caster) and 782 (maximum, on the roll's target).
4. The roll limit of 671 by a spell function (R15, pending item 3) remains unread.
5. In 82, 91 to 95 the caster gains half of the damage; with the 106 diversion the caster is the target and also the one healed, as in the game.
6. Community search: the search brought only class guides, with no description of the turns above 0 of these effects nor of the count of sacrifice and
   return. We follow only the code.

## Batch A — effects 9, 81, 107, 115, 116, 117, 122, 130, 131, 140, 141, 143, 144 and 145

Each number has an arm in the dispatch and a test.

- 115, 116, 117, 122 and 145 are stat buffs (145 lowers the damage 121 of whoever carries it; 116 lowers the range 117; 115 enters the critical rate). 117 does not add again outside the buff.
- 144 records two buffs 145 on the target: the first with the value adjusted by the target's buffs 782 and 781, the second with a new roll. The second happens even if the first roll is invalid.
- 81 and 143 heal at once (the spell heal count over the caster's total stats, cap at the missing life, `GA;108` without color). With turns above 0 they become a parked buff (value 0), outside the start-of-turn list. 521 (in 81) and 470 (in 143) heal only the same team; 470 heals at once even with turns. 450 (in 143) uses the raw value. 143, if the target has buff 87 from spell 1009, does that buff's percentage damage instead of healing.
- 9 stores a buff. When receiving melee damage, if the chance passes, it pushes the target away and the damage of that strike becomes 0. Poison and self-strike do not push. Without grid (percentage damage, self damage, punishment, gift) it does not push. The collision that rolls 28 to 33 and the packet for cell 0 are not done: if the push does not move, the damage stays.
- 107 stores a buff with the line. On the strike, it returns damage to the attacker (cap on the damage that came in), with resistances, flat armor 265, morph 149 of spell 197 and reduction 105. The owner loses a tenth of what was returned in max life. Spells 66, 71, 196, 181 and 200 and the self-strike send the packets with total 0. The sacrifice 765 on the attacker diverts the return.
- 130 takes kamas from a character (floor 0) and the caster receives the whole rolled value. Against a monster the value goes to 0. With turns, a parked buff.
- 131 at the end of the turn: damage = line value × (PA spent in the turn / step). The PA spent are those at the start of the turn minus those remaining. Reductions 184 and 105 come out first; spell 200 raises the damage with intelligence and percentage damage, integer division first.
- 140 skips the turn (no start packet) if the buff's turns are above 0. The morph 149 of spell 197 also skips the opening of the turn.
- 141 kills with the remaining life, except the monster of sheet 1088. Buff 765 diverts the target.

Pending items (closed in T290, see the end of this document): collision of 9 (28 to 33 and cell 0); 9 and the resistance of 107 in strikes without grid use the neutral path or do not push; the PA of 131 do not count a PA gain in the middle of the turn; 144 rolls again per target.

## Batch B — effects 164, 165, 171, 179, 183, 184, 185, 186, 220, 232, 233, 320 and 423

- 164: buff on the target with the line's first value (no roll; -1 does nothing). The damage that comes in goes down by this percentage, integer division, after the formula, never below 0. Applies to direct damage and percentage life damage. Turns -1 also count.
- 165: buff only on the caster, once; the value is the second field, the spell is the spell cast. The weapon strike adds the buffs whose spell is the type's mastery one.
- 171: buff on the target with the roll. The critical rate reads 115 minus 171 (spell and weapon).
- 179: buff on the target with the roll adjusted by 781 and 782. The spell heal (81, 108, 143) takes this value from the roll before the formula, floor 0. The half of the life steal heal does not enter.
- 183 and 184: buff with the roll. The formula already takes 183 from magic damage and 184 from physical.
- 185: parked summon. It does not check the limit nor the occupied cell, does not enter the turn order, does not count toward the limit of 181, stays in state 6 for 9999 turns. GA message 185, no GA 999.
- 186: buff on the target with the roll adjusted by 781 and 782. The formula already takes this value from the damage factor of whoever receives. Each target adjusts its own roll.
- 220: with turns below 1 does nothing. With turns, the buff stores the first value (it does not read the equipment). In direct damage and steal, after 107 and after the formula, this value comes out of the damage already calculated, capped at the damage, and the caster loses that life (GA 107 with origin -1 and GA 100). It does not apply to percentage life damage. The life lost by the caster also takes the tenth, as any loss.
- 320: the first value becomes buff 116 on each target and a buff 117 on the caster with the sum (once per line, not per target).
- 232, 233 and 423 are not spell lines. They are reactions of a fighter whose sheet is that number, after 91 to 100, 101 (without turns and with loss), 127 (with loss), 168 and 169. Sheet 1045 is left out. 1071 is in batch C.
  - 232: if it already has buff 112, it gets another 112 of 5 for -1 turn (only GA).
  - 233: 168 or 101 give 1 PM to the fighter itself (buff 128, 2 turns, the caster is whoever cast the spell) already in this turn; 169 or 127 give 1 PA; 100 or 97 take life from the caster (up to 200, capped at the missing life; 0 if full) and the packet is GA 108 on the sheet's fighter. The packet is a heal; the count takes life, without erosion.
  - 423: the strike's element puts a state and removes the other three: 99 or 94 put 37, 98 or 93 put 35, 97 or 92 put 38, 96 or 91 put 36. GA 950 only for those that were on and the new one. The states are written directly.
- A character on team 1 (no monster sheet, no summoner, not a copy) counts as a character: erosion, resistance cap and a 0-turn buff that does not become permanent. A monster on team 1 stays a monster. A summon and a copy continue not to be a character.

Batch C (17/12):

- 666: empty arm. Does not change life nor store a buff.
- 776: one roll for all targets, stored as a buff. Is not spent on the strike.
- 780: the last dead of the same team (a character wins over a monster) returns on the cast cell. The life is the maximum minus the percentage that is missing up to 100 in the first field. The summoner becomes the caster. It enters the order right after the caster. No sheet packet. The monster line shows the max life.
- 783: pushes the next diagonal's living fighter (`GA;5`, author is the caster). Skips state 6 and parked summons 282, 556, 2750 and 7000. Occupied cell (dead body counts) or not walkable stops at the previous one. A trap stops on the trap's cell. The movement settles right after.
- 784: returns to the fight's starting cells, in several passes, `GA;4`. A dead body occupies the cell. The cells are those of the start of the fight.
- 786: only `GIE`. In damage 96 to 100, in steal and in percentage damage 85 to 89 and 671, whoever strikes recovers the life taken (capped at the missing one), with `GA;100` before the damage packet.
- 787: only `GIE`. At the end of the turn, if the inner level was in the table at the cast, effect 89 of that level hits the four fight diagonals (the buff's owner is the caster) and the whole level is cast by whoever plays now, on the owner's cell.
- 1002: the dispatch remains in R17 (`place_ia20`). Non-walkable cell does nothing. The spell inside stays empty.
- 1071: the element's reaction only with buff 214 (not worth 100 or 95): four buffs of 50 for 4 turns (5 stored, spell 1039, not removed) and a `GA;1039`. The 101 without turns becomes buff 111 of the first field for 1 turn. With turns, buff 111 of the roll and the PA is not given at once.
- Sheet 1045 entered in T290 (below).

## T290 iteration (18/12/2026): what was left of S6 and S7

Each rule has a unit test in `fight/effects/tests.rs`, `fight/strike/tests.rs` and `fight/ai/*_tests.rs` (no socket).

- **Collision of 9.** If the push does not move even one cell (another fighter or wall right behind, and the target is not rooted), the strike stops being 0 and takes 28 to 33 life, and the displacement packet (`GA;5`) goes to cell 0. If it moves one or more cells, the damage is 0 as before; the push left after hitting moves only as far as it can.
- **Percentage damage and punishment go through the grid.** Effects 85 to 89 and 671 without turns and 672 were calling the reaction hook without grid or element. They now call it with the grid and with the effect's element (neutral in 672): 9 pushes for real and 107 returns with the strike element's resistance. Life gift, self damage and `heal_as_percent` stay without grid (whoever strikes is whoever receives, or buff 87 already comes from inside).
- **Color of 81.** The immediate heal of 81 sends `GA;108` with the third color field 2 (`alvo,cura,2`); 143 and 108 remain without color.
- **131 and the spent PA.** The end of the turn counts the PA the turn spent (`Fighter::ap_used`: cost of each spell and of each weapon strike, reset when the turn opens), not the difference to the opening PA. Gaining PA in the middle of the turn no longer reduces the damage.
- **144.** The two rolls (the first buff's and the second's) are drawn once per effect and apply to all targets in the zone, as in the game; before, each target received its own seed.
- **Sheet 1045.** After a damage or steal, the even line (93, 94, 98, 99) turns on state 30 and turns off 29; the odd (91, 92, 96, 97) turns on 29 and turns off 30. The new state goes first (`GA;950`), then the one that leaves.
- **Weapon strike (spec 50 T228).** The multiplier (type mastery and class factor) already counted; the zone by weapon type and the remainders come in: type 4 also hits the first fighter beside the caster (or the cell before the target, if far) in the two neighboring directions; type 7, the fighter two cells away, the two neighbors and the target; types 2, 3, 5, 6, 8 and 19 to 22 only the first fighter of the cell; off a straight line, only the first fighter of the cell; a fighter that falls twice is hit twice. Type 83 always fails (`GA;305` and the turn ends, without spending PA). The weapons that heal (models from the game's list, 1355 to 8118) heal each target hit from 1 up to the model's max heal, by intelligence and by the healing of whoever strikes, plus the critical bonus, with a positive `GA;100`. The reflection (107) and the other reactions come through the same path as the spell.
- **Class initiative in the fight.** `hero_of` puts stat 174 in the `Hero` (the function `breeds::initiative`: life now and max, items and stats). Whoever enters the fight (`join_hero_in`) takes the turn before the characters that have less; a tie goes after those who were already there. **Ours:** characters still come before monsters (the fight's opening assumes a character the first time); the mixed order with monsters is left for the playing phase.
