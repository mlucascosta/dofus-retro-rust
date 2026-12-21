# 50 — Dungeons

A dungeon is a queue of rooms. Each room holds a fixed group of monsters. When the winners of the group's fight are
taken to the next room, the chain goes on; the last room holds the boss, and winning it leads to the treasure room or to
the exit. This specification covers the entrance (the guardian, the key and the key ring), the passage from room to
room, what happens to whoever loses or dies inside, leaving and rewards, the special mechanics, the data each part
reads, and what is not ported or not checked.

**Status.** The rules are implemented in the Rust server and covered by tests, among them socket tests that play whole
dungeons with the data package. They have not been checked in the original game client. "The reference" below means the
original game's behaviour and its data scripts, as read by the data generators.

Main code: `crates/game-server/src/dungeons.rs` (rules and entrance), `crates/game-server/src/session/dungeon.rs`
(the guardian's dialog and the walk into a room), `crates/game-server/src/doors.rs` (sliding doors),
`crates/importer/src/dungeons.rs` (the table).

## 1. Sources and scope

The entry rules come from the game's dungeon scripts and data tables. Community guides describe a dungeon as entered with
a key or key ring, most keys dropped by the boss or by monsters outside the dungeon, a class-temple key ring that opens
all dungeons but one once a week, and a series of rooms beaten in order. The server follows the scripts and the data.
It does not model the weekly limit of the key ring (§12). The source of each key is in §2 and §8.

## 2. Entrance: the guardian and the key

Each dungeon has a guardian (an NPC, identified by its model), a key item, the guardian's question, two answers ("use the
key" and "use the key ring") and a destination (map and cell of the first room).

Rules:

1. When talking to the guardian, the dungeon's question is shown. The answers offered **are not** those of the dialog
   table: they are computed on the spot. The key answer appears only if the character carries at least 1 of the key item;
   the key-ring answer appears only if the character's key ring holds this dungeon's key. With neither, the question
   appears without answers, and the player can only leave.
2. Answering with the key takes 1 of the key item and, if it did, moves the character to the destination. If he had no
   key, nothing happens. In both cases the dialog ends.
3. Answering with the key ring removes this key from the key ring and, if it did, leads to the destination. The key ring
   keeps keys as text effects of type 814 (`32e###<key number in lowercase hexadecimal>`, one effect per key); using a key
   removes every effect equal to that number. The key-ring item is template 10207. If the key was not there, nothing
   happens. The dialog ends.
4. The key is spent **at the entrance**, when answering. The teleport is the same as that of a dialog answer that
   teleports (spec 18 §7).
5. There is no other entry condition (level, group, quest) on this path.

**Where the keys come from.** Each key has its own source, read from the data:

- Key 8545 (first dungeon): quest 193 pays it on completion (with 55 XP, NPC 884 on map 10332). It also drops from
  eighteen monsters, mostly at a chance of 1 in 1000; the shop list does not sell it.
- Key 1568 (second dungeon): step 267 of quest 151 gives it.
- Keys 7511 and 8320 (list dungeon), 8143, 8135, 7918 and 8139: NPC 786, on the hall map 10121, sells them (2000 kamas
  each for 7511 and 8320; 500 kamas for 8143). Key 7927 costs 1000 kamas.
- Key 8437 (dungeon 798): no source in the data package (§12).

**The first dungeon's line** (guardian 886; the table generated from the data package):

`E886:3828:8545:3358:3358:10360:364:1`

The question is 3828, the key 8545, the key answer 3358, and the key-ring answer is also 3358. Answer 3359 is only a
refusal: it closes the dialog and the key stays in the backpack. The destination is map 10360, cell 364. The guardian
stands on map 10359, cell 213, at the dungeon's entrance (§7 explains how that map is reached).

There are guardians in two forms in the scripts:

- **Standard form** (`direct` = 1): the NPC's first question is already the dungeon's question, and the dialog table is not
  consulted for it.
- **Form with an opening** (`direct` = 0): the NPC opens with a fixed question, and one of its answers leads to the
  dungeon's question. The first question and the passage to the dungeon's question stay those of the dialog table.
  Every such guardian speaks on each map where he stands, by a map rule or by the dialog table (P-M1).

Rules 1 to 3 apply in both forms. Two dungeons may share a question but have different answers and keys, so the record
is kept per guardian model: the guardian who speaks decides which dungeon applies.

## 3. Rooms, fixed groups and the room chain

- **Fixed group.** Each room has one fixed group: a cell and a list of monsters, each with the grades it may take. The
  grade is drawn from the list, with equal chance, when the group is formed. Fixed groups go into the map group table
  (`grupos-mapas.txt`, spec 46 §6.16) with the respawn time of the fixed-group table (spec 46 §6.19).
- **Victory destination.** Each room has a destination (map and cell of the next room, or of the treasure room or exit).
  When a fight against monsters on that map ends with the character's victory, the winners are taken to the destination.
  Whoever lost is not. The rule applies to every fight on that map, not only to the fixed group. Rooms with no fixed group
  (only a destination) follow it too.
- **When the teleport happens.** The end of the fight (`GE`) leaves each winner on the destination cell and sends the data
  of the new map, as is done for a return to the save point. A disconnected character is taken at once.
- **Last room.** Winning the last room leads to a destination that is already the treasure room or the exit. It is just
  one more destination in the table.
- **Group size.** A group can have up to eight characters. A fight takes no more characters than the starting cells of the
  team 0 of the room (`posicoes-luta.txt`); the rest wait outside. A room with two starting cells admits two characters.
  A group of eight does not enter a room with three or four starting cells.
- **Walls and exits.** Rooms 10359 to 10364 of the first dungeon have no exit by cell: only the victory leads on.

**P-M4 (closed).** The time a room's fixed group takes to come back after it is won comes from the data, and the
server uses it. The timer counts from the victory. The game does not restart the map when everyone has left, so the
server does not either. In the second dungeon, the group of the first room returns on cell 270 after a 30 000 ms
wait.

**Chain of the first dungeon.** 10360 (entry, cell 364) → 10361 (victory cell 379) → 10362 (cell 320) → 10363, the boss
room (cell 305) → 10364 (cell 305), where guardian 886 holds the exit (§11.1). The boss of this dungeon is monster 1001
(not 1002, which is the monster of quest 191).

## 4. Losing, dying, leaving and rewards

**Losing and dying.** The common fight rule applies (spec 41 §22 and §23). Whoever loses loses energy. With energy left he
returns to the save point; without energy he dies. A character who loses or dies does **not** go to the room's victory
destination. The fixed group of a room that was won stays on the map (P-M4).

**A winner who falls.** In a fight won by the group, a member who falls leaves the fight with 1 life, without loss of
energy, and shares the experience like the others. The group's fight counts as won when it ends, the enemies fall and at
least one member is still standing. Only whoever loses, or leaves the fight, loses energy and returns to the save point.

**Leaving.** Walking out through an exit cell of the map follows the common exit rule (the exit table). The exits of the
dungeons are described in §8 and §9.

**Recovery between rooms.** Sitting regenerates life. The bread item (template 520, a consumable) restores life up to the
maximum and is spent. A character at full life does not spend it.

**Rewards.** Each won fight pays the experience and the loot of its monsters. Experience is shared by the formula of
spec 42: the party bonus for the number of winning characters above a third of the highest level is 0.5, 0.5, 2.1,
3.2, 4.3, 5.4, 6.5, 7.8 and 9 for 0 to 8 winners. Dungeons have no reward table of their own in the data; the items
that exit talks give are in §9. The treasure room's table (`baus.txt`) has no entry for the list dungeon's
treasure room (§12).

## 5. Table `masmorras.txt` (format)

The importer writes `masmorras.txt`, one record per line. Empty lines and lines starting with `#` are skipped. A line that
does not read refuses the whole file, with its line number.

- `E<guardian model>:<question>:<key>:<key answer>:<key-ring answer>:<map>:<cell>:<direct>`: the guardian, its question,
  the key item, the key answer, the key-ring answer, the destination, and `direct` = 1 for the standard form or 0 for the
  form with an opening. A model appears once.
- `S<map>:<destination map>:<destination cell>`: the room. Winning a fight against monsters on this map leads the winners to
  the destination. A map appears once.
- `R<map>:<model>:<count>:<destination map>:<cell>`: the count rule (§9). When exactly `<count>` monsters of `<model>` are
  among the monsters defeated, the winners go to the `R` destination; otherwise the room's `S` applies. Two identical `R`
  rules refuse the text.
- `B<model,grade,...>|<model,grade,...>|...:<room>,<room>,...`: the boss group of a dungeon. Each member is a model followed
  by the grades it may take. The rooms are the rooms of the boss's list, in the script's order. At most one per file (§9).

The server reads `masmorras.txt` from the gather texts folder (`--gather`), as it reads `zaaps.txt`. Without the folder or
without the file there are no dungeons, and nothing else changes. The fixed groups of the rooms do not go into this file:
they go into `grupos-mapas.txt` (§3).

## 6. Importer (`--only dungeons`)

- The dungeons come from the script that creates them. That script holds five data items per dungeon: the key, the
  question, the key-ring answer, the key answer and the destination, each stored in a variable named after the dungeon.
  The NPC scripts give the guardian's model and the name of the dungeon it opens.
- The rooms come from each dungeon script (its local map table: victory destination, cell and group composition). Each file
  is read on its own, because the table has the same name in all of them. A map that two scripts give as a room keeps the
  one from the script read last (files are read in name order), with a warning (P-M6).
- A guardian whose dungeon is not in the script, or a dungeon script that does not read, gives a warning. A model that is
  guardian in two scripts refuses the file.
- The rooms of a list are counted by the `mapId` field of each entry, not by the entry's position in the list.

## 7. Sliding doors (P-M2)

A sliding door is a rock that blocks a cell until someone steps on a trigger cell. The table is `portas.txt`, one line per
door: `mapa|porta|gatilhos|jogadores|ms aberta|ms abrindo|ms fechando` (map, door cell, trigger cells, players, time open,
time opening, time closing, in milliseconds).

- The first door is on map 10352: rock on cell 98, triggers on cells 299, 327 and 355, 30 000 ms open, 3 333 ms opening and
  3 700 ms closing. Maps 736 and 8538 have one trigger cell each.
- **States.** Closed (frame 1). When a character's walk ends on a trigger and at least one trigger is occupied, the closed
  door starts opening (frame 2, `GDF`, after the opening time). It stays open (frame 3, `GDC` with movement 4 in mask
  `800`, and the cell moves) for 30 s counted from the trigger. It closes (frame 4, after the closing time) and returns to
  closed (frame 1). A trigger in any other phase does nothing.
- The phase is a function of the trigger's instant, and the walk is judged exactly. The frames go to the map by the
  server's clock (`Doors::tick`). Whoever enters the map receives `GDC` and `GDF` of every door that is not closed.
- A `GDC` on a cell with mask `800` swaps the movement field of the cell. A `GDC` with mask `0` returns the cell to the map.
- For path planning, a closed door is a wall. An open door is walkable. With the rock closed, a planned walk through it
  is cut before cell 98.
- Exit 84 of map 10352 leads to map 10359 and is behind this rock. The guardian of the first dungeon stands on 10359 (§2).

## 8. The 26 dungeons with a list record

Each of the 26 `E` records of `masmorras.txt` opens one dungeon. The table below is generated from the data package, one
row per record. Form 1 is the standard form and 0 the form with an opening (§2).

| Guardian (model) | Question | Key | Key answer | Key-ring answer | Destination map | Cell | Form |
|---|---|---|---|---|---|---|---|
| 174 | 660 | 1568 | 564 | 6602 | 2073 | 409 | 1 |
| 706 | 2940 | 7309 | 2576 | 6603 | 8282 | 444 | 1 |
| 707 | 2941 | 7311 | 2577 | 6604 | 8502 | 388 | 1 |
| 712 | 7071 | 6884 | 6636 | 6602 | 7530 | 385 | 1 |
| 754 | 3119 | 7908 | 2742 | 6607 | 8950 | 408 | 0 |
| 758 | 3138 | 8073 | 2762 | 2762 | 8969 | 380 | 1 |
| 772 | 3163 | 7927 | 2781 | 6602 | 9578 | 384 | 0 |
| 774 | 3200 | 7926 | 2829 | 6602 | 9589 | 436 | 1 |
| 775 | 3172 | 8135 | 2794 | 6602 | 9750 | 351 | 1 |
| 777 | 3175 | 7918 | 2797 | 6602 | 9521 | 451 | 0 |
| 779 | 3177 | 8156 | 6616 | 2801 | 9645 | 451 | 1 |
| 780 | 3178 | 8143 | 2802 | 6602 | 9768 | 306 | 1 |
| 781 | 3179 | 8139 | 2947 | 6602 | 9775 | 436 | 1 |
| 783 | 3204 | 8307 | 2844 | 2844 | 9879 | 437 | 1 |
| 797 | 3272 | 7557 | 2927 | 6605 | 8713 | 292 | 0 |
| 798 | 3289 | 8437 | 2944 | 6602 | 10156 | 247 | 1 |
| 799 | 3292 | 8439 | 2947 | 6619 | 10200 | 50 | 1 |
| 800 | 3294 | 8438 | 2950 | 6618 | 10194 | 450 | 1 |
| 886 | 3828 | 8545 | 3358 | 3358 | 10360 | 364 | 1 |
| 1034 | 5402 | 9248 | 4531 | 6623 | 11881 | 120 | 1 |
| 1036 | 5471 | 9247 | 4580 | 6622 | 11931 | 436 | 0 |
| 1038 | 5503 | 11474 | 4621 | 7707 | 11971 | 32 | 1 |
| 1162 | 7069 | 1569 | 6632 | 6602 | 2085 | 408 | 1 |
| 1163 | 7070 | 1570 | 7708 | 6602 | 2110 | 118 | 1 |
| 1165 | 7072 | 7310 | 6638 | 6639 | 8289 | 317 | 1 |
| 1284 | 5503 | 11475 | 7708 | 7709 | 11965 | 366 | 1 |

Each record opens a dungeon with the entry rule of §2, the chain of rooms of §3 (`S` and `R` records, one fixed group per
room from `grupos-fixos.txt`), the return of whoever loses (§4), and the way out (exit maps, cells with a script, and talks
in the guardian's and the exit NPCs' scripts).

**Ways out, in brief.** The first dungeon's exit is guardian 886 on map 10364, cell 170 (§11.1). The second dungeon's exit is
guardian 177 on map 2084, cell 255 (§11.2). Exit talks of the other dungeons are in §9.

**Proof by data.** The test `the_real_pack_serves_each_dungeon_from_the_door_to_the_way_out` (`crates/game-server/src/dungeons.rs`;
it needs the data package) checks, for each guardian: the guardian stands on a map; the key is an item of the catalogue;
the talk opens (standard form, script or start of dialog); the arrival map and cell exist in the grid; every map reachable
inside the dungeon that is a room has a fixed group whose cell is in the grid and whose monsters have a sheet in at least
one grade; every victory destination is a package map with its cell in the grid; every `R` rule fires with some group of its
room; and the dungeon has an exit. The result is 26 of 26 dungeons and 212 rooms with a group. Two exceptions are listed in
§12 (dungeon 707 has no room; the last room of dungeon 1162 has no way out in the reference).

**Played end to end by socket tests:** the first dungeon, the second dungeon, the list dungeon (§11.3), dungeon 780
(§11.4), and dungeons 775, 777 and 781 with a group of eight. Dungeon 772 is lost in its room 9583 with a group of two
(§12).

## 9. Special mechanics

**Count rule `R`.** A room can send its winners to different maps by the number of one monster model defeated. The list
dungeon's room 8545 is the example: the line `R8545:123:2:8543:403` takes the winners to 8543, cell 403, when exactly two
monsters of model 123 were defeated. With any other count, the room's `S` record applies (`S8545:8547:393`). The count is of the
monsters defeated in the fight, by model. Two identical `R` rules refuse the file.

**Rooms that choose the path by the monster defeated.** The 16-room dungeon of guardian 774 has no `S` destination per room.
Its script chooses the path by the monster that was defeated: one monster leads down, another to the right, and the boss
leads to the treasure room. The data holds 48 `R` lines, three per room (down, right, boss), each with the amount of the
model that must be defeated (`R<map>:<model>:<amount>:<map>:<cell>`).

**Boss of dungeon 774 (P-M8, closed).** The dungeon's script puts the boss's group in one room of its list of sixteen,
drawn when the server starts. The server keeps the boss as a dormant group (cell -3) on every room of the list, placed last
among the room's fixed groups and taking no place from the drawn groups. A dormant boss wakes in the drawn room on the first
turn of the clock. After that, the next drawn room gets the boss as soon as the fight against him is won, so the boss never
exists twice when a group loses and returns to the room. No boss in a fight leaves its room. The group's cell is chosen among
the free cells at that moment. The room NPC's hint is the dialog of the room where the boss is.

**Exit talks (P-M7, three of four closed).** The exits of several dungeons are talks in the NPCs' scripts, read by item and
room conditions:

- Dungeon 760: the exit asks for four brooches and the key, spends the five and gives item 8072.
- Dungeon 759: the gate of the boss's room opens only with the four brooches.
- Dungeon 783: the labyrinth's entry asks for the labyrinth key without spending it; the labyrinth's exit and the dungeon's
  exit spend key 8307 (a second labyrinth, not described in §11.3).
- Dungeon 797: the entry has an opening question, and it had no talk in the dialog table. The slab room only speaks to a
  character on cell 142. The second dungeon's entry uses key 8436.
- Dungeon 1162: the treasure room has only one NPC, who speaks and does not move the player. This dungeon has no exit in the
  reference (P-M7, §12).

A talk condition that only checks the key does not spend it: the labyrinth entry of dungeon 783 has no `take` (P-M3). The key
ring branch of these talks is not in the rule format, so only the real key counts (§12).

**Cell state (`cell:N`).** A rule can require the character to stand on a cell. Only the cell is kept: the server does not keep
the character's direction, and one reference guardian also asks for direction 5, which is not modelled (§12).

**Buffs add up.** When the same caster recasts a buff spell whose previous buff still holds, the new buff adds to the first
one; it does not replace it, and there is no cap on the sum. Vitality buffs (effect 125) raise the maximum life by their sum
while each lasts. The recast limit belongs to the spell: a spell with a recharge of 5 turns can be cast again every 5 turns,
whatever the number of buffs it made. The server does the same.

**Other closed points.**

- **P-M1 (closed).** Every guardian of the form with an opening speaks on each map where he stands, by a map rule (`map:` in
  the state) or by the dialog table. The test checks this map by map.
- **P-M3 (closed by what the reference does).** Dungeons that transform the character or reset its level are not modelled:
  the reference only teleports, without transforming or restoring the character, and the server does the same.
- **P-M5 (closed by what the reference does).** The current scripts send no "no key" or "wrong map" message. The answer is
  simply not offered, or the talk ends.
- **P-M6 (closed).** A room given by two scripts to the same map keeps the one read last (§6). The server refuses a table with a
  repeated room, so the result is always the same.

## 10. The 14 dungeons with no list keeper

Fourteen dungeons have no `E` record in `masmorras.txt`. Their door is an NPC's own talk (scripts with answers built from
the item, the worn set or the cell and direction), or a map cell that asks for keys. Their rooms (`S`) are in the data; the
entry rule is written in `roteiros-masmorra.txt` and `acoes-celula.txt`.

