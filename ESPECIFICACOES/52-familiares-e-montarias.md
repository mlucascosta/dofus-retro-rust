# 52 — Familiars, mounts and paddocks

Scope: the familiar (item of type 18, used in position 8), the mount (dragoperu, dragopeste, etc., with the certificate as
item) and the paddock (the property where mounts are created). This file grows by rounds; each round has its own
section. Game rules; where something is not clear, it stays out and goes into the list of pending items of the section.

**Status: rules not yet proven against the real server running.** Checked by reading the data and the behavior of the
game; not yet seen in a Dofus Retro client.

## 1. Familiars

### 1.1 What the community describes

Community guide descriptions say the familiar has an interval between meals, with a minimum and a maximum of
hours; that feeding it before the minimum makes it obese, and staying beyond the maximum makes it thin; that a badly fed familiar
loses life points and, at zero, dies; that each meal gives a fixed amount of a characteristic, up to a cap; and
that the familiar that eats souls (those that feed on dead monsters) has no interval and does not die of hunger. This matches
what the game does (below). The community does not describe the exact count of meals and life points; for that the
game applies.

### 1.2 The table `familiares.txt`

The importer writes `familiares.txt` (one record per line; empty lines and those beginning with `#` are skipped; a
line that does not read refuses the whole file, with the line number). Eight fields separated by `:`:

`<modelo>:<tipo>:<min>,<max>:<ganhos>:<teto>:<ganho>:<modelo morto>:<modelo da poção>`

The importer reads the familiar table from the dump (columns `TemplateID`, `Type`, `Gap`, `StatsUp`, `Max`, `Gain`,
`DeadTemplate`, `Epo`); a line whose type or gains do not read is left out, with a warning, and a repeated model keeps the
first one.

- `modelo`: the model of the living familiar's item.
- `tipo`: 0 does not eat; 1 eats souls of monsters; 2 eats items of given models; 3 eats items of given types (categories).
- `min,max`: hours of the interval between meals (only types 2 and 3 use it). If it does not read, 0 and 0 apply.
- `ganhos`: `<efeito em hexa>|<lista>;<efeito em hexa>|<lista>...`. Types 2 and 3: the list is of decimal numbers separated
  by `#` (item models in type 2, item types in type 3). Type 1: the list is of `<monstro>,<quantidade>` separated
  by `#` (the number of souls of that monster that is worth one gain). Type 0: empty.
- `teto`: the maximum value **of each characteristic** of the familiar (and, in total, the maximum weight, see 1.5).
- `ganho`: how much one meal adds to the characteristic.
- `modelo morto`: the item model the familiar turns into when it dies (the ghost); 0 = the item disappears.
- `modelo da poção`: the potion item that gives the familiar the increase of 10 percent on the cap (Eupeoh); 0 = none.

The server reads `familiares.txt` from the folder of the gathering texts (`--gather`). Without the folder or without the file, there are no
familiars (nothing changes).

### 1.3 The familiar's state

Each familiar item has a state, kept by item number: the living model (to revive), the time of the last
meal, the pending consecutive meals, the life points (0 to 10; a new item is born with 10), the corpulence (an
integer; starts at 0) and whether it has the potion. The state is born when the familiar item first appears.

The item's effect text shows the state to the client: life (effect 800, `320` in hex), corpulence (806, `326`), date of the
last meal (808, `328`), last food (807, `327`) and the potion (940, `3ac`). The corpulence shown is 7 when the
stored number is not zero and 0 when it is zero. The date is shown as year, month-day (month from 0 to 11) and hour-minute,
in hexadecimal.

### 1.4 Feeding

The client feeds by moving the food to the familiar's position (`OM<comida>|8`) with a familiar worn. The food cannot
be of type 18. Order of the game:

1. The living model of the worn familiar is not in the table: nothing happens.
2. The food is the familiar's potion item (`modelo da poção`): the familiar gets the potion (1.7); nothing is spent.
3. The food is not item 2239 and the familiar does not eat it (1.2): `Im153`.
4. The familiar of type 2 or 3, or the food 2239: one of the food is spent (`OQ` or `OR`) and then, if it is 2239, the
   familiar recovers life (1.6); otherwise it eats (1.5). Then the client receives the updated item (`OCO`), the pods, and the sheet.
   A type 0 or 1 familiar with other food does not get here (it already left at step 3).

### 1.5 Eating (types 2 and 3)

Let `c` be the corpulence, `[min,max]` the interval in hours, `t` the meal this time, and `r` the gain needed: one
meal (the game sets 1).

