# 53 — Guilds and collectors (percepteurs)

Scope: the guild (creation, members, ranks and rights, invitation, leaving and expulsion, experience given by the members), the
level and bonus points of the guild, and the collector (percepteur) placed on a map. Guild houses and chests are not included. This
file grows by iterations; each iteration has its own section. Game rules; where something is not clear, it stays out and goes into the
section's list of pending items.

**Status: rules not proven against the real server running.**

## 1. Guild: creation, members, rights, invitation, leaving

### 1.1 What the community describes

Community guide descriptions say that the guild is created with the item guildalogema, that the creator chooses the crest
(background, colour, symbol, colour) and the name, that the name does not change afterwards and has no accent or special character (space and hyphen
may), and that the creator becomes the leader. They also say that the leader gives rights per member and that each member chooses a
part of the experience it earns to give to the guild. This matches the game. Divergences, which stay as pending items: the
community talks about requiring level 50 to place a collector and about a member limit that rises with the guild level from
140; the game here does not require a level and limits members to 40 plus the guild level.

### 1.2 Messages

From the client: `gC<fundo>|<cor>|<símbolo>|<cor>|<nome>` (create; the four numbers go in base 10), `gV` (closes the
creation panel), `gIG`, `gIM`, `gIB` (ask for the guild in general, the members, the bonus panel), `gJR<nome>`, `gJK<id>`,
`gJE<id>` (invite, accept, decline), `gK<nome>` (expel; with one's own name, leaves), `gP<id>|<patente>|<xp>|<direitos>`
(changes a member's rank, share of experience and rights).

From the server: `gn` (opens the creation panel), `gC<resposta>` (`K` created; `Ea` already has a guild; `Ean` name refused;
`Eae` crest in use), `gV` (closes the panel), `gS<nome>|<brasão em quatro campos>|<direitos em base 36>` (the character
is in the guild: when entering the game, when creating, when joining and when its rights change), `gIG...`, `gIM+...`, `gJ...`,
`gK...` (already read by `retro-protocol`; the answers `gC`, `gV`, `gn` and the new requests come in this iteration).

### 1.3 Create

Whoever is already in a guild receives `gCEa`. Whoever is in a fight or busy (dialog, shop, bank, workshop) is not served. An empty name is also refused. The name is
refused (`gCEan`) when a guild with it already exists (case-insensitive), when it goes over 20 characters, when
it contains `mj`, `modo`, `fuck` or `admin` (case-insensitive), or when it has a character outside letters A-Z, hyphen, space
and apostrophe; hyphens and spaces added together pass three when counting the fourth, which refuses the name (the game counts both in the
same three-counter). A crest already used by another guild refuses the creation with `gCEae`. The crest is stored as
`fundo,cor,símbolo,cor` with each number in base 36. In the guild temple map (map 2196) the creation requires the item
guildalogema (model 1575), which is spent; on another map the game does not ask for the item (the dialog answer that opens the panel
is what spends it; see pending items). Created: the guild is born at level 1, experience 0, no bonus points, no collector
allowed, the twelve collector spells (451 to 462) at level 0, and the characteristics 176 (prospecting) at 100, 158 (pods) at
1000 and 124 (wisdom) at 0. The creator is the leader: rank 1, rights 1 (all), experience share 0. It receives `gS`,
`gCK` and `gV`.

### 1.4 Rights

Rights are bits: 2 manage bonuses, 4 manage rights, 8 invite, 16 expel, 32 manage everyone's experience division,
64 manage ranks, 128 place collector, 256 manage one's own experience share, 512 collect at the collectors, 4096 use
enclosures, 8192 arrange enclosures, 16384 manage others' mounts. The value 1 is the leader's and has all rights. `gS`
carries the number in base 36. A bit outside this list is discarded when stored.

### 1.5 Invite, accept, decline

`gJR<nome>`: the target character must be in the game and whoever invites must have a guild, otherwise `gJEu`; target in
fight `gJEo` (the trade or dialog state of another player is not visible here; see pending items); target already with a guild `gJEa`; whoever invites without right 8 (and not the leader) `gJEd`; guild
already with 40 plus the guild's level in members, `Im155;<limite>`. Once the request is accepted, the two store each other's invitation; whoever invites
receives `gJR<nome>` and the target `gJr<id>|<nome>|<guilda>`. `gJK<id>` with the id of the inviter joins their guild
with rank 0, share 0 and rights 0: the inviter receives `gJKa<nome>`, the new member receives `gS` and `gJKj`. `gJE<id>`: whoever
invited receives `gJEc`. Here the invitation is erased on refusal (the game does not erase it; only a forged packet would notice).

### 1.6 Expel and leave

`gK<nome>`. Target from another guild: `gKEa`. Whoever does not have right 16 and is not the target: `gKEd`. Target different from whoever asks: the
leader cannot be expelled (nothing happens); otherwise the target leaves, whoever asked receives `gKK<quem pediu>|<nome>` and the target, if it is
in the game, receives `gKK<quem pediu>`. Target equal to whoever asks: leaves the guild; the leader only leaves when it is the only member (the game
shows a fixed text when not); leaves with `gKK<nome>|<nome>`. The guild that is left without members is erased (with its
collectors, §3).

### 1.7 Change rank, experience share and rights (`gP`)

The experience share goes from 0 to 90 (above that, 90 applies). The leader: when changing itself only the experience share applies
(rank and rights stay); when giving rank 1 to another, the leader becomes rank 2 with all rights (29694), and the other
becomes leader (rank 1, rights 1) with its experience share unchanged. Whoever is not the leader: if the target is the leader, only the
experience share can apply; otherwise the rank only changes with right 64 and never to 1; the rights only change with right
4 and never to 1; the character's own experience share only changes with right 256 or 32; that of another only with right
32. Then the character who asked receives `gS` for it, and the target in the game does too. Target from another guild: `gKEa`.

### 1.8 Members panel (`gIM+`)

One member per line `id;nome;nível;figura;patente;experiência dada;parte;direitos;no jogo 1/0;alinhamento;horas desde a
última conexão`, with rights in decimal. Alignment is 0 (alignment does not exist here yet). Hours: whole days since
the last connection times 24.

### 1.9 Storing

A table `guildas` in the game file (format 9): per guild, id, name, crest, level, experience, bonus points,
collectors allowed, spells, characteristics, creation date and the members (character, rank, share, experience
given, rights, last connection). It is stored at the end of each action that changes the guild.

### 1.10 Pending items of this iteration

- The dialog answer that opens the creation panel: done in §6.
- The text the game shows when the leader tries to leave with other members inside.
- Alignment of the member; that of the guild house (an expulsion target loses the house).
- Member limit as the community describes it (the divergence of §1.1).

## 2. Guild experience, level and bonus

### 2.1 Experience given by members

Each member has a share, from 0 to 90 percent (§1.7). When the character earns experience in a won fight, the share goes
to the guild and the character keeps the rest: the character's experience drops by `xp * parte / 100` (the rest is truncated
downward). What the guild receives is at most a tenth of what the character gave (`xp * parte / 100 * 0,10`) and falls with the
distance between the character's level and the guild's: from 0 to 9 levels, the maximum; from 10 to 30, the maximum minus `0,20 * máximo`
for each whole ten of the distance; from 31 to 69, the maximum minus `0,10 * máximo` for each whole ten of `distância +
30`; 70 or more, a tenth of the maximum. The value is rounded (half up) and, if it goes over 1,000,000, it is 1,486,215. The
guild adds the value, the member adds the same value to the experience it already gave. The guild's share comes out before the
mount's share (§ 52 2.6). The end-of-fight message (`GE`) carries the value in the guild experience field (empty when it is
zero). The community describes the same: a tenth at most and a reduction from 70 levels of distance.

