# 53 — Guilds and collectors (percepteurs)

Scope: the guild (creation, members, ranks and rights, invitation, leaving and expulsion, and the experience given by the
members), the level and bonus points of the guild, and the collector (percepteur) placed on a map. Guild houses and chests
are not covered. The guild's enclosures are in spec 52; this specification covers only their entry in the guild panel
(§2.4) and the teleport to them (§5.6).

The rules are game rules. Where a rule is not clear, it is listed under "Not ported" or "To be confirmed" in its section.

**Status: not yet checked against the real server.**

## 1. Guild: creation, members, rights, invitation, leaving

### 1.1 What the community describes

Community guide descriptions say that the guild is created with the item guildalogema, that the creator chooses the crest
(background, colour, symbol, colour) and the name, that the name does not change afterwards and has no accent or special
character (space and hyphen may), and that the creator becomes the leader. They also say that the leader gives rights per
member, and that each member chooses a part of the experience it earns to give to the guild. This matches the game.

Divergences from the community, which the server does not follow: the community talks about requiring level 50 to place a
collector, and about a member limit that rises with the guild level from 140. The game here does not require a level, and
it limits members to 40 plus the guild level.

### 1.2 Messages and rights

From the client: `gC<fundo>|<cor>|<símbolo>|<cor>|<nome>` (create; the four numbers are in base 10), `gV` (closes the
creation panel), `gIG`, `gIM`, `gIB` (ask for the guild in general, the members, and the bonus panel), `gJR<nome>`,
`gJK<id>`, `gJE<id>` (invite, accept, decline), `gK<nome>` (expel; with one's own name, leaves), and
`gP<id>|<patente>|<xp>|<direitos>` (changes a member's rank, share of experience, and rights).

From the server: `gn` (opens the creation panel); `gC<resposta>` (`K` created; `Ea` already has a guild; `Ean` name
refused; `Eae` crest in use); `gV` (closes the panel); `gS<nome>|<brasão em quatro campos>|<direitos em base 36>` (the
character is in the guild: when entering the game, when creating, when joining, and when its rights change); `gIG...`,
`gIM+...`, `gJ...`, `gK...`.

The twelve rights of a member are bits. They are listed here, and their use is in §1.4:

| Bit | Right |
|---|---|
| 2 | manage bonuses |
| 4 | manage rights |
| 8 | invite |
| 16 | expel |
| 32 | manage everyone's experience division |
| 64 | manage ranks |
| 128 | place collector |
| 256 | manage one's own experience share |
| 512 | collect at the collectors |
| 4096 | use enclosures |
| 8192 | arrange enclosures |
| 16384 | manage others' mounts |

### 1.3 Create

Whoever is already in a guild receives `gCEa`. Whoever is in a fight, or busy (dialogue, shop, bank, workshop), is not
served. An empty name is refused too. The name is refused (`gCEan`) when:

- a guild with the same name already exists (case-insensitive);
- it goes over 20 characters;
- it contains `mj`, `modo`, `fuck` or `admin` (case-insensitive);
- it has a character outside letters A-Z, hyphen, space and apostrophe. Hyphens and spaces added together pass three
  when counting the fourth, which refuses the name (the game counts both in the same three-counter).

A crest already used by another guild refuses the creation with `gCEae`. The crest is stored as `fundo,cor,símbolo,cor`,
with each number in base 36.

On the guild temple map (map 2196), the creation requires the item guildalogema (model 1575), which is spent. On another
map, the game does not ask for the item; the dialogue answer that opens the panel is what spends it (§6.1).

A new guild is born at level 1, with experience 0, no bonus points, no collector allowed, and the twelve collector spells
(451 to 462) at level 0. Its characteristics are: 176 (prospecting) at 100, 158 (pods) at 1000, and 124 (wisdom) at 0.
The creator is the leader: rank 1, rights 1 (all), and experience share 0. It receives `gS`, `gCK`, and `gV`.

### 1.4 Rights

Rights are bits:

| Bit | Right |
|---|---|
| 2 | manage bonuses |
| 4 | manage rights |
| 8 | invite |
| 16 | expel |
| 32 | manage everyone's experience division |
| 64 | manage ranks |
| 128 | place collector |
| 256 | manage one's own experience share |
| 512 | collect at the collectors |
| 4096 | use enclosures |
| 8192 | arrange enclosures |
| 16384 | manage others' mounts |

The value 1 is the leader's, and has all rights. `gS` carries the number in base 36. A bit outside this list is discarded
when it is stored.

### 1.5 Invite, accept, decline

`gJR<nome>`: the target character must be in the game, and whoever invites must have a guild, otherwise `gJEu`. Refusals:

- target in a fight: `gJEo` (the trade or dialogue state of another player is not visible here; §2.4);
- target already with a guild: `gJEa`;
- whoever invites has no right 8 and is not the leader: `gJEd`;
- the guild already has 40 plus the guild's level in members: `Im155;<limite>`.

Once the request is accepted, the two store each other's invitation. Whoever invites receives `gJR<nome>`, and the target
receives `gJr<id>|<nome>|<guilda>`. `gJK<id>`, with the id of the inviter, joins their guild with rank 0, share 0, and rights
0. The inviter receives `gJKa<nome>`; the new member receives `gS` and `gJKj`. `gJE<id>` makes whoever invited receive
`gJEc`. On refusal, the server erases the invitation. The game does not; only a forged packet would notice the difference.

### 1.6 Expel and leave

`gK<nome>`:

- target from another guild: `gKEa`;
- whoever does not have right 16, and is not the target: `gKEd`;
- target different from whoever asks: the leader cannot be expelled (nothing happens). Otherwise the target leaves;
  whoever asked receives `gKK<quem pediu>|<nome>`, and the target, if it is in the game, receives `gKK<quem pediu>`;
- target equal to whoever asks: leaves the guild, with `gKK<nome>|<nome>`. The leader leaves only when it is the only
  member; otherwise the game shows a fixed text (not ported, §1.10).

A guild left without members is erased, with its collectors (§3).

### 1.7 Change rank, experience share and rights (`gP`)

The experience share goes from 0 to 90. Above 90, 90 applies.

- The leader, changing itself: only the experience share applies. Rank and rights stay.
- The leader giving rank 1 to another: the leader becomes rank 2 with all rights (29694), and the other becomes the leader
  (rank 1, rights 1). Its experience share does not change.
- Whoever is not the leader:
  - if the target is the leader, only the experience share can apply;
  - otherwise, the rank changes only with right 64, and never to 1;
  - the rights change only with right 4, and never to 1;
  - the character's own experience share changes only with right 256 or 32;
  - the experience share of another changes only with right 32.

Then the character who asked receives `gS` for it, and the target, if it is in the game, does too. Target from another
guild: `gKEa`.

### 1.8 Members panel (`gIM+`)

One member per line: `id;nome;nível;figura;patente;experiência dada;parte;direitos;no jogo 1/0;alinhamento;horas desde a
última conexão`. Rights are in decimal. Alignment is 0, because alignment does not exist in this server yet. Hours are the
whole days since the last connection, times 24.

### 1.9 Storing

Table `guildas` in the game file (format 9): per guild, the id, name, crest, level, experience, bonus points, collectors
allowed, spells, characteristics, creation date, and the members (character, rank, share, experience given, rights, last
connection). It is stored at the end of each action that changes the guild.

### 1.10 Not ported

- The text the game shows when the leader tries to leave with other members inside.
- The alignment of a member, and that of the guild house. An expulsion target loses the house.
- The member limit as the community describes it (§1.1).

## 2. Guild experience, level and bonus

The guild receives a share of the experience its members earn. It levels up with that experience, and its level gives
bonus points.

### 2.1 Experience given by members

Each member has a share, from 0 to 90 percent (§1.7). When the character earns experience in a won fight, the share goes
to the guild, and the character keeps the rest. The character's experience drops by `xp * parte / 100`, with the rest
truncated downward.

What the guild receives is at most a tenth of what the character gave (`xp * parte / 100 * 0,10`). It falls with the
distance between the character's level and the guild's level:

- from 0 to 9 levels: the maximum;
- from 10 to 30 levels: the maximum minus `0,20 * máximo` for each whole ten of the distance;
- from 31 to 69 levels: the maximum minus `0,10 * máximo` for each whole ten of `distância + 30`;
- 70 or more: a tenth of the maximum.

The value is rounded (half up). If it goes over 1,000,000, it is 1,486,215.

The guild adds the value, and the member adds the same value to the experience it already gave. The guild's share is
taken before the mount's share (spec 52, §2.6). The end-of-fight message (`GE`) carries the value in the guild experience
field, which is empty when the value is zero. The community describes the same rule: a tenth at most, and a reduction from
70 levels of distance.

### 2.2 Level

The guild's experience table is the character's table times ten (the game's data says `mult(10, tabela do personagem)`).
The guild levels up while its experience reaches the end of the level it is at, up to level 200. Each level gives 5 bonus
points. Without a table, the level does not change. The game has 200 levels in the table, so the cap of 200 matters only
with short tables.

### 2.3 Bonuses

Only whoever has right 2, or is the leader, spends points. `gB<o quê>`:

- `p` prospecting: 1 point, +1, up to 500;
- `x` wisdom: 1 point, +1, up to 400;
- `o` pods: 1 point, +20, up to 5000;
- `k` one extra collector: 10 points, up to 50.

`gb<feitiço>`: 5 points raise by 1 the level of one of the twelve collector spells (451 to 462), up to level 5. At level 5,
nothing is taken and nothing is raised.

After spending, the server sends `gIB` again: `coletores permitidos|coletores postos|100*nível|nível|pods|prospecção|sabedoria|coletores permitidos|pontos|preço do coletor|feitiço;nível|...`, with the spells in number order. `gIG` is `válida|nível|piso|experiência|teto`, with the floor and cap of the guild table.

### 2.4 Enclosures in the guild panel, and what is not ported

The guild's enclosures are sent in the panel with the form `+<mapa>;<montarias>;<capacidade>|...`, one entry per enclosure.
When the guild has none, the panel sends `null`. The enclosure rules are in spec 52, §7.

Not ported in this section:

- The panels of houses and of enclosures (`gIF`, `gIH`) are not answered. The panel of collectors (`gIT`) is in §3.5.
- The trade or dialogue state of an invitee is not seen by whoever invites. The game says "ocupado" in that case.
- The guilds 1 and 2 of the game (the alignment ones) have members without having them; there are no such guilds here.
- Member alignment is always 0.

## 3. Collectors (percepteurs)

### 3.1 What the community describes

Community guide descriptions say that the collector is placed on a map by a member with the right, that each guild has a
maximum number of collectors (bought with bonus points), and that a map takes no more than one. A collector withdrawn
leaves the map waiting (guild level times ten minutes) before another can be accepted. The collector keeps a share of what
the fights on that map give: experience, kamas and items. The items are limited by pods, and pulled by the prospecting of
the guild. This matches the game.

Divergence: the community talks about a summoning potion and about level 50 of the character. The game here charges kamas
(a thousand plus ten per guild level), and does not require a level.

### 3.2 Place (`gH`)

Whoever places it must have a guild, not be in a fight nor busy, have right 128 (or be the leader), and the guild must have
ten members or more. Otherwise nothing happens.

Then, in this order:

1. kamas less than the price (1000 + 10 per guild level): `Im182`;
2. the map already has a collector: `Im1168;1`;
3. the guild already has all the collectors it can have (from the bonus points, §2.3): nothing;
4. the map is waiting: `Im1167;<minutos que faltam>` (the guild's level times ten minutes, counted from the moment the
   previous collector was placed, in whole minutes).

Placed: the price leaves the character's kamas (`As` again). The map starts waiting from now on. The collector is born on
the character's cell, facing 3, with two name numbers drawn at random (1 to 129 and 1 to 227). Whoever is on the map
receives the collector as an actor: `GM|+<célula>;3;0;<id>;<nome>;-6;6000^100;<nível>;<guilda>;<brasão>`. Each member in the
game receives `gITM` (the panel, §3.5) and `gT S<nome>|<mapa>|<x>|<y>|<quem pôs>`. The actor number goes from -10000
downward.

### 3.3 Remove (`gF<id>`)

Whoever has right 128 and is not in a fight nor busy removes the collector from their guild. The game does not look at
which guild it is from; here it only removes one from the character's own guild. The map starts waiting from the moment
the collector was placed, if it was not already waiting.

Whoever is on the map sees the actor leave (`GM|-<id>`). The members receive `gITM` and
`gT R<nome>|<mapa>|<x>|<y>|<quem tirou>`. What the collector kept is lost; the game erases the items along with it.

### 3.4 What it collects from fights

In a fight against monsters on a map with a collector, won by the characters, the guild's collector receives:

- experience equal to a tenth of what a winner would receive with the collector's wisdom (half the guild level plus
  characteristic 124);
- kamas drawn between the monsters' totals, in the order the game passes them to the function. The function expects the
  largest and the smallest total: the draw goes from `máximo` downward by a whole number smaller than the difference, so
  that the smallest total and the next one almost never come out;
- items, drawn with the fight's item rules (only actions -1 and -2, with the cap against the characters' combined
  prospecting). Each item's chance is multiplied by the guild's prospecting over one hundred, and each rule applies at
  most once.

Only what fits gets in. With the pods already full (the weight of the stored items against characteristic 158), nothing
gets in. An item whose weight would take the pods beyond the limit is left out. Equal items add up.

The experience, the kamas and the items stay in the collector until someone collects them (§4). The game also credits the
collector in a lost fight, but the credit is zero (§6.3).

### 3.5 Panels and notices

`gIT`, and at each change: `gITM+<id>;<n1>,<n2>,<quem pôs>,<data>,,-1,<próxima>;<mapa em base 36>,<x>,<y>;<estado>;0;45000;7;`
for each collector, separated by `|` (the first carries the `+`), or `gITMnull` with no collectors. The date is in
milliseconds, and the next is the date plus the guild's level times ten minutes. The map coordinates exist only for the
zaap maps; on the others they are `0,0` (not ported). `gIB` says how many collectors the guild has placed. A member who
enters the map receives its collectors among the actors.

### 3.6 Not ported in this section

- The signature of the player (the game refuses without it) does not exist here.
- The maps where the game does not accept a collector: the arena maps are in §6.2. The maps without fight start points, the
  marked ones, and the per-subarea limit are not in the data here (§6.5).
- The text of each `Im` notice that the client shows.

## 4. Collecting a collector (trade `ECK8`)

A member opens the exchange window of a collector, and takes kamas and items from it. The server keeps, per member, the
numbers of the collectors whose exchange the member has opened.

### 4.1 Open (`ER8|<ator>`)

The request is valid when the collector exists, is not in a fight, is not already in a trade with another member, belongs to
the guild of whoever asks, and is on the map of whoever asks. Otherwise nothing happens.

Whoever asks needs right 512 (or to be the leader). Without it, the character receives `Im1101`, and nothing opens. Whoever
is in a fight, in a dialogue, in a shop, at the bank, at the workshop, or in a trade with another player, is not served
either.

Once the trade is open, the collector is marked as in trade. No other member opens it, and it does not enter a fight. The
character receives `ECK8|<ator>` and `EL<itens>G<kamas>`. Each item is written as in the inventory (`O...;`), and the kamas
appear only when they are not zero. The collector's items have no object number of their own, so the number the client
uses for each item in the window is that of its model.

### 4.2 Take kamas and items

Only withdrawal exists.

- `EMG-<kamas>`: the sum only counts if the collector has at least that much; otherwise nothing happens. The kamas go to
  the character, which receives the sheet (`As`) and `EsKG<kamas que sobram>`.
- `EMO-<item>|<quantidade>`: the quantity is cut to what the collector keeps. The item reaches the character: it adds to the
  equal object it already has, otherwise it is a new object, with `ItemsAdded` or `ItemQuantity`, as in the bank. The
  collector loses the quantity. The client receives `EsKO+` with what remains, or `EsKO-<item>` when the item is finished,
  and the character's pods sheet.

Depositing (`EMG+`, `EMO+`) does nothing. Each withdrawal of an item is noted in the notice record (§4.3). For an item taken
only in part, the record shows what was left in the collector. For an item taken whole, it shows what there was, not what
came out. Each withdrawal saves the collector.

### 4.3 Close (`EV`)

Closing the trade does the following, in this order:

1. Each member of the guild in the game (whoever closed too) receives the `gITM` panel. It is still sent with the collector,
   before the collector is removed. Each member also receives the notice `gT G<nome>|.|<x>|<y>|<quem fechou>|<experiência do coletor><;modelo, quantidade...>`. The `;` list is the record of the withdrawals; nothing comes after the experience when there was no withdrawal.
2. The collector's whole experience goes to the guild. It adds to the experience given by whoever closed, and the guild levels up if it reaches the threshold.
3. The actor leaves the map (`GM|-<id>`, for everyone on the map).
4. The map starts waiting from when the collector was placed, if it was not already waiting.
5. The collector, and what it still kept, disappear.
6. Whoever closed receives `EV`.

The `EV` of whoever leaves a collector trade is handled this way every time, even when nothing was taken.

### 4.4 Not ported in this section

- The game closes the trade by itself after five minutes, with the same effect as closing, but it sends the guild's
  experience once per member in the game, which looks like a bug. It is not ported until there is a session clock.
- Dropping the connection with the trade open: the game does not make it clear. Here only the trade mark is released, and
  the collector stays.
- The game notes in the record an item that the collector did not have. Here it is not noted, because that is an obvious
  bug of the game.
- The object number of the collector's items in the window (here, that of the model; §4.1).

## 5. Attacking a collector (fight type 5)

Attacking a collector is a fight of type 5. The members who defend the collector can also join it (§5.5).

### 5.1 Who can attack, and how it starts (`GA909<ator>`)

The request is valid for a character that is not in a fight, not in a trade, not in a dialogue, and not dead (no energy).
The collector must exist, must not be in a fight, and must be on the character's map. A collector with an open trade
refuses with `Im1180`.

The game does not look at the attacker's guild: a member of the same guild can also attack its own collector. Not checked
here: an expired signature, the server's fight lock, and the aggression rule (`canAggro`).

The fight starts already at placement, with the 45-second time, as in fights against monsters. The attacker stays alone in
team 0, and the collector alone in team 1. Whoever is on the map sees the collector's actor leave (`GM|-<ator>`).

The game also sends a fight flag to the map. The server does not do this yet (§5.5).

A collector in a fight does not open a trade, and does not appear as an actor to whoever enters the map.

### 5.2 The collector as a fighter

The collector's level is equal to the guild's. Its maximum life is `100 * nível`. Its action and movement points are 0, and
its initiative is 0; the game does not give base characteristics to the collector. Its resistance to each of the seven
types is `min(50, nível / 2)`. Its spells are the guild's (451 to 462) at its levels, with the level-0 ones left out. Its AI
is described in §5.5.

No experience or item reward is given for its death, and the fight does not count challenges.

Fighter line: `+<célula>;1;0;<ator>;<nome>;-6;6000^100;<nível>;1;2;4;<resistência>x7;<vida>;<PA>;<PM>;<time>`. The collector's
parts are the game's. The end follows the layout of the monster lines here, which is not checked with the client.

### 5.3 Notices to the guild

When the fight starts, each member in the game receives:

- `gITM` (the panel);
- `gITp+<ator>|<id36>;<nome>;<nível>;0;` for each attacker (the list of the attackers);
- `gITP+<ator>` (the list of the defenders, empty when there are none);
- `gA<A><nome>|.|<x>|<y>` (the notice).

When the fight ends: `gITM` and `gA<S ou D><nome>|-1|<x>|<y>`, where `S` means the collector survived, and `D` means it died.
The coordinates exist only for the zaap maps; on the others they are `0,0`, as in §3.5.

### 5.4 The end

The attackers win when the collector dies. The fight ends right away, as with monsters. The collector then leaves the list
and the map, and the map starts waiting from when the collector was placed (§3.3). What it kept goes to the winners:

- the kamas: the game divides twice by the number of winners (the ceiling of the division, and then the floor of each
  one's share);
- the items: each winner takes `piso(itens / vencedores) + 1` of the collector's items, shuffled, and each whole item (the
  whole stack);
- the experience of the collector is divided (floor) among the winners who have a guild (any guild). It goes to the guild of
  each one of them, and to the experience the winner gave. It appears in the end-of-fight entry, in the guild field.

The winners do not gain experience of their own. If the collector wins, it stays on the map, becomes an actor again, and the
attackers lose as in a lost fight (energy, and the rest). The collector's share in a fight won against monsters (§3.4) does
not apply here.

### 5.5 Defenders, and the collector's AI

**Defenders (`gTJ<id>`, `gTV<id>`).** Whoever has a guild and is free (out of fight, conversation, shop, bank, workshop)
enters the list of defenders of a guild collector that is in a fight, up to eight (the size of the team). A defender leaves
with `gTV`. Entering twice does not count. The list disappears when the fight ends.

The guild receives `gITP+<coletor>|<id36>;<nome>;<figura>;<nível>;<cores em base 36>;` at each change.

**In the team.** When the last attacker is ready, or the placement time ends, the defenders from the list who are in the game
and out of fight enter team 1, in a free cell of it, ready, coming from any map. The session of the defender adopts the fight
and its map on the next line. A defender who cannot enter leaves the list. Each one of the list receives
`gITP-<coletor>|<id36>`.

The defenders stand on the collector's side. If the collector dies, the attackers share what it kept (the rest of §5.4 applies
only to the attackers), and the defenders lose as the losing side (energy, weapon). If the collector wins, the defenders win,
and the attackers lose. The `GE` marks the side of each one (2 for the winner, 0 for the loser) when there are defenders.
AI 7 already chooses enemies by team.