1. **NPC keepers** (`roteiros-masmorra.txt`):
   - NPCs 941, 942, 943, 945 and 946: the key's answer appears only with the key, and the entry does not spend it. The guardian
     of the treasure room spends the key, gives the items and leads back.
   - NPC 754, on cell 213: spends key 7908.
   - NPC 1034, on map 11891: spends key 9254.
   - NPC 818, on map 9638: spends keys 8476 and 8477.
   - NPC 147: needs helmet 969, cape 971 and staff 970 worn (state `wear:<model>`).
   - NPC 795, on map 9946: key 4613 is free; with 9460 the answer is 4614; with 9459 it is 4615. The talks of 9468 and 9979
     complete the rule.
2. **Cells** (`acoes-celula.txt`):
   - Cell 356 of map 822 leads to map 1767, cell 394, with 961, 962 or 963 (does not spend).
   - Cells 110 and 125 of map 9788 lead to map 10098 with keys 8342 and 8343 (both spent).
   - New effects: `need:<model>` (the action does not run without the item) and `take:<model>:<n>` (the action does not run
     without the amount).
3. The server reads `acoes-celula.txt` in full. Before, 86 of its 1 003 cells were not in the exit table and never ran. The
   map's exit is still decided before the cell's action.

**Deliberate deviations.** The scripts of two keepers send to the first dungeon's entry (map 10360, cell 364): a copy error in
the reference. The destinations of the dump stand for action 15 (map 11067, cell 245; map 10814, cell 436). The key ring of
these keepers is not modelled.