### 2.2 Level

The guild's experience table is the character's times ten (the game's data says `mult(10, tabela do personagem)`). The
guild levels up while experience reaches the end of the level it is at, up to level 200, and each level gives 5 bonus points.
Without a table the level does not change. After the table's last value the game keeps going up to 200 (the real game has
200 levels in the table, so the case only appears with short tables).

### 2.3 Bonuses

Only whoever has right 2 (or is the leader) spends points. `gB<o quê>`: `p` prospecting (1 point, +1, up to 500), `x` wisdom (1
point, +1, up to 400), `o` pods (1 point, +20, up to 5000), `k` one extra collector (10 points, up to 50). `gb<feitiço>`: 5
points raise by 1 the level of one of the twelve collector spells (451 to 462), up to level 5; the game takes the 5 points even
at level 5 and does not raise: here nothing is taken at level 5 (the game's loss is a bug of its own). After spending, the server sends
`gIB` again: `coletores permitidos|coletores postos|100*nível|nível|pods|prospecção|sabedoria|coletores permitidos|pontos|
preço do coletor|feitiço;nível|...` (spells in number order). `gIG`: `válida|nível|piso|experiência|teto` with the floor and
cap of the guild table.

### 2.4 Pending items of this section

- The dialog answer that opens the creation panel: done in §6.
- The panels of enclosures, houses and collectors (`gIF`, `gIH`, `gIT`) are not answered: enclosures and houses stay out of this
  iteration; that of collectors comes into §3.
- The trade or dialog state of the invitee is not seen by whoever invites (the game says "ocupado").
- Guilds 1 and 2 of the game (the alignment ones) have "membros bastantes" without having them; there are no such guilds here.
- Member alignment (always 0).

## 3. Collectors (percepteurs)

### 3.1 What the community describes

Community guide descriptions say that the collector is placed on a map by a member with the right, that each guild has a maximum
number of them (bought with bonus points), that a map takes no more than one, that a collector withdrawn leaves the
map waiting (guild level times ten minutes) before accepting another, and that the collector keeps a share of what the
fights on that map give (experience, kamas and items, the items being limited by pods and pulled by the prospecting of the
guild). This matches the game. Divergence (pending item): the community talks about a summoning potion and about level 50 of the
character; the game here charges kamas (a thousand plus ten per guild level) and does not require a level.

### 3.2 Place (`gH`)

Whoever places it must have a guild, not be in a fight nor busy, have right 128 (or be the leader), and the guild must have ten
members or more; otherwise nothing happens. Then, in this order: kamas less than the price (1000 + 10 per guild level):
`Im182`; the map already has a collector: `Im1168;1`; the guild already has all it can (those from the bonus points, §2.3): nothing; the map
waits: `Im1167;<minutos que faltam>` (level times ten minutes, counted from the moment the previous collector was
placed, in whole minutes). Placed: the price leaves the character's kamas (`As` again), the map starts waiting from now on, the
collector is born on the character's cell, facing 3, with two name numbers drawn at random (1 to 129 and 1 to 227). Whoever is on the
map receives the collector as an actor (`GM|+<célula>;3;0;<id>;<nome>;-6;6000^100;<nível>;<guilda>;<brasão>`); each member in the
game receives `gITM` (the panel, §3.5) and `gT S<nome>|<mapa>|<x>|<y>|<quem pôs>`. The actor number goes from -10000 downward.

### 3.3 Remove (`gF<id>`)

Whoever has right 128 and is not in a fight nor busy removes the collector from their guild (the game does not look at which guild it is from;
here it only removes the one from one's own guild). The map starts waiting from the moment the collector was placed, if it was not already waiting.
Whoever is on the map sees the actor leave (`GM|-<id>`); the members receive `gITM` and `gT R<nome>|<mapa>|<x>|<y>|<quem tirou>`. What
it kept is lost (the game erases the items along with it).

### 3.4 What it collects from fights

In a fight against monsters on a map with a collector, won by the characters, the guild's collector receives: experience equal to
a tenth of what a winner would receive with the collector's wisdom (half the guild level plus characteristic 124);
kamas drawn between the monsters' totals in the order the game passes them to the function (which expects the largest and the smallest: the
draw goes from `máximo` downward by a whole number smaller than the difference, so that the smallest total and the next one
almost never come out); and items, drawn with the fight's item rules (only actions -1 and -2, the cap against the characters' combined
prospecting), with each item's chance times the guild's prospecting over one hundred, at most once per rule. Only what fits gets in:
with the pods already full (weight of the stored items against characteristic 158) nothing gets in, and an item whose weight
would take the pods or beyond is left out. Equal items add up. The experience, the kamas and the items stay in the collector
until someone collects them (§3.6). The game also credits the collector in a lost fight, but the credit is zero (§6.3).

