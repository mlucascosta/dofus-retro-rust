# 54 — Houses and chests

Scope: the houses in the world (door, inside map, price), buying and selling, the door code, entering and leaving, the guild
house and its rights, and the chests inside the houses (open with a code, put in and take out items and kamas). This file
grows by rounds; each round has its own section. Game rules; where something is not clear, it stays out and goes into the list of
pending items of the section.

**Status: rules not yet proven against the real server running.**

## 1. Houses: table, owner, buy, sell, code, enter

### 1.1 What the community describes

Community guides say that a house for sale has a sign on the door, that each account can have only one house, that whoever
buys pays the sign's price to the seller, that the owner puts an eight-digit code on the door and that whoever does not know the code
does not enter. They also say that the owner can put the house up for sale at any price and take it off sale. This matches the game.
Divergences, which stay as pending items: the community speaks of a tax on the sale and of a house that goes back on sale when the
owner disappears for a long time; the game here has neither of the two.

### 1.2 The house table

Each house has a number, a map and cell for the door (outside), a map and cell for the inside, and the starting price. The importer
writes `casas.txt`, one line per house: `número:mapa da porta:célula da porta:mapa de dentro:célula de dentro:preço`.
The dump table has the columns `id`, `map_id`, `cell_id`, `mapid`, `caseid` and, when it exists, `saleBase` (the price); without
the column the price is 0 and the house is not for sale. A line that does not read is left out and reported; a repeated number: the first one counts.
Without the file there are no houses.

What changes in the game is stored per house: owner (the account, or nobody), sale price (0: not for sale), code (text;
`-` when there is none), guild (0: none) and guild rights (a number, see 1.9). A house that has not changed yet has
nobody as owner, starting price, code `-`, guild 0 and rights 0. The state goes to storage (format 10,
table `houses`).

### 1.3 Objects and skills

The door of a house is an interactive object of one of the graphics from 6700 to 6776 on the door cell. The skills are:
81 lock (set a code), 84 enter, 97 buy, 98 and 108 sell (or change the price). The house of a door is the one that has that map
and that door cell; without a house, nothing happens. The same skills 81, 97 and 98/108 also arrive from inside the house
through the panel (`GA507<habilidade>`) and apply to the house the character is in (see 1.4).

### 1.4 Entering

Skill 84. If the inside map does not exist, or the inside cell is not walkable, the house is broken and nothing happens (the
game sends a text; the text is not clear, see pending items). Built: `Im1118` and nothing else. After that the character
starts to "be in the house" of this door (the game keeps the house, even when the entry did not work), and the house tries to receive it:

1. In a fight or busy (dialogue, shop, bank, exchange, workshop, stable, zaap list, code window): nothing else.
2. The owner (same account), or a member of the house's guild when the house grants the right "enter without code" (see 1.9): enters without
   code.
3. House with an owner: the server asks for the code, `KCK0|8` (the 8 is the number of digits).
4. House without an owner: enters without code.

Entering means: the character goes to the inside map and cell (a map change; the client asks for the content again) and the
code window closes (`KV`). The character stops "being in the house" when it reaches the door's map (outside).

`KK0|<código>`: the server tries to enter with the code, for the house the character is in. Enters when the code equals the
stored one and the house does not have the right "entry forbidden to outsiders of the guild" (see 1.9; the game does not check whether whoever
types is in the guild). Otherwise it answers `KKE` and `KV`. The client's `KV` closes the window.

### 1.5 Lock (set the code)

Skill 81: the character becomes "setting a code" and receives `KCK1|8`. `KK1|<código>` changes the code: it only counts if the character
is the owner; the new code is all the text after the `|` (the game does not check size or content); in any case the
window closes (`KV`). Without being "setting a code", `KK1` does nothing.

### 1.6 Buy

Skill 97 at the door: the character starts to be in the house and receives `hCK<casa>|<preço>`. The client answers `hB`:

- if the character (account) already owns some house: `Im132;1` and nothing else;
- if it does not have the kamas for the price: nothing happens (the window stays open);
- otherwise: pays the price; the items of the house's chests go to the bank of the old owner (when there is one), the kamas of the chests (plus
  the price) go to the bank of the old owner (when there is one; without an old owner the kamas of the chests vanish); the chests go back to having zero
  kamas, code `-` and the buyer as owner; the house comes to have the buyer as owner, price 0, guild 0, rights 0 and
  code `-`. The buyer receives the sheet (`As`) and `hV`; whoever is on the door's map receives again the notices of the houses of the
  map (1.8). The old owner, if in the game, receives a notice: "A house that belonged to you was sold for N kamas".

The game does not check whether the house is for sale (price 0) before selling; here buying a house with price 0 is refused (a
house that is not for sale cannot be taken for free; see pending items).

### 1.7 Sell

Skill 98 or 108: if the character is the owner, it receives `hCK<casa>|<preço atual>`. The client answers `hS<preço>`: it only counts
for the owner; the server sends `hV` and `hSK<casa>|<preço>`, stores the price and resends the notices of the map's houses to whoever is
on it. Price 0 takes the house off sale. A price that does not read as an unsigned number does nothing (the game would accept a
negative price, which also means "not for sale"). The client's `hV` closes the window.