**Open points.** Keepers 754 and 1034 also have `E` records (§8). Keeper 754 spends key 7908 in both sources; keeper 1034
spends key 9254 here and key 9248 in its `E` record. The sources are not reconciled (§12).

## 11. Worked examples

### 11.1 First dungeon (guardian 886)

- **Entrance.** Guardian 886 on map 10359, cell 213, with the line in §2. Key 8545 (quest 193 or a monster drop) opens the
  dungeon. The key answer and the key-ring answer are both 3358.
- **Rooms.** 10360 → 10361 → 10362 → 10363 (the boss room) → 10364. The fixed groups of the rooms are in the data
  (`grupos-fixos.txt`). The boss of the dungeon is monster 1001. A character with its group that wins the boss room goes to
  10364.
- **Exit.** Guardian 886 on map 10364, cell 170, asks question 3829. Answer 3360 leads to map 10335, cell 267. Answer 3361
  leads to map 10354, cell 297. On map 10359, answer 3359 is always offered after the key answers and leads to map 10335,
  cell 267, taking nothing.

### 11.2 Second dungeon (guardian 174)

- **Reaching the entrance.** Map 1856, where the guardian stands on cell 212, is reached from the zaap of Astrub (map 7411)
  by 19 real exits: 7410, 7409, 7408, 7424, 7423, 7422, 7421, 7420, 7419, 7418, 7434, 8551, 8550, 1868, 1869, 1859, 1858,
  1857 and 1856.