- **c ≤ 0 (thin or normal)**: the time of the last meal goes to now, `c` goes up 1, the consecutive meals go up 1,
  `Im029`; as 1 meal is enough, the gain comes (below) and the consecutive meals go back to 0.
- **c ≥ 1 and the last meal was less than `min` hours ago (too early)**: the time goes to now, `c` goes up 1; if `c` became
  1, the consecutive meals go up 1 and `Im026`; otherwise (`c` ≥ 2) the familiar loses 1 life point and `Im027`. If the consecutive
  meals reached 1, the gain comes and they go back to 0.
- **c ≥ 1 and the last meal was more than `min` hours ago**: the time goes to now; the consecutive meals go up 1 (the game
  checks that the food gives a characteristic; it always does, since it passed step 3 of 1.4); the gain comes and they go back to 0;
  `Im032`.
- If the last meal was exactly `min` hours ago (in milliseconds) and `c` ≥ 1, none of this applies and the familiar does not
  eat (the food was already spent).

**The gain**: the characteristic of the food gets `ganho` points added, but only if the familiar's weight is still less than the cap (the
cap, or 110 percent of it when the familiar has the potion). The weight is the sum of the values of all the item's characteristics,
each times a factor: 2 for effect 138 (`8a`), 3 for 124 (`7c`, wisdom), 4 for 210 to 214 (`d2` to `d6`), 8
for 178 (`b2`) and 112 (`70`), 1 for the others; the familiar's state effects (800, 806, 807, 808, 940 and the souls,
717) do not count. If the item already has the characteristic, the new value is the old one plus `ganho`, at most the `teto`; if it does not have it,
the characteristic is born with `ganho` (without the cut of the cap).

After eating: if the life points reached 0 or less, the familiar dies (1.8). The last-food effect now holds
the food's model (hex).

### 1.6 Recovering life (food 2239)

With 10 or more life points: `Im032`, nothing changes. With 1 to 9: goes up 1 and `Im032`. With 0 or less (already dead): nothing. The time
of the last meal does not change.

### 1.7 The potion (Eupeoh)

If the familiar's state does not yet have the potion, the game puts effect 940 (`3ac#1##1`) on the item, sends `Im032` and shows the
item again. The potion is not spent. The familiar's state (the mark that the 110 percent cap reads, 1.5) does not change: it is only
set when the familiar is born from an item with the effect, so giving the potion again repeats `Im032`. The server does the same.

### 1.8 Life and death

- **Losing a fight** (the character loses the fight or abandons it in the fights where energy is lost) with a familiar worn: the
  familiar loses 1 life point (there is no `Im`; only the item changes). At 0, it dies.
- **Entering the game**: for each familiar of type 2 or 3 that the character carries (worn or in the bag), that is not dead: if
  the last meal was more than `max` hours ago, the familiar loses `floor(tempo / max)` of corpulence (the game only shows the
  new number when `floor` is different from 0), loses 1 life point, and the time of the last meal goes to now;
  otherwise, and if it has life, `Im025`. Familiars of types 0 and 1 do not age.
- **Dying**: life 0; if the `modelo morto` is 0 the item disappears (`OR`); otherwise the item becomes of the dead model and, if it was
  worn, goes to the bag (`OM`). `Im154`. The ghost is not in the table, so it does not eat nor suffer anything.
- **Reviving**: the item goes back to the living model, life 1, corpulence 0, meals 0, last meal now.

### 1.9 Souls (type 1)

On winning a fight against monsters, the type 1 familiar worn eats the souls: each defeated monster (of any
characteristic of the list) adds 1 to the soul counter of that monster on the item (effect 717, `2cd#<monstro em hexa>#0#<contador
em hexa>`). Then, for each characteristic `e` of the table and each pair `(monstro, quantidade)` of it with quantity ≠ 0, the
points are `sum over all the item's souls of floor(counter / q) * ganho`, where `q` is the quantity of the monster's pair
of that soul in characteristic `e` (0 counts as 1). The points have the cut of the `teto`. If the item already has characteristic `e`
with a value greater than the points, it keeps the value. The characteristic now is worth the points.

### 1.10 Pending items (round 1)

- P-F1: (resolved on 27/11) the potion follows the game: only the item is marked, the state does not change (1.7).
- P-F2: (resolved in section 7.9, T289) the exchange with the NPC that revives the familiar.
- P-F3: using the potion item through the item menu (use action) stays pending; only feeding by position is done.
- P-F4: the game goes through a familiar's characteristics by a hash table; the server goes through them in ascending
  number order. It only matters when a food appears in two characteristics.