### 1.8 Notices of a map's houses

When the character enters a map (content request, `GI`), it receives one notice per house whose door is on the map:
`hP<casa>|<dono>;<à venda: 1 ou 0>` and, if the house has a guild, `;<nome da guilda>;<brasão>` when the crest shows to it
(1.9). The owner shown is the account name (see pending items); without an owner, empty. Whoever owns the house also receives
`hL+|<casa>;0;<à venda>;<preço>` (the `0` is the access field, which the game never changes). A guild with fewer than 10 members
(and number greater than 2) loses the house at that moment.

### 1.9 Guild house rights

The rights are bits: 2 show the crest to the guild members, 4 show the crest to the others, 8 guild members enter
without code, 16 nobody enters by the code (entry forbidden to outsiders), 32 guild members open the chests without code,
64 chests forbidden to outsiders, 128 guild members teleport to the house, 256 rest (the game does not use this bit for
anything; pending item). The value 1 and the bits above 256 are not house rights (the game falls into an error with them; here they are
discarded). Who changes these rights and how the house enters and leaves the guild is in section 3.

### 1.10 Expel

`hQ<id>`: the owner sends out a character that is on the same map (inside the house), in the game and out of a fight: it goes
to the door's map and cell, and receives `Im018;<nome do dono>`. Whoever is not the owner does nothing.

### 1.11 Pending items of this section

1. The text the game sends when the house is broken (inside map missing or cell that does not walk) is not clear: nothing
   is sent.
2. The owner's name in the notice is the account's nickname; the game server here only knows the account name and uses that.
3. The game does not check a price of 0 on purchase; here we refuse (see 1.6). The author decides.
4. Teleports to one's own house by item (item actions "go home") stay with the return of the items.
5. Community divergences (1.1): tax on sale and abandoned house.

## 2. Chests: table, open, code, items and kamas

### 2.1 What the community describes

Community guides say that each house has chests, that the chest opens with a code that the owner chooses, that the owner and the
authorized guild members open it without code, that the chest keeps items and kamas with no weight limit, and that two players can
look at the same chest at the same time. This matches the game. Divergence, which stays as a pending item: the community says
anyone who knows the code opens the chest; in the game here this only applies to members of the house's guild (see 2.4).

### 2.2 The chest table

Each chest has a number, house, map and cell. The importer writes `baus.txt`, one line per chest: `número:casa:mapa:célula`,
from the dump table `world_base_trunks` (columns `id`, `id_house`, `mapid`, `cellid`); a line that does not read is left out
and reported; a repeated number: the first one counts. What changes is stored per chest: house, map and cell (for the chest that the game
creates by itself, see 2.3), owner (the account, or nobody), code (`-` when there is none) and kamas. The state goes to storage
(table `chests`, format 10). The chest's items are inventory objects under the name `#<número do baú>`, as the bank's
are under the name `@<conta>`; the object numbers remain unique in the world.

### 2.3 Objects and skills

The chest is an interactive object of graphic 7350, 7351 or 7353 on a cell of the house's inside map. The skills are 104
open and 105 set the code. Opening only counts with the character "in the house" (1.4). When the cell has no chest in the table, the game
creates one: from the house the character is in, on that map and that cell, with the house's owner, code `-` and zero kamas, with the number
after the largest. Here the chest is only created when the map is the house's inside map (the game does not check; see pending items).

### 2.4 Open

Skill 104; in a fight or busy: nothing. If the house's owner is the character (same account) and the chest's owner is someone else, the chest
becomes theirs. Then:

1. The chest's owner, or a member of the house's guild when the house grants the right "chests without code" (1.9): opens without code.
2. A member of the house's guild without that right: receives the code request `KCK0|8`, and the next `KK0|<código>` counts for the
   chest: opens when the code equals the chest's; otherwise `KKE`, `KV`, and the request ends. It does not check the right "chests forbidden to
   outsiders".
3. Whoever has no guild and the house grants the right "chests forbidden to outsiders": receives the text "this chest only opens for
   guild members" and nothing else.
4. Chest with an owner (from someone who is not in cases 1 to 3): receives the request `KCK0|8`, but the game does not mark the request as a chest one, so the
   next `KK0|<código>` is read as the code of the house's door (1.4). In practice a visitor without a guild does not open the chest
   (see pending items).
5. Chest without an owner: nothing happens.