- **Entrance.** `E174:660:1568:564:6602:2073:409:1`: question 660, key 1568, key answer 564, key-ring answer 6602,
  destination map 2073, cell 409. Key 1568 comes from quest 151.
- **Rooms.** Ten rooms: 2073 to 2077 and 2079 to 2083 (there is no room 2078). Each victory leads to cell 409, except the
  last room (2083), which leads to map 2084, cell 395. The fixed groups are on cells 270, 267, 211, 282, 270, 183, 183, 296,
  268 and 269, in room order, with four to eight monsters at a time. The first rooms hold models 134 and 149, the middle
  rooms model 101, and room 2083 holds the boss 147 (grades 1 to 5) with three 148 and four 101. The spells of these
  monsters use effects the engine already applies.
- **Exit.** Guardian 177 on map 2084, cell 255, asks question 677. Answer 605 gives item 1728 and leads to map 1856, cell
  226. The table lines are `177|-|0|ask:677:605` and `177|-|605|give:1728:1;tp:1856:226`. Two other exit NPCs of the same
  flat form, models 1282 and 1283, have question 7678, answers 7703, 7705 and 7706, and destinations map 11975 cell 282 and
  map 11976 cell 436.
- **Keychain.** With keychain 10207 carrying effect `32e###620` (key 1568) and no key in the backpack, guardian 174 offers
  only answer 6602, which leads to room 2073, cell 409, and sends the keychain back without the key. A keychain that holds
  another key (`32e###621`) leaves question 660 without answers.