Difference from the game: the game gives 15 more seconds of placement after the defenders enter. The server starts the fight right away.

**Collector AI (model 7).** The collector takes seven steps per turn. Its phase goes up by one at each step that has an
enemy:

- phase 0: uses one of the reinforcement spells (461, 451 to 454) on itself, and stays in the phase while another remains;
- phase 1: uses 460 on an enemy up to twelve cells away, with more than one effect;
- phase 2: uses the first attack (458, 456, 457, 462) that reaches the nearest enemy. Spell 458, the stone, is used only
  where it hits two or more;
- phase 3: uses 459 on itself;
- phase 4: flees from the enemies.

Without an enemy, it flees, and the phase does not go up. The server has no walk to range. The debuff's enemy is the first
in the fight order.

**Not ported in this section:**

- the collector's walk to range;
- the fight flag on the map, and the `GJK` counter for whoever is on the map;
- state 2 (fight already started) of the `gITM` panel: the panel shows 1 throughout the fight, and the defender slots are
  always 7;
- the type 5 fight sends the end with the challenge type (0) in the header. This is kept as in monster fights.

### 5.6 Teleport to the guild's enclosure (`gf<mapa>`)

`gf<mapa>` teleports the character to the guild's enclosure. Without a guild, or with an enclosure of another guild, the
game answers `Im1135`. Without the item of model 9035, it answers `Im1159`. With the item, it spends one (`Im022;1~9035`)
and goes to the enclosure's house. In a fight, or busy, nothing happens.

