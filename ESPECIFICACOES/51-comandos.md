# 51 — Player commands (chat) and administration commands (console)

Scope: the commands the game accepts by text. There are two channels: the **map chat**, where a line starting with
`.` is a player command, and the **administration console**, the client's `BA<texto>` message, which only answers to
characters that have an administration group. This file grows as commands are added; each group of commands has its own section.

## 1. Access: groups, not numeric levels

The game **has no GM level on the account**. Access is an **administration group**, stored **on the character** (integer;
`-1` = no group). Each group has: number, name, an "is a player" flag and the set of commands it
can use (or "all"). The groups the game ships with:

| Group | Name | Commands |
|---|---|---|
| 1 | Fondateur | all |
| 2 | Administrateur | all |
| 3 | Community Manager | fixed list (see `commands.rs`, table `COMMUNITY_MANAGER`) |

Both "is a player" flags are false in the three groups. There are no other groups; an unknown number is
"no group" for access purposes.

Project note: the task asked for a "GM level field on the account". The game does not do that, so the field went to the
**character** (`group`), and the database format went from 3 to **4** (3 was already the one for hashed passwords). The
character record went from version 1 to 2 (`group` field at the end); a v1 record is read with group `-1`. Migrating from
format 3 to 4 only rewrites the format number; no data is lost. To create the first administrator without a
console, the character's text line accepts the suffix `:g<número>` (before the `:j…` of the crafts, or after).

## 2. The console (`BA<texto>`)

- The message is split into words by space; the first one is the command.
- Whoever has no group that knows it: the game **disconnects** the player (no group). This is followed: suit: without a group, the session closes.
- If the group does not have the command: reply `Commande invalide !` (normal notice).
- The comparison with the list of a restricted group is **exact, case-sensitive**; an "all" group accepts any name, and
  a name nobody implements gets no reply. The implemented commands compare case-insensitively.
- Internal error during the command: the player receives `Error: <causa>` as a normal notice.
- Every output text goes in `BAT<tipo>|12||<texto>` (the client version is greater than 1.35.0): type 0 normal, 1 error,
  2 success.
- Each console line from a character with a group is recorded in the server log (account, character, line).

### Loop 1 — commands ported

| Command | Effect |
|---|---|
| `HELP [parte]` | no argument: the group's name and all the group's commands, with arguments and description; with an argument: only the commands whose name contains the text (uppercase) |
| `TP <mapa> <casa> [nome]` | teleports; map that does not exist → "MapID invalide."; cell outside the map → "cellID invalide." (here only the character itself is teleported; the named target is a pending item) |
| `GON`/`GONAME`/`JOIN <nome>` | goes to the character (same map and cell as theirs); name that does not exist → "Le personnage de destination n'existe pas." |
| `INFOS` | time online in d/h/m/s and connected players |
| `SAVE` | saves the state and replies that the save was started |

The `COMMANDS` table in `commands.rs` only brings the commands that already have code (name and arguments as in the game; the description
is not in the reference); `HELP` lists the group's ones that are in it. The names that group 3 lists and that do not yet have code reply
nothing. Group 3's list **does not contain `HELP`** (nor `LEVEL`, `KAMAS`, `ITEM`, `SETGROUPE`…): for it `HELP` is
"comando inválido", as in the game.

Target on another connection: each connection is its own session, so `TP … <nome>` and `GON … <nome>` leave an **order**
in the presence (`Teleport`, `Kick`); the target's connection carries it out on the next tick (up to ~1 s) and replies to the target as to a
map change. Target in a fight: refused. Target not in the game: the game changes the character offline; here it
refuses (pending item).

## 3. Player commands (map chat, channel `*`)

- A line starting with `.` is a command and **does not** reach the map; the server replies `BN` at the end. The `|` is removed
  from the line before everything.
- The name matches by **case-insensitive prefix**, and the line must be **longer** than `.` + name
  (`.help` matches; `.infosxyz` also matches with `infos`). The test order is fixed (below).
