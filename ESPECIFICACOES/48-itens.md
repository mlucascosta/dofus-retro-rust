# 48. Items: model, equipping, conditions and sets

This document describes what an item is for the server, the rules for equipping it, the language of the equipment
conditions, and the set bonuses (panoplies). The protocol list (`OM`, `Od`, `Ow`, `As`) is in spec 17 §3; here are the
rules. Everything is a game rule. What the game decides by lot does not appear here, because equipping draws nothing.

## 1. What an item is

**Model** (the item's sheet in the game): number, type, level, weight (pods), NPC sale price, base effects text, set
number (or none), conditions text (or empty) and, for weapons, the two-handed information. The name is not on the server:
it belongs to the client's data pack.

**Object** (the piece a character carries): own number, model, quantity, position (`-1` in the bag, or the number of the
position where it is worn), and effects text with the values already drawn. The drawn values stay on the object; the
model only keeps the range. The server adds to the character the object's effects text, not the model's.

**Effects that give a characteristic** (id in hexadecimal in the text, in decimal here): life 110, AP 111, critical 115,
range 117, strength 118, agility 119, luck 123, wisdom 124, vitality 125, intelligence 126, MP 128, initiative 174,
prospecting 176. Each entry of the text is `id#a#b#c#dado`. The value is the fourth field when it is not zero, otherwise
the second. Other effects (damage, weapons, weapon data, texts) do not change the sheet.

**Positions**: 0 amulet, 1 weapon, 2 and 4 rings, 3 belt, 5 boots, 6 hat, 7 cloak, 8 pet, 9 to 14 dofus, 15 shield,
16 mount. Positions 35 to 48 are the item bar (consumables); what is in them does not add characteristics. Each item type
accepts certain positions (weapon and tool: 1; ring: 2 or 4; dofus: 9 to 14; and so on).

## 2. Equipping rules (`OM<objeto>|<posição>`)

The game checks in this order; the first check that fails ends it:

1. The object must belong to the character, and the character must not be in a trade. In a fight, equipping and removing
   are allowed only while the fight has not started (the placement phase still allows them). A started fight and an open
   trade allow nothing.
2. The position must be one the type accepts (or `-1`, to remove). If not, nothing happens and there is no answer.
3. **Conditions**: the model's conditions text must be true for the character (§3). If it is not, the game warns with the
   message `Im119|44;<modelo>` and changes nothing. The game also checks this when removing (position `-1`). The conditions
   text of an item the character already wears may have stopped being true; removing such an item is refused in the same
   way (§6, item 2).
4. **Two hands**: with a shield worn, a two-handed weapon is not equipped; with a two-handed weapon worn, a shield is not
   equipped. In both cases the game removes the already-worn piece that gets in the way, warns with `Im119|44`, and does
   not equip the new one.
5. **Level**: the model's level cannot exceed the character's. If it does, the game answers `OAEL`.
6. **One of each**: a set item, or a dofus, cannot be equipped if an object of the same model is already worn (in any
   position). The game silently ignores the request.
7. If there was an object in the position, it goes back to the bag (the server sends its `OM` with an empty position),
   and the new one is equipped. Then the server sends `As` and `Ow`.

The rules file sits next to the item table (`itens-regras.txt`). Without it, no model has a set, two hands, or a
condition.

## 3. Condition language

The text is an expression, with no spaces that matter (line breaks at the end are ignored). The game replaces `&` with
"e" (and), `|` with "ou" (or), `=` and `~` with "igual" (equal), and `!` with "diferente" (different), and leaves `<` and
`>` as they are. Parentheses group. The precedence is the usual one: comparison, then "e", then "ou". The result must be
true or false. Text that does not parse leaves the condition as not satisfied.

Shortcuts that apply to the whole text, checked in this order by the presence of the letters: `BI` (the item is not
equippable) is never true; `Sc` (the item works only by script) is always true; `Pg` (alignment gifts) is never true.

Variables an item uses (the ones this step knows):

| Letters | Value |
|---|---|
| `PL` | character's level |
| `PK` | kamas |
| `PG` | class (1 to 12) |
| `PS` | gender (0 or 1) |
| `PZ` | signature (always 1) |
| `Ps`, `Pa`, `PP` | alignment, alignment level, grade (the server does not keep them: 0) |
| `CS CV CW CC CA CI` | total characteristic (base + items): strength, vitality, wisdom, luck, agility, intelligence |
| `Cs Cv Cw Cc Ca Ci` | base characteristic (the server does not keep the base: 0) |
| `PO` | `PO=<modelo>`: the character has the model in the bag or worn; `PO!<modelo>`: does not have it |
| `Pj` | `Pj=<ofício>`: the character has the trade |
| `JL` | `JL<ofício>` compared with `<` or `>`: the trade's level on the character; 0 when it does not know the trade |
| `Qa`, `QE`, `QT` | `==<missão>` or `!=<missão>`; quest state (never had it, in progress, completed); the exact table is in spec 41 §26 |

A variable the server does not know leaves the condition as not satisfied. The variables `PB` (subarea), `SI` (map), `PJ`,
`PN`, `JOB`, `RA`, `RO`, `PX`, `PR`, `PW`, `CM`, `MA`, `Mph`, `Ti` and `Ce` are pending (§6, item 1). `PO` with `&` or `|`
follows the same comparison rule: has = the number equal to itself.

## 4. Sets (panoplies)

A set has a number, a list of models, and a list of bonuses. The bonus is a text `grupo;grupo;...`, where each group is
`efeito:valor,efeito:valor` (effect in decimal, the same id as in §1). The first group applies for 2 worn pieces, the
second for 3, and so on. With 1 piece, the bonus is empty. More pieces than groups give an empty bonus.

The game counts the set's pieces worn and adds the bonus once per set, together with the objects' characteristics: it
enters the sheet (`As`), the pods (strength), and the fights. Positions 35 to 48 do not count for the characteristic, but
they count in the piece count. The server reads `conjuntos.txt` next to the item table. The count is made when the sheet
is assembled, so it applies everywhere that the sheet and the fights use. The set window (`OS`) is in §7.

## 5. Data

`itens-regras.txt` has one line per model that has a set, two hands, or a condition: `modelo:conjunto:duasmaos:condições`.
The set is `0` when there is none. Two hands is `0` or `1`. The conditions are as in the game, without line breaks; the
last field can contain `:`.

`conjuntos.txt` has one line per set: `conjunto:modelo,modelo:bônus`.

The importer writes both files (`--only items`). The repository keeps only the format.

## 6. Pending items

1. Conditions that need state the server does not have yet (§3).
2. Whether removing an item whose condition has stopped being true should be refused. The game does it; it is a side
   effect, and it stays as in the game.
3. The set text in the object list. The `OS` window is in §7.
4. Class items (sets 81 to 92: spell bonus), and those of the obvijevans, pets and mounts: outside this step.
5. Forgemagic (runes): see §8, and the pending items at its end.
6. The order of the checks in §2 is not confirmed by any community source.

## 7. Set window (`OS`)

The game sends `OS` to the client for each set whose pieces change. The form is `OS+<conjunto>|<modelos vestidos>|<bônus>`
when there is at least one worn piece, or `OS-<conjunto>` when none is left. The worn models are those of the set, in the
order the set lists them, separated by `;`, and only the ones the character has worn (a position other than the bag). The
bonus is that of the number of worn pieces (§4). Each effect is written `efeito#valor#0#0`, with effect and value in
hexadecimal, separated by a comma. With only one piece (or more pieces than groups), the bonus is empty, and the packet
ends in `|`. A negative value comes out in 32-bit two's complement (`fffffffd` for -3). Repeated effects in the same group
add up.

When it is sent:

- When an object of a set is put on or taken off (`OM`): after the `OM` and the sheet, the `OS` of the set of the moved
  object. If the object put on pushed another out of the position, the `OS` of the set of the one that came out follows
  right after its `OM`, before the `OM` of the new one. An object without a set generates no `OS`.
- On entering the game (map): an `OS+` for each set that has at least one worn piece, in number order, after the sheet and
  the pods, and before the trade information. A set with no worn piece generates nothing.

Pending: the order of the effects within the bonus. The game uses a map with no guaranteed order; this specification
writes them in increasing effect order.

## 8. Forgemagic (magic workshop, runes)

**Data.** `runas.txt` sits next to the item table. The importer writes it with `--only items`, from the rune table. It has
one line per rune model: `modelo:peso:bônus`. The weight is decimal (the lightest rune of each characteristic is worth the
weight of one unit of that characteristic). The bonus is how much the rune adds. The rune's characteristic is the first
effect of the effects text of the rune's model (hexadecimal); 112 counts as 121 (damage). "The base rune" of a
characteristic is the one with the lowest weight among those that have it.

**Magic workshops** (by the skill number): 1, 113, 115 to 120 and 163 to 169. The trade accepts only its own item types:
trade 62 types 10 and 11; 63 types 1 and 9; 64 types 16, 17 and 81 (backpack); 43 type 5; 44 type 6; 45 type 7; 46 type 8;
47 type 19; 48 type 2; 49 type 3; 50 type 4. In the window, the game looks for an object of the trade's type, a rune
(type 78), a potion (type 26), and the signature rune (model 7508). Without an object, or without a rune nor a potion,
the window is closed. An object that carries any negative characteristic (ids 101, 116, 127, 145, 152 to 157, 159, 162,
163, 168, 169, 171, 175, 177, 179, 215 to 219, 245 to 249, 255 to 259) cannot be forged. The potion does nothing.

**Calculations.** Values are in `f32`. The game's byte cuts apply: a result of `ceil` becomes an integer, then a byte with
wrap-around; a negative result becomes 0. For the rune of weight `P` and bonus `B` (the game's rune "r"):

- Original effect: the object's model line with the rune's characteristic (`id#a#b#c#XdY+Z`, minimum `X+Z`, maximum
  `X*Y+Z`). Without it, the case is exotic (minimum 0, maximum 1). Current `j`: the object's value in that characteristic,
  0 if it has none.
- `PWRrune = P/B`; `PWRatual = j*PWRrune`; `PWRmax = máx*PWRrune`.
- `PWRGmin` and `PWRGmax`: the sum, over the original effects that have a base rune, of the base rune's weight times the
  minimum and the maximum. `PWRGatual`: the sum, over the object's current characteristics (minus 985, 987 and 988) that
  have a base rune, of the base weight times the value. `PWRexotico`: the sum, over the current characteristics that do not
  exist in the original, of the same (weight 1 if there is no base rune).
- `EstadoJet = 0` if max − min <= 0; otherwise `(((j+B)-mín)*100)/(máx-mín)` in integer division; minimum 60.
  `EstadoObjeto = 0` if `PWRGmax-PWRGmin <= 0`; otherwise `ceil((PWRGatual-PWRGmin)*100/(PWRGmax-PWRGmin))`; minimum 15.
  The game's factor for `j/máx` is an integer division of `short`; it is 1 only when `j >= máx`. When the original effect of
  the rune's characteristic has maximum 0, this division overflows and the forging stops: the object does not change.
- Three cases: exotic (no original effect), "above the maximum" (`PWRatual+P > PWRmax` and `< 101`), and normal. Each has
  factors (jet/object 47/50; 40/54 if `P<50` in the exotic case; 60/54 in the above-the-maximum case; level 5), adjustments
  of `EstadoJet` (150, 300, 200 according to `j/máx` and `P<=3`), and cuts (minimum critical success 15 in the normal case;
  25/25/50 and 1/22/77 in the above-the-maximum case; 1/0/99 for `P>50` in the exotic case; 0/0/100 if `PWRexotico >= 101`).
  In all cases, `PWRatual+P > PWRmax` and `>= 101` gives 0/0/100. The exact numbers are in the code of the forging module
  (`forgemagic::chances`), with a test for each branch.
- Roll: a list with `crítico` times 0, `neutro` times 1, and `falha` times 2. One element is taken at random.

**Results.**

- Critical success (0): 1 rune comes out of the window. The object gains `B` in the characteristic (it creates the
  characteristic if the object did not have it). XP is `xpfm(nível do objeto, floor(P))` times the trade rate. The well does
  not change. The new object has a new number.
- Neutral (1): the same XP. If the object has only this characteristic (or none), it "cancels": it neither loses nor gains.
  Otherwise it loses points of other characteristics and gains `B`. Message `Im0194`.
- Failure (2): loses points by the same loop, without gaining anything and without XP. Message `Im0117`.

**Well.** The well (`puit`) is the object's forging counter.

- `perda = P`. If `puit > 0`: `puit = round(puit − perda)`. If `puit < 0`: `perda = −puit` and `puit = 0`. If `puit > 0`
  still, `puit = round(puit − perda)` again (the game subtracts twice).
- When the well covers the weight, `perda` remains `P`; the well does not reduce it.
- In results 1 (without cancelling) and 2, the new object's well is `−ceil(perda que sobrou do laço)`, cut at 0. This
  replaces the value calculated above. Only in the cancelled neutral and in the critical is the new well the calculated
  one (critical: the old one).
- The game keeps the well on the object. The server writes the same number in the item record, version 2, as an `i32`
  after the effects (spec 49). A version 1 record enters with well 0. A well of 0 or less is not kept in the list.

**Loss loop.** While `perda > 0` and the list is not empty:

- pick at random one characteristic from the list. The "high" ones are preferred if there are any: those that do not
  exist in the original, or go over the maximum. Otherwise the "low" ones. Only those that have a rune count, and in the
  neutral result the rune's own characteristic does not count;
- with its base rune (`PWRJet = peso*bônus`): in the neutral result, it draws 1 to 100 against
  `quebra = round(10 + P*k/PWRJet)`, where `k` is 20 if `P>50`, 50 if `10<=P<=50`, and 100 below. If the draw passes, the
  characteristic leaves the list until the end;
- in the failure, and in the neutral when the draw did not pass, the characteristic loses `sorteio(1, ceil(perda/PWRJet))`.
  Then `perda -= (PWRGjet - peso*novoValor)`. If the value went below 0, `perda += -velho*peso`. A value <= 0 disappears
  from the object.

**Output.** The worked object leaves. The result (new text, quantity 1) returns to the window with the rune that was left.
If the bag already has an unworn object of the same model and the same effects text, the quantity adds to it. The number
is that object's, and its well does not change. Without that object, a new one enters, with a new number, and the
calculated well stays on it.

**Messages.** Success: `EmKO+<novo>|1|<modelo>|<efeitos>`, `IO<personagem>|+<modelo>`, `EcK;<modelo>`, `EMKO+<novo>|1`, and
`EMKO+<runa>|<resto>` if something was left. Neutral and failure: `Im0194` or `Im0117`, `EmKO+...`, `IO...|-<modelo>`,
`EMKO-<velho>|1`, `EMKO+<novo>|1`, and `EMKO+<runa>|<resto>` or `EMKO-<runa>`.

The neutral result gains the same XP as the critical, and does not send a trade packet (`JX`, `JN`, `JS`, `JO`). The
critical sends it.

**Workshops in the trade list** (`JS`): skill 1 of trade 43; 113 of 44; 116 of 45; 117 of 46; 115 of 47; 118 of 48;
119 of 49; 120 of 50; 163 and 164 of 62; 169 and 168 of 63; 165, 166 and 167 of 64. Each has 3 places, and the trade's
level as the chance (`3;0;0;nível`). The server opens the magic workshop window with the skill and the known trade. The
`EK` (with the half-second wait of spec 45, §18) makes the calculation of this section.

**Pending items of this section:** in the critical, the game does not send `EMKO-` for the old object; the signature
(7508) and the potion; the `getEffect` calculations with dodge and wisdom; the order of the effects in the new text; the
text of the warning "fraqueza".

**Divergence with the community.** The public descriptions of forgemagic speak of a chance by total weight and object
state, in their own tables. No source reproduces the calculations above. The reference game is followed; to be checked in
the game later.

## 9. New object: drawing the values (jet)

When the game creates an object from the model (combat drop, trade, purchase from an NPC shop, mission or NPC delivery,
or an administration command), it does not copy the model's effects text. Each entry of the model's text
(`id#mín#máx#c#dado`, separated by commas, with id, mín and máx in hexadecimal) is read and becomes a value on the new
object. One creation draws only once; the whole stack (quantity) shares the same values.

**What it draws.** Every entry whose id is not a weapon effect. Weapon effects (ids 91 to 101 and 108: damage, life steal,
heal) are not drawn as characteristics. They stay on the object as an effect, with min, max and the model's dice, in the
format `id#mín#máx#0#dado`. Ids 110, 139, 605 and 614 do both things: they stay as an effect (in the same way), and they
also draw a value. Within the draw, id 112 counts as 121 (damage).

**The draw.** The fifth field is the dice `NdF+S`: it adds `N` uniform draws from 1 to `F`, plus `S`. Special case: `F = 0`
and `S = 0` draws uniformly from 0 to `N`; `0d0+S` gives exactly `S`. If the field is missing or does not have the form `NdF+S`, the value is 1
when the text is too short (missing field), and -1 when a number does not read; in that case the value is discarded.

**Perfect option** (administration command with `MAX`): instead of drawing, the value is the maximum of the entry (third
field). If the maximum is 0, it is the minimum (second field). If it does not read, it goes back to the draw. The draw is
always over the same choices, with the same weights of the dice. The seed is the server's.

**Joining values.** The value enters the object's characteristic map, adding to what there already is for the same id. A
value that ends up less than or equal to 0 does not enter (if the id did not exist yet), or erases the id (if the sum gives
0 or less). That is why negative characteristics drawn for a new id disappear.

**New object's text** (as the game writes it): first the effects (the weapon ones, and 110, 139, 605 and 614), as
`id#mín#máx#0#dado`. Then each drawn characteristic as `id#valor#0#0#0d0+valor` (id and value in hexadecimal, and the value
in decimal in the dice; for id 615 it is `id#0#0#valor`). The order is that of the game's map walk: by bucket (the id
modulo the table size; the table size is 16, and doubles when it goes over 75% full), with ties in insertion order.
Weapons (types 1 to 8) with entry 812 also keep the text `32c#valor#0#0#0#valor` of the minimum value (resistance). A model
without effects gives an empty text.

**Stacking.** The new object enters the bag and joins an object in the bag (not worn) with the same model and the same
effects text. Otherwise it stays a new object. The game compares the drawn characteristics, which gives the same result.

**Outside this step (pending).** The types that the game treats separately keep the model's base text, without a draw:
mascot (18), mount certificate (97), kennel certificate (77), soul stone (83 and 85), creation object (93), living object
(113), incarnation weapons, IA certificates 110 to 121, and quest items of type 24; and the "mimibiote". The spells of class
items (sets 81 to 92) also keep the model's text, without a draw, including in the perfect option. Mascots and mounts are
created by another function. Incarnation weapons, IA certificates 110 to 121, and the mimibiote have no number in this
specification.

Divergence with the community: the public pages speak of a "jet between min and max" for each characteristic. The game
draws the die, which almost always gives the same range, but with the sum of dice when `N > 1`. The game's rule is
followed.

## 10. The single creation function and who calls it

There is one function only: `items::roll_effects` (pure), and `Inventories::create`, which stores the object. Every
creation path uses them: combat drop, trade result, purchase from an NPC, delivery by dialogue (NPC or mission), and the
`ITEM` command. The `jp`/`MAX` values of the command become the perfect option. Objects from gathering come without
effects, because their models have no entries (spec 45). The seed of each creation is the server clock, mixed with the
next object number.

- The object is born with the drawn values, not with the model's text. The addition to the character still reads the
  object's text.
- An object with effects also joins an equal one in the bag (each unit is not a separate object).

## 11. Pending items of the creation

1. The special types of §9 that still have no number: incarnation weapons, IA certificates 110 to 121, and the mimibiote.
   Sets 81 to 92 keep the model's text.
2. The resistance text (812) applies only to weapons. A lost fight spends one, and at zero the weapon disappears (spec 41,
   §15).
3. The exact order of the game's map, for many effects with high ids: the bucket rule of §9 is followed.
4. Negative drawn values become nothing, as the game does. There is no error notice for a malformed die here.

## 12. Dated certificate and incarnation weapon

- **Class double certificate (models 10289 to 10300 and 6653, type 24).** The new object has no characteristic at all, only
  the creation date text: `325#<ano>#<mês*100+dia>#<hora*100+minuto>`, all in hexadecimal. The month is counted from 0, on
  the server clock in UTC (`item_roll::new_effects`). The rest of type 24 keeps the model's text.
- **Incarnation weapon (models 9544 to 9548, 10125 to 10127 and 10133).** It is drawn as a common weapon. The incarnation
  level text, `3c2#3c2#0#1` (level 1), enters after the effects that stay (weapon and resistance), and before the drawn
  characteristics. The reference also keeps a second counter (1000, without text). It has no text, and it does not enter.
- **Who calls it:** `Inventories::create`, the single creation function (§10), passes the model and the clock.
- **Stays out:** the soul stone. The mount certificate won in combat received its own mount (spec 52 §5.2). The object
  actions table runs in `OU` (spec 46 §33).

**Checked by tests:** the certificate date (year, month from 0, day, hour), only for type 24, and the order of the
incarnation weapon text.

## 12b. Mimibiote: one object's look on another

- **The mimibiote (model 4)** puts the look of one piece of equipment on another of the same kind. Only hats (type 16),
  capes (17), backpacks (81), shields (82) and weapons (a model with a weapon sheet) take a look.
- **Where the look is kept.** The host carries effect `969` with the text `<number>;<model>` in hexadecimal: `model` is
  the model the host now looks like, `number` names the object that gave its look.
- **The eaten object** is kept by the server under that number, with its model and its own effect text, so it can be
  given back once, unchanged. Numbers start at `0x40000000`, far from the numbers of real objects; after a restart the
  next number goes past the highest one written. A number the table does not know gives back a new object of the model.
- **Taking the look off** removes effect `969` from the host and gives the eaten object back.
- **Saving.** The eaten objects are written to the `eaten` table of the store (spec 49 §13), only the rows that changed.