### 11.3 List dungeon (rooms 8541 to 8549)

The list dungeon is entered through the labyrinth, not through a `E` record. It is made for up to eight characters.

- **Hall.** NPC 786, on map 10121, sells the labyrinth key 7511 and the dungeon key 8320 (2000 kamas each). The hall and its
  eight neighbour maps have no exit to the world. The way out is the zaap of map 10114 (zaap point on cell 282; the zaap
  object on cell 268).
- **Labyrinth.** NPC 784 speaks on every map of the path, and each talk is chosen by map:
  - Map 9397 (entry): question 3216 shows answer 2847 only to whoever holds key 7511. Answer 2849 opens the explanation of
    seven questions. Answer 2847 leads to map 9396, cell 387.
  - Maps 9371 to 9394 (inside the labyrinth): question 3220 offers to leave (answer 2853, back to map 9396, cell 387) or the
    explanation (answer 2852). The labyrinth's cells are the teleport cells with action 979 (0 is the plain teleport).
  - Map 9396 (slab): questions 3221, 2854, 3222 and 2855. Answer 2855 returns to map 9397, cell 90.
  - Map 9395 (labyrinth exit): question 3223 shows answer 2856 only to whoever holds both keys. The answer spends one of each
    key and leads to room 1 (map 8541, cell 336).
  - The keyring for the labyrinth key is not ported (§12).