### 3.5 Panels and notices

`gIT` and at each change: `gITM+<id>;<n1>,<n2>,<quem pôs>,<data>,,-1,<próxima>;<mapa em base 36>,<x>,<y>;<estado>;0;45000;7;`
per collector, separated by `|` (the first carries the `+`), or `gITMnull` with no collectors; the date is in milliseconds and the next
is the date plus the guild's level times ten minutes. The map coordinates only exist for the zaap maps; on the others they go
`0,0` (pending item). `gIB` now says how many collectors the guild has placed. A member who enters the map receives its collectors
among the actors.

### 3.6 Pending items of this section

- Collecting: done in §4.
- Attacking the collector: done in §5; defending: the defenders list (`gTJ`/`gTV`, `gITP`) is done in §5.5, the remaining step is to put them on team 1 when the fight starts.
- Maps where the game does not accept a collector: the arena ones came in (§6.2); those without fight start points, the marked ones and the
  per-subarea limit are not in the data here.
- The player's signature (the game refuses without it) does not exist here.
- Text of each `Im` notice that the client shows.

## 4. Collecting a collector (trade `ECK8`)

This section is from the collecting iteration; it resolves the first pending item of §3.6.

### 4.1 Open (`ER8|<ator>`)

The request is valid when: the collector exists, is not in a fight, is not already in a trade (with another member), belongs to the guild of whoever
asks and is on the map of whoever asks; otherwise nothing happens. Whoever asks needs right 512 (or to be the leader); without it it
receives `Im1101` and nothing opens. Whoever is in a fight, in dialog, in a shop, at the bank, at the workshop or in a trade with another player
is not served either. Once the trade is open, the collector is marked as in trade (no other member opens it, and it does not enter
a fight) and the character receives `ECK8|<ator>` and `EL<itens>G<kamas>` (each item as in the inventory, `O...;`, and the kamas only
when they are not zero). Since the collector's items have no object number of their own, the number the client uses for each
item in the window is that of its model.