- An unknown command replies with the help text.
- Reply to the player: `cs<font color='#B9121B'>texto</font>`.

Test order: help, all, noall, staff/admin, deblo, infos, master/maitre/maître/maestro, pass, interval,
start/astrub, walkfast, vip, savepos, transfert, banque, groupe, event, auction.

### Loop 1 — ported

| Command | Effect |
|---|---|
| `.help` | the help text |
| `.infos` | time online and players online |
| `.staff` / `.admin` | lists the connected characters with a group (group name and name), except the invisible ones; with none, its own notice |
| `.deblo` | if the cell the character is on does **not** walk: goes to a random free cell of the same map; if it walks: "Você não está bloqueado." Does not act in a fight |
| `.savepos` | returns to the save point (does not act in a fight) |
| `.start` / `.astrub` | goes to map 952, cell 250 (does not act in a fight) |

## 4. Pending items (loop 1)

- The output texts are not in the reference (the game has them in translation files of a specific server); only the effect counts.
- The console's `INFOS` in the game also lists the virtual machine's memory and threads: not applicable.
- Outside this section, the player commands: `.all`/`.noall` (cross-server general channel), `.master`/`.pass`/
  `.interval` (group mules), `.transfert`, `.banque` (requires subscription), `.groupe`, `.event`, `.auction`, `.vip`,
  `.walkfast`.
- The game's prison state and `cantTP` (which prevent `.start` etc.) do not exist here yet.
- Invisibility (`INV`) does not exist yet: `.staff` lists all connected characters with a group.
- `.deblo`: the game also excludes from the choice the cells with an object, pen and end-of-movement cells, and those of groups of
  monsters and players; here only the cells that do not walk and NPC cells are excluded.
- `TP` to an offline target, and the target that only enters the game after the teleport (still without `GI`): no handling.
- The console commands have no rate limit; the game does not either.

## 5. Loop 2 — commands ported

Target of a command: the game looks for the character **online** by name; where the text says "or the own one" it is because the game
falls back to the character itself when the name does not exist (and does not reply with an error).

| Command | Effect |
|---|---|
| `KICK <nome> [motivo]` | no name: error "informe o nome"; a name not online: error; otherwise the target receives `M018\|<quem expulsou>;` (with `<br>motivo` when there is a reason) and the connection closes; success for whoever kicked |
| `KAMAS <qtd> [nome]` | adds (or removes, if negative) kamas of the target or of the own character; value that is not a number: "valor incorreto"; zero: "valor inútil"; the result stays between 0 and 1.000.000.000; the target receives the sheet |
| `LEVEL <nível> [nome]` | target or the own one; level below 1 counts as 1, above the maximum (200) counts as the maximum; **only goes up**: if the current level is lower, the character goes to the requested level with its minimum experience and full life, and the target receives `AN<nível>` and the sheet; success (type 2) even when nothing changed; text that is not a number: "nível inválido" |
| `ITEM <modelo> [qtd] [jp]` | creates the object in the bag of whoever types; model 0 or nonexistent: "o modelo N não existe"; quantity below 1 counts as 1; replies "criação do item N concluída"; sends the object, the sheet and the pods |
| `NGO <nome> [destino]` | takes the target to the destination (or to whoever types); target offline: error; target in a fight: error; destination offline: error |
| `DEBUG <nome>` | takes the target to the save point; without a name does nothing; target in a fight: error |
| `SETGROUPE <grupo> [nome]` | -1 removes the group; a number without a group lists the groups ("-> id - nome"); without a name: error "nenhum jogador"; target not online: nothing; otherwise records the group and the target receives `BAIO` (with group) or `BAIC` (without) |
| `ANAME <texto>` | sends everyone online a `Im116` message with the name and group of whoever wrote; the text loses `<` and `>` when a tag does not close |

