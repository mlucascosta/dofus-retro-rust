# 42 — Combat formulas

Rules described in this project's own words; the code is in `crates/game-server/src/formulas.rs`. **Status: rules not yet verified against the running server.**

## 1. Fighter numbers

Each fighter keeps its numbers by effect id: characteristics (strength 118,
agility 119, luck 123, intelligence 126), fixed damage (121), percentage damage (138), physical damage (142), heals
(178), physical (184) and magic (183) reductions, AP dodges (160) and MP dodges (161), resistances.

- **Character**: the sum of the effects of all the worn items (`items::Bonus::stats`). The character's base characteristics
  are not kept by the server, so only the items count.
- **Monster**: the seven resistances of the grade, in the order of the grade's line: neutral, earth, fire, water, air
  (percentage), AP dodge, MP dodge. The monster's characteristics (strength etc.) and the grade's fixed damage are not
  written by the table generator; they count as 0.

## 2. Direct spell damage

Effects 96 water, 97 earth, 98 air, 99 fire, 100 neutral. In order, with 32-bit numbers, as the game does:

1. Characteristic of the caster's element (neutral and earth: strength; water: luck; fire: intelligence; air: agility);
   negative counts as 0.
2. `valor = sorteio × (100 + característica + dano%) / 100 + dano fixo`; neutral and earth also add the physical damage.
3. The target's percentage resistance in the element; if the target is a character, at most 50. If the caster is a character,
   the target's "against character" resistances are added (the PvP ones).
4. `valor −= trunc(valor / 100 × resistência%)`, then `valor −= resistência fixa + redução` (physical for neutral and
   earth, magic for the others).
5. Below 1 becomes 0.

The fixed resistance ids are the game's own pairs (neutral 241, earth 242, water 243, fire 240, air 244);
they differ from the best-known numbering.

**Erosion**: a character that is hit loses one tenth of the damage from its maximum life, rounded down, until the end of the fight.

Not covered here (the weapon hit, the hit multiplier and the zone by type are in spec 43): damage multiplier (114), spell armours
(265 and 105), damage reflection (220), spells with their own rule (66, 71, 164, 181, 196, 200, 219, 450),
traps (225, 226). They come in with the spell effects (spec 43).

## 3. Other formulas

| Formula | Rule |
|---|---|
| Spell heal (spec 43 §Group 1) | `sorteio × (100 + inteligência) / 100 + curas / 2`; negative intelligence counts 0. The item heal is `sorteio × (100 + inteligência) / 100 + curas`, not used yet |
| Chance to lock | `300 × (agilidade de quem trava + 25) / (soma das duas agilidades + 50) − 100` |
| AP/MP lost | a roll from 0 to 100 per point; lost if `arredondar(pontos restantes / pontos do turno × esquiva de quem lança / esquiva do alvo × 0,5 × 100)` ≥ roll; dodges ≤ 0 count 1 |
| Vitality cost | `AB11` spends 1 capital point per 1 base vitality point (`formulas::VITALITY_COST`); the maximum and current life each go up 1 and the new `As` shows the smaller capital. Source: game rule, characteristic cost table per class (spec 17 §1), for all classes except class 11. Class 11 and the other characteristics (cost by band) are not specified. Code: `session::login::boost_stat` |
| Spell upgrade cost | spell points up to level `n`: 1 + 2 + … + (n − 1) |
| Points on level up | each level gained gives 5 characteristic points (capital, group 2 of the `As` sheet) and 1 spell point. Source: the game (the `LEVEL` command of spec 51 gives 5 capital points and 1 spell point) |

## 4. Known difference

The spell roll is uniform between the minimum and the maximum (`spells::draw`). The game rolls dice (`XdY+Z`), which
gives the same range with another distribution. The table `feiticos.txt` does not bring the dice formula.

## 5. Tests

`formulas::tests` (17 synthetic cases, one per rule above). The fight uses the formulas in `Fight::hit` for the character's spell
and the monster's; the fight tests are unchanged, because their monsters have resistance 0.

## R7-E1 — Buff packet (GIE), mount and duration

This section has no code: it records what the game sends and what is missing.

