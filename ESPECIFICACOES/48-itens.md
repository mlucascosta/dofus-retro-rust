# 48. Items: model, equipping, conditions and sets

This document describes what an item is for the server, the rules for equipping it, the language of the equipment conditions and the
set bonuses (panoplies). The protocol list (`OM`, `Od`, `Ow`, `As`) is in spec 17 §3; here are the
rules. Everything is a game rule; what the game decides by lot does not appear, because equipping draws nothing.

## 1. What an item is

**Model** (the item's sheet in the game): number, type, level, weight (pods), NPC sale price, base effects text,
set number (or none), conditions text (or empty) and, for weapons, the two-handed information. The name is not
on the server: it belongs to the client's data pack.

**Object** (the piece a character carries): own number, model, quantity, position (`-1` in the bag, or the number of the
position where it is worn) and effects text with the values already drawn. The drawn values stay on the object; the model
only keeps the range. The server adds to the character the object's effects text, not the model's.

**Effects that give a characteristic** (id in hexadecimal in the text, in decimal here): life 110, AP 111, critical 115,
range 117, strength 118, agility 119, luck 123, wisdom 124, vitality 125, intelligence 126, MP 128, initiative
174, prospecting 176. Each entry of the text is `id#a#b#c#dado`; the value is the fourth field when it is not zero, otherwise the
second. Other effects (damage, weapons, weapon data, texts) do not change the sheet.

**Positions**: 0 amulet, 1 weapon, 2 and 4 rings, 3 belt, 5 boots, 6 hat, 7 cloak, 8 pet, 9 to 14 dofus, 15 shield,
16 mount. Positions 35 to 48 are the item bar (consumables); what is in them does not add characteristics.
Each item type accepts certain positions (weapon and tool: 1; ring: 2 or 4; dofus: 9 to 14; and so on).

## 2. Equipping rules (`OM<objeto>|<posição>`)

Order in which the game checks; the first one that fails ends it:

1. The object must belong to the character and the character must not be in a trade; in a fight, only while the fight has not started
   (the placement phase still allows it).
2. The position must be one the type accepts (or `-1`, to remove). If not, nothing happens.
3. **Conditions**: the model's conditions text must be true for the character (§3). If it is not, the game warns with the
   message `Im119|44;<modelo>` and changes nothing. The game also checks this when removing (position `-1`); as the conditions text of an
   item the character already wears may have stopped being true, removing such an item is refused in the same
   way. (Pending item 2.)
4. **Two hands**: with a shield worn, a two-handed weapon is not equipped; with a two-handed weapon worn, a shield is not equipped.
   In both cases the game removes the already-worn piece that gets in the way, warns with `Im119|44` and does not equip the new one.
5. **Level**: the model's level cannot exceed the character's; if it does, the game answers `OAEL`.
6. **One of each**: a set item, or a dofus, cannot be equipped if an object of the same model is already worn
   (in any position). The game silently ignores the request.
7. If there was an object in the position, it goes back to the bag (the server sends its `OM` with an empty position) and the new one is equipped.
   Then the server sends `As` and `Ow`.

State: rules 1 to 7 are in the server. Rule 1: the fight's placement still allows equipping and removing; a fight already started
and an open trade change nothing. Before, the server answered with the `OM` of the previous position when it refused
(wrong position or level); the game does not answer like that, so now the wrong position gets no answer and the level answers
`OAEL`. The rules file sits next to the item table (`itens-regras.txt`); without it no model has a set,
two hands or a condition.

## 3. Condition language

The text is an expression, with no spaces that matter (line breaks at the end are ignored). The game replaces `&` with "e" (and),
`|` with "ou" (or), `=` and `~` with "igual" (equal), `!` with "diferente" (different), and leaves `<` and `>` as they are; parentheses group. The precedence
is the usual one: comparison, then "e", then "ou". The result must be true/false; text that does not parse leaves the
condition as not satisfied.

Shortcuts that apply to the whole text, checked in this order by the presence of the letters: `BI` (the item is not equippable):
never true; `Sc` (the item only works by script): always true; `Pg` (alignment gifts): never true.

Variables an item uses (the ones this iteration knows):

| Letters | Value |
|---|---|
| `PL` | character's level |
| `PK` | kamas |
| `PG` | class (1 to 12) |
| `PS` | gender (0 or 1) |
| `PZ` | signature (always 1) |
| `Ps`, `Pa`, `PP` | alignment, alignment level, grade (the server does not keep it: 0) |
| `CS CV CW CC CA CI` | total characteristic (base + items): strength, vitality, wisdom, luck, agility, intelligence |
| `Cs Cv Cw Cc Ca Ci` | base characteristic (the server does not keep the base: 0) |
| `PO` | `PO=<modelo>`: the character has the model in the bag or worn; `PO!<modelo>`: does not have it |
| `Pj` | `Pj=<ofício>`: the character has the trade |
| `JL` | `JL<ofício>` compared with `<` or `>`: the trade's level on the character; 0 when it does not know it |
| `Qa`, `QE`, `QT` | `==<missão>` or `!=<missão>`; quest state (never had it, in progress, completed), exact table in spec 41 §26 |

A variable the server does not know leaves the condition as not satisfied. Pending items: `PB` (subarea), `SI` (map), `PJ`,
`PN`, `JOB`, `RA`, `RO`, `PX`, `PR`, `PW`, `CM`, `MA`, `Mph`, `Ti`, `Ce` (they need state the
server does not have yet). `PO` with `&` or `|` follows the same comparison rule: has = the number equal to itself.

## 4. Sets (panoplies)

A set has a number, a list of models and a list of bonuses. The bonus is a text `grupo;grupo;...` where each group is
`efeito:valor,efeito:valor` (effect in decimal, the same id as in §1). The first group applies for 2 worn pieces, the second
for 3, and so on; with 1 piece the bonus is empty; more pieces than groups gives an empty bonus. The game counts the set's
pieces worn and adds the bonus once per set, together with the objects' characteristics: it enters the sheet (`As`),
the pods (strength) and the fights. Positions 35 to 48 do not count for the characteristic, but they count in the piece count.
The server reads `conjuntos.txt` next to the item table; the count is made when assembling the sheet, so it applies everywhere
that the sheet and the fights use. The `OS` information (the set window) is in §7.

## 5. Data

`itens-regras.txt` (one line per model that has a set, two hands or a condition): `modelo:conjunto:duasmaos:condições`,
set `0` when there is none, two hands `0` or `1`, conditions as in the game, without line breaks (the last field can have `:`).
`conjuntos.txt` (one line per set): `conjunto:modelo,modelo:bônus`. The importer writes both (`--only items`); the
repository only keeps the format.

## 6. Pending items

1. Conditions that need state that does not exist yet (§3).
2. Whether removing an item whose condition has stopped being true should be refused: the game does it, but it is a side effect; it stays as in the game.
3. The set text in the object list (the `OS` window is in §7).
4. Class items (sets 81 to 92: spell bonus) and those of the obvijevans, pets and mounts: outside this iteration.
5. Forgemagic (runes): in §8; pending items at its end.
6. Divergence with the community: no source was found to check the order of the rules of §2.

## 7. Set window (`OS`)

The game sends `OS` to the client for each set whose pieces change. Form: `OS+<conjunto>|<modelos vestidos>|<bônus>`
when there is at least one worn piece, or `OS-<conjunto>` when none is left. The worn models are those of the
set, in the order the set lists them, separated by `;`, only the ones the character has worn (a position
other than the bag). The bonus is that of the number of worn pieces (§4), each effect written `efeito#valor#0#0` with effect and
value in hexadecimal, separated by a comma; with only one piece (or more pieces than groups) the bonus is empty (the packet
ends in `|`). A negative value comes out in 32-bit two's complement (`fffffffd` for -3). Repeated effects in the same
group add up.

When it is sent:
- When putting an object of a set on or taking it off (`OM`): after the `OM` and the sheet, the `OS` of the set of the moved object. If the
  object put another out of the position, the `OS` of the set of the one that came out comes right after its `OM` (before the `OM` of the
  new one). An object without a set generates no `OS`.
- On entering the game (map): an `OS+` for each set that has at least one worn piece, in number order, after
  the sheet and the pods and before the trade information. A set with no worn piece generates nothing.

Pending items of this section: the order of the effects within the bonus (the game uses a map with no guaranteed order; we write in
increasing effect order).

## 8. Forgemagic (magic workshop, runes)

**Data.** `runas.txt` next to the item table (the importer writes it with `--only items`, from the rune table):
one line per rune model, `modelo:peso:bônus`. The weight is decimal (the lightest rune of each characteristic is worth
the weight of one unit of that characteristic); the bonus is how much the rune adds. The rune's characteristic is the first effect of the
effects text of the rune's model (hexadecimal); 112 counts as 121 (damage). "The base rune" of a characteristic is the one with the
lowest weight among those that have it.

**Magic workshops** (by the skill number): 1, 113, 115 to 120 and 163 to 169. The trade accepts only its own item types:
trade 62 types 10 and 11; 63 types 1 and 9; 64 types 16, 17 and 81 (backpack); 43 type 5; 44 type 6; 45 type 7; 46 type
8; 47 type 19; 48 type 2; 49 type 3; 50 type 4. In the window the game looks for an object of the trade's type, a rune (type 78),
a potion (type 26) and the signature rune (model 7508); without an object, or without a rune nor a potion, the window is closed. Object
that carries any negative characteristic (ids 101, 116, 127, 145, 152 to 157, 159, 162, 163, 168, 169, 171, 175, 177,
179, 215 to 219, 245 to 249, 255 to 259) cannot be forged now. The potion does nothing.

**Calculations** (values in `f32`, the game's byte cuts apply: a result of `ceil` becomes an integer and then a byte with
wrap-around; negative becomes 0). For the rune of weight `P` and bonus `B` (the game's rune "r"):
- Original effect: the object's model line with the rune's characteristic (`id#a#b#c#XdY+Z`, minimum `X+Z`, maximum `X*Y+Z`).
  Without it, it is the exotic case (minimum 0, maximum 1). Current `j`: the object's value in that characteristic, 0 if it has none.
- `PWRrune = P/B`; `PWRatual = j*PWRrune`; `PWRmax = máx*PWRrune`.
- `PWRGmin`/`PWRGmax`: sum, over the original effects that have a base rune, of the base rune's weight times the minimum/maximum.
  `PWRGatual`: sum, over the object's current characteristics (minus 985, 987 and 988) that have a base rune, of base weight times
  the value. `PWRexotico`: sum, over the current ones that do not exist in the original, of the same (weight 1 if there is no base rune).
- `EstadoJet = 0` if max−min <= 0, otherwise `(((j+B)-mín)*100)/(máx-mín)` in integer division; minimum 60.
  `EstadoObjeto = 0` if `PWRGmax-PWRGmin <= 0`, otherwise `ceil((PWRGatual-PWRGmin)*100/(PWRGmax-PWRGmin))`; minimum 15.
  The game's factor for `j/máx` is an integer division of `short` (it is only 1 when `j >= máx`). When the original effect
  of the rune's characteristic has maximum 0, this division overflows and the forging stops: the object does not change.
- Three cases: exotic (no original effect), "above the maximum" (`PWRatual+P > PWRmax` and `< 101`) and normal. Each has
  factors (jet/object 47/50, 40/54 if `P<50` in the exotic, 60/54 in the above-the-maximum; level 5), adjustments of `EstadoJet`
  (150, 300, 200 according to `j/máx` and `P<=3`) and cuts (minimum critical success 15 in the normal; 25/25/50 and 1/22/77 in the above
  the maximum; 1/0/99 for `P>50` in the exotic; 0/0/100 if `PWRexotico >= 101`). In all, `PWRatual+P > PWRmax` and `>= 101`
  gives 0/0/100. The exact numbers are in the code `forgemagic::chances`, with a test for each branch.
- Roll: a list with `crítico` times 0, `neutro` times 1 and `falha` times 2, one element at random.

**Results.** Critical success (0): 1 rune comes out of the window; the object gains `B` in the characteristic (creates it if it did not have it); XP
`xpfm(nível do objeto, floor(P))` times the trade rate; the well does not change; the new object has a new number. Neutral (1):
same XP; if the object only has this characteristic (or none) it "cancels" (it neither loses nor gains), otherwise it loses points of
other characteristics (loop below) and gains `B`; message `Im0194`. Failure (2): loses points by the same loop, without gaining
nor XP; message `Im0117`.
- Well: `puit` of the object; `perda = P`; if `puit > 0`: `puit = round(puit - perda)`; if `puit < 0`: `perda = -puit`, `puit = 0`;
  if `puit > 0` still: `puit = round(puit - perda)` again (the game subtracts twice). Attention: when the well covers
  the weight, `perda` remains `P` (the well does not reduce it). In results 1 (without cancelling) and 2 the new object's well is
  `-ceil(perda que sobrou do laço)` cut at 0, which erases the value calculated above; only in the cancelled neutral and in the critical
  the new well is the calculated one (critical: the old one). The game keeps the well on the object. The server writes the same number in the
  item record, version 2, as i32 after the effects (spec 49). A record of version 1 enters with well 0. Well 0
  or less is not kept in the list.
- Loss loop: while `perda > 0` and the list is not empty, pick at random one characteristic from the list (the "high" one if
  there is one: they do not exist in the original or go over the maximum; otherwise the "low" one; only those that have a rune, without the one of the rune itself
  in the neutral) and, with its base rune (`PWRJet = peso*bônus`): in the neutral it draws 1 to 100 against `quebra = round(10 + P*k/PWRJet)`
  (k = 20 if `P>50`, 50 if `10<=P<=50`, 100 below), and if it passes, the characteristic leaves the list until the end; in the failure (and
  in the neutral, when it did not pass) it loses `sorteio(1, ceil(perda/PWRJet))`, `perda -= (PWRGjet - peso*novoValor)`, and if the
  value went below 0, `perda += -velho*peso`. A value <= 0 disappears from the object.
- The worked object leaves. The result (new text, quantity 1) returns to the window with the rune that was left. If the bag already has an
  unworn object of the same model and the same effects text, the quantity adds to it, the number is that object's
  and its well does not change. Without that object, a new one enters, with a new number, and the calculated well stays on it.

**Messages** (checked in the game): success `EmKO+<novo>|1|<modelo>|<efeitos>`, `IO<personagem>|+<modelo>`, `EcK;<modelo>`,
`EMKO+<novo>|1`, and `EMKO+<runa>|<resto>` if something was left; neutral and failure: `Im0194`/`Im0117`, `EmKO+...`, `IO...|-<modelo>`,
`EMKO-<velho>|1`, `EMKO+<novo>|1`, `EMKO+<runa>|<resto>` or `EMKO-<runa>`.
The neutral result gains the same XP as the critical and does not send a trade packet (`JX`, `JN`, `JS`, `JO`); the critical sends it.

**Workshops in the trade list** (`JS`): skill 1 of trade 43; 113 of 44; 116 of 45; 117 of 46; 115 of 47; 118 of 48;
119 of 49; 120 of 50; 163 and 164 of 62; 169 and 168 of 63; 165, 166 and 167 of 64; each one with 3 places and the trade's level
as the chance (`3;0;0;nível`). The server opens the magic workshop window with the skill and the known trade, and the
`EK` (with the half-second wait of §18 of spec 45) makes this section's calculation.

**§8 pending items:** in the critical the game does not send `EMKO-` for the old object; signature (7508) and potion; the `getEffect` calculations with dodge and wisdom; the order of the effects in the new text; the warning text "fraqueza".

Divergence with the community (§8): the public descriptions of forgemagic speak of chance by total weight and object state in
their own tables; no source was found that reproduces the calculations above. We follow the reference game; check in the game later.

## 9. New object: drawing the values (jet)

When the game creates an object from the model (combat drop, trade, purchase from an NPC shop, mission or NPC delivery,
administration command), it does not copy the model's effects text: each entry of the model's text
(`id#mín#máx#c#dado`, separated by commas, id, mín and máx in hexadecimal) is read and becomes a value on the new object. One
creation draws only once; the whole stack (quantity) shares the same values.

**What it draws.** Every entry whose id is not a weapon effect. Weapon effects (ids 91 to 101 and 108: damage, life steal,
heal) are not drawn as characteristic: they stay on the object as an effect, with min, max and the model's dice, in the format
`id#mín#máx#0#dado`. Ids 110, 139, 605 and 614 do both things: they stay as
effect (in the same way) and also draw a value. Within the draw, id 112 counts as 121 (damage).

**The draw.** The fifth field is the dice `NdF+S`: it adds `N` uniform draws from 1 to `F`, plus `S`. Special case: `F = 0` and
`S = 0` draws uniformly from 0 to `N`; `0d0+S` gives exactly `S`. If the field is missing or does not have the form `NdF+S`, the value is 1
when the text is too short (missing field) and -1 when a number does not read (and then the value is discarded).
**Perfect option** (administration command with `MAX`): instead of drawing, the value is the maximum of the
entry (third field); if the maximum is 0, it is the minimum (second field); if it does not read, it goes back to the draw. The draw is always
over the same choices, with the same weights of the dice; the seed is the server's.

**Joining values.** The value enters the object's characteristic map adding to what there already is for the same id. A value
that ends up less than or equal to 0 does not enter (if the id did not exist yet) or erases the id (if the sum gives 0 or less). That is why
negative characteristics drawn for a new id disappear.

**New object's text** (as the game writes it): first the effects (weapon ones, and 110/139/605/614) as
`id#mín#máx#0#dado`; then each drawn characteristic as `id#valor#0#0#0d0+valor` (id and value in hexadecimal, value in
decimal in the dice; for id 615 it is `id#0#0#valor`), in the order the game's map walks them (by bucket: id modulo the
table size, 16 and doubled when it goes over 75% full, ties in insertion order). Weapons (types 1 to 8) with entry
812 also keep the text `32c#valor#0#0#0#valor` of the minimum value (resistance).
A model without effects gives an empty text.

**Stacking.** The new object enters the bag and joins an object in the bag (not worn) with the same model and the same
effects text; otherwise it stays as a new object. The game compares the drawn characteristics, which gives the same result.

**Out of this iteration (pending items).** The types that the game treats separately keep the model's base text, without a draw:
mascot (18), mount certificate (97), kennel certificate (77), soul stone (83 and 85), creation object (93),
living object (113), incarnation weapons, IA certificates 110 to 121 and quest items of type 24; the "mimibiote". The spells
of class items (sets 81 to 92) also keep the model's text, without a draw, including in the perfect option.
Mascots and mounts will be created by another function. Incarnation weapons, IA certificates 110 to 121 and the mimibiote do not have a
number in this spec.
Divergence with the community: the public pages speak of "jet between min and max" for each characteristic; the game draws the
die, which almost always gives the same range, but with the sum of dice when `N > 1`. We follow the game.

## 10. The single creation function and who calls it

There is one function only (`items::roll_effects`, pure, and `Inventories::create`, which stores the object) and every creation path uses it: combat drop, trade result, purchase from NPC, delivery by dialog
(NPC/mission) and the `ITEM` command. The `jp`/`MAX` values of the command become the perfect option. The other creations (resource
gathering, which come without effects) still have no draw because the model has no entries. The seed of each creation is the
server clock mixed with the next object number.
- Changed relative to §1: the object now is born with the drawn values, no longer with the model's text; the addition to the
  character still reads the object's text.
- Changed in stacking: the object with effects also joins the equal one (before, each unit was an object).

## 11. Pending items of the creation

1. The special types of §9 still without a number: incarnation weapons, IA certificates 110 to 121 and the mimibiote. Sets 81 to 92 keep the model's text.
2. The resistance text (812) only applies to weapons. The lost fight spends one and, at zero, the weapon disappears (spec 41 §15).
3. Exact order of the game's map for many effects with high ids: we follow the bucket rule of §9.
4. Negative drawn values become nothing (as the game does); there is no error notice for a malformed die here.

## 12. Dated certificate and incarnation weapon (T270)

- **Class double certificate (models 10289 to 10300 and 6653, type 24).** The new object has no characteristic at all, only the creation date text:
  `325#<ano>#<mês*100+dia>#<hora*100+minuto>`, all in hexadecimal, with the month counted from 0, on the server clock in
  UTC (`item_roll::new_effects`). The rest of type 24 keeps the model's text.
- **Incarnation weapon (models 9544 to 9548, 10125 to 10127 and 10133).** It is drawn as a common weapon, and the incarnation level text,
  `3c2#3c2#0#1` (level 1), enters after the effects that stay (weapon and resistance) and before the
  drawn characteristics. The reference also keeps a second counter (1000, without text): it has no text, it does not enter.
- **Who calls it:** `Inventories::create`, the single creation function (§10), passes the model and the clock.
- **Stays out:** soul stone. The mount certificate won in combat received its own mount in T294 (spec 52 §5.2); the object actions table runs in `OU` since T286 (spec 46 §33).
- **Tests:** certificate date (year, month from 0, day, hour), only type 24, and the order of the incarnation weapon text.