- P-F5: the date of the last meal is shown in UTC (the game uses the server's clock).
- P-F7: (part resolved in section 6) a new familiar is born without the model's characteristics; the perfect creation by `jet` stays
  pending (P-F10).
- P-F8: the lost fight: the game spends the familiar's life in every lost fight that is not a challenge, and also when the
  character abandons the fight in which energy is lost; the server does the same in both cases (only fights against monsters
  exist today).
- P-F9: the game keeps the corpulence as a number and shows it as 7 or 0; the community speaks of obese and thin. The server only
  has what the game has (the number's sign); the client decides the drawing.
- P-F6: the game checks, on dying in the fight, that the dead model exists in the item table; the server only checks whether it is 0.

## 2. Mounts

### 2.1 What the community describes

Community guides say that the mount (dragoperu, dragopeste, dragotubo, depending on the version) is mounted from
level 60, gives characteristic bonuses while the character is mounted, goes up in level receiving a part of the
experience of the fights (the player chooses the percentage), spends energy when mounted and gets tired; that the color decides the bonus and
the generation; and that breeding happens in the paddock (section 3). What the game does with each number is below.

### 2.2 The mount

Each mount has a number, an owner (the character's name), a color, a sex (0 or 1, drawn with the same chance at
birth), a name (`SansNom` at birth), level, experience, tiredness (0 to 240), energy, maturity, love, resistance
(the last two from 0 to 10000), state (from -10000 to 10000), reproduction (-1 = neutered), size (100 when adult, 50 as a
young one), whether it is wild, the ancestors (14 fields, `?` when there are none) and the capabilities (list of numbers). A mount
new starts at level 1, with 0 experience, tiredness, energy, maturity and state, size 100 and reproduction 0 (the colors
75 and 88 are born with -1: they do not reproduce).

The **generation** comes from the color (table `mount_colors`: 1 to 10; unknown color = 1). From it come:
- maximum pods: `(100 + 50·g - 1) + (5 + 5·(g/2))·nível` (integer division in `g/2`);
- maximum energy: `(1000 + 100·g - 1) + (10 + 5·(g/2))`;
- maximum maturity: `g · 1000`.

**Rideable** (the `montável` field of the package): 0 if the maturity is less than the maximum, or the tiredness is 240, or it is wild;
otherwise 1 (and a young one of size 50 becomes 100 when it is consulted). **Fertile** (field of the package): 10 if reproduction ≠ -1,
love ≥ 7500, resistance ≥ 7500, maturity = maximum and (wild, or not wild and level ≥ 5); otherwise 0.

**Characteristics** (mounting bonuses): each color gives a list of effects, each one with a rule of the level `n` (table
`mount_colors`: integer product `n·k`, integer division `n/k`, or the product/division by a number with a comma cut to
an integer). A color that is not in the table gives nothing. The package only shows the effects with a value greater than zero, in ascending
order of the effect number, as `<efeito hexa>#<valor hexa>#0#0`.

**Experience and level**: the mount experience table has 100 entries `T`: `T[0] = 0` and `T[k] = 125·(k+1)·(k+2) + 250`
for `k` from 1 to 99. The floor of level `L` is `T[L-1]` and the cap is `T[L]` (that of level 100 is `T[99]` itself). When adding
experience, while it is greater than or equal to the level's cap and the level is less than 100, the level goes up 1.

### 2.3 The mount package (`Re+`, `Rd`)

`<número>:<cor>:<ancestrais>:,,<capacidades>:<nome>:<sexo>:<exp>,<piso>,<teto>:<nível>:<montável>:<pods máximos>:<selvagem 0/1>:<resistência>,10000:<maturidade>,<máxima>:<energia>,<máxima>:<estado>,-10000,10000:<amor>,10000:<horas de gestação>:<fecunda>:<características>:<cansaço>,240:<reprodução>,20:`

- the capabilities are the numbers separated by `,`, or `0` when there are none;
- the gestation hours are -1 without gestation, or the hours passed since the date plus 1.

### 2.4 The client's and the server's packets

| Client | Does |
|---|---|
| `Rr` | mounts or dismounts (2.5) |
| `Rx<n>` | the percentage of experience that goes to the mount: `n` stays between 0 and 90; the server answers `Rx<n>` |
| `Rn<nome>` | renames the equipped mount; answers `Rn<nome>`; without an equipped mount nothing happens |
| `Rd<número>` | describes mount `número` (`Rd<pacote>`); number 0 or unknown: nothing |
| `Rf` | releases (kills) the equipped mount (2.7) |
| `Rc` | neuters the equipped mount: reproduction -1 and `Re+<pacote>`; without a mount: `ReEr` |

Server: `Re+<pacote>` (equipped mount), `Re-` (none), `ReEr` (error), `Rr+`/`Rr-` (mounted or on foot).

### 2.5 Mounting and dismounting

In the order the game checks (the first one that fails ends it, with no further answer, except where stated):
1. no equipped mount, or level less than 60, or the character is a ghost: nothing;
2. mounting and the mount is not rideable: `ReEr`;
3. the mount's energy is less than the cost of the current tiredness: `Im1113` (the rule also applies to dismounting);
4. when mounting, the energy loses the cost;
5. the mounted state inverts; if it became mounted and there is a familiar worn, the familiar goes to the bag (`OM`);
6. if the energy ended at 0 or less: energy 0 and `Im1114`, and nothing else is sent (the state has already inverted);
7. otherwise: `Re+<pacote>`, `Rr+` or `Rr-`, and the sheet (`As`).

Cost by the tiredness `c`: up to 170: 4; 171 to 179: 5; 180 to 199: 6; 200 to 209: 7; 210 to 219: 8; 220 to 229: 10; 230 to 240: 12;
above 240: 10.

While mounted, the mount's characteristics add to the character's sheet. The character always enters the game on foot.
Losing the condition of mounting (dying, becoming a ghost) dismounts. Wearing a familiar while mounted dismounts.

### 2.6 Fight experience

If the character wins a fight while mounted, the mount receives experience. `p = percentage/100 + 0.2`; `d = |character's level
- mount's level|`; the coefficient `k` is 0.1 for `d` from 0 to 9; 0.08 from 10 to 19; 0.06 from 20 to 29; 0.04 from 30 to 39; 0.03 from
40 to 49; 0.02 from 50 to 59; 0.015 from 60 to 69; 0.01 from 70 onward. The mount gains `round(xp · p · k)`. If `p > 0.2`, the
character keeps `xp - xp·(p - 0.2)` (truncated); with the percentage 0, `p = 0.2` and the character keeps all the experience.
After the addition the client receives `Re+<pacote>`.

### 2.7 Releasing the mount

With objects on the mount: `Im1106`, nothing else. Otherwise: if mounted, dismounts; `Re-`; the mount disappears from the world.

### 2.8 Storage

The state of each mount goes to the bank (format 6): number, owner, color, sex, name, level, experience, tiredness, energy,
maturity, love, resistance, state, reproduction, size, wild, ancestors, capabilities, whether it is equipped and the
percentage of experience. Being mounted is not stored.

### 2.9 Pending items (round 2)

- P-M1: (resolved in section 5) the certificate, the stable and equipping exist; breeding (P-C2) stays pending.
- P-M2: the rest of tiredness (the game takes 10 of tiredness from every mount each hour) and the tiredness that rises in the paddock stay
  pending, together with the paddock.
- P-M3: (the map part was resolved in section 7.9; the fight stays pending) the appearance of the mounted character on the map and in the fight (the mount in the drawing) and the notice to the other players stay
  pending: the server does not yet resend the character on the map.
- P-M4: the server option "subscription" (the game refuses mounting with `Im1115`) and the house (`Im1117`) do not exist here.
- P-M5: (resolved in section 4) the percentage stays with the character.
- P-M6: the energy only falls (the game also lowers it when entering the fight with tiredness ≥ 220): this wear stays pending.

## 3. Paddocks

### 3.1 What the community describes

The guides say that the paddock is a piece of land that a guild buys; that mounts are bred in it; that a breeding object put in the
paddock increases the love, the maturity or the resistance of the mount that passes through it; that two
mounts, a female and a male, produce a young one after a gestation; and that the paddock has a stable, where the
player keeps the mounts they are not breeding. The server carries, in this round, only the land and its notice to the client.

### 3.2 The table `cercados.txt`

The importer writes `cercados.txt` from the paddock table of the dump (`world_base_mountparks`: `mapid`, `cellid`,
`size`, `priceBase`, `cellMount`, `cellporte`, `cellEnclos`, `sizeObj`). One line per paddock; empty lines and those
beginning with `#` are skipped; a line that does not read refuses the whole file, with the line number:

`<mapa>:<célula>:<tamanho>:<preço base>:<célula da montaria>:<porta>:<células dos objetos>:<máximo de objetos>`

- `células dos objetos`: numbers separated by `;`; those that are not greater than zero are ignored;
- a map appears only once.

The server reads `cercados.txt` from the gathering folder (`--gather`); without the file, there are no paddocks (nothing changes).

### 3.3 The paddock notice (`Rp`)

When the character requests the content of a map that has a paddock, the server sends, after the character's state:
`Rp<dono>;<preço>;<tamanho>;<máximo de objetos>;;`. With no owner stored, the owner is `0` and the price is the base price. (The game
adds the name and the emblem of the owning guild; the guild does not exist here, so the field stays empty.)

### 3.4 What the game does and is not yet here (pending items)

- P-C1 (stable): the client opens the stable by a dialogue action, receives `ECK16|<montarias do estábulo>~<montarias
  criando>` and works it by `Er<letra><número>`: `C` certificate to stable (the mount of the certificate, read from the effect
  995, becomes the player's and the certificate disappears; full stable: `Im1105`), `c` stable to certificate (an
  item of the color's certificate is born, with the effects 995, 996 and 997 of the mount's number, owner and name), `g` stable to
  equipped (only with no equipped mount; a mount in gestation refuses; `Im1104` if it is not in the stable; answer `Re+`, `Ee-`
  and `Rx`), `p` equipped to stable (only if the mount does not carry objects: `Im1106`; dismounts first). The stable keeps up to
  100 mounts per player (paddock without owner) or 100 in total (paddock with owner). When the exchange closes, the certificates without a
  mount that the player takes are removed from them. The table of certificates by color is in `mount_colors`. Without the stable
  there is no way for the server to give an equipped mount to a player (only by code).
- P-C2 (breeding): putting the mount to breed (`Ep`), taking it out, the breeding objects (durability, maximum of objects, the
  effect of each one on love, maturity and resistance), the tiredness that rises with movement, the young one (gestation, the
  drawing of the color and the capabilities, the ancestors) and the `Ee` message of the young one.
- P-C3 (purchase and sale): buying the paddock (only the guild leader, after a time of the guild, within the limit of the guild's
  paddocks, with the price), selling (price or withdrawing), the owner, the guild and the `Rp` notice updated for whoever is on the map.
  They depend on guilds.
- P-C4 (mounts on the map): showing the mounts that breed as map actors (`GM`) and the breeding objects (`GDO`) when
  the character enters the map; the automatic movement of the mounts.
- P-C5: the rest of 10 tiredness per hour of the mounts (section 2, P-M2).

## 4. The experience percentage on the character (round 3, round 1)

Resolves P-M5. In the game the percentage that the character gives the mount (0 to 90) is a field of the **character**, not of the mount.
Therefore:

- the character has the field `porcentagem da montaria`, from 0 to 90, which starts at 0 and applies with or without an equipped mount;
- `Rx<n>` records `n` (limited to 0..90) on the character, even without a mount, and answers `Rx<n>`;
- the fight experience (2.6) uses the character's percentage; switching mounts does not change it;
- releasing the mount (`Rf`) does not zero the percentage; only the loss of the mount by a character reset zeroes it, which does not exist here;
- on choosing the character the game sends, before the selection sheet, `Re+<pacote>` if there is an equipped mount and then always
  `Rx<n>`; the server does the same;
- storage (format 7): the character's record gains the percentage (version 3) and the mount's record no longer has it (version 2).
  In the migration from format 6, each character receives the percentage of its equipped mount, or 0 if it has none; the
  game offers no other value, the game's default is 0.

P-M5 is resolved.

## 5. The stable and the mount certificate (round 3, round 2)

Resolves the stable part of P-C1 and P-M1. Breeding (`Ep`, objects, young ones) and the purchase of the paddock stay
pending (P-C2, P-C3).

### 5.1 Where a mount is

A mount is in one of four places: **equipped** (the character takes it), **in the stable** of a paddock, **breeding**
(P-C2, does not exist here) or **in the certificate** (an item of the player). The server keeps the place: equipped (`equipada`), or the
paddock's map where it is in the stable; without either of these it is one of a certificate. Storage (format 8; see also section 4): the mount's record
goes to version 3 and gains the stable's map (empty = none); version 2 is read without a stable.

### 5.2 The certificate

It is an item of type 97 (the model comes from the color, table `mount_colors`). It carries three effects: `3e3` (995) with the mount's number,
`3e4` (996) with the owner's name and `3e5` (997) with the mount's name. The item's text is, in this order,
`3e4####<dono>,3e5####<nome>,3e3#<número em hexa>###0d0+<número>`. The mount of a certificate is the one with the number equal to the
effect 995. A color without a certificate in the table: nothing happens.

**Certificate won in a fight (T294).** The certificate item that drops from a fight (`combat.rs`) brings a new mount of the model's color, at the maximum (level 100, love and resistance 10,000, energy and maturity full; `Mount::to_max`), of the player who won, and the three effects above; each certificate is its own object (`stable::win_certificate`). The other creation paths (shop, dialogue action, console) stay as in the reference: the certificate is born only with the model's text, and leaving the stable takes it out of the bag (§5, leaving the stable). The NPC exchange that creates the mount in the reference does not exist here.

### 5.3 Opening the stable

A dialogue answer with the action `S` (in the game, action 70) opens the stable. The paddock is the one on map 8743, or the one on map 8848
when the character is on map 10332; if that paddock does not exist, nothing opens. The server answers
`ECK16|<montarias do estábulo do jogador, sem os filhotes de tamanho 50, separadas por ;>~<montarias criando>` (the breeding list
stays empty) and, for each young one of size 50 of the player in the stable, `Ee~<pacote>`. The exchange stays open until `EV`.
The game also refuses (`Im183`) whoever has 5 or more of dishonor, and checks the right to use the guild's paddock: with no honor
or guild here, this stays pending. The game sends the young ones half a second after the `ECK`; the server sends them right after.

### 5.4 The `Er<letra><número>` packets (only with the stable open)

The paddock that counts is the one of the map the character is on, or the fixed one of section 5.3 if the map has no paddock. The stable
is full when the player has 100 mounts in it (paddock without owner, the only case here).

- `C` (certificate to stable, number = item): the item must be in the bag. Stable full: `Im1105`. The mount is the one of
  effect 995; if it does not exist, nothing. Otherwise it becomes the player's, the item disappears (`OR<item>`), the mount enters the stable
  and `Ee+<pacote>` comes (or `Ee~` if it is a young one of size 50).
- `c` (stable to certificate, number = mount): it must be in the stable; otherwise nothing. It leaves the stable, the color's
  certificate is born (with the effects of 5.2, owner = the character) and the item comes (`OAKO`), then `Ee-<número>`.
- `g` (stable to equipped): mount not in the stable: `Im1104`. With an equipped mount, or a mount in gestation
  (never happens here): `BN`. Otherwise it becomes the player's, equipped, and `Re+<pacote>`, `Ee-<número>` and `Rx<n>` come.
- `p` (equipped to stable, number = the equipped mount): stable full: `Im1105`. Mount with objects: `Im1106` (there are no mount objects
  here, so it never occurs). Mounted, it dismounts first (as `Rr`). Then the mount goes to the stable and
  `Ee+<pacote>` (or `Ee~`), `Re-` and `Rx<n>` come.

On leaving the exchange (`EV`) the game answers `EV` and takes out of the bag, with `OR`, every certificate (type 97) whose mount of effect 995
does not exist.

### 5.5 Divergences and pending items of this round

- P-S1: the game does not check the owner when taking out or equipping from the stable, and the stable of a paddock without owner is a single list, of
  all players; the server only accepts the player's own mounts (a client that sends the number of another mount does not take it).
  It also does not let a mount be in two places: the certificate only counts if the mount is a certificate's.
- P-S2: the game's `ECK16` list puts one extra `;` per mount of another player in the same stable;
  the server only joins the player's. The order is that of the mount's number (the game uses the order of entry into the stable).
- P-S3: the paddock with owner (limit of 100 in total), the guild's stable and the list of the mounts breeding depend on P-C2 and P-C3.
- P-S4: when putting the mount in the stable with the mount too tired to dismount, the game leaves the character "mounted" with no
  mount; the server leaves it on foot.
- P-S5: the game, when opening the stable by action 70, also checks whether there is a young one to be born (`checkBaby`): it belongs to breeding (P-C2).
- P-S6: the game creates the mount of a certificate delivered as an account gift (gelded and at the maximum); gifts do not exist
  here, so only the certificate of a mount that exists counts.

## 6. The new familiar (round 3, round 3)

Resolves the clear part of P-F7. When creating a familiar object (type 18) by any normal path (shop, drop, profession,
NPC gift), the game does **not** copy the model's effect text: the object is born with no numeric characteristic;
only the state (life 10, date 0, corpulence 0) exists, and the server shows it on first use (1.3). The characteristics
come with the meals. Only the "perfect" creation (the console, at the maximum) gives characteristics at birth: the game takes them from the
`jet` field of the model (one of the options separated by `|`, with the same chance), at the maximum value of each effect. That part
stays pending: the `jet` is not in `familiares.txt` (P-F10). The perfect object keeps the model's text, as before.

Pending items of this round:

- P-F10: the `jet` field of `familiares.txt` (importer and perfect creation, above).
- P-F2 and P-F3 stay pending for reasons that are not about familiars: the ghost exchange with the NPC depends on a dialogue action of item exchange that the server does not have,
  and the use of an item by the menu (`OU`) does not exist on the server (only the
  moving to the familiar's position); the game's rule for the potion (marking only the item, only if the worn familiar's item
  is within the conditions of the potion's model, and only outside a fight) is that of section 1.7 and the use menu will reuse it.
- P-M6 (energy falling when entering a fight with high tiredness) and P-M2 (the rest of tiredness) stay pending: they were not read
  in this round with the rigor of the other rules, and the fight and the mount clock do not exist here.

## 7. Breeding, paddocks and the remaining `R` packets (S15, 18/12)

With this section the 11 `R` packets exist (`Rd`, `Rp`, `Rf`, `Rn`, `Rr`, `Rx`, `Rc`, `Rb`, `Rs`, `Rv`, `Ro`). Code:
`game_server::breeding` (pure rules, tested with fixed draws), `session/park.rs` (packets), `mounts` (state) and
`retro_game::mount_panels` (client model). Player texts in `retro_game::texts`.

### 7.1 Packets

- `Rb` (buy the paddock of the map): refuses, in this order, `Im197` (price 0, not for sale), `Im1135` (no guild), `Im198` (not
  the leader), waiting notice (guild with up to one hour of life), `Im1103` (paddock limit: guild level ÷ 10), `Im182`
  (kamas). If it works: takes the kamas, pays the old owner into their account's bank, passes owner and guild, the price goes back to 0 (out
  of sale) and the new `Rp` notice goes to everyone on the map.
- `Rs<preço>` (put up for sale or take down): only by the owner and only with the paddock without mounts (its own notice); `Im194` without owner, `Im195` whoever
  is not the owner. The new `Rp` notice goes to the map.
- `Rv`: the server answers `Rv` and the sale panel closes.
- `Ro<célula>` (take out the breeding object): without a guild the answer is empty; without the paddock right `Im193`. The object returns to
  the inventory with the durability effect (`32c####` + durability in hexadecimal) and the server sends `GDO+` removing it from the
  cell.
- `Rp<número>` (from the client, with `|…` tail ignored): describes a mount of the paddock like `Rd`.
- `Ef`: with the stable open, `Efp<número>` takes the stable's mount to the paddock and `Efg<número>` brings it back; the answer
  is `Ef+<pacote>` or `Ef-<número>`. A full paddock gives `Im1107` (the limit is the paddock's size; the stable has its own).

### 7.2 Breeding objects

Each model is of a type: maturity, resistance, energy, love, serenity or calm (bands in `breeding::kind_of`). The mount
only uses the object if it is not at the tiredness limit (240) nor ready to cross. Each use spends 1 of durability (some models do not
spend it), gives the type's effect multiplied by the tiredness factor (`fatigue_factor`, 1.0 up to 160 and rising to 3.0; 0 at the limit),
adds 1 of tiredness and pulls the serenity by 2 (down in the male, up in the female). Maturity only counts with the serenity near 0
and makes the young one grow when it gets close to the maximum; resistance only with serenity below 0; love only above 0. The corresponding capability
adds 1 to the gain. `ParkState::place` keeps the refusals of putting the object (no guild, no right, wrong or occupied cell,
full paddock).

### 7.3 Tiredness, rest and the clock

Every hour every mount loses 10 of tiredness (`rest_hour`, `rest_all`; resolves P-M2 and P-C5). The server, every 30 s, lets each
mount of each paddock use a drawn object and crosses those that can (`breeding::tick`), and sends the new durability to the map. The
movement state is approximate: in the game the mount walks around the paddock and uses the object of the neighboring cell; here the draw plays that role.

### 7.4 Pairing, gestation and young ones

A female and a male of different sexes, both ready (high level, love and resistance, reproduction below 20 and not gelded)
cross: each pays 500 of love and of resistance, the female keeps the date and the pair, the male counts the reproduction at once and the female at the
birth. The birth comes after `gestation_hours` (average between 36 and 12 hours by generation); a week past the deadline the litter is
lost. The litter is 1 or 2 (the reproduction capability adds 1 per parent). The color of the young one comes from the crossing table
(`CROSSINGS`) or from a drawn ancestor; the ancestors are the 14 of the mother and the father shuffled by generation; the young one is born with
size 50, level 1 and serenity 5000, in the paddock's stable, and may gain a drawn or inherited capability. The wild male or
female disappears after the birth. The young ones are counted when opening the stable (`Im1111` with the quantity, `Im1105`, `Im1112`).
Resolves P-S5 and the gestation part of P-C2.

### 7.5 Persistence

The mount keeps in the bank (mount format version 4) whether it is breeding, the date of the gestation and the partner. The state of the
paddock (owner, guild, price, objects) has been recorded since T281 (spec 49 §13).

### 7.6 Familiar resurrection

`pets::resurrect_ghost` spends a resurrection item (model 8012) from the bag, brings back the living model, 1 of life, corpulence 0 and a new meal,
and returns the object with the effects. The exchange with the NPC (P-F2) calls the rule since T289 (7.9).

### 7.7 Client

`retro_game::mount_panels` (`UI_Mount`, `UI_MountStorage`, `UI_MountParkSale`, `UI_MountViewer`, `UI_MountAncestorsViewer`): state of the
stable and of the paddock (`ECK16`, `Ee`, `Ef`, `Rd`, `Rv`) in `GameState::mounts` and the clicks that become packets (`Efp`/`Efg`, `Rs`,
`Rv`, `Rb`, `Rp`, `Ro`). The drawing does not go in.

### 7.8 Pending items

- P-C2b, P-C6, P-F2: resolved in section 7.9 (T289).
- P-C4: resolved in part (7.9): the mounts are map actors; the path is missing: the mount does not walk around the paddock on its own.

### 7.9 Objects placed, mount on the map and the ghost exchange (T289, 18/12/2026)

- **`OU<objeto>|<alvo>|<célula>`** (`UseItemAt`): puts a breeding object (model from the bands of `kind_of`) on the cell of the paddock of the
  map. Refusals, in this order: no guild and a cell that does not take an object or is already occupied, answer `BN`; without the paddock right
  `Im193`; paddock with all the objects `Im1107`. If it works: one object leaves the bag, `Im022;1~<modelo>`, `GDO+<célula>;<modelo>;1;<dur>;<máx>`
  to the map. The durability comes from the object's effect `32c#<máx>#<agora>#<máx>` (in hexadecimal); the form `32c####<agora>` (the one that `Ro`
  writes) has only the now and the maximum comes from the model; without an effect the object is new and has the model's durability. Any other
  object with `OU` and a target follows the earlier use.
- **Mount in the paddock as a map actor**: `GM|+<célula>;1;0;<número>;<nome>;-9;<7002 ou 7005 (cor 88)>^<tamanho>;<dono>;<nível>;<cor>`
  (`breeding::pen_actor`; an empty owner shows "Sem dono"). Whoever enters the map receives them together with the other actors; `Efp` sends the
  `GM|+` to the paddock's map and `Efg` the `GM|-`. The cell is the paddock's starting one (`mount_cell`).
- **Mounted mount**: the mount field of the character's actor (`Actor::set_mount`) carries the mount's color and, if it has the
  capability 9, the three colors of the character in decimal (`10,-1,-1,-1`). Mounting and dismounting sends `GM|~` to the map (whoever mounts
  too), and whoever enters mounted appears this way. Nothing is sent when the energy runs out in the exchange (`Im1114`).
- **`Im0111;~x,y`**: the wild male that crosses and leaves the paddock (`Schedule::left`, consumed by the clock) disappears from the map (`GM|-`)
  and the owner, if in the game, receives the notice with the map's coordinates, `Ee-<número>` and `Ef-<número>`.
- **Ghost exchange (`session/ghost.rs`)**: `ER17|<npc>` opens the window (`ECK9|<npc>`) if the NPC is on the map; `EMO+`/`EMO-` put and
  take out objects (the quantity fits what the bag has); with the ghost and a resurrection item, one of each, the NPC shows the familiar
  alive; `EK` with both in place calls `resurrect_ghost`, sends the object again (`OCO`) and closes with `EVa`; `EV` closes without changing the bag.
  Changing any object removes the ready mark.
- **Left out**: the automatic path of the mount around the paddock (each one stays on the starting cell).

Tests: `session/park.rs` (mount in the paddock as an actor when entering and leaving, `OU` with the three refusals, paddock objects when entering, notice of the
male that left), `session/mount.rs` (mounting shows the mount to the map and at entry), `session/ghost.rs`, `breeding/tests.rs` (the clock
records the male that left; the paddock actor), `retro-protocol/tests` (`OU` with cell; mount field of the actor).