Pending items:
- `ITEM`: the game draws the object's attributes (or uses the maximum with `MAX`) and accepts a fifth argument that binds the
  object to the cited player; the server does not draw object attributes yet (the shop also gives the object without attributes),
  so `jp` and the fifth argument are read and ignored. Creation objects without a template text and mount certificates
  (the game handles each one separately) were not ported.
- `LEVEL`: the game also gives 5 capital points, 1 spell point and the spells of the level; the server does not yet store
  these points. Without an experience table the level goes up but the experience has no value of its own.
- `KAMAS` and `LEVEL` with a name that is not online fall back to the own character, as in the game.
- `SETGROUPE`: the game only looks for characters online; here too.

## 6. Loop 3 — commands ported

| Command | Effect |
|---|---|
| `STARTFIGHT` | outside a fight: "você precisa estar em uma luta"; in a fight: forces the start of the fight of whoever types (everyone in the fight becomes ready; the start is the same as the last ready one) and replies that the fight started |
| `INCARNAM` | teleports whoever types to map 10292, cell 284 |
| `ASTRUB` | teleports whoever types to map 7411, cell 311 (the player's `.start` goes elsewhere: map 952, cell 250; these are two destinations of the game) |
| `A <texto>` | sends everyone online `Im116` with the prefix `<b>Server</b>`; without text: error |
| `ENERGIE <n> <nome>` | both arguments are required (without them the game does not reply); target not online: nothing; adds `n` to the target's energy, at most 10000; the target receives the sheet |
| `LIFE <pct> [nome]` | percentage from 0 to 100 of maximum life; the target falls back to the own character when the name does not exist; bad number: "valor incorreto"; the target receives the sheet |

Pending items:
- **`SPAWN`** (monster group on the cell of whoever types, in the format `monstro,graumin,graumax;…`, grade drawn among those
  that fit the range, group that is not fixed): not ported. It requires groups created at run time; today the groups of a map come from the table and each one is found by its order number (`Monsters::group(mapa, k, …)`), and
  the presence, the encounter and the fight start from that number. A record of groups created at run time touches `monsters.rs`,
  `combat.rs` and the presence (and the work of the dungeons).
  It is left for its own round.
- `STARTFIGHT` when the fight has already started: the game calls the start again and replies the same text; here nothing changes and the
  reply is the same.
- `ENERGIE`: the game accepts a negative sum (energy below zero). The server uses -1 as "dead"; a sum below
  zero, or a dead target, changes nothing (pending item).
- Of the game's catalog commands still without code: `WHO`/`WHOALL` (they need a class name and IP), `MUTE`/`JAIL`/
  `BAN…` (account state does not exist yet), `RES` (ghost and phoenix statue exist, but the game changes states
  that we do not store yet), `KICKALL`, `SHUTDOWN`/`EXIT`/`ETATSERVER`, `MORPH`/`SIZE`, `ADDNPC`/`DELNPC`, the trap ones
  (`…TRIGGER`), the fight-map ones (`…FIGHTPOS`, `…SF`), the mission, crafting and guild ones, the sub-area monster ones
  and the raw packet ones (`SEND…`).

## 7. Moderation and lookup batch 1 (18/12)

Code in `session/console_admin.rs`; state in `moderation.rs` (in the `Presence`); replies to the player in Portuguese in
`retro_game::texts` (`admin_*`). One test per command.

| Command | Effect |
|---|---|
| `WHO`, `WHOALL`, `WHOFIGHT` | list (first 30, all, only those in a fight): name, number, class, sex, level, map and "Luta"; `WHO` counts those above the limit; with nobody in a fight the text says so |
| `WHOIS <nome>` | the characters of the target's account, with the group and "banido" (the game groups by IP; there is no IP here) |
| `MAPINFO` | players and NPCs of the map of whoever types |
| `ETATSERVER <n>` | stores the server state (1 without a number) |
| `SHOWITEM`, `SHOWBANK <nome>` | objects (number, model, quantity) and kamas of the character or of the account's bank |
| `JAIL <nome>`, `UNJAIL <nome>` | prison: map 666, one of four cells drawn at random; an administration group cannot be jailed; target in a fight or offline: error; `UNJAIL` takes to the save point only those who are on the prison map |
| `BAN <nome> [dias]`, `BANACCOUNT <conta>`, `BANBYID <n>`, `UNBAN <nome>` | ban or free the account (without days, forever); whoever is online receives the kick (in a fight, only the `Im1201` notice); a banned account no longer chooses a character. Memory only: the refusal at login and the saving belong to S1 |
| `KICKALL` | kicks (`M04`) everyone who has no group |
| `RES [nome]` | dead from energy comes back with 1000; the others get full life; in a fight: error |
| `SHUTDOWN <1\|0> [min]`, `EXIT` | schedules (30 min without a number) or cancels the restart; at 15 min or less it blocks fights; warns everyone (`Im115`); at the end of the countdown, or with `EXIT`, the server clock saves and exits (`net::restart_tick`). The game, when cancelling, leaves the fights blocked; here they are released |
| `FREEZE`, `NOAGRO`, `BLOCKFIGHT`, `BLOCKMAP`, `BLOCKTRADE`, `SETMAX`, `WALKFAST`, `MPTOTP` | store the marker or the block and reply; **the game does not read them yet** (walking, aggression, fight, map, trade and the player limit) |
| `SPELLPOINT`, `CAPITAL <n> [nome]` | add (or remove, down to zero) points; the target receives the sheet |
| `DELINVENTORY <nome>` | deletes all objects (`OR` for each one and the sheet) |
| `SEND`, `SENDTO`, `SENDTOMAP` | raw packet to oneself, to a player, to the map |
| `SHOWRIGHTGROUPE <grupo> [parte]` | catalog commands that the group has |
| `JOBLEFT` | releases the workshop that is waiting |

Pending items: IP commands (`BANIP`, `BANBYIP`, `UNBANIP`, `MUTEIP`, `UNMUTEIP`; the game server does not store the IP), `KICKFIGHT`,
`RENAMEPERSO` (the name is the key of the objects), `SPAWN` (§6), `XPJOB`, `LJOB` and the rest of set 2.

## 8. Administration batch 2 (18/12)

Code in `session/console_lot2.rs`; replies in Portuguese in `retro_game::texts` (`admin_*`). One test per command.

| Command | Effect |
|---|---|
| `SHOWPOINTS [nome]` | "<nome> possui N ponto(s) de loja"; N is the points of the character's account in the warehouse (0 without a warehouse or without the account) |
| `SHOWSTORE <nome>` | the objects of the character's stall (number, model, quantity), between two lines of `=` |
| `ONLINE [nome]` | saves and kicks the player (`M04`) so they enter again with the state read back; on oneself it only saves and replies |
| `XPJOB <ofício> <xp> [nome]` | adds experience to a craft the target knows; value that is not a number, craft -1 or negative experience: "valores inválidos"; craft the target does not have: error; the target receives `JX` (and `JN` if it levelled up) |
| `LJOB <ofício> [nome]` | the target learns the craft at level 1 (`JS`, `JX`, `JO`); number that is not a craft: "valor inválido" |
| `DELJOB <ofício> [nome]` | the target forgets the craft; number below 1 or a craft the target does not have: nothing; name not online: error |
| `RENAMEGUILDE <antigo> <novo>` | renames the guild (case-insensitive on the old name); guild that does not exist or name already used: error; saves the guilds |
| `RENAMEPERSO <antigo> <novo>` | renames the character (any one on the list, not only those online); the objects and the stall go along; name already used: error; the game does not check the letters of the new name, nor does this one |
| `LISTEXTRA` | "não existe nenhum monstro extra" (the server has no extra monsters) |
| `LISTTYPE <tipo>` | the numbers of the object models of that type, in order |
| `ITEMSET <panóplia> [MAX]` | one object of each piece of the set in the bag of whoever types; set 0 or unknown: error |
| `RESET [nome]`, `RESETALL` | zeroes the bought points (base and vitality) and returns 5 points per level after the first to capital; `RESETALL` applies to all characters on the server |
| `LOG` | turns the console log on and off (just the marker) |

### Recorded ban

The ban (`BAN`, `BANACCOUNT`, `BANBYID`, `UNBAN`) now goes to the database (`store`, table `bans`: account and the second
when it ends, or without an end), on each change, and the server reads it again on startup. The refusal when choosing a character (`AS`)
already existed (§7) and now holds after a restart.

Pending items of set 2:
- `SPAWN` (§6), the IP ones (`BANIP`, `BANBYIP`, `UNBANIP`, `MUTEIP`, `UNMUTEIP`: the game server does not store the IP).
- `KICKFIGHT`, `ENDFIGHT`, `ENDFIGHTNULL`, `ENDFIGHTALL`, `CLEANFIGHT`: they touch the fight engine, which another front is
  touching.
- `MORPH`, `SIZE`, `DEMORPHALL`, `FULLMORPH`, `UNFULLMORPH` (the character has no changeable appearance), `TITRE`, `INV`,
  `EMOTE`, `LSPELL`, `UNLSPELL`, `GETCASES`, `RETURNTP`, `SAVETHAT`, `APPLYTHAT`.
- Traps (`ADDTRIGGER`...), map (`ERASEMAP`, `RMOBS`, `MOVEMOB`, `ADDNPC`, `DELNPC`...), sub-area monsters,
  `SF`, `FIGHTPOS`, guild created by command, gifts, `RELOAD`, `UTILITY`.
- `RENAMEPERSO`: whoever is online sees the old name until they enter again; the name is the key of the objects and of the stall (done)
  and of nothing else the server stores by name (to check when the name stops being a key).

## 9. Batch 2 of player commands (18/12)

| Command | Effect |
|---|---|
| `.all <texto>` | one line in the general channel (`Im116`, with the time, "Geral" and the name), for everyone online who has not turned off the channel, the speaker included; `;` becomes `:` and `~`, `<` and `>` disappear; whoever has no group waits 10 s between two lines ("espere mais N segundo(s)"); jailed (map 666) does not speak; the channel turned off replies "seu canal geral está desativado". No sending to other servers (the server is only one) |
| `.noall` | turns the general channel on and off only for whoever typed |
| `.walkfast` | turns instant walking on and off (the same marker as the console, without checking the group; the game does not read it yet) |
| `.vip` | shows the VIP bonus text |
| `.banque` | opens the account's bank from anywhere (the game requires a subscription; here every account has one); no effect in a fight, jailed, or with bank, shop or workshop open |
| `.transfert [bank]` | with the bank open, moves to the bank every loose object from the bag (except models 491, 493 to 496); `bank` brings back only the objects without effects; replies "N objeto(s) transferido(s)" and shows the bank again; without the bank open: notice |
| `.master`, `.pass`, `.interval` | only the game's refusals: no group ("você não está em nenhum grupo"), not the leader, no master; the master mode (followers, passing the turn, interval) does not exist, so the group never has a master |

Pending items: `.groupe` (group with the other characters of the same connection), `.event`, `.auction`; the whole master mode;
`.transfert` without excluding the game's object types (potion, document, mission and others) and without the master variant
(collecting the followers' objects); `.banque` without the subscription.

`LISTMAP`: lists the maps that are in the same world position as the map of whoever types, `número | ` for each one, by the
world position table of the importer (spec 46 §31); without a position for the map, a line warns.

## 10. Batch 3 of administration and the group (18/12, T292)

Code: `session/console_lot3.rs` (commands), `edits.rs` (adjustments to the commands, memory only: the server goes back to the tables on restart),
`parties.rs` and `session/party.rs` (group). Texts in `retro_game::texts` (block "Console, lote 3").

**Group packets (S12b).** `PF+<id>` / `PF-<id>`: follow (compass `IC` on the followed one's cell, reply `PF+<id>`; the followed one
receives `Info` 052 with the name of whoever follows them); `PF-` undoes it (compass erased, `PF-`, the followed one receives `Info` 053). `PG+<id>` /
`PG-<id>`: the same for the whole group (`Info` 0178). `PW`: lists `x;y;mapa;2;id;nome` of each member. Leaving the group undoes
following. The live sheet `PM~` goes to the whole group when the member's life, level or position change (`LIFE` command, sheet
redone, end of fight).

**Address (IP).** Each connection stores the peer's address (`Presence::set_ip`). The server refuses connection from a banned address
(ban table, line `ip:<endereço>`).

| Command | Effect |
|---|---|
| `KICKFIGHT <nome>` | removes the character from the fight (the others see the exit; it returns to the map); a fight without one of the sides ends |
| `ENDFIGHT <0\|1\|2> [nome]` | ends the fight of the character (or of whoever types): 0 no winner, 1 red team wins, 2 blue team |
| `ENDFIGHTNULL [nome]` | the same with type 0 |
| `ENDFIGHTALL` | ends the fights not yet started (red team wins) |
| `CLEANFIGHT` | undoes the fights on the map of whoever types, without a winner |
| `SPAWN <monstro,min,max;...>` | monster group on the cell of whoever types (grade between min and max) |
| `RMOBS` | erases the groups placed by hand and brings back those that vanished from the map |
| `MOVEMOB` | a group on the map takes a step to a free adjacent cell |
| `ADDMOBSUBAREA <grupo>` / `GSMOBSUBAREA <4 números>` | puts the group on the maps of the map's sub-area / stores the sub-area limits (only stores) |
| `FINDEXTRAMONSTER` | lists the maps of the extra monsters |
| `MORPH <figura> [nome]` | changes the figure (-1 returns the own one); `FULLMORPH <figura>` does it on whoever types; `UNFULLMORPH [nome]` and `DEMORPHALL` return it |
| `SIZE <percentual> [nome]`, `INV` | size; `INV` turns size 0 (invisible) on and off |
| `TITRE <título> [nome]` | title shown next to the class |
| `EMOTE <n> [nome]` | gives emoticon n (the list is sent again) |
| `LSPELL <feitiço> [nome]` | the character learns the spell at level 1 |
| `PETSRES <objeto>` | revives the object's pet (life 1) |
| `SHOWMOUNT <nome>` | lists what the mount carries (here the mount carries no objects: only the header; the reference lists the objects of the mount's inventory, which does not exist here) |
| `ERASEMAP`, `ERASEALLMAP` | erase the objects on the map's floor / on all maps |
| `ADDTRIGGER <mapa>,<célula>`, `DELTRIGGER <célula>` | step trigger that leads elsewhere / erases the cell's triggers |
| `SAVETHAT` (`STRIGGER`), `APPLYTHAT`, `APTRIGGER` | saves the place; trigger from here to the saved place; from the saved place to here |
| `RETURNTP` | returns whoever was taken by private message (`MPTOTP`) to the place they left from |
| `ADDNPC <modelo>`, `DELNPC <número>` | places an NPC (copy of the table's model) on the cell of whoever types / removes the NPC from the map |
| `ADDNPCITEM <npc> <objeto>`, `DELNPCITEM <npc> <objeto>` | adds and removes an object from the NPC's shop (price from the object table) |
| `SHOWFIGHTPOS`, `ADDFIGHTPOS <time> [célula]`, `DELFIGHTPOS <time> [célula]`, `DELALLFIGHTPOS` | placement cells of the map (valid in the next fight) |
| `ADDSF`, `RSF`, `MSF <de> <para>`, `SF <n>`, `ISSF <n>`, `SHOWSF`, `HAVESF` | placement schemes: create from the map, erase the map's one, swap one for another, give to the map, see if it fits, list, see the map's one |
| `DALLSFBUG`, `APPLYALEASF` | removes the bad cells from maps with monsters / gives a scheme that fits to maps without cells |
| `GETCASES` (`B1`), `A1`, `C1` | captures the cells that whoever types walks over (on and off); cell of the mounts' pen; object cells of the pen |
| `FLOOD <nome> <n>` | only checks the words and refuses (the server never opens pages on the player's computer); the reference has no such command, so there is no behavior to port |
| `MUTEIP <nome> <min>`, `UNMUTEIP <nome>` | silences / frees all the accounts that play from the character's address |
| `BANIP <nome>`, `BANBYIP <ip>`, `UNBANIP <nome ou ip>` | bans the address (and the accounts online from it) / bans the given address / removes the ban |

`MPTOTP`: a private message to whoever pulled them in brings that person to the sender's place (outside a fight); the origin place
stays stored for `RETURNTP`. The placement, NPC, shop, placed groups and trigger adjustments last while the server
runs.

Pending items of set 3: solved in set 4 (§11), except `GSMOBSUBAREA` and `ADDMOBSUBAREA`, which only store the numbers (the
group draw does not read them), and the pen cells of `A1` and `C1`, which do not yet enter the real pen.

## 11. Batch 4 (T296, 18/12/2026): the last commands and the real effects

With this set the catalog closes at 158 of 158 commands (module `session/console_lot4.rs`; one test per command).

Administrator:

| Command | What it does |
|---|---|
| `GETAREA` | shows the map sub-area of whoever types, the area (sub-area table) and the super-area (positions from the language file); what the data does not bring stays at -1 |
| `ITEMTYPE <tipos>` | lists the equipment models of the given types, level 2 to 50, without types 23 and 18 |
| `LINEM <monstro>,<nível>` | builds the group line `\|monstro,nível\|` |

Player:

| Command | What it does |
|---|---|
| `.groupe` | puts into a group the characters in play at the same address as whoever types (`Parties::join`, without an invitation) |
| `.event` | enters the open event (`Events`: open, full, same network, already started); the event itself has no games yet (the reference has two and reads the table of a database that the package does not bring; marked as such) |
| `.auction [mostrar\|preço]` | the auctioneer's sale queue: up to 3 per seller, price from 10 to 1.000.000; the exchange with the auctioneer is not done, the "aberto" state is marked by code |
| `.master [nome]` | turns master mode on and off, or passes the leadership to another group member; notifies the group |
| `.pass` | turns on and off, for the follower, the option to pass the turn |
| `.interval <s>` | the follower's interval, from 1 to 29 seconds (other values are refused) |

Master mode: whoever has the mode on takes the group's followers to the same map and cell on each map change
(`Order::Teleport`). When the master enters a fight that already exists (`GA903`), each follower on the same map and outside a fight receives `Order::JoinFight` and enters the same fight after the seconds of its `.interval`. Leaving the group, or changing the leader, erases the master and the options of whoever leaves. Substitute: `.pass` only stores the option.

Real effects (before, they only stored the signal), each with a test:

| Signal | Effect |
|---|---|
| `FREEZE` | the character does not walk outside a fight |
| `NOAGRO` | the path does not stop at an aggressive monster group |
| `BLOCKFIGHT` | no monster encounters, no entering a fight, no duel (silent) |
| `BLOCKMAP` | no picking up objects from the floor |
| `BLOCKTRADE` | no trade, no bank (refuses `E`) |
| `SETMAX <n>` | choosing a character is refused when n are already playing, except those in a group |
| `WALKFAST` | the step ends right away (the others still see the animation) |