### 4.2 Take kamas and items

Only withdrawal exists: `EMG-<kamas>` (the sum only counts if the collector has at least that much; otherwise nothing happens) passes the kamas to the
character, which receives the sheet (`As`) and `EsKG<kamas que sobram>`. `EMO-<item>|<quantidade>`: the quantity is cut to what
the collector keeps; the item reaches the character (it adds to the equal object it already has, otherwise it is a new object, with
`ItemsAdded` or `ItemQuantity`, as in the bank), the collector loses the quantity, the client receives `EsKO+` with what remains or
`EsKO-<item>` when it is finished, and the character's pods sheet. Depositing (`EMG+`, `EMO+`) does nothing. Each withdrawal
of an item is noted in the notice record (§4.3); the game notes, for the item taken only in part, what was left in the collector, and for the
item taken whole, what there was (not what came out); this is kept. Each withdrawal saves the collector.

### 4.3 Close (`EV`)

Closing the trade does, in this order: each member of the guild in the game (whoever closed too) receives the `gITM` panel (still with the
collector: the game sends it before removing it) and the notice `gT G<nome>|.|<x>|<y>|<quem fechou>|<experiência do coletor><;modelo,
quantidade...>` (the record of the withdrawals; nothing after the experience when there was no withdrawal); the collector's whole
experience goes to the guild (it adds to the experience given by whoever closed, and the guild levels up if it reaches it); the actor leaves
the map (`GM|-<id>`, for everyone on the map); the map starts waiting from when the collector was placed, if it was not already waiting; the
collector and what it still kept disappear; whoever closed receives `EV`. The game handles the `EV` of whoever leaves a collector trade
this way always, even without having taken anything.

### 4.4 Pending items of this section

- The game closes the trade by itself after five minutes (with the same effect as closing, but sending the guild's experience
  once per member in the game, which looks like a bug); it stays out until there is a session clock.
- Dropping the connection with the trade open: the game does not make it clear; here only the trade mark is released and the collector stays.
- The game notes in the record the same item that the collector did not have; here it is not noted (an obvious bug).
- The object number of the collector's items in the window (here, that of the model).