- **Rooms.** 8541 → 8542 (cell 198). 8542 → 8545 (cell 320). Map 8545 has the count rule `R8545:123:2:8543:403`; otherwise its
  victory leads to map 8547, cell 393. Map 8543 → 8544 (cell 345) → 8546 (cell 245) → 8545 (cell 74). Map 8547 → 8548 (cell
  407) → 8549 (cell 422). Room 8549 holds the boss 113 with monsters 600, 601, 603 and 123.
- **End.** The victory of 8549 leads to the treasure room, map 9989, cell 422. Guardian 784 stands on cell 284 of that map.
  His script is `784|map:9989|0|ask:3231:2855` and `784|map:9989|2855|tp:9397:90`: answer 2855 takes the character back to
  map 9397, cell 90, the labyrinth's entry, and the exit table of map 9989 has the same way out (`404>9397:90`).

### 11.4 Guardian 780

`E780:3178:8143:2802:6602:9768:306:1`: question 3178, key 8143 (bought from NPC 786 at 500 kamas), key answer 2802, key-ring
answer 6602, destination map 9768, cell 306. The dungeon is a linear chain of seven rooms, each with one fixed group of three
to eight monsters: `S9768:9769:415`, `S9769:9770:308`, `S9770:9771:293`, `S9771:9772:394`, `S9772:9773:289`,
`S9773:9774:276`, `S9774:9786:276`. The starting cells of map 9770 are three and of map 9772 are four, so a group of eight
cannot fight there (§3). Map 9786 exits on cell 260. Map 7453 (cell 187) holds the guardian, nine exits from Astrub.