Opening means: `ECK5`, `EL<conteúdo>` (the list like the bank's, objects `O<objeto>;` and `G<kamas>` when there are any) and `KV`; the character
keeps the chest open. Several characters can have the same chest open. `EV` closes it.

### 2.5 Chest code

Skill 105 (the owner is not checked): the character receives `KCK1|8` and becomes "setting the chest code". `KK1|<código>` changes the
code only when the chest's owner is the character's account; the window closes (`KV`) in any case.

### 2.6 Items and kamas

The bank rules apply (spec 21 §4) with these differences. `EMO+<objeto>|<quantidade>` puts from the bag into the chest, `EMO-` takes out.
A quantity of 0 or negative does nothing; more than there is, takes what there is. An equipped object, or an object that already has a recorded owner (the
effect 987), does not enter the chest. The chest does not go past 10000 different objects; going past, nothing enters (the game sends a text that
is not clear; see pending items). An object equal to one already in the chest adds the quantity to it. Whoever moves receives the packets
of the bag and those of `EsK` of the chest, and the others who have the same chest open receive those of `EsK` (`EsKO+<objeto>|<quantidade>|
<modelo>|<efeitos>`, `EsKO-<objeto>`, `EsKG<kamas>`). `EMG<kamas>` puts kamas in the chest (positive, cut to what the character has)
or takes them out (negative, cut to what the chest has); whoever moves receives the sheet (`As`).

### 2.7 Buying a house and the chests

On purchase (1.6): if the house had an owner, the items of each chest go to the bank of the old owner; the kamas of each chest go to
their bank together with the price; the chests keep zero kamas, code `-` and the buyer as owner. Without an old owner the items
stay where they are and the chests' kamas vanish.

### 2.9 The trash bin (skill 153)

A trash bin (an object that is not a chest) with skill 153 opens the chest that the table keeps on its cell, without code and inside or
outside a house (the game opens it with the key `-`). Whoever already has the chest open is blocked: the second receives `Im120`. A cell without a chest
in the table: nothing. The chest opened this way uses the same object and kamas exchanges (§2.6).

### 2.8 Pending items of this section

1. A visitor without a guild cannot open the chest with the code (the code goes to the door). The game seems not to have
   wanted this; the author decides whether the code starts to apply to the chest.
2. The game, when the house the character is in is its own and the chest belongs to another owner, compares the character's number with the account's;
   here only the rule of 2.4 applies (the house's owner becomes the chest's owner when opening it).
3. The texts of the full chest and of the guild-only chest are not clear; they go as simple notices.
4. The chest created by itself only on a house's inside map (2.3) and the items with a recorded owner (2.6) are handled here, not by the game.
5. Skill 153 (trash bin) opens a chest: done on 18/12 (§2.9).

## 3. Guild houses: putting in the guild, rights, list and teleport

### 3.1 What the community describes

Community guides say that the owner of a house can put the house in their guild, that the guild needs at least ten
members and that the number of the guild's houses grows with its level (one every ten levels). They say the owner chooses what the
guild can do: see the crest on the door, enter without code, open the chests without code, teleport to the house with the guild potion.
This matches the game. Divergence, which stays as a pending item: the community speaks of a limit of one house per guild
from level 10 and of a rest right; the game here limits by level divided by ten and does not use the rest right.

### 3.2 The guild panel of the house

`hG` (no text), with the character in a house (1.4) and in a guild: the server answers `hG<casa>` when the house has no
guild, or `hG<casa>;<nome da guilda>;<brasão>;<direitos>` when it has one. `hG+` puts the house in the character's guild, with rights 0,
and `hG-` takes the house out of the guild (rights 0); after both the server sends the panel again. `hG<número>` stores the rights
(only the bits of 1.9 remain). `hG+` is refused silently when the guild has fewer than 10 members (and number greater than 2) and with
`Im1151` when the guild already has too many houses: the guild's level divided by ten (and number greater than 2). The game does not check
who the character is; here only the house's owner (same account) does this (see pending items).

### 3.3 The house list in the guild panel

`gIH` (from the guild panel): the server answers `gIH+` followed, for each guild house with rights greater than 0, by
`<casa>;<dono>;<x,y>;0;<direitos>`, separated by `|`. The owner is the account name and the `x,y` would be the coordinate of the house's inside map;
the server here does not have the coordinate of the maps and leaves the field empty (see pending items).

### 3.4 Teleport to the guild house

`gh<casa>`: no guild, `Im1135`; in a fight or busy, nothing; house nonexistent, nothing; house of another guild, `Im1135`; house
without the teleport right (128), `Im1136`; without the item of model 8883 in the bag, `Im1137`. With all of that: spends an item 8883
(`Im022;1~8883`) and the character goes to the house's inside map and cell.

### 3.5 Leaving the guild and the end of the guild

When the owner of a house leaves the guild or is expelled, their house leaves the guild (guild 0, rights 0). When the guild
ends (the last member left), all its houses leave the guild.

### 3.6 Pending items of this section

1. The game lets any guild member in a house put the house in the guild and change the rights; here only the owner. The author decides.
2. The list (3.3) now brings the coordinate of the house's inside map when a zaap knows it (18/12); without a zaap it is empty. The owner's nickname is the account name, which is the nickname here.
3. The rest right (256) stays stored and does nothing, as in the game.
4. When the guild loses members and falls below 10, the house only leaves it when someone sees the door's map (1.8), as in the game.
5. The game, when a member leaves, releases their house if the guild has any house; here it releases their house when it is the guild's.
6. Whoever reaches the house by the guild teleport does not become "in the house" (1.4), as in the game; so they do not open chests until they pass through the door.