## 5. Attacking a collector (fight type 5)

This section is from the attacking iteration; it partly resolves the second pending item of §3.6.

### 5.1 Who can attack and how it starts (`GA909<ator>`)

The request is valid for a character that is not in a fight, not in a trade nor in dialog, and is not dead (no energy);
the collector must exist, not be in a fight and be on the character's map; a collector with an open trade refuses with
`Im1180`. The game does not look at the attacker's guild: a member of the same guild can also attack its own collector. Not
present here: expired signature, the server's fight lock, the aggression rule (`canAggro`); they stay out. The fight
starts already at placement, with the 45-second time as in fights against monsters; the attacker stays alone in team 0 and the
collector alone in team 1. Whoever is on the map sees the collector's actor leave (`GM|-<ator>`); the game also sends a fight flag to the map,
which the fights here do not yet do (pending item). A collector in a fight does not open a trade and does not appear as an actor
to whoever enters the map.

### 5.2 The collector as a fighter

Level equal to the guild's; maximum life `100 * nível`; action and movement points 0 and initiative 0 (the game does not give base characteristics
to the collector); resistance to each of the seven types of `min(50, nível / 2)`; spells the guild's
(451 to 462) at its levels, the level-0 ones left out. The collector's AI (model 7) is not ported: the collector does not
play (like a monster without AI). No experience or item reward for dying, and the fight does not count challenges. Fighter line:
`+<célula>;1;0;<ator>;<nome>;-6;6000^100;<nível>;1;2;4;<resistência>x7;<vida>;<PA>;<PM>;<time>` (the collector's parts are the game's;
the end follows the layout of the monster lines here, not checked with the client).

### 5.3 Notices to the guild

When it starts, to each member in the game: `gITM` (the panel), `gITp+<ator>|<id36>;<nome>;<nível>;0;` per attacker (list of the
attackers), `gITP+<ator>` (list of the defenders, empty) and `gA<A><nome>|.|<x>|<y>` (notice). When it ends: `gITM` and `gA<S ou D><nome>|-1|<x>|<y>`
(`S` the collector survived, `D` died). The coordinates only exist for the zaap maps (0,0 on the others, as in §3.5).

### 5.4 The end