## 12. Not ported and not checked

- **Key ring of the labyrinth key.** The package has no item for the labyrinth key, so the labyrinth's key-ring branch is not
  ported (§11.3).
- **Key ring limit.** The weekly limit of the class-temple key ring, described by the community (§1), is not modelled.
- **Reward of the list dungeon's treasure room.** The treasure room of map 9989 has no entry in `baus.txt`. The group receives
  only the loot of the last fight. Whether the reference pays nothing there, or the package lost the table, is not decided.
- **Keys without a source.** Key 8437 (dungeon 798) has no source in the package. Dungeon 797 has no route by exits from
  Astrub. For dungeon 777, the other route (key 8142, rooms 9528 and 9529) and the key ring of its keeper are not checked.
- **Dungeon 707** has a door and a first map but no room (the reference lists none). **Dungeon 1162** ends in a room where its
  only NPC speaks and no exit exists in the reference (P-M7).
- **Dungeon 772 with two characters.** The group of two is lost in room 9583. Monsters of the room drain AP and MP
  for many turns, and no object of the package gives AP or MP dodge. This is a balance question, not a missing rule. The
  dungeon has been played with a group of two only.
- **Keepers listed twice.** Keepers 754 and 1034 have records in §8 and entries in §10, with different keys for 1034 (§10).
  The two sources are not reconciled. The count of fourteen in §10 is not mapped to named dungeons.
- **Direction.** The server does not keep the character's direction. One guardian's rule asks for direction 5, which is not
  checked.
- **Weapon strike.** The strike of a worn weapon is ported. Its area for hammer and staff (cross and line) is not: only the
  aimed cell is struck. The shovel and the soul stone have no special strike. The factor table covers classes 1 to 10 and 12,
  and gives 90 to the others.
- **Class pieces.** The reference ties the spell changes of worn class pieces (effects 281 to 291) to object set 81 to 92. The
  package does not carry the set table, so the port keys the changes by the effect range and the position. This is a recorded
  divergence.
- **Original client.** The rules have not been checked in the original game client.