## 6. The creation panel through a dialogue answer, forbidden maps and the lost fight

### 6.1 The creation panel opened by a dialogue answer

A dialogue answer can have the action to create a guild. In the dialogue file, this is `C` with no fields (`R<resposta>:C`).
The dialogue ends (`DV`), and then:

- whoever is in a fight, in a shop, at the bank, or at the workshop is not served;
- whoever already has a guild receives `gCEa`;
- whoever has the guildalogema (model 1575) receives `gn`. It loses one unit of the item. The game writes the loss in the
  notice `Im022;-1~1575`, and its removal count is -1, which in fact adds one. Here one is taken, as the notice says. The
  character receives the notice `Im022;-1~1575`;
- whoever does not have the item receives nothing. The game shows a text that is not available here (§6.4).

The panel opened this way has already spent the item. On the temple map (2196), the creation (`gC`, §1.3) charges another
guildalogema, as the game does.

### 6.2 Forbidden maps for the collector

After `Im1168;1` (the map already has a collector), and before the guild limit, the position is refused with `Im113` on the
arena maps 10131 to 10138. The game compares the map number with the text of the list, so numbers that are part of the
text would also be refused. This is a bug of the game; here the list applies.

The game also refuses the maps with fewer than two fight start points, and the maps marked as without a collector. It
limits one collector per guild subarea (`Im1168;1`, after the wait). The subarea limit uses the importer's data (§6.5). The
maps with fewer than two start points, and those marked without a collector, still have no data (§6.4).

### 6.3 The collector's credit in a lost fight

In a fight against monsters on a map with a collector, the game also puts the collector's entry at the end of the fight
when the characters lose. The experience, the kamas and the items come out of what the losers give. The totals come from
the losing side, which here is the characters: there is no monster experience, no kamas, and no items. So the credit is
zero. The entry appears with zeros, and the collector does not change.

### 6.4 Not ported in this section

- The importer writes `C` for the guild-creation action of the dialogues. Until then, the action goes as `X`.
- The text shown to whoever opens the panel without the item.
- The maps without start points, and those marked without a collector. The subarea data comes from `mapas-posicao.txt`
  (§6.5). Until the file is in the package, the rule never refuses.

### 6.5 Subarea limit

After the wait, the game refuses the collector with `Im1168;1` when the guild already has another collector in the same
subarea of the map. The server has the rule (`Collectors::subarea_taken`). It takes the subarea of each map from the map
position table (`mapas-posicao.txt`, read by `load_map_positions`, spec 46, §31). The coordinates of the notices (`gITM`,
`gA`) come from the same table, and before it they came only from the zaaps. Without the file, the rule never refuses, and
the coordinates go back to those of the zaaps.