**1. Where GIE is born.** The `GIE` packet is assembled by the fight's buff-sending function, called from inside the
function that applies a buff. That function receives the id, the value, the duration, whether it is a debuff, the spell, the arguments, who
cast it, and two signals: one sends `GA` and the other sends `GIE`.
- When the `GA` signal is on, `GA;7` with the stored turn of the effect goes out first.
- When the `GIE` signal is on, the buff packet goes out to all fighters (team 7), with the local duration,
  after the method's own deductions.
- That is: the GIE value is not the value stored in the buff. The stored one is what comes before the two local
  deduction blocks; GIE takes the value after them. For a buff that the caster puts on itself (outside effects 84 and 950 and
  spell 446), the GIE value is one less than the stored one; for spells 1, 4, 5, 6, 7, 14, 18 and 20 cast on
  another fighter, the same. The buff itself counts by the stored one.
- Restart path: the buffs in the list are copied, the list is emptied and, 750 ms later (timer scheduling),
  each one comes back without the GA and GIE signals, and the buff packet goes out by direct call, with duration `turn` if the
  caster is not the fighter itself, otherwise `turn - 1`. The count uses the variable from outside the method (it looks like a game bug):
  this branch is not implemented.

**2. Mount.** In the base fighter class, the mount is empty; the character subclasses override it. The mount's colour comes from
its own function, null in the base.
The server has no mount data: there is no mount table nor mount statistics in `crates/`
(only the mount drawing in `retro-game/src/render2d.rs` and `retro-data/src/sheet.rs`). Not implemented: the entry already
mounted depends on the mount data, which the server does not have.

**3. Theft of PA and PM.** The code is in `steal_points` (effects 84 and 77). Its rule is set out in R7-G2 and is not
confirmed against the game.