The attackers win when the collector dies (the fight ends right away, as with monsters). Then the collector leaves the list and the
map; the map starts waiting from when the collector was placed (§3.3); what it kept goes to the winners: the kamas, the
game divides twice by the number of winners (the ceiling of the division and then the floor of each one's share); each winner
takes `piso(itens / vencedores) + 1` of the collector's items, shuffled, and each whole item (the whole stack); the experience
of the collector, divided (floor) among the winners who have a guild (any guild), goes to the guild of each one of them and to the
experience the winner gave (it appears in the end-of-fight entry, guild field). The winners do not gain experience
of their own. If the collector wins, it stays on the map, becomes an actor again, and the attackers lose as in a lost fight (energy
etc.). The collector's share in a fight won against monsters (§3.4) does not apply.

### 5.5 Pending items of this section

- Defending: done on 18/12 (§6.5).
- The collector's AI (model 7).
- The fight flag on the map and the `GJK` counter for whoever is on the map.
- State 2 (fight already started) of the `gITM` panel: the panel shows 1 throughout the fight; the defender slots are always 7.
- The type 5 fight sends the end with the challenge type (0) in the header; kept as that of monster fights.

## 6. The creation panel through dialog, forbidden maps and the lost fight

This section is from iteration 3 (`gn`, forbidden maps, credit in a lost fight).

### 6.1 The creation panel opened by a dialog answer

A dialog answer can have the action to create a guild (in the dialog file, `C` with no fields: `R<resposta>:C`; the
importer does not write it yet, it goes as `X`). The dialog ends (`DV`) and then: whoever is in a fight, in a shop, at the bank or
at the workshop is not served; whoever already has a guild receives `gCEa`; whoever has the guildalogema (model 1575) receives `gn`, loses one
unit of the item (the game writes the loss in the notice `Im022;-1~1575`, and the removal count it makes with -1 actually adds
one; here one is taken, as the notice says) and receives the notice `Im022;-1~1575`; whoever does not have the item receives nothing (the game shows
a text we do not have). The panel opened this way has already spent the item: on the temple map (2196) the creation (`gC`, §1.3) charges
another guildalogema, as the game does.

### 6.2 Forbidden maps for the collector

After `Im1168;1` (the map already has a collector) and before the guild limit, the position is refused with `Im113` on the arena maps
10131 to 10138 (the game compares the map number with the text of the list, so numbers that are part of the text would also be refused;
this is a bug of the game and here the list applies). The game also refuses the maps with fewer than two fight start points
and those marked as without a collector, and limits one collector per guild subarea (`Im1168;1`, after the wait);
the subarea limit uses the importer's data (§6.5); the maps with fewer than two start points and those marked without a collector still have no data (pending item).

### 6.3 The collector's credit in a lost fight

In a fight against monsters on a map with a collector, the game also puts the collector's entry at the end of the fight when the
characters lose. There the experience, the kamas and the items come out of what the losers give (the totals come from the losing side,
which are the characters: no monster experience, no kamas, no items), so the credit is zero. Here the entry appears
with zeros and the collector does not change.

### 6.4 Pending items of this section

- The importer writes `C` for the guild-creation action of the dialogs.
- The text shown to whoever opens the panel without the item.
- The maps without start points and those marked without a collector. The subarea data comes from `mapas-posicao.txt` (§6.5); until the file is in the package, the rule never refuses.

### 6.5 Subarea limit, defenders, AI and the guild's enclosure (18/12)

- **Subarea.** After the wait, the game refuses the collector with `Im1168;1` when the guild already has another in the same subarea of the
  map. The server has the rule (`Collectors::subarea_taken`) and the map position table (`mapas-posicao.txt`, `load_map_positions`, spec 46 §31): the subarea of each map comes from it, and
  the coordinates of the notices (`gITM`, `gA`) too (before, only those of the zaaps). Without the file the rule never refuses and
  the coordinates go back to those of the zaaps.
- **Defenders (`gTJ<id>`, `gTV<id>`).** Whoever has a guild and is free (out of fight, conversation, shop, bank, workshop) enters the
  list of defenders of a guild collector that is in a fight, up to eight (the team's size); leaves with `gTV`. Entering twice
  does not count. The list disappears when the fight ends. The guild receives `gITP+<coletor>|<id36>;<nome>;<figura>;<nível>;<cores em base
  36>;` at each change. **In the team (T283).** When the last attacker is ready, or the placement time ends, the defenders
  from the list who are in the game and out of fight enter team 1 in a free cell of it, ready, coming from any map (the session
  of the defender adopts the fight and its map on the next line); whoever cannot enter leaves the list; each one of the list receives
  `gITP-<coletor>|<id36>`. The defenders stand on the collector's side: if it dies, the attackers share what it kept
  (the rest of §5.4 applies only to the attackers) and the defenders lose as the losing side (energy, weapon); if it wins, the
  defenders win and the attackers lose. The `GE` marks the side of each one (2 winner, 0 loser) when there are defenders.
  AI 7 already chooses enemies by team. Stand-in: the game gives 15 more seconds of placement after the defenders enter; here the
  fight starts right away.
- **Collector AI (model 7).** Seven steps per turn, in a phase that goes up one at each step with an enemy: phase 0 uses one of the
  reinforcement spells (461, 451 to 454) on itself and stays in the phase while another remains; phase 1 uses 460 on an enemy up to twelve cells away with
  more than one effect; phase 2 uses the first attack (458, 456, 457, 462) that reaches the nearest enemy (458, the stone, only where
  it hits two or more); phase 3 uses 459 on itself; phase 4 flees from the enemies. Without an enemy, it flees and the phase does not go up. Here there is no walking
  to range, and the debuff's enemy is the first in the fight order.
- **`gf<mapa>`.** Teleport to the guild's enclosure: without a guild or an enclosure of another guild, `Im1135`; without the item of model 9035,
  `Im1159`; with it, it spends one (`Im022;1~9035`) and goes to the enclosure's house. In a fight or busy, nothing.