**Pending items (this section's list):**
1. The buff packet format (fields after the fighter: value, parameters, text, turns,
   spell) is not confirmed. The protocol test uses `GIE101;2;1;;;;1;249` as the client example, not confirmed by the game.
2. GIE rule: send the value after the local deductions (not the stored one), as above. The `add_buff`
   in `fight/` returns only the stored value and does not send GIE.
3. Restart path (750 ms, `turn - 1`): not implemented; the use of the variable from outside the method needs
   checking.
4. Mount: no mount data on the server; depends on a mount table (outside this spec).
5. PA and PM theft rule (`steal_points`, effects 84 and 77): to be confirmed against the game.

## R7-G1 — GIE buff packet and duration sent

**1. Format.** `GIE<efeito>;<alvo>;<corpo>;<duração>;<feitiço>`. The body is a list of fields, each followed by `;`.
- Effect 79: `valor;máx;chance;;`.
- Effects 91 to 100, 107, 114, 165, 781, 782: if the argument's maximum is `-1` or the spell is 82 or 94,
  `valor;;;;`; otherwise `valor;máx;;;`.
- Effect 106: `-1;valor;10;;`.
- Effects 108, 606, 607, 608, 609, 611: `mín;máx;máx;;` (roll of the jet in argument 5).
- Effect 788 with argument `125`: besides the packet, a separate `GIE108;<alvo>;<arg1>;;;;<turnos-1>;<feitiço>` goes out to the
  receivers; the main packet continues with `;<arg1>;<arg2>;;`.
- Effect 950: `valor;;valor;;`.
- Other effects: `valor;;;;`.
- The duration is the call's (`clientDuration`, passed by the buff function), not the stored one; the value -999, which says to use
  the stored turn, is not used on this path.

**2. Duration that GIE carries (buff function rule).** The buff stores `S` (already with the additions by the caster on itself,
by the shield on another fighter and by the monster bonus from 0 to -1). After storing it, the function makes two local deductions,
and GIE carries the result `G`:
- if the target is not the caster and the spell is on the list 1, 4, 5, 6, 7, 14, 18, 20: `G = S - 1`;
- if the effect is not 950 and the spell is not 446: if the spell is 101, 114 or 170, `G` deducts 1 when `G` is not 0;
  otherwise, deducts 1 when the caster is the target itself (or the target is held, not yet ported).
In short: the buff counts by `S`; the packet shows `G`. For effects 84 and 950 and spell 446 the deductions are different,
see the rule above.

**3. Implementation.** `Fight::add_buff` sends no message. A function assembles the
GIE duration from `S` (`local_buff_turns`), and the `GIE` packet with the body "valor;;;;" (default effect) and, for
effect 106, "-1;valor;10;;". The `buff_effect` (the path of the attribute buffs, which the game handles with both signals
on) sends the GIE after the buff's own `GA`, as the game does.

**Pending items:**
1. Bodies that depend on the spell's arguments (79, 91 to 165, 108, 606 to 611, 788, 950): not implemented; the code
   `Effect` does not keep the list of arguments. They are sent without GIE until the data is available.
2. Effect 788 with argument 125 (separate packet `GIE108`): not implemented.
3. Reconnection branch (effects 149 and 150, `GA` to the returning player): implemented, see §8 of spec 41.
4. Restart path (750 ms later, with `turn - 1`): not implemented; it uses the variable from outside the method, probably a
   game bug, and it is not reproduced.
5. Held fighter (trap) in the buff function's deduction: the state is not available; the calculation assumes it is not held.
6. Effects the game puts with the GIE signal off (for example, a spell-effect buff with GA off and GIE
   on, and branches 84 and 77 with GA off): handled case by case later.
7. The characteristic theft pairs have not been confirmed against the game; GIE is not sent for them.

## R7-G2 — PA (84) and PM (77) theft: duration and messages

The buff calls match the game (101/127 with `turns == 0 ? 1 : turns`, without GA; 111 with 0 and 128 with `turns` for
the caster), and so do the messages GA 308/309, 101/127 (raw turn) and 111/128. The constants: 101, 111, 127, 128. The only difference in form:
the game checks whether the fighter can play; the code uses `is_active` (already in the list).

The design is the same for PA (84) and PM (77), swapping one for the other.

**1. Per target** (with `value` = the jet's roll; `pointsLost` = the count of points lost, `formulas::points_lost` over the value):
- If `pointsLost < value`: `GA;308` (84) or `GA;309` (77) goes out from the caster, with `value - pointsLost`, to the target.
- If `pointsLost >= 1`: the target receives a buff 101 or 127 with `pointsLost`, duration `turns == 0 ? 1 : turns`, without GA and with
  GIE. In other words: the loss buff lasts `turns`, or 1 when `turns` is 0; no `GA` of the buff goes out, only the `GIE` packet.
  Then `GA;101` (or `GA;127`) goes out from the caster, with `-pointsLost` and the spell's **raw** `turns` (it can be
  0). The total adds up `pointsLost`.
- The loss does not touch the target's PA/PM right away: the buff does not call the PA nor the PM exchange. The point leaves through the buff.

**2. After the loop** (once, with the total of all targets): if the total is not 0, the caster receives a buff 111 or 128
with `total`, with `turnos`, with GA and GIE on:
- for the PA theft (84) the stored turn is `0` (the game writes 0); for the PM one (77) it is the spell's `this.turns`;
- `GA;111` (or `GA;128`) goes out with the value and the **stored** turn (`caster,total,S`) and then the `GIE`;
- and, only if the caster can play, the PA or PM goes up right away.

**3. Current behaviour.** `Fight::steal_points` sends what the game sends:
- target: buff 101/127 with `turns` (1 if 0), `GIE` in place of `GA`, message `GA;101/127` with the spell's raw `turns`;
- the point does not leave the target right away (it leaves through the buff);
- caster: buff 111/128 with the stored turn (84: `0` by the rule of the buff function, which gives 1 to whoever casts on itself;
  77: `turns` plus the caster's self-addition), message `GA` with `valor,turno guardado`, and `GIE`; the PA/PM goes up right away
  only when the fighter is the one whose turn it is (`is_active`), as the game does and as `gain_mp` already does.

**Pending items:**
1. Several targets: the game gives one gain only, with the total. `apply_effect` calls `steal_points` once per target,
   so each target generates its own gain `GA`/`GIE`. Not covered here (the loop belongs to the caller).
2. The adjustment of the target's PA/PM does not apply: the game does not touch the target's point right away (see 1).
3. The count of lost points uses the same letter for PA and PM in the game; the calculation that already exists is kept
   (`formulas::points_lost`), without changing the criterion. Confirm the letter used for PM, if it is different.

## R8-N1 — Raw effect arguments (`Effect`): the third value

The game reads `args` as `valor;v2;v3;turnos;chance;dado` (value is `args[0]`, turns `args[3]`, chance `args[4]`, dice
`args[5]`). The buff packet body still reads `args[1]` and `args[2]` per effect.

**1. Gap.** The `Effect` struct kept `min` (`args[0]`), `max` (`args[1]`), `turns`, `chance` and `dice`, but not
`args[2]` (the third value, here `v3`). The table the generator writes (`effect,min,max,turns,chance,dice`, outside the
repository) does not bring `v3`, so it is lost before reaching the server.

**2. Form.** `Effect` gains `third: i64` (the `v3`, `args[2]`, 0 when the line does not give it). The reader accepts a
third line form, of 7 fields: `effect,min,max,v3,turns,chance,dice`. The 3- and 6-field forms stay the
same, with `third = 0`. Nothing changes in behaviour: no effect reads `third` yet.

**3. Pending items.**
1. The table generator (outside the repository) must write `v3` in the 7-field form. Until then, the current tables
   have `third = 0` and the effects that read `v3` (79, 788, 950) come out with that zero.
2. The `:` arguments (effect 181) stay as they are: `min` and `max` keep the first value of each list.

## R8-Q — Formulas of `formulas.rs` checked line by line against the game rule

**1. Check, function by function.** "Same" means: same order of calculations and same constants.

| Function (`formulas.rs`) | Game rule | Result |
|---|---|---|
| `Element::characteristic`, `resistances`, `player_resistances`, `is_physical` | final damage calculation, by element | Same: strength 118 (neutral and earth), luck 123 (water), intelligence 126 (fire), agility 119 (air); resistances 210 to 214 and 240 to 244; PvP 250 to 264; physical 184, magic 183. |
| `FightStats::effect` | reading of characteristic effects | Same for the ids it handles, **except** 124 (wisdom): the game has no case for 124, so the reading of 124 is the raw one. The mapping `124 => perde 156` was removed. |
| `FightStats::get` | reading without a special case | Same (raw). |
| `damage` / `damage_with_armour` (spell path) | final damage calculation | See item 2. Same in order: factor of (100 + characteristic + damage in %), fixed damage (121, plus 142 for physical), percentage reduction (truncated), then the armour (265/105), then the fixed resistance; 50% caps only for characters; not below 0. |
| `armour_owner` | armours by element | Same: 1/452 fire, 6/453 earth and neutral, 14/454 air, 18/451 water count only for their own element and with the numbers of the caster; the other armours apply to every element with the numbers of the user. |
| `armour` | armour, same stretch | Same: `valor × (100 + inteligência / 2 + característica / 2) / 100`, truncated divisions. |
| `erosion` | erosion (`removePdvMax(floor(num / 10))`) | Same: one tenth, truncated, only for characters (the caller decides). |
| `heal` | spell heal | **Corrected**: the game reads intelligence through effect 126 (with the loss 155 taken out), not the raw value. The divisor 105 (melee) does not apply: all spell calls pass false in the heal application (effect 108). |
| `tackle_chance` | chance to lock | Same: `300 × (agi tacleador + 25) / (agi + agi + 50) - 100`, divisor 0 becomes 1. |
| `points_lost` | PA/PM lost | **Corrected** in two points (see item 3). |
| `spell_cost` | spell upgrade cost | Same: sum from 1 to level minus 1. |
| `critical_rate` | critical rate (weapon path, `critStrikeCheck`) | The calculation is the same (`truncado(taxa × 2,9901 / ln(agi + 12))`, negative agi as 0, minimum 2). But the order in the game is: if the rate is below 2, there is no critical **before** taking out the critical bonus (115); the caller takes it out first and tests 0. Not changed here (see the open items). |

**2. Spell damage factor.** The game uses `(100 + força + dano em % − perda do alvo + multiplicador × 100) / 100`, with:
- the multiplier is the caster's effect 114 (`STATS_MULTIPLY_DOMMAGE`), and enters as `× 100`;
- the target's loss is effect 186 (`STATS_REM_PERDOM`), which comes out of the factor.
The tests for this rule cover both terms.

**3. `points_lost`: rounding and divisor.**
- Rounding: the game rounds to the nearest integer, half up (with `floor(x + 0,5)`), over
  `pts / max × dodge of the caster / dodge of the target × 0.5 × 100`. Rounding half away from
  zero would differ only when the value is negative, and that does happen: with more points taken out than the target had, `pts` stays
  negative. The code rounds half up, as the game does.
- Divisor 0: the game divides directly (`pts / 0` becomes infinity, and rounding infinity gives the largest integer; zero divided by
  zero becomes 0). The maximum 0 is replaced by 1, as in the game.

**4. Not implemented.**
1. Effect 450 (Folia sanguínea): the game does not take damage, only resistances. It needs the spell id, which the
   signature of `damage` does not receive (and the callers are outside this spec).
2. Poison potions (spells 66, 164, 71, 196, 219, 181, 200): the game does another calculation (only the characteristic of the
   poison's type, without armour or fixed resistance, and the target's buff 184). It needs the spell id.
3. Damage change through buff 114 (buff value): `FightStats` does not keep the buff value as damage, only the
   effect.
4. Target trap (effects 225 and 226 of the caster, target held): it needs the trap's state.
5. Return (effect 220): the game takes damage from the caster. It mutates the caster: left to the caller.
6. Melee attack: the game adds the class bonus and the weapon mastery. Not ported.
7. Fixed damage (element -1): the game does not apply resistance or characteristic. No caller passes that
   element today; no data path.
8. Dodge of the `points_lost`: the game reads the caster's dodge with the base only, and the target's with base plus buffs, adding
   wisdom and taking out the dodge loss. The caller passes the raw `stats.get(dodge)`. Caller's data, outside this section
   (`fight/`). Also the monster's maximum PA/PM belongs to the caller.
9. Lock and erosion: the caller must pass the agility with `effect` and decide whether the target is a character.

**5. Influence of the heal (spec 44 §42), what the generated data would need. Reading only, no AI code.**
- The game adds `100 × jet médio` per effect and gives 0 if any effect is not 108. The average jet calculation is
  `(1 + faces) / 2 × des + add`, and gives 0 when the text does not parse (including `0d0+0`, which gives 0).
- The actual heal uses the same jet: applying effect 108 makes `heal = 1` when the `args` has fewer than 6 fields,
  and rolls the die of the sixth field when it has one. In other words: the jet is the sixth field (`args[5]`), and without it the heal is **1**,
  not the first value.
- Data: `feiticos.txt` already accepts the sixth field (`effect,min,max,turns,chance,dice`, `spells.rs`) and
  `Dice::parse` reads `<n>d<faces>+<add>`. For the heal (108) to carry data, the table generator (outside the repository;
  its output was not read here) must write, in each effect 108 line, the
  sixth field of the game's `args`, in the format `<n>d<faces>+<add>` (`0d0+0` when there is no jet, which becomes "no die" in
  `Dice::is_none`). Nothing else changes in the format.
- `heal_influence` today uses `100 × (min + max) / 2`. Switching to `100 × middle_jet(e)` (which already exists in
  `fight/`) only makes sense with that data. Without it, all heals would give influence 0 and `best_heal` (which requires
  influence above 0) would stop healing. So the switch is not made, and the AI is not changed.
- Jet differences to note when the data comes: (a) the average jet calculation with a negative sign (`1d5-2`) gives 0 in the game
  (the reading splits on `+` and fails), and `Dice::parse` refuses the whole line; (b) the game does not treat a missing jet
  (`null`) as 0 (the reading fails outside the error handling); (c) the actual heal without a jet gives 1, not the `min` that the code
  `effect_value` uses for an effect without data. (c) is outside this spec (`spells.rs` and `fight/`), noted for whoever owns it.
- Another difference of the heal, outside this spec: the heal (effect 108) does not act when the attack is melee nor when the
  spell is 441, and only acts with `turns <= 0`. `HEAL_EFFECT` does not have these rules.

**Tests (`formulas.rs`):** see the list of tests. The cases cover: the 124 (effect
of the raw reading), the heal's intelligence with loss, the multiplier 114 and the loss 186 in the damage, the negative rounding of the
`points_lost` and the divisor 0.

## R8-N2 — GIE packet body by effect family

The body per effect is in the selection branch by id inside the buff packet function. The minimum and maximum of the data
come from the data line's calculation; the stored turn `S` is written after the additions, and it is from it that the 788 packet
subtracts 1. The body put in `Effect.third` comes from here.

**1. Body per family** (the fields after the target; each followed by `;`, the turn and the spell come after):
- 106: `-1;valor;10;;` with the value drawn from the buff (already ported).
- 79: `min;máx;terceiro;;`, with the three **raw** values of the effect line (`args[0..2]`), not the roll.
- 91 to 100, 107, 114, 165, 781, 782: `min;;;;` if the line's maximum is `-1` or the spell is 82 or 94; otherwise `min;máx;;;`
  (raw from the line).
- 108, 606, 607, 608, 609, 611: `mín;máx;máx;;`, with `mín = quantidade + acréscimo` and
  `máx = quantidade × faces + acréscimo` from the data line (minimum and maximum of the die, not the roll range:
  for `3d0+0` the packet carries `3;0;0`). Without data: `0;0;0`.
- 788: `;máx;terceiro;;` (the body starts with one extra `;`, as the game does: `GIE788;alvo;;máx;terceiro;;turno;feitiço`).
  When the line's first value is 125, a separate packet `GIE108;alvo;máx;;;;(S-1);feitiço` goes out first, to the players.
- 950: `terceiro;;terceiro;;` (raw).
- the others: `valor;;;;` with the value drawn from the buff.

The packet's duration is `local_buff_turns`; that of the separate 788 packet is `S - 1`, with `S` the stored turn.

**2. Where it goes out.** The packet only goes out when there is a buff. In the dispatch:
- the time buffs (91 to 100 and 108 with turns, `put_over_time`) send the `GIE` now, without `GA`, like the game's buff with
  GA off and GIE on (checked on 91 and 108; the other 91 to 100 are not checked one by one);
- the attribute and characteristic-theft buffs use the drawn value.
The PA and PM losses and gains (101, 127, 111, 128) stay on the default body.

**3. Pending items.**
1. Effects 79, 606 to 611, 788 and 950: the packet is assembled and tested, but the dispatch does not yet put a buff for them
   (`apply_effect` has no branch; the game puts a buff on these effects). They stay without `GIE` in play until the buff is ported
   (outside this spec).
2. The third value arrives only with the generator's new form: until then, `terceiro` is 0 and the packets for 79, 788 and
   950 come out with zero.
3. 788 packet with 125 (separate): it only goes out when the 788 buff exists (point 1).
4. The `GIE` of 91 to 100 with turns uses the line's data (`min`, `máx`), not the roll: it matches the game, but there is
   no test against the client.

## R8-S — Who calls the formulas in `fight/`: critical, `points_lost` and heal

This section covers the callers in `fight/` (critical roll and spell failure, call to
`points_lost`, application of the heal and the heal's `effect_value`). The limits of `may_cast_at`, in `gie_packet`, are unchanged,
in the `Hero` nor in the AI.

**1. Critical rate: order on the spell path.** The order "rate less than 2 before
taking out the critical bonus (effect 115)" exists only on the weapon path. The spell path
has no "less than 2" check: it only tests rate 0, then applies the critical modifier. For a character, the
modifier takes out bonus 115, takes out the class modifier (spell effect 287), divides by `ln(agilidade + 12)` with
the factor 2,9901 and returns at least 2. For a monster, the modifier is the default: the rate is the spell's.
- `critical_hit` follows this order: it tests 0 on the raw rate, takes out 115, divides by the agility and sets minimum 2. The test:
  rate 1 becomes 2 (the game gives 1 in 2 chances, the minimum of 2 applies).
- Not implemented: the class modifier 287, which depends on item data per class.
- The "less than 2 before" check is left for when there is a weapon path; today there is no melee attack in `fight/`
  (see item 3).

**2. `points_lost`: dodge and maximum.** The game reads:
- the caster's dodge with the base only, with wisdom and the losses that the effect reading applies;
- the target's dodge with base plus buffs.
The call passes `effect(dodge)` for both, with the caster's base and the target's total (base plus buffs), as the game does.
The raw value without wisdom or losses is not used.
- The monster's maximum PA/PM is the sheet's PA/PM: the monster's `max_ap` / `max_mp` is the same number (the sheet).
  No change for monsters.
- Open: for a character the game reads the base PA through effect 111; the code uses `max_ap`, which comes from the session (`hero.ap`).
  It is not verified that the two numbers are always equal. There is no "is monster" field in `Fighter`; creating one only for
  this is left to whoever owns the structure.
- Open, not implemented here: the game uses the target's total PA as its current points
  (base plus buffs), and not the PA left over in the turn. The PA left over is stored in the fight state (`curFighterPa`).
  `points_taken` uses the PA left over. Changing that changes the chance of every PA loss; it is left for a later decision.

**3. Heal without data and melee.**
- The game: if the `args` has fewer than 6 fields, the base heal is **1**; with the sixth field, it is that field's roll. The code
  `HEAL_EFFECT` uses `effect.min` when the line has no data (`spells::draw`).
  **Not implemented.** The rule breaks at least seven heal tests that use lines `108,min,max`
  without the sixth field. The production data (written by the table generator, outside the repository) was not read. If the production heal line
  does not have the sixth field, every real heal would fall to 1. The rule comes in only after the generator writes the
  sixth field in each line 108 (see §5). Blocked by the data.
- Melee: the game does not heal when the attack is melee. `fight/` has no melee attack path: every cast,
  including monster spell 7, goes through the spell path (`false` in the game). The rule
  cannot trigger; the parameter is not created.
- Not implemented: spell 441 does not heal in the game. The heal application does not know it today; it is left for a later version
  that deals with the spell ids in the heal.

## R8-Y — Chance of losing PA/PM: the target's total, not what was left in the turn

This closes the `points_lost` divergence listed under R8-S.

**1. Confirmation.** The game calculates, for each point, `pts = PA do alvo − perdidos` (in the case of PM, the target's PM). The target's PA
is the total: base plus buffs, through the PA effect; PM does the same with the PM effect. The number does not drop with the turn's PA
spending: the total stays the same. `points_taken` passed what was left in the turn (`t.ap` or `t.mp`), and this
number drops with each spending. Using the leftover points, for PA and for PM, is not the game's rule.

**2. What changed.** Only the `pts` value of the calculation. The target's total becomes:
- PA: the sheet (`max_ap`, with the items) plus the PA buffs, `buff_points(alvo, false)`;
- PM: the sheet (`max_mp`) plus the PM buffs, `buff_points(alvo, true)`.
This is the same number the turn starts with, and it follows buffs created later in the turn.

It did not change:
- the maximum (`ptsMax`), which remains `max_ap` / `max_mp`;
- the final cap of the result, which remains what the target has now (`t.ap` / `t.mp`). This cap is not the game's:
  it only prevents taking more points than the target has at the moment, which `take_points` already does with zero.

**3. Tests.**
- Target with 1 PA in the turn and 6 total. The chance per point is that of a full target (50 percent, with both
  dodges at 1); reading only the 1 PA left over would give about 8 percent, which this rule rejects.
- The existing tests use the target with full PA, where the total and what is left are equal; so they do not change.
  What the tests assert about the dodge with wisdom still holds.

**4. Open.**
- The doc comment of `formulas::points_lost` still says that `left` is "the target's points now"; the parameter receives the total.
  Fixing the comment is left to the owner of `formulas.rs`.
- Open: the character's `ptsMax`, which is left to the caller: the game reads the base PA through effect 111,
  and the code uses `max_ap`. It is not changed here.

## R9-CAP — Cap of PA/PM lost: no cut by the points the target has now

**1. What the game does.** For each point of the removal, the game rolls whether the target loses a point. The chance uses the target's total PA
(or PM), with the buffs (as in R8-Y), and the dodges of both sides. The game counts the points lost
at the end of the loop and does not compare this number with the PA or PM the target has at that moment. The whole number goes to the
removal buff (for the effect's turns) and to the loss message.

**2. Cut.** The game does not cut the result at the points left in the turn: a target with 1 PA left out of a total of 6 loses the number the roll gives, 2 or 3 included.

**3. Current behaviour.**
- `points_taken` returns the roll's result, without a cut; the loss message (101 or 127), the buff and the value of the
  partial dodge use that number.
- The current PA or PM still does not go below zero (`take_points`). This is the implementation of the turn's counter, not a removal rule:
  the lost number goes whole to the buff, and the counter only stops at zero.

**4. Research in community sources.** A community combat guide (article "Les bases du combat") talks about
wisdom, which increases the chance of dodging PA and PM losses, and says that PA can vary with spells. It does not say
whether the loss is limited to the turn's PA. So the game's rule (the reference code) applies, with no divergence noted.

**5. Tests.**
- Target with 1 PA in the turn and a total of 6, removal of 3 points, equal dodges. With some seed the roll gives 2 or
  more points lost; a cut at 1 point would be wrong.
- The existing tests still hold; none asserted the cut.

**6. Open.**
- Does the game take from the turn's PA, right away, what the PA removal takes? Not checked here. `take_points` takes
  it right away; the reference passage that applies the PA removal to the turn's counter was not found with certainty. It stays open,
  outside this section: it is not the cap.
- The doc comment of `formulas::points_lost` still cites the "PA agora" wording; its owner is `formulas.rs`.

## R9-OURS — Effect 788 with life and negative gain

The open items 1 and 2 of the effect 788 section of spec 43 are covered here.

**1. Life above the maximum.** The reference code writes life with `setPdv(pdv + ganho)`, and this
method cuts at `min(vida máxima, pdv)`. The cut by the maximum life is, therefore, the game's, and it stays as it is: the server
continues to cap life at the maximum. The life packet (`GA;110`) is sent with the whole gain, even when life is already full,
and the characteristic's accumulation goes up by the whole gain.

**2. Negative gain.** A negative gain (damage turned into heal by the 79 before the 788) is not cut at the cap
(the game's condition is only `ganho > teto`), and if it is different from zero it enters the normal flow. So the game:
- adds the negative gain to the characteristic's accumulation (the total drops);
- on life (125): takes this value from life and sends `GA;110` with the negative number;
- on the other characteristics: puts the 5-turn buff with the negative value and sends `GA;7` with it.
Only a gain of exactly zero does nothing.

**3. Research in community sources.** No text was found describing effect 788 (chatimento) with these cases.
The reference code applies, with no divergence noted.

**4. Tests.**
- Negative life gain (a 79 turned the damage into heal before the 788): life drops by the value and the accumulation drops
  the same way.
- Life at the maximum: the life packet carries the whole gain (5), not the value cut at the missing life (2). Life stays at 50 (the cap of `setPdv`),
  and the accumulation stays 5.
- Full life with gain: the `GA;110` packet goes out with the whole gain.

**5. Open.**
- Does the game check death after a negative gain that brings life to zero? The reference code, in this passage,
  only adds; who handles death afterwards is not confirmed. The code does not handle it at this point either.

## TK1 — Tackling while walking: chance, roll and loss

The chance is that of `formulas::tackle_chance`, unchanged: `300 × (agilidade do que tacla + 25) / (agilidade do que tacla +
agilidade do alvo + 50) − 100`, with divisor 0 swapped for 1, and both agilities are the totals. The game checks the chance
once per enemy neighbour of the exit cell, in the order `b`, `d`, `f`, `h`.

The roll is from 0 to 99 (uniform). The tackle happens when the roll is greater than the chance. The game's roll does not have
a seed; the code takes the number from a fight seed, the action number and a constant of the tackle. The loss, when
the tackle happens, is `PA × chance / 100` (integer division that cuts to zero, taken unsigned), and the PM goes to zero.

Details and open items: spec 47, §16 to §18. Community sources describe a fixed loss without a roll; the code
rolls, and the code is followed (open item 1 of spec 47 §18).

Tests: in `crates/game-server/src/fight/` (walking), see 47 §19.
