# 50 — Dungeons

A dungeon is a queue of rooms. Each room has a fixed group of monsters; beating it takes the winning group to the room
next; the last room has the boss. This section covers: the entrance (the door guardian, the key and the key ring), the
passage from room to room after victory, what happens to whoever loses or dies inside, and the tables the importer
writes for this.

**Status: rules not yet proven against the real running server.** What is here was checked against the description of the rules
of the game and by reading the data scripts; it has not yet been seen in a Dofus Retro client.

## 1. What the community describes

A community source (a guide article on dungeons, in French) says the dungeon is entered for free, with a
key or key ring, with a specific item or through a quest; that most keys drop from the boss or from monsters outside
the dungeon; that the key ring, handed out by the NPC of the class temple, opens all dungeons but one, once per
week; and that the dungeon is a series of rooms in which you defeat the room's group to advance. The source does not say whether the key
is spent on entry, nor what happens on leaving, losing or dying. For that, the game itself is the reference (the rules below).

## 2. Entrance: the guardian and the key

Each dungeon has: the key item, the guardian's question, the answer "usar a chave", the answer "usar o chaveiro" and the
destination (map and cell of the first room). Game rules:

1. When talking to the guardian, the dungeon's question is shown. The answers offered **are not** those in the dialog table:
   they are computed on the spot. The key answer only appears if the character carries at least 1 of the key item;
   the key-ring answer only appears if the character's key ring holds this dungeon's key. With neither of them, the
   question appears without answers (the player can only leave).
2. Answering "usar a chave" takes 1 of the key item and, if it did, moves the character to the destination. If he had no key,
   nothing happens. In both cases the dialog ends.
3. Answering "usar o chaveiro" removes this key from the key ring and, if it did, leads to the destination. The key ring keeps keys as
   text effects of type 814 (`32e###<key number in lowercase hexadecimal>`, one effect per key); using the
   key removes all effects equal to that number. The key-ring item is template 10207. If the key was not there, nothing
   happens. The dialog ends.
4. The key is spent **at the entrance**, when answering; the teleport is the same as that of a dialog answer that teleports
   (spec 18 §7).
5. There is no other entry condition (level, group, quest) on this path of the game.

**First dungeon line (the one on map 10360, where the fixed group of 973 is; table generated on 07/12 by the importer
`--only dungeons` over the reference server's scripts):** the dungeon's creation in the script gives the key **8545**, the
question **3828**, the answer **3358**, the same for the key and the key ring (**3359** is only the refusal: it closes the dialog and the key stays in the backpack), and the destination **map 10360, cell 364**;
the room comes as `S10360:10361:379` (winning on 10360 leads to 10361, cell 379). The following rooms in the table are `S10361:10362:320`, `S10362:10363:305` and `S10363:10364:305`; the group cells of these rooms are not in the data package. The regenerated package carries the line `E886:3828:8545:3358:3358:10360:364:1` (guardian of model 886; key and key ring
answer 3358; 3359 only refuses).

There are guardians in two forms in the scripts: the standard form (the NPC's first question is already the dungeon's) and a form
with an opening question (the NPC opens with a fixed question, and one of its answers leads to the dungeon's; there are few NPCs).
In both, the dungeon's question gets the computed answers (rule 1) and the key and key-ring answers do what
rules 2 and 3 say. In the standard form the NPC's first question is the dungeon's, without looking at the dialog table;
in the form with an opening, the first question and the passage to the dungeon's question stay those of the dialog table (P-M1).
Two dungeons have the same question but different answers and keys, so the record is per NPC model: the
guardian who speaks decides which dungeon applies.

## 3. From room to room

- The group of each room is **fixed**: it has a cell and a composition defined in the dungeon's script, each monster with the list of
  possible grades (the grade is drawn from the list, with the same chance, when the group is formed). These groups
  go into the map group table (`grupos-mapas.txt`, spec 46 §6.16) as fixed groups, with the respawn time from the
  fixed-group table of the dump (spec 46 §6.19).
- Each room has a victory destination (map and cell of the next room). When a fight against monsters **in one of these
  rooms** ends with the character's victory, he is taken to the destination. Only the winners are taken; whoever lost is not.
  This applies to every fight against monsters on that map (not only against the fixed group). Rooms without a fixed group (only the destination)
  also follow this rule.
- In the game the teleport happens when the client asks for the map information after the end-of-fight screen; for a
  disconnected character, immediately. On the server the effect is the same: the end of the fight (`GE`) already leaves the character on the cell
  of the destination and sends the data of the new map, as is already done with whoever returns to the save point.
- Winning the last room leads to a destination that is already the treasure room or the exit: it is just one more destination in the table.

**First room (map, group and grade 1 sheet):** the map and cell of the first room are the guardian's `destino`
(spec 50 §2), fixed by the dungeon script (spec 50 §6); the session test uses a synthetic room map, because that
map does not come in a sheet line of the package. The room's fixed group is **one 973**, the monster of the tutorial class
(spec 31 §3, §11), grade 1. Grade 1 lines of the data package: `monstros.txt` `973:1:1571:100:-1:-1:-1:1:1`;
`monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1` (life 15, 4 AP, 2 MP, spells 250 and 259 at
level 1); `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (the low-level spell of class 8, 4 AP, range 1, 1 to 2 of
neutral damage), `250:1:4:1:2:1:127,1,-1` (drains AP) and `259:1:3:1:1:0:100,1,5` (1 to 5 damage).

**Next room (map, group and grade 1 sheet):** the map and cell of the next room are the victory destination of the
first room (spec 50 §3), fixed by the dungeon script (spec 50 §6); the session test uses a synthetic room map,
because that map does not come in a sheet line of the package. The room's fixed group is **one 1002**, the boss of the
first dungeon (figure 20, level 10; the monster that NPC 880 faces in quest 191, spec 31 §20), grade 1. Lines
grade 1 of the data package: `monstros.txt` `1002:1:20:100:-1:-1:-1:10` (8 fields, no AI: the AI stays 0);
`monstros-fichas.txt` `1002:1:10:70:1:1:0:5,5,5,5,5,2,2:35@1,34@1` (life 70, 1 AP, 1 MP, spells 35 and 34 at level 1);
`feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (the low-level spell of class 8, 4 AP, range 1, 1 to 2 neutral damage),
`34:1:5:1:1:1:181,43,1` and `35:1:6:1:1:1:181,36,1` (the two boss spells, 5 and 6 AP, effect 181 of
summoning).

**On the Rust server (30/11):** a session test (`crates/game-server/src/session/dungeon.rs`) plays the first
dungeon from start to finish with synthetic data — enters through the guardian's key answer, wins the fight of the first
room and is taken to the second, wins the boss room and reaches the treasure —, chaining the entrance (§2) and the room-to-room
passage of this section. Both room fights are won with real spells (two casts of the low-level spell,
3 AP each, knock down the two monsters of the room), without rewriting the monsters' life.

**On the Rust server (01/12):** a session test plays the first dungeon from the guardian to the treasure against a monster
with real AI (ai 1) that takes its turn instead of the blank AI (0) — the low-level character survives the monster's turn and
knocks it down with the class spell (two casts of 3 AP take 4 and then 2 of the real life of 6), without
rewriting the monster's life, and the victory takes him to the treasure room (test
`the_first_dungeon_is_played_to_the_treasure_against_a_monster_that_fights_back`).

**On the Rust server (01/12, for real):** a session test plays the first dungeon's room against a real Incarnam monster — the 973 of the tutorial class
(spec 31 §3, §11), with real AI (the ninth field, ai 1, spec 44 §1) and the
real sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; spec 31 §52). Sources, grade 1: `monstros.txt`
`973:1:1571:100:-1:-1:-1:1:1`; `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`;
`feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (the low-level spell of class 8, 4 AP, range 1, 1 to 2 damage
neutral), `250:1:4:1:2:1:127,1,-1` (drains AP) and `259:1:3:1:1:0:100,1,5` (1 to 5 damage). The breed 8 character
walks, **on the fight grid**, to the cell where the 973 was placed (the monster's cell is **not** rewritten, no
`target.cell =`) and knocks it down with the 143, without rewriting the life; the victory takes it to the treasure room (test
`the_first_dungeon_room_is_won_by_walking_to_a_real_monster_that_fights_back`).

**On the Rust server (01/12, boss room):** a session test plays the first dungeon's boss room against the real boss
— the 1002 (figure 20, level 10; the monster that NPC 880 faces in quest 191, spec 31 §20), with the real
sheet (life 70, 1 AP, 1 MP, spells 35 and 34 at level 1; spec 31 §52). Sources, grade 1: `monstros.txt`
`1002:1:20:100:-1:-1:-1:10` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt`
`1002:1:10:70:1:1:0:5,5,5,5,5,2,2:35@1,34@1`; `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (the low-level spell of
class 8, 4 AP, range 1, 1 to 2 neutral damage), `34:1:5:1:1:1:181,43,1` and `35:1:6:1:1:1:181,36,1`
(the two boss spells, 5 and 6 AP, effect 181 of summoning). The breed 8 character walks, **on the fight grid**,
to the cell where the 1002 was placed (the monster's cell is **not** rewritten, no `target.cell =`) and knocks it down
with the 143, without rewriting the life; the victory takes it to the treasure room (test
`the_first_dungeon_boss_room_is_won_by_walking_to_a_real_boss`).

## 4. Losing, dying and leaving

The game has no dungeon-specific rule for this: the common fight rule applies (spec 41 §22 and §23). Whoever loses loses
energy; with energy left he returns to the save point, without energy he dies. The fixed group of the room that was won stays
on the map. The character who loses or dies **does not** go to the victory destination. Walking out through an exit cell
of the map follows the common exit rule (exit table); those exits are not part of this section (P-M2).

## 5. Table `masmorras.txt` (format)

The importer writes `masmorras.txt` (one record per line; empty lines and those starting with `#` are skipped; a
line that does not read refuses the whole file, with the line number):

- `E<NPC model>:<question>:<key>:<key-answer>:<key-ring-answer>:<map>:<cell>:<direct>` — the guardian: the dungeon's
  question, the key item, the key answer, the key-ring answer, the destination, and `direct` = 1 in the standard form
  (the NPC opens on the dungeon's question) or 0 in the form with an opening. A model appears only once.
- `S<map>:<destination map>:<destination cell>` — the room: winning a fight against monsters on this map leads the winner to the
  destination. A map appears only once.

The server reads `masmorras.txt` from the gathering texts folder (`--gather`), like `zaaps.txt`. Without the folder or without the
file, there are no dungeons (nothing changes). The fixed groups of the rooms go into `grupos-mapas.txt`, not into this file: the importer's
group step reads, besides the maps, the dungeon scripts and gives each room its fixed group (the dungeon script's
replaces the map's fixed group list, as the game does when loading).

## 6. Importer (`--only dungeons`, needs only the scripts)

- The dungeons come from the script that creates them (the calls with the five data items: key, question, key-ring answer,
  key answer, destination, each stored in a variable with the dungeon's name) and from the NPC scripts (the NPC's
  model and the name of the dungeon that the guardian opens).
- The rooms come from each dungeon script (the local map table: victory destination, cell and group composition).
  Each file is read on its own (the table has the same name in all of them). A map that two scripts give as a room keeps
  the one from the script read last (files are read in name order), with a warning: in the game the last one loaded applies, and
  the game's loading order is not known (P-M6).
- A guardian whose dungeon is not in the script, or a dungeon script that does not read, enters as a warning; a model that is
  guardian in two scripts refuses the file.

## 7. Open items

- **P-M0 (07/12).** How far the newborn gets: the test `a_newborn_character_chains_the_first_eleven_incarnam_quests`
  (spec 31 §3) completes the eleven quests and reaches the door of the first dungeon at level 3, but **without the key**: none of
  the eleven quests pays it, and the spec does not say where it comes from. By the entry rule (§2, rules 1 and 2) the guardian does not offer
  the answer and the key answer only ends the dialog; the character stays outside. The origin of the key still has to be found (game data);
  without it the rooms (973, 1002, boss) are played in the dungeon tests with the key given by hand.
  **Update of 07/12 (table exists).** The `masmorras.txt` now exists in `~/DofusDados/servidor/` (23 entries, 318
  rooms), generated by the importer; the first dungeon's key is item 8545 (line in §2). The guardian still has to be found (no
  `E` line for it) and where item 8545 comes from in `drops.txt` or `lojas.txt`.
  **Search of 07/12 (no finding).** In the data package (`~/DofusDados/servidor/`: `chaves-mapas`, `dialogos`, `drops`,
  `experiencia`, `feiticos-classe`, `feiticos`, `grupos-mapas`, `itens`, `lojas`, `monstros-fichas`,
  `monstros-recompensas`, `monstros`, `npcs`, `saidas`) **there is no `masmorras.txt`**: it only comes out of the importer
  `--only dungeons` (§6), which reads the game's scripts, and those scripts are not in the package. Without it there is no model of the
  key, the guardian's question, the answers or the destination; the other tables do not link a key to a dungeon (the
  `drops.txt` and `lojas.txt` list items per monster and per shop, without saying which one is the key), and the `idioma` folder
  only has name texts. So the chain test's values (key 9400, question 9301, answers 9311 and 9312,
  room 1002) remain as substitutes and the test does not change; solving it requires running the dungeon importer over the
  scripts and then reading the guardian's `E` line (NPC model, key, question, destination) and finding the key in `drops.txt`
  or `lojas.txt`.
  **Update of 07/12 (real values in the tests).** The chain test and the one for entering the first dungeon now use
  the numbers of the §2 line (key 8545, question 3828, answer 3358 for key and key ring, room 10360). **P-M0 reduced:** only
  the guardian's NPC model (no `E` line) remains, which the tests still bring as a substitute (7004), and the origin of item 8545.
  **Origin of the key (search of 07/12, found).** Searched: `drops.txt`, `lojas.txt`, `itens.txt`, `npcs.txt`,
  `dialogos.txt`, `monstros-recompensas.txt` and `masmorras.txt` of the package, and the reference server's scripts (read-only;
  nothing copied). Numeric lines that give item 8545 (format `monstro:item:...:chances`):
  - `drops.txt:12778`: `973:8545:-1::0:1,1,1,1,1` (monster 973, the one of the fixed group of room 10360); the same item drops, with the
    same line, from 18 monsters in total (970 to 984, 996, 998, 1001 on lines 12708 to 13230, and 2781 on line 22462
    with chances `100,100,100,100,100`). The chances `1,1,1,1,1` are those of spec 46 (1 per thousand); the 2781's is 100.
  - `itens.txt:7717`: `8545:84:1:1:10::` (the template exists).
  - Quest 193 (spec 31 §20; NPC 884, map 10332) pays **55 XP and 1 item 8545** on completion; the data package does not
    have a quest table, so the reward comes only from the quest's script and the chain test still does not pay it.
  - `lojas.txt` **does not** have 8545 (0 lines); the script of a key shop (NPC 786) lists it, but that NPC is not
    in `lojas.txt`.
  How the player gets the key: (a) by finishing quest 193, the only one that gives it for free; (b) by knocking down monsters from the
  list above (1 in a thousand chance per death); (c) the shop of NPC 786, if it gets into the package. **Guardian:** the script
  of NPC 886 uses key 8545, question 3828, answer 3358 (key and key ring; 3359 refuses) and destination 10360, cell 364; in `npcs.txt:746`
  it is on map 10352, cell 255 (`10352:255:1:886:...`). So the guardian is model **886**, not the 7004 of the tests.
  **P-M0 now:** quest 193 is seeded (spec 31 §3, line 12) and the session tests use guardian 886; only the newborn's chain still needs to fight 984 and receive the key.
- **P-M1 (closed in T295, §9).** Guardians with an opening question (form with an opening): the first question and the passage to the dungeon's
  come from the dump's dialog table or from the map's rules; the test checks each map.
- **P-M2 (11/12, partly).** Read from the reference script: guardian 886 appears on three maps, and the one at the **dungeon's entrance
  is that of map 10359, cell 213** (the one on 10352 is that of quest 198; the one on 10364, cell 170, is the exit's). 10359
  is reached by the exit through cell 84 of 10352 (`saidas.txt`), but that exit is behind a sliding rock (cell 98,
  animation 6571) that only opens when someone steps on one of the three slabs (cells 299, 327, 355) and stays open for 30 s (ready
  phase, movement 4). Done (12/12, T184): the door's state machine (`doors.rs`, table `portas.txt` from the generator
  `gerar_portas.py`: `mapa|porta|gatilhos|jogadores|ms aberta|ms abrindo|ms fechando`; 10352 has rock 98 with slabs 299,
  327 and 355, 30000, 3333 and 3700; 736 and 8538 have one trigger cell). As the reference: closed (frame 1); when
  walk of a character ends on a slab and at least 1 slab is occupied, a closed door opens (frame 2, `GDF`, after
  3333 ms), stays open (frame 3, `GDC` with movement 4 in mask `800`, the cell moves) for 30 s **counted from the
  trigger**, closes (frame 4, 3700 ms) and returns to closed (frame 1); a trigger in any other phase does nothing. The phase
  is a function of the trigger's instant (the walk is judged exact) and the frames go to the map by the server's clock
  (`Doors::tick`); whoever enters the map receives `GDC` and `GDF` of the doors that are not closed. The session test left the grid
  with cell 98 open: the character steps on slab 299, the clock passes 3400 ms and exit 84 is walked; with the rock closed the
  walk planned through it is cut before cell 98. Also done: the map dialogue rule (`map:N`,
  `scripts.rs`) and the table `roteiros-masmorra.txt` (generator `gerar_roteiros_masmorra.py`), which gives 886 of 10364 question
  3829 and answers 3360 (back to 10335, cell 267) and 3361 (10354, cell 297); 886 of 10359 answer 3359, always
  offered after the key's ones (3358, 3359 with the key; only 3359 without it), which leads to 10335, cell 267, taking nothing; and to
  quest 198 on 886 of 10352 (3823 with 3354 or 3353, 3824 with 3355, 3826 with 3356 that starts the quest, then 3847; with no quest
  to give, the talk ends). Missing: the guardians of the other dungeons (the generated lines of 784 and 797 have no test).
  Rooms 10360 to 10363 (and 10359 and 10364) **have no exit by cell** (the scripts have no `onMovementEnd`): only the victory leads
  to the next one.
  **End-to-end test (11/12, real server, real grids):** `newborn_breed_8_grown_by_real_fights_wins_three_dungeon_rooms_and_loses_the_boss_room_over_sockets`:
  the newborn (level 1, no XP given) reaches level 14 with only 275 real fights against the weakest group of maps 10295,
  10297, 10301, 10302 and 10312 (capital and spell points spent by `AB` and `SB`), takes 193 on 884 (forced fight
  against 984 on the real cells of 10332), receives key 8545, walks the real exits to 10352 and cell 84, spends the key
  on the guardian of 10359 and wins rooms 10360, 10361 and 10362 alone on the real fixed groups (each candidate of the script is one
  member, the drawn grade: 5, 6 and 7 monsters). **The boss room (10363) is lost** (8 monsters, with 1001 of level 24; **the
  dungeon's boss is 1001, not 1002**, which is the one of quest 191); the same holds for the character brought to level 30 by the
  console (300 life lasts six turns against eight attackers): the defeat rule holds (§4), with no victory destination.
  Room 10362, which the old test lost (grids chosen by hand), is won with the real draw. Quests 172 to 191 are not
  played in this test (they give XP and optional items; 193 requires none).
- **P-M3.** Dungeons that change the character (transformation, level reset) and those with "no key loss" (teleport that
  only checks the item) are not done.
- **P-M4 (closed in T186).** The return time of a room's fixed group after it is won comes from the dump and is what the
  engine uses; the game does not restart the map when everyone leaves (socket test in the second dungeon).
- **P-M5.** The text of the "no key" and "wrong map" messages of the old dungeon teleport actions is not
  included: the path of the current scripts sends no message.
- **P-M6.** Two dungeon scripts give a room to the same map; the game uses the one loaded last, which depends on the order of the
  file system. Here the last by name counts.

- **Boss room 10363 (T183).** Measured turn by turn with a level 30 character (life 300, 6 AP, 3 MP; fire spells
  of 12 to 47 damage): the eight monsters (971 grade 4, 976 g2, 978 g4, 980 g2, 981 g5, 983 g1, 996 g1 and the boss
  1001 grade 4: 230 life, 7 AP, 5 MP) add up to 504 life; the character takes 12 to 47 per turn and receives 34 to 73, so it falls
  in the sixth turn with more than 400 life of monster still standing. The engine matches the reference in the damage formulas and in the
  spell targets; what was missing was the boss's Odorat (115), whose effects 111, 168 and 169 were not applied (now
  they are, and the draw is one for all the targets), and the map rule of guardian 886 on 10364, which read the place saved
  at server start instead of the live place. A lone character does not win the room (nor two of level 30); **four
  of level 30** win it (three win with one loss), reach 10364 and leave through guardian 886: answer 3360 leads to
  map 10335 (cell 267) and 3361 to 10354 (cell 297). Group members enter the fight by `JoinFight` at placement.

- **Second dungeon (T185).** Guardian of model 174 on map 1856, cell 212 (line `E174:660:1568:564:6602:2073:409:1`:
  question 660, key 1568, key answer 564, key ring 6602, destination 2073 cell 409). 1856 is reached from the
  zaap of Astrub (7411) by 19 real exits (7410, 7409, 7408, 7424 to 7418, 7434, 8551, 8550, 1868, 1869, 1859, 1858,
  1857, 1856). Ten rooms by `S` lines (2073 to 2077, 2079 to 2083; 2078 does not exist in the script), all with victory
  destination on cell 409, except the last (2083 to 2084, cell 395); fixed groups from `grupos-fixos.txt` on cells 270,
  267, 211, 282, 270, 183, 183, 296, 268 and 269, of 4 to 8 monsters at a time, at the drawn grades of list 1 to 5 (the
  models 134 and 149 in the first rooms, 101 in the middle, 148 and, in room 2083, the boss 147 of grade 1 to 5 with three 148 and
  quatro 101). The monsters' spells (249, 250, 253, 202, 252, 251, 259) use effects that the engine already applies (100, 101,
  108, 112, 127): nothing had to change in the engine. **Exit:** guardian 177 of map 2084 (cell 255) asks 677 and, on
  answer 605, pays item 1728 and leads to 1856, cell 226. It was the only flat-form exit guardian (without a per-map table)
  that `roteiros-masmorra.txt` did not have: the generator (`gerar_roteiros_masmorra.py`) now reads it and writes
  `177|-|0|ask:677:605` and `177|-|605|give:1728:1;tp:1856:226`; the same lines come out for the Forças Estranhas 1282 and 1283
  (question 7678, answers 7703, 7705 and 7706, destinations 11975:282 and 11976:436), which were also of this form and
  had no rule. **End-to-end test (real server, real grids, sockets):**
  `four_console_raised_breed_8_characters_win_the_ten_rooms_of_the_second_dungeon_over_sockets`:
  four breed 8 characters (level 50 via the `LEVEL` console, characteristics and spells via `AB` and `SB`, as in the first dungeon), leaving
  map 7411, walk the real exits to 1856, spend key 1568 on guardian 174 (question 660, answer 564; notice
  `022`), win the ten rooms together (the leader walks to the group, the others enter the fight via `JoinFight`, each plays
  their turns) and leave through 177 with item 1728 (notice `021`) on 1856, cell 226. At level 30 the group also wins (one
  draw); at 25 and at 20 it loses in one of the rooms.

  **T186.** (1) **Key earned in the game:** `character_plays_quest_151_and_spends_the_key_it_pays_on_the_guardian_of_the_second_dungeon_over_sockets`
  plays quest 151 to the end (item 1568 comes from step 267, notice `021`), walks the real exits from the last fight to 1856 and spends
  that key on guardian 174 (question 660, answer 564, notice `022`, cell 409 of room 2073), without `ITEM`. **T194 (script without substitute):**
  the NPC 810's script is now the real one, generated from the reference script (`roteiros-npc.txt`, Astrub zone, `810|-|0|ask:3353:2987,2988`):
  question 3353 always shows both answers and the script only ends the dialog on answers 2987 and 2988, so the converter
  does not generate a rule for them and the effect stays with the dialog table (`R2987:M151` starts the quest, `R2988:X` closes). Opening the
  dialog with 810 again marks the conversation (569); the test no longer writes rules for 810. No other path in the package gives 1568 (the shop of 786 and recipe 182 do not serve).
  (2) **Growth only through real fights: not done.** Level 30 requires 621 600 experience, level 14 of the first dungeon 50 500
  (275 fights); the fight routine (`Grind`) only spends points on spell 141 and on strength. Measured with the level via the console: a group of
  four wins the ten rooms at 35, 30 (three of three) and 28 (two of two); at 25 one casualty in room 2080, at 20 one casualty in 2079
  (the group wins the fight, but one character falls); a character alone falls in 2079 at 50 and in 2082 at 80 and 90 (4 monsters 148
  and 4 101) and wins the ten rooms at 100, 110 and 120. Nothing differed from the reference in the formulas and the targets of spells 202, 249,
  250, 251, 252, 253 and 259: the room is heavy because there are eight attackers. (3) **Keychain:** `character_with_the_keychain_enters_the_second_dungeon_by_the_answer_6602_over_sockets`:
  with keychain 10207 with effect `32e###620` (key 1568) and no key in the backpack, guardian 174 offers only 6602, which leads to
  room 2073 (cell 409) and sends the keychain back without the key; a keychain that holds another key (`32e###621`) leaves question 660
  without answers. (4) **Loss:** `character_alone_falls_in_a_room_of_the_second_dungeon_and_leaves_the_dungeon_over_sockets`:
  a level 10 character alone wins room 2073 and falls in 2074; the fall does not give the victory destination and takes him to map 7411
  (save point), outside the dungeon. (5) **P-M4:** `fixed_group_of_the_second_dungeon_comes_back_after_its_wait_over_sockets`:
  after room 2073 is won (30 000 ms wait from `grupos-fixos.txt`), a second character who stayed in the room sees the map without the group
  at 20 s and the group back on cell 270 at 35 s; the reference also only counts the group's time (`timer` since the victory) and
  does not restart the map when the players leave. **Missing:** a character (or group) grown only through real fights to the level that
  wins the rooms (30 in four, about 100 alone).

  **T187.** Growth through real fights gained a group routine (`PartyGrind` in `incarnam_birth.rs`): four newborns of
  class 8 are born in Incarnam without the `LEVEL` console (player accounts), fight together (the leader walks to the group, the others
  enter with `JoinFight`, each plays their turn), spend capital and spell points at each level like `grow_character`
  (element of the three best spells of the final level; capital in the element up to the cap of one point per level and the rest in
  vitality; spell points in the three best) and choose the map by the level band of the groups drawn from
  `grupos-mapas.txt` (average level of the candidates from a third of the group's level up to three above, by the map's experience
  value), fighting only against the strongest group that wins (sum of levels up to level plus 3, no member above level plus 2).
  Reaching level 4 counts as close the surroundings of the Astrub zaap. Tests: `four_newborns_grow_to_level_5_by_real_fights_alone_over_sockets`
  (quick: level 5, 83 fights, about 70 s) and `four_newborns_grown_by_real_fights_play_quest_151_and_win_the_second_dungeon_over_sockets`
  (`#[ignore]`: level 30, quest 151 played by the group together, key spent on the guardian and the ten rooms; **not measured to the end**).
  Measured: level 6 in 147 fights (about 115 s, in Incarnam) and level 9 in 137 fights (about 800 s) with the map choice
  looser: the cost is the walk between maps with few groups, not the fight. Nothing differed from the reference engine that
  needed correction: the casualties seen (a character falls against groups of five monsters at level 3 and 6) are of group
  too strong for the test player, and the sum of levels above avoids them. **Missing:** measure the climb to 30 (the experience rate
  per fight in Astrub, about 3 000 for a level 20 monster, should close in a few hundred fights) and tune
  the map choice to walk less.

  **T188 (measured, not closed).** Tuning the map choice alone is not enough; what limits the climb is not the walk, it is that a
  group of monsters is only drawn again when it is fought: what the group of four does not beat stays parked on the map, and waiting for the respawn
  changes nothing (twenty waits in a row showed the same three groups). Each map then gives about
  `grupos * p / (1 - p)` fights (p = chance that a draw is beatable) before only strong groups remain, and the cost becomes the
  walk of about 8 fights to the next map. Tried (the map's value from draws of the candidates with the victory rule,
  staying in Incarnam until level 5, maps up to twelve exits, not fighting the group that closes the path when it is not beatable,
  tolerating the end of a fight in which a member loses the last message): the long test reached level 10 in 435 fights and about
  470 s (the previous one, level 11 in 659 fights and 590 s) and stopped there, with map 7805 and all the neighbours full of level
  15 groups that the victory rule (at most three monsters, sum up to 1.25 times the level plus 3, none above level plus 2)
  does not allow fighting; a looser rule (four or five monsters) knocked a member down at levels 5, 7 and 8. **Missing:** a criterion of
  victory by the group's real strength (life and spell damage against the group's life and damage), instead of the sum of levels, to
  fight the level 12 to 20 groups that pay 1 000 to 4 000 per monster; without it level 28 requires more than 2 000 fights.

  **T195 (measured, not closed).** (1) **Experience formula checked and corrected.** Against the reference three things differed:
  the bonus (the engine used 1; the game uses a table by the number of winning characters above a third of the highest level:
  0.5; 0.5; 2.1; 3.2; 4.3; 5.4; 6.5; 7.8; 9 for 0 to 8), the group factor (the engine used the ratio of the highest to the lowest monster; the
  game uses the ratio of the level sums, losers against winners, 1 below 3 and the inverse above) and, as a consequence,
  the count for a single character (0.5 + 0.6 instead of 1 + 0.6). A group of four of the same level now earns (4.3 + rapport)
  per head, more than twice the previous amount; a character alone against weak monsters earns much less (the 973, level 1, against
  level 3 pays 18 and not 81). Unit tests: `party_bonus`, `group_factor`, sharing between one and two winners; the
  session tests of the 973 (48 fights of 18 XP) and of the level 1 fight were adjusted to the new numbers. (2) **PartyGrind:** the map's value
  became the experience estimated by the same formula (group of up to three candidates that the group beats, times the chance that the
  draw is all beatable), and the group fought is the one with the highest estimate, not the one with the highest level sum. Result: level 5 in
  73 fights (before 83) and level 6 in 43 (before about 150 parked in Incarnam). (3) **Long test** (`#[ignore]`): in 237 s
  it reached level 6 in 62 fights and stopped on a `travel` walk (a character with no `GA` answer to the movement request on
  map 7298 to 7314, while a group was moving); **not yet closed** the climb to 30 nor the dungeon. **Missing:** make the
  group's walk robust to that moving group and measure levels 10 to 30 with the new formula.

  **T197 (test only).** The route of the newborn test (`first_dungeon_end_to_end`) intermittently failed with "a path
  from cell 238 to cell 28": another group closed the path to the chosen group, or the chosen group stayed in a closed pocket
  of the map. The engine did not change (`find_path` treats an occupied cell as a block, as the rest does). In the test: the fight
  against a group whose path is closed by another now fights the first group that is on the simple path; groups
  in cells without a path are set aside; and the group's `travel` judges each member by the groups of its own map content,
  rereads the map after a wait and tries at most 10 times before failing with a message. The test was green in
  3 consecutive runs and the `server` crate's suite stayed green. The climb of the group of four to 30 was not measured this round.

  **T198 (level 200 in Incarnam).** By the package, Incarnam has **one** formal dungeon: that of guardian 886 (map 10359, key
  8545, rooms 10360 to 10364, boss in 10363); the other `E` lines of `masmorras.txt` are from other areas. Socket test
  `#[ignore]` `level_200_breed_8_plays_the_dungeon_of_incarnam_over_sockets` (14 s): class 8 character taken to 200 by the
  console (`LEVEL`, then `AB` and `SB`), real path to 884, quest 193 (key), quest 198, rock, key spent and the four
  rooms; it won **all, including the boss** (at level 30 it falls). Life 1740. Table of one run (the damage varies between
  runs; class 8 has no healing spell, so the fight healing is 0):

  | Room | Group (model, grade) | Life start → end | Damage | Turns | XP | Kamas | Items |
  |---|---|---|---|---|---|---|---|
  | 10360 | 970/4, 974/1, 975/4, 978/1, 982/2 | 1740 → 1727 | 13 | 5 | 102 | 300 | 301, 367, 2269, 2270 |
  | 10361 | 970/1, 971/3, 979/4, 980/2, 981/2, 998/4 | 1740 → 1701 | 39 | 4 | 497 | 352 | 311, 374, 383, 384, 1870, 2659, 6818, 8545, 12793 |
  | 10362 | 972/4, 973/2, 976/2, 977/3, 983/3, 984/2, 996/1 | 1740 → 1706 | 34 | 6 | 1610 | 433 | 310, 385, 386, 393, 486, 883 |
  | 10363 (boss) | 971/4, 976/2, 978/4, 980/2, 981/5, 983/1, 996/1, 1001/4 | 1740 → 1676 | 64 | 4 | 12903 | 455 | 300, 304, 309, 377, 383, 384, 393, 486, 519, 1870, 6818, 12721, 12793 |

  Recovery: sitting (60 s standing and 60 s seated) gave back exactly the damage (`ILF` 13); the bread from the inventory (model 520,
  `OU`) brought life to the maximum (the `As` sheet 1740/1740, `Im01`); a long rest gave back 34 and 64. Death and return: there was none
  at level 200; the case (falling in the boss room, returning to map 10335 with energy) remains in the level 30 test.
  **Differences found and corrected in the engine:** (1) the server did not handle `OU` (use consumable): now the life effect (110)
  heals up to the maximum, spends one and answers the object, sheet and `Im01;<points>`; full life does not spend (test
  `a_bread_gives_its_life_points_and_is_spent_but_a_full_life_keeps_it`). (2) `DV` (leaving the dialog) was not answered; the
  reference answers `DV` when a dialog is open, and without it the client never closed the balloon (nine assertions of short tests
  changed from "nothing" to `DV`). **Visual mode:** the client gained `--script incarnam200` (console `LEVEL 200`, the
  quest chain, the route to the door, quest 198, rock, key and the four rooms) and the window (`--features window`) now
  accepts `--script`, `--enter` and `--record`. Run without a window, the script played quest 172 (level 200, 105 XP) and several
  quests, but **stopped in a fight** on map 10281 (the client's automatic fight stayed on turn 1 for minutes): it has not yet
  reached the dungeons. The other Incarnam quests remain proven by test (spec 31).

  **T200 (visual mode at level 200).** The client's `--script incarnam200` now plays the whole match against the
  Rust server, without a window, until it leaves the dungeon (test `#[ignore]`
  `the_client_script_plays_incarnam_at_level_200_to_the_end_of_the_dungeon`, 19 minutes in real time, in the foreground,
  with `DOFUS_RETRO_DADOS`): level 200 via the console, capital in strength and spell points in the two earth spells
  (`Goal::Boost`), quest chain, route to the door, quest 198, rock, key and the four rooms, all won, including
  the boss, and the exit (the guardian sends the character back to map 10335). **Why the fight was stuck (findings in the client):**
  (1) the automatic fight started with a click that landed on top of an NPC, and the open dialog balloon swallowed every click
  of the fight: the pilot now closes the balloon before acting, and the "leave the group's cell" step picks a cell without an actor;
  (2) cells of different heights overlap each other, and the click on the centre of a hidden cell fell on the one in front (without
  a path): the pilot only steps onto a cell whose click point resolves to it (`clickable_point`) and tries each cell once
  per turn; (3) the game state ignored `GDC` (map cell change: the rock of door 98 opens): now the cell swaps the
  movement field (mask 800) or returns to the map (mask 0), and the walk 299 followed by exit 84 passes. The fight pilot
  is the one that already existed (ready at placement; on the turn, the nearest damage spell, a step toward the enemy, passing the turn)
  with these corrections. With all capital in strength the character has maximum life 1045 (in the packet test, with capital
  in vitality above the limit, 1740); the script heals with `LIFE 100` before each room in place of the rests, which
  remain proven by the packet test (sitting, bread). `--script incarnam200-dungeon` skips the chain (level 200, key
  8545 and `TP 10352 123` via the console) to see only the dungeon in about 3 minutes; `--from N` works in both.


## T201: recording per turn, window exit and end-to-end proof

- `--record` records a frame at the start of each player turn in the fight (`record::new_turn`, one per value of `my_turns`),
  besides the placement and the step swaps; the names stay numbered in order.
- With `--script`, the window closes on its own at the end of the script and the process exits with code 0 (finished) or 1 (failure or time
  exhausted); the decision is the pure function `record::exit_code`, covered by a test without a window.
- The ignored test `the_client_script_plays_incarnam_at_level_200_to_the_end_of_the_dungeon` (client without a window against the
  Rust server, with the real package) passed in 1122.73 s (about 19 min), with no cause change to fix.

## T203 (group of four newborns up to level 30: measured, not closed)

Test `#[ignore]` `four_newborns_grown_by_real_fights_play_quest_151_and_win_the_second_dungeon_over_sockets`, `GRIND_LOG=1`,
real package, `--release`. Fixes only in the test (the engine did not change; the experience formula did not diverge from the reference):
(1) `walk_around` with origin equal to the destination (a fight left the character on the exit cell) now goes out to a
neighbouring house and returns; before, it asked for an empty path and the server did not answer, which stopped the return to map 7314 (T195);
(2) `travel_gated`: the group that closes the path is only fought if `beatable` accepts it (before, the group (106, 4)+(31, 3) of map
2060 killed the level 9 group), waiting advances the clock so the draw changes, and, if a parked group closes the path after
12 attempts, the destination map goes on the skipped list and the climb continues from where it is; (3) from level 12
`beatable` requires the strongest monster `<=` the group's level and the level sum `<= level + 5`.
**Status:** the best run reached level 15 in 248 fights and 996 s, a pace of about 4 s per fight; level 30 requires
621 600 experience, that is, 40 to 50 min at the current pace. **Blocker:** from level 14 a member dies in
fights against the group with model 48 (level 14 to 15, life 125 to 140; sheets 4 and 5), even with the monster within the group's
level limit (fights 248, 251 and 237 in three runs). It is still unknown whether it is just variance of the damage of spells 183 and 200 against
the four's life (the test does not spend points beyond `AB`/`SB`) or a divergence of the engine; next step: measure damage and life
per turn of this fight against the reference before going on to levels 15 to 30.

## T204 (the group of four reaches level 30 in the game; the quest 151 phase not yet)

**Ally death in a won fight.** In the reference, the winner who fell during the fight leaves it with 1 life, without loss
of energy (the loss and the return to the save point are only for whoever loses or leaves) and sharing the experience like the
others; the Rust server does the same (`conclude`: `life = hero_life.max(1)`, loss only on `lost` or `has_left`). So the
death of a member in a fight won by the group **was not a defeat**: the test treated it as a failure (`alive` per member). Now
the group's fight counts if it ended, the enemies fell and at least one member is standing; whoever fell walks again after
sitting to regenerate, like a real group (no console, no writing life). No engine divergence was found: the
model 48 (grades 4 and 5: spells 183, earth damage 9 to 17, 4 to 5 AP, and 200) and the life of the four explain a member's fall
by variance; no per-turn measurement was made this round.
**Second fix of the test:** `pick_map` with no map (all skipped) clears the skipped list and tries again, instead of
stopping the test (it stopped at level 16 after 360 fights).
**Measured:** level 15 at fight 305 (about 18 min), level 16 at 331, the group of model 101 yields the climb from 20 on;
the four reach level 30 (621 612 experience) in 3711 fights and 3729 s (62 min). **Next blocker:** in the phase of
quest 151 (`play_quest_151_together`), in a fight on map 488 against the group `[(255, 5), (104, 3), (104, 5), (48, 5),
(104, 5), (48, 5), (48, 2)]` (seven monsters) the victory assertion failed; the message now shows `(ended, alive, down)` of
each member. It remains to see whether it was a real defeat or just an ally falling (the assertion has the same tolerance of growth since
this round); a full run takes about an hour.

## T205 (saved state of the level 30 group; the climb was left unfinished)

**Done.** The long test (`four_newborns_grown_by_real_fights_...`) now, after the climb, copies the state file of the
server itself (`estado.redb`, written by it at each fight and each exit) to `PARTY_STATE` (default
`party-level30.redb` in the temporary folder) and checks the copy by loading it: four characters, all at level 30 by
experience. A second ignored test (`saved_party_of_four_plays_quest_151_and_wins_the_second_dungeon_over_sockets`)
starts a new server on a copy of that file and runs only quest 151 and the second dungeon; without console, level,
experience or life written (`real_server_from` accepts the saved file). In quest 151 the group only chooses groups of up to
four monsters in the first six attempts (a real group waits for a new draw instead of attacking seven monsters); this
correction for map 488 **was not verified** (the fight was never reached).
**Blocker.** The climb run (release) passed 2h10 without reaching level 30 (about 174 thousand experience, level
about 21, at 1h54) and was ended by SIGTERM; the log ends in repetitions of «the way from cell 184 to the exit
450 of map 2060 stays shut»: the group kept circling in a map with a closed passage instead of moving on, which the run
of T204 (62 min) did not show. Missing: find out why `pick_map`/travel insists on map 2060 (skip the map when the exit
is closed), produce the saved state once and then run the second test.

## T206 (the 62 min climb closes; quest 151 in group not yet)

**Exit 450 of map 2060 (and 192 of 1866).** Not an engine divergence: the exit is the package's (`2060:450>2059:71`) and the
path exists; what closes it is the test, which only fights groups it beats (`beatable`) and leaves standing groups of 7 and 8
monsters parked in the corridor (on 2060, three groups of 3, 8 and 8). Since the server does not draw again a group that nobody
killed, it does not leave there. Fix in the test: `travel_gated` notes the exit that did not open (`shut_exits`, which the next route
avoids, `real_route_avoiding`) and the map stays in `closed`, from where `pick_map` never again chooses or returns. No line of the
server changed.
**Measurement and limit.** The climb prints one line per fight on `stderr` (time, map, group, level, experience) and fails with a
clear message after 75 min (`CLIMB_LIMIT`). Round: level 30 (621 710) in 3665 fights and 3674 s; 2060 and 1866 were
closed at level 9, with no return. To keep the log: `... --nocapture 2>&1 | tee <file> | head -c 20000000`.
**Quest 151 in group.** (1) The "defeat" objective only counts with the character alone in the fight (engine rule, `defeat`
with `alone`): in a group the marks 566 to 568 stay at 0. Now each member fights alone, one after the other, and sits to
heal. (2) The group of 7 monsters on map 488 (`255`, three `104`, three `48`) was a real defeat, not a fallen ally: the four
ended without life and without knocking down the enemies; but in the saved test the fighters did not even have the spell list (`PACK_SPELLS`
was only filled by `spend`, which the saved state does not call): `party_from_saved_state` now reads the spells from the `SL` and calls
`spend`. The draw of 488 became a stand-in in the group's state (only 104, two per group, like that of 188), because the real draw
only gives the pair of 104 in groups of 6 to 8. (3) The group waits for a new draw of up to four monsters (80 attempts), instead of
attacking seven.
**Blocker.** In the saved test member 0 beats the group `[(31, 2), (63, 3)]` of 174 alone; member 1, against
`[(31, 2), (31, 4)]`, leaves the placement (`FighterReady`) without the fight starting and the result is `(true, false, false)`. Missing:
find out why the fight of the second member alone does not start (saved life, or the `FightState` of a single fighter after the fight of the
first) and then run the rest of quest 151 and the second dungeon. Saved state of the climb:
`scratchpad/party-level30.redb` (`PARTY_STATE`), to be redone with the long test (about 62 min).

## T207 (the second member's solo fight: it was not the engine)

**Cause.** The fight starts and ends normally; member 1 lost because the test's fight player only knew the three
best spells of the saved state, which cost 6, 6 and 5 AP. The monsters 31 of map 174 drain AP (spell 212) and the member
had 3 to 5 AP at the start of the turn: no spell fit, he passed the turn next to an enemy that fled and
shot, and fell from attrition (`ended`, no life, enemies standing). There was no leftover state on the map nor on the server; the
match of a single fighter only works like the group's (`set_ready`) and the saved life was full. No line of the server
changed; no new unit test, since there is no engine defect.
**Test fix.** `party_from_saved_state` adds to the best spells the cheap damage spells (up to 4 AP) that
the characters have. With that, member 1 beats 174 alone.
**Remaining blocker.** The server only draws a group again after a group is beaten, and map 174 (group size
with no limit in the package) now gives groups of 4, 6, 7 and 8 monsters: a member alone loses to those of 4 (member 2,
twice) and the fourth member is left without a group of up to 3 after 80 attempts. The test now makes the four together
beat the smallest group (up to 6) when none suits the solo member, without counting the objective, only so the map draws
again; the next draws of 174 all come out with 7 and 8 monsters. One of two exits remains: the fourth member fulfils the
"31 ×1" on another map with monster 31 in small groups (route outside 174), or the fight player becomes strong enough
to beat a group of 4 alone (the AP drained by 31 and the damage of about 10 per turn of a level 30 is what defeats him).
The rest of quest 151 and the second dungeon were not played in this round.
**Stand-in of map 488 (provisional).** Only monster 104, two per group, like that of 188. The goal is to drop the stand-in and
fulfil the objective with the package's real draw (which gives the pair of 104 only in groups of 6 to 8); it was not removed because that
requires a fight player who beats those groups alone.

## T208 (the "alone" rule was the engine's, not the reference's; quest 151 in group and the second dungeon close)

**Reference.** On the reference server the end-of-fight event runs once for each player in the fight
(`earlyEndfightEvent`), only counts if the player is on the winning side and the fight is against monsters (PvM type), and the "defeat"
objective compares the number of monsters of the model among the fight's losers with the requested count. There is no test for
"alone"; the objectives of type 6 (one fight) and 7 (used only by one objective) use the same count, and the package's table
(`defeat:<model>:<qty>`) carries no "alone" mark. The word "alone" in spec 31 came from the game text, not from the code.
**Engine.** `QuestBooks::defeat` no longer receives `alone`: each winner of the fight has the objective marked, with or without
companions (`session/combat.rs` stopped computing `fight.heroes.len() == 1`). Unit test
`defeating_the_monsters_alone_marks_only_that_objective` now requires the credit without `alone` (it failed before the fix:
`left: []`). Server changed.
**Long test.** `play_quest_151_together` went back to group fights (the four together, up to four monsters in the first
attempts, up to 80 attempts); the stand-in of map 488 (only 104, two per group) stays. The test
`saved_party_of_four_plays_quest_151_and_wins_the_second_dungeon_over_sockets` passes on a copy of the saved state
(23.6 s in release): quest 151 ends for the four and the ten rooms of the second dungeon fall, without console and without
writing level, experience or life.

## T209 (quest 151 in group with the package's real draw, without stand-in)

**Stand-ins removed.** The test group's server state (`party_server_state`) no longer swaps the draw of maps
188 and 488: all maps have the package's groups. With the real draw, two `61` in a group on 188 come out in about 2 % of
groups (0.3 % of those of up to four monsters): waiting does not close it. A real group goes to the right map: the package has maps
made only of `61` (grade 5: 7912, 7984, 7989, 8014, 8180, 8181) and Astrub fields where `104` is one candidate in four
(8554: 5.5 % of the groups of up to four have two `104`). The test follows `QUEST_151_MAPS`: 174 (one `31`), 7989 (two `61`,
31 real passages through Astrub) and 8554 (two `104`). No map, table or rule of the package changed; the four fight together,
wait for new draws and rest between fights as before. The server did not change in this round.
**Result.** On the copy of the level 30 saved state, quest 151 ends for the four with the real draw and the ten
rooms of the second dungeon fall (26 s in release), without console and without writing level, experience or life.
**Long test (from level 1): FAILED in the climb, not in the quest.** With the real draw on all maps the climb does not
close in 75 min: it stopped at `CLIMB_LIMIT` at level 24 (321 988 experience, 1289 fights, 4500 s), against level 30
(621 710) in 3665 s of T206. The difference is the draw: the stand-ins of 188 and 488 (two `61` and two `104` per group)
were also the best experience maps of the climb. It was not verified separately (one round costs 75 min). Missing:
keep the package's draw only for the quest (or make the climb spend more time on the real maps at level 20 to 30), and
run the long test again. The stand-in of quest 151 for **one** character (`quest_151_rules`) remains.

## T210 (the climb from 1 to 30 with the real draw: where the time goes)

**Experience per fight (measured without running the long test).** With the test's map choice model (`PartyGrind::value`) over
the package's draw, the expected experience per fight of a group of four (per character) on maps up to six exits from the
Astrub zaap is about 500 to 650 at levels 18 to 22 (8569, 8611, 7422, 2060) and 500 to 830 at levels 24 to 30 (2060,
2059, 2057, 742). Each level from 24 to 30 requires 43 000 to 65 400: about 70 to 100 fights per level, nothing that the
engine's experience rule prevents. The engine's formula (`share_xp_with`: wisdom half the level, bonus of four = 4.3, ratio
of the level sums, difference factor from 3) is the same as spec 42's and the test model's; **the engine did not change**.
**Where the time goes.** Two complete climbs (4500 s each) stopped at levels 23 and 24. The experience per map in the record:
map 7805 (a single candidate, `101`, ten groups of one monster, new draw at each rest) yields **about 500 experience
per second** (541 fights, 190 s); all the other maps visited at levels 17 to 23 yield 3 to 25
per second, because the group walks one map at a time (one fight, one exit, sometimes a map with no group it can beat) and
almost 95 % of the 4500 s is walking. One fight costs a fraction of a second; a trip, tens of seconds. `pick_map` measures the map by
experience per fight and distance and leaves the map when it pays less than a third of the best: it swaps a 500-per-second map
for one of 15.
**Attempts (not kept: none closed).** (1) Emptying `closed` and `shut_exits` every three levels (maps 2060 and 2059
stayed closed for good since level 9 because of a group at the exit that would later be beatable): the climb stopped at level 23
(307 283), no gain. (2) Stay factor 12 instead of 3: the round fell at 760 s, at level 13, when leaving 7805 full
of groups (ten of ten occupy the field; the path to the exit closes and `walk_around` finds no route to the group). Missing:
(a) make the test leave a crowded map (fight the group nearest the exit instead of requiring a free path up to
its cell), then (b) raise the stay factor and (c) store the rate measured per map (experience per second) to
choose the map, in place of the value per fight. The long test did not pass; `CLIMB_LIMIT` stays at 75 min. The diff of the
attempts is only in the round's working environment, not in the repository.

## T211 (the climb loop: nearest group, measured rate, stay)

**Only the test changed; the engine did not.** (1) On a crowded map, when other groups close the path to the chosen group, the
leader fights the first group that is on the path (`group_in_way`), in the climb and in the trips, instead of panicking
(the panic "a path from cell 193 to cell 285" of T210 came from a mate with no route). (2) The stay was raised from 3 to 12
(`STAY_FACTOR`). (3) Maps are now ordered by experience per second measured in the round itself (`MapRate`, decreasing sum
of experience and seconds per map, with the rests and waits), with a visit estimate (experience of the
groups the group beats over seconds of fight, wait and walk) calibrated by what the visited maps paid
(`optimism`). New short probe: `four_newborns_grow_to_level_15_by_real_fights_alone_over_sockets` (ignored).
**Measurement.** Level 15 in 945 s, against 984 s of T210 (4 %): the short probe hardly shows a gain because map 7805 only enters
from level 14 on. The walk between maps costs about 0.1 s per exit; the time goes to the waits for new groups.
**Long test: FAILED again, for another reason.** Level 17 in 1555 s, 18 in 2293 s, 19 in 2964 s (T210: 1755, 2626, 3008) and,
at 3543 s, fight 558 on map 5004 against `[(281, 2), (153, 1)]` was lost by the four at level 19: the climb visits more
varied maps and draws a risky group that the `cap_sum` margin does not cover. Missing: a smaller margin for groups of three
monsters from level 15 on, and even so the estimated climb passes 75 min.

## T212 (the 1 to 30 climb closes: respawn checked, margin of three monsters, climb in stretches)

**Respawn: the engine did not change.** Checked against the rule of the reference game (dirty room): when a fight starts
against a drawn group, the map schedules a return; every 30 s the routine draws a new wait of 120 to 300 s for the
pending ones and returns a group when the time since scheduling passes it, provided the map has fewer groups than
the map's limit (fixed groups count separately, and they also enter the count of drawn ones, as the engine already does). The
reference's average wait stays close to 205 s plus the 30 s granularity (about 218 s); the engine's, 120 to 300 s drawn per
group and generation, passes 210 s and counts from the victory. It is not slower; the number of groups per map is the one in the
package's column for both. The climb time of T211 did not come from the engine.
**Test.** (1) `cap_sum` gained the number of monsters in the group: for groups of three or more, from level 15 on, the level sum
must fit within level + 3 (before level + 5). (2) The climb is resumable: `grow_in_stretches` climbs five levels at a time
and, with `PARTY_CHECKPOINT_DIR`, copies the server's state to `checkpoint-L<level>.redb` (checked by reading); with
`PARTY_RESUME=<file>` the long test restarts from there, only with real fights, and the 75 min limit (`CLIMB_LIMIT`) counts per
stretch (`born`). (3) The saved state read the spell list after the map had cleared the connection: it came out empty and the resumption
with spell points still to spend refused the increase; now the list is read before clearing.
**Result.** One stretch only, from level 1 to 30, passed: climb in 3859 fights, level 15 in 614 s of the stretch, 20 in 303 s, 25
in 361 s, 30 in 595 s; the whole test (quest 151 and the ten rooms of the second dungeon included) in 2340 s, far from the
75 min. The climb became dominated by map 7805 from level 14 on, without the lost fight of T211.
**Resumption proven.** A second stretch restarted from the checkpoint of level 25 (`PARTY_RESUME`), climbed only with real
fights (1940 fights) to level 30 in 572 s and passed quest 151 and the second dungeon: whole test in 598 s.

## T213 (the descent to Astrub and the first Astrub quest with the saved level 30 character)

**Survey of the descent.** The exit from Incarnam is already complete in the engine and proven over the network (spec 31 §23): NPC 888 (map
10318, question 3840, answer 3373, rule `breed:<class>` with `tp:`) leads to the class statue in Astrub, and the cells 198 and
320 of 10318 lead to 7395 and then to 7411. The package carries no level condition either for question 3840 or for the answers
(`dialogos.txt`, `roteiros-npc.txt`): whoever reaches the statue leaves at any level. The saved group was born in Incarnam (map
10294) and climbed to 30 walking only by these real exits, so the saved state is already that of whoever went down. Nothing was missing
in the engine (NPC actions, dialogs, transports, quest steps); no server code changed.

**First Astrub quest.** Chosen at 25 (NPC 480 at 7381, two map changes from the zaap): it gives a real fight (the wool
comes from the real groups of 7607 with a `101`, 60 % at grade 1) and goes through eleven real maps. The body of the level 80 test became
`play_quest_25` (no change in behaviour) and the saved group's loader gained `party_from_state_file_with`, which applies
the test's rules and backpack after the group server's state.
**Test.** `saved_level_30_character_plays_quest_25_in_astrub_over_sockets` (ignored, needs the saved state; a copy
of it in `PARTY_STATE`): the first member of the level 30 group, parked on 7805 (harbour), walks the real exits to the map of the
zaap 7411, fights the real groups of 7607 with the character's own spells until the wool drops, and finishes quest 25 (055, 056,
08 1200). 4.4 s in release; no console, no level, no life written.
**Substitutes that remain** (those of spec 41 §26): the rule that starts 25 and the forced fight with `472` (no group brings it), the
objective 155 as answer 176 and item 88 in the backpack; 6853 comes from quest 39, which the test plays.
**Missing:** 25 is not the first quest the original game offers in a new account's order (that would require knowing the
real offer order, which the package does not carry); quests 9, 12 and 147, with craft items, stay without the items from real fights or
crafting (9 asks for 151, 6868 and 468, made by recipe, none drops from a monster).

## T214 (the quest 25 substitutes checked against the reference)

Each of the five substitutes of the test of 25 was searched again in the reference (NPC and map scripts, database tables
and server code). Result: the engine leaves nothing out; **the reference has no behaviour to port** for
four of them, and the fifth is already real. No server code changed and no new test came in.
- **Start of 25.** NPC 480 only asks question 2080, which has no answer at all in the database (text from someone with no time). The
  quest has no script of its own (only 43 and 45 have one, in Astrub), no `M` answer action names it, the quest line does not
  carry an NPC or condition. Nothing starts it; the converter already writes that.
- **Fight against 472.** No map, script or dungeon group brings the monster; the NPC 480 script does not force a fight
  (the `472` that appears in the scripts of 7581 is NPC Saketsu, not the monster). No real trigger.
- **Objective 155.** It is a generic objective (no NPC, no item, no monster). No script nor server code fulfils it; the
  answer 176 of question 2083 has no action. Answer 176 as fulfilment remains as the port's choice (§26).
- **Item 88.** Recipe only (`303*4;420*1`, craft 13, workbench 7013). 303 is gathered (craft 2), but 420 only drops from six monster
  groups far from Astrub at 0.1 to 0.2 % and from nowhere else (no gathering, shop or reward), besides requiring
  learning two crafts. It does not fit in a socket test; it stays in the bag.
- **Item 6853.** Already real since T167: it comes from step 102 of quest 39, which the test plays end to end. What remains
  written in the test is only the start of 39 by NPC 484 (no real source, like that of 25).
So what remains is the same as T213: start of 25, fight of 472, objective 155 and item 88 as substitutes, all for lack of
behaviour in the reference (or, for 88, the cost of prospecting), not for lack of engine. The test of 25 (network, copy of the
level 30 state and the level 80 one) still passes.


## T215 (survey of the Astrub quests that the reference runs end to end; quest 53 played by the saved level 30 character, without stand-in)

**Criterion.** A mission is «real» when the reference (a) starts it through an NPC or real action, (b) fulfils all its
objectives on the server, (c) has for every item asked a source reachable by a character of about 30 levels (monster drop from a
group of a map or fixed, gathering, shop, step reward) and for every monster asked a group, and (d) places on the map the NPCs
that it asks it to speak to. Surveyed the 64 missions of the Astrub guide plus the 43 (package: `missoes.txt`, `dialogos.txt`,
`roteiros-npc.txt`, `drops.txt`, `grupos-mapas.txt`, `grupos-fixos.txt`, `lojas.txt`, `receitas.txt`, `npcs.txt`).

**Why the quests with an `M` answer almost never start.** The question that leads to the answer `M<n>` carries the condition `QE!=<n>` in
11 of the 12 Astrub quests (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151). By the table of §26 of spec 41, `QE!=` does not hold for
whoever never had the quest, so the dialog falls to the «already completed» question (for 14: 1856 shows 2133) and the answer that
starts it never appears to a new character. That is what the test of 14 with the saved character showed: the first `DQ` already came
with 2133. The `avail:<n>` rules written in the tests of quests 5, 9, 14 and similar are, therefore, start substitutes
that the reference does not have.

| Verdict | Quests | No. |
|---|---|---|
| **Real** | 43 (NPC 524 at 7423: answer 1878 and forced fight of the 469, both from the package's rule; existing level 14 socket test), **53** (NPC 477 at 7551: question 1852 without condition, answer 1610 `M53`; eight 480 of the fixed group of 7552; closing talk with 477) | 2 |
| Starts for real, but does not close | 4 (3 `later` objectives), 44 (1 `later` and item 6859 with no source), 45 (the talk with NPC 506, which is on no map), 152 (the talk with NPC 813, no map, at step 281) | 4 |
| Start blocked by `QE!=` | 3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151 | 11 |
| Board of 606 | 29, 30, 32, 33, 34, 35, 115 to 119: generic objectives; the sought monster (459, 460, 462, 463, 464, 481, 446, 550, 552, 554, 555) is in no group and the trophy drop is action 4, which nobody draws | 11 |
| No start in the reference | 7, 8, 12, 15, 16, 19, 20, 21, 25, 27, 36 to 39, 42, 47 to 52, 112, 126, 127, 130, 146 to 150, 157, 281, 304, 446, 471, 493, 494 (T164 and T214); among them 8, 16, 19, 21, 27, 147 and 281 still ask for items with no source (6815, 6803, 6806 to 6814, 6833 to 6838, 6820 to 6826, 593, 10016, 471) | 37 |

Total: 2 real, 63 not. Of those blocked by `QE!=`, 14 and 5 would have real sources for all items (881 and 885 from the 134 and 149 of 7289,
384 from the 101, 387 and 388 from the 104, 1690 from the 159 and 407 from the 103 of 7375 at 8 zaap changes; 365, 385 and 377 from the 52, 101 and 59 and the 47 of 3676 for 5), but
they do not start; if the reference ever starts them some other way, the items already have where to come from.

**Chosen: 53.** `saved_level_30_character_plays_quest_53_in_astrub_over_sockets` (ignored, needs the saved state; a copy in
`PARTY_STATE`): the first member of the saved level 30 group (parked on 7805) walks the real exits to 477 at 7551, starts the
quest through the real answer 1610, wins alone the real fixed group of the eight 480 of 7552 with its own spells (marks the defeat, 10 XP),
and the next talk with 477 pays step 148 (40 XP, 30 kamas) and ends it. No written rule (`set_rules(game, "")`), nothing in the
backpack, no console, level or life written. 2 s in release. The only rule of the test is the group list: only the fixed group of 7552.

**Ported.** Nothing: the engine already had everything (answer `M`, defeat by fixed group, talk that fulfils an objective). No server code changed;
only the test came in. The attempt with 14 (`farm_items`, a group of four fighting the real sources) was left out of the code because of the block above;
the diff stays at `scratchpad/t215/quest14-attempt.diff`. Incidental finding: the level 30 character alone loses to the groups of
four to eight monsters of the Astrub fields (7289, 7607, 7423, 7440 have no gen. zero group with fewer than four monsters, even after the clock advances); these fields ask for the group of
four, as the climb does.
**Missing:** the original game leaves the level 30 character without an Astrub quest that has an item and a playable fight without stand-in (only 43 and 53, without item);
the ones blocked by `QE!=` depend on a different reading of the condition (spec 41 §26 follows the reference's table).

## T216 (the `QE!=` condition checked in the reference; none of the 11 blocked quests really starts)

**Finding.** The reading of §26 of spec 41 is right: the reference's condition evaluator returns, for `QE` without the quest,
«the operator contains `==`» (`!=` does not hold) and, with it, «completed». But the reason 14 and 5 do not start is not the condition. The
reference's NPCs speak through an NPC script that asks directly (question and list of fixed answers, without evaluating the condition of the
legacy table) and, in the scripts of the NPCs of quests 3, 5, 9, 10, 11, 13, 14, 24, 128, 131 and 151, no answer starts the
quest: that of 14 goes from 1856 to 1612/1613, 1858, 1649 and ends on 2133 without action; that of 9 ends on 2069. The `M<n>` answer of
the package's table exists only in the legacy table, which these NPCs do not use. Only one reference NPC script starts a quest (NPC
196 at 7388, quest 18, answer 685), and its questions 985, 986 and 685 are not in the package's `dialogos.txt`.

**Engine.** Nothing changed (the test of the `QE`/`QT`/`Qa` table in `conditions.rs` already fixes the reading). No quest played: 14 and 5 would only
run with an `avail:<n>` rule, which is a stand-in.

**Missing.** When the script generator reads quest 18 (NPC 196 at 7388: questions 985/986, answer 685 that starts it; steps 55,
57 and 58: discover, defeat a 182 and bring items 1746 and 1747), it is the candidate for an Astrub quest with a real start and item.

## T217 (the original client's dialog table starts the quests that the reference's script does not start; 14 played by the saved group of four, without stand-in)

**Quest 18 is not played.** The script of NPC 196 starts quest 18 through answer 685 after question 985, and the
script converter now reads it (`p:questFinished`, `p:questOngoing`, `p:startQuest` and an empty `p:ask()`, this only in the zone
`specials`; rules `196|done:18|0|end`, `196|open:18|0|ask:986`, `196|-|0|ask:985:685`, `196|-|685|quest:18;ask:986`), and the package
generator now puts into `dialogos.txt` the questions of the NPC scripts without a model in the dump (Q985, Q986 and R685; the other lines
of the file did not change). But NPC 196 is on no map in the package nor in the dump: the line `7388:196:1:564` of `npcs.txt` is
NPC 564 on cell 196, and T216 took it for model 196. Besides, no group of the package has monster 182, no
table gives item 1747 and objective 102 (discover) has no map. Without an NPC in the world, quest 18 does not start in any game, and the
converted script was not installed in the package (nothing to play). No socket test of 18.

**Port decision** (spec 41 §26, T217): when the reference's script does not start the quest, the engine follows the original client's dialog
table; `QE!=n` holds only for whoever never had quest `n`. Change: `conditions.rs` (`QE` without the quest holds with both
operators; with the quest, only `==` and only completed). Tests that failed before: `quest_state` (the `QE!=` line adjusted) and
`a_start_answer_gated_on_not_having_the_quest_is_shown_to_a_character_who_never_had_it`. Socket test that fixed only the reference's
reading and was adjusted: `newborn_breed_8_plays_quest_194_to_the_end_over_sockets` (starts at 190 through the real chain before 3788).

**How many of the 11 start.** All 11 (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151) start through the package's table for a character who
never had them, and none is offered again to whoever has it in progress or completed
(`the_dialog_table_of_the_pack_starts_the_eleven_astrub_quests_for_a_character_who_never_had_them`). Quest 151 already started, through the
script of 810 which only asks 3353 (answer 2987 falls to the table); the other 10 now start.

**Played: 14.** `saved_level_30_party_plays_quest_14_started_by_the_dialog_table_over_sockets` (ignored, needs the saved state;
a copy in `PARTY_STATE`): the saved level 30 group of four fights the real groups of the fields (package rules, no written rule,
nothing in the backpack, no console, level or life written) and the first member gathers, through the real drops 881, 885 and 384 from the 134,
149 and 101 and 387, 388, 1690 and 407 from the 104, 159 and 103 (this round: 6, 7 and 11, and 1, 6, 2 and 2); walks to NPC 467 at 7548, is shown
1856 and starts through the real answers 1613 and 1649 (`M14`); the three deliveries are from the table itself (opens the dialog, the server takes the
items and pays the step): 2500 XP and item 6800, 3500 XP and 6801, and finally 11000 XP, 500 kamas and 6802, with the quest completed
(056). 52 s in test mode. The new helper is `farm_with_party` (the group fights the map groups with the requested monsters, until the
items drop) and `MateOutcome` now carries each member's items from the end of the fight.

**Missing.** The tests of quests 5, 9, 14 and similar with `avail:<n>` rules (only one for 14, at level 80 with console) remain,
but they are no longer necessary start substitutes; replacing them with the table is work for a round of its own. Quest 5 (365, 385 and 377
from the 52, 101 and 59, and the 47 of 4239) has sources for all items and is the next candidate for the saved group. 18 only plays if a
map puts NPC 196, monster 182 and the source of item 1747.

## T218 (the `avail:<n>` stand-ins replaced by the real start of the dialog table; quest 5 played by the saved group of four, without stand-in)

**Replaced: 8 of 11.** The tests of quests 9, 11, 128, 131, 5, 14, 53 and 152 stopped writing the `avail:<n>` rule: the
character starts through the package's table (questions 1840, 1910, 3016, 3044, 1918, 1856, 1852 and 3364 with the real answers). Two
things changed together: the reserve rules `-|0|ask:<n>` of the same NPCs were removed (with a script rule in the NPC, the script
wins over the table and would hide it), and in 53 the rule `477|open:53|0|ask:1854` was left, because the table shows 1852 also after the
start (the question has no condition); that stretch remains a substitute, only from then on. The step rules (`step:`, `bring:`, `obj:`)
of the old tests remain as they were: what the table dispenses with is only the start.

**Still with a start rule (3).** 147 (NPC 807), 12 (449) and 27 (486) start through a script `quest:<n>`; their tables' questions
(3330, 1841 with `QE!=3`, 2030) have no answer with `M<n>`, so the table does not start those quests and the start remains a written rule.
The other `avail:` (quests 179 to 199, Incarnam NPC) were not examined this round: the tests say they copy the real lines of the script;
it is left for a round of its own to check them one by one.

**Quest 5 played.** `saved_level_30_party_plays_quest_5_started_by_the_dialog_table_over_sockets` (ignored, needs the saved
state; copy in `PARTY_STATE`): the level 30 group of four fights the real groups of the fields (365 from the 52, 385 from the 101 and 377 from the 59:
11, 14 and 6 of each this round), the first member walks to NPC 462 at 7544, 1918 is shown by the table and the answers 1657
and 1658 (`M5`) start; the three deliveries are from the table (1700 XP and 6773; 1700 XP and 200 kamas; 2600 XP and 250 kamas) and the group
defeats monster 47 in the real group of 4239; the quest ends. 86 s in test mode. No written rule, nothing in the backpack, no
console, level or life written. No change in the engine. The end-of-fight notices (055, 056, 11000 XP) are not checked in the
group test: the helper rereads the map after the fight and erases them; the quest state (completed) is what counts.

## T219 (the level 5 test without a loose draw; quests 12, 27, 4, 44 and 45 checked in the reference)

**The unstable test.** `four_newborns_grow_to_level_5_by_real_fights_alone_over_sockets` lost a drawn fight in one complete round and passed
alone. The server is already deterministic (groups of a map by a fixed seed of map and generation; fight draws by a fight seed), so
there was no seed to inject. The variation comes from the test itself: the group chooses the map by the rates measured in wall-clock seconds
(`record`, `hop_secs`), and each map's group moves over time; two rounds in a row went through different maps and fights (from
fight 4 on). Change, only in the test: in short climbs (target up to 5 levels) the rates' seconds come from the model (`FIGHT_SECS`, `VISIT_SECS`) and
not from the clock, and the level-sum margin below level 12 drops from `1.25 n + 3` to `1.25 n + 2`. No engine rule changed. The route
still depends on which groups the map shows at the moment, so the climb is not identical each round, but the safer margin is the one that
keeps away the lost fight. Five rounds in a row pass (records in `scratchpad/t219`).

**Quests 12 and 27: not played without a stand-in.** No package answer starts 12 nor 27 (the answers of 449 are 1637 `M3+P1881`
and 1636; question 2030 of 486 leads only to 1952, `P2347`); `roteiros-npc.txt` has no `quest:12` nor `quest:27`, and the reference's scripts
(`scripts/data`) only call `finishQuest(12)` on NPC 891 of Incarnam, which is another quest 12 of the cycle 6, 12, 18, 24. The items also have no
source: 6850 (the three steps of 12) and 6820, 6822 to 6824 and 6826 (of 27) are not in `drops.txt`, `lojas.txt` nor `receitas.txt`. The start and the
items of the two existing socket tests remain written rules and a full backpack; that is what there is to play while the reference has no
start.

**Quests 4, 44 and 45: they start and do not close, and the reference does not close them either.**
- 4: the scripts of NPC 457 (`457_Soki_q4`) and of 470 (`470_Raih_Resserd_q44`) carry the mark «TODO: linked to quest 4 / 44» and only ask and
  end the dialog; the `later` objectives (35, 41, 39 in 4; 263 in 44) have no code that fulfils them. Nothing to port: the engine follows the reference.
- 44: besides, item 6859 (step 145) has no source.
- 45: the script of NPC 506 exists and fulfils objective 306 after the answers 1859, 1959, 1960 and 2106, but only for whoever has the quest
  available; the NPC is placed on maps 5803 and 7571 (cell 164) by the reference's map script, and the package's generator reads the positions
  only from the SQL dump, so `npcs.txt` does not have it. Port still missing: the converter reads `map.npcs` from the map scripts and the package gets the line;
  not done this round (it is package and converter data, not engine), and 45 also asks for monster 465, 505 and the «discover» objective 264.

**Engine.** Nothing changed in the engine (`crates/game-server` untouched); only the socket test and this section.

## T220 (NPCs placed by map script in the package; quest 45 played to the end by the saved group)

**What was missing.** The package generator read the NPC positions only from the SQL dump. The reference also places NPCs by `map.npcs` in the map
scripts (map, model, cell, direction) and declares models in NPC scripts (`Npc(id, figure)`, sex 0, size 100 and colours -1 by default). The
NPC 506, which quest 45 asks for, exists only by these two paths. Change in the converter (dirty room): `le_lua_npcs` and `le_lua_npc_modelos`, with
tests; the script's model applies only where the dump has no model. Result: `npcs.txt` goes from 803 to 887 lines (84 NPCs more; 506
on maps 5803 and 7571, cell 164). The converter's objective map of the scripts gained 306 of quest 45 (identity), and the script of 506 was
placed in `roteiros-npc.txt`. The regenerated `dialogos.txt` differs from the package's (hand edits from before), so it was not swapped. Copies:
`npcs.txt.bak-t220` and `roteiros-npc.txt.bak-t220`.

**Quest 45, without stand-in.** `saved_level_30_party_plays_quest_45_over_sockets` (copy of the saved group, nothing written): 505 (map 7557)
starts through the dialog table (question 2214, answer 1858); reaching 7571 fulfils objective 264 (discover, 4000 XP); the fixed group of
monster 465 of 7571 falls to the four (objective 305); talking to 506 fulfils 306; returning to 505 fulfils 309, pays 8000 XP and closes the quest.
The engine already had everything (discover map, talk, defeat, dialog table); nothing had to be ported.

**Engine.** Nothing changed in `crates/game-server`; the socket test and this section changed.

## T221 (the whole package comes out of the generator again: `dialogos.txt` and `roteiros-npc.txt` regenerated and installed)

**The comparison.** The 40 tables of the package (`servidor/*.txt`): 27 come out of the Python converters in the dirty room (`gerar_roteiros_npc.py`, `gerar_tabelas_servidor.py`,
`gerar_missoes.py`, `gerar_portas.py`, `gerar_custos_capital.py`, `gerar_roteiros_masmorra.py`), regenerated in a copy and compared byte a
byte by byte with the installed ones. Only two files differed: `dialogos.txt` and `roteiros-npc.txt`.
There were 3 line differences in the dialog (Q985, Q986 and R685, those of quest 18 of T217) and 5 in the script (the four rules of NPC 196 and the
header), and the causes were two converter faults, not legitimate hand edits:
1. **Script of NPC 196 not installed, and the `specials` zone had no place in the converter.** The script of 196 only comes out with `--zona specials:196`, and
   that zone turned the empty question (`p:ask()` becomes `end`) on for all zones of the run, which changed NPC 382 of Incarnam
   (previously skipped, it started to output `382|-|0|end`). Now the signal holds only during the `specials` zone, and without `--zona` the converter generates the
   package's zones (`ZONAS_DO_PACOTE`: Incarnam, Astrub 505, 506, 524, 606 and 810, and `specials:196`), which reproduces the installed file plus the
   four rules of 196 (orphans: no map places NPC 196, nothing to play).
2. **Script questions lost after T220.** The table generator only accepted the NPC script questions of an «NPC without model»; since
   T220 the model declared only in script (196, 506) exists, with no initial question, and Q985, Q986 and R685 stopped coming out. Now the rule is «no
   initial question in the dump» (`tem_pergunta_inicial`). A certain side effect: the questions of the script of NPC 506 (2215 to 2217, 2353 and
   2354, with the answers 1859, 1959, 1960 and 2106) gain lines in `dialogos.txt` (nine new lines; the script of 506 shows these
   questions and the table only knew them from the dump).
No difference was left without an origin in the source. Installed with a copy `.bak-t221`; after that, the 27 generated tables are identical to the installed ones. The other 13 (`zaaps`, `zaapi`,
`bancadas-oficios`, `experiencia-oficios`, `coleta-pericias`, `masmorras`, `familiares`, `casas`, `receitas`, `animacoes-coleta`,
`cercados`, `ferramentas-oficios`, `baus`) have no Python converter in the dirty room (they come from the Rust importers or another source) and
were not touched: nothing to check here. Converters: 4 new tests in the two test files (package zones, empty question only in `specials`, script-only model).

**Proof.** `cargo test -p game-server -p server` (cut at 20 MB): 1282 pass, 10 ignored. No change in the engine.

**Saved-state quests (copies of `party-level30.redb`, nothing written).** They pass with the regenerated package: 14 (37 s), 5 (53 s), 45 (4 s),
53 (2 s), 25 (4 s) and 151 in group with the second dungeon (25 s), all in release mode.

**Long climb in stretches.** `four_newborns_grown_by_real_fights_play_quest_151_and_win_the_second_dungeon_over_sockets` with
`PARTY_CHECKPOINT_DIR`: one stretch only, from level 1 to 30 by real fights, control points at levels 5, 10, 15, 20 and 25, quest 151 in group
and the ten rooms of the second dungeon; whole test in 2466 s (75 min limit per stretch), with no resumption needed.

## T222 (the other 13 package tables get a converter in the dirty room; the 40 come out of the generator)

**Converters.** New `gerar_tabelas_dados.py` (dirty room, with tests) reads the SQL dump and the data scripts and writes, one by one: `zaaps`, `zaapi`,
`bancadas-oficios`, `experiencia-oficios`, `coleta-pericias`, `ferramentas-oficios`, `animacoes-coleta`, `masmorras`, `familiares`, `casas`,
`receitas`, `cercados` and `baus`. Only code and converter tests stay in the dirty repository; the data stays only in the package. Compared byte by byte
with the installed package (and with the output of the Rust importer): 11 of the 13 are identical in output. With the 27 of T221, 38 of the 40 come out equal; the two
that differed were decided by the source and installed (copies `.bak-t222`). After that, the 40 generated tables are identical to the installed ones.

**Difference 1, `receitas.txt` (128 lines fewer).** The package had the recipes of the initial load; the update of 16/04/23 erases and recreates the recipe table
(2,261 lines against 2,369) and the reference server only runs with that one. The 128 items left without a recipe (for example 7040, 3204,
638) remain in the craft lists and now come out as «no recipe», as the game treats them. Decision: the source applied in order is the one that counts
(2,210 lines).

**Difference 2, `masmorras.txt` (the rooms `S1` to `S10` swapped for those of `S8541` to `S8549`).** The script of one of the dungeons keeps the rooms
in a list (`{mapId = 8541, ...}`) and the Rust importer read the list position as the map number, which generated ten false rooms (maps 1 to 10) and
left the dungeon without a victory destination. Now the room counts by the `mapId` field (also corrected in `rooms_of`, with a test). Map 8545 appears
twice in the list and the script still gives it its own rule (destination by the count of monsters 123 defeated); the table has only one destination per
room, so the lower entry counts (room 7, 8547:393), as the script's loop does. The count rule does not fit the format and stays as a pending item.

**No source / known gaps.** Fishing: the fisherman's file does not call the gathering record, it only has a local list; so `coleta-pericias`
does not have the fishing skills (P16 of spec 46), the same as the installed one. Nothing changed.

**Proof.** `cargo test -p game-server -p server` (cut at 20 MB, release mode): 1282 pass, 10 ignored. Importer tests: 156 pass.

## T223 (room 8545 of the list dungeon chooses its destination by the monsters defeated)

**Reference rule.** The dungeon's script puts, on map 8545, its own end-of-fight function: it counts how many monsters of model 123
were among the defeated; with exactly 2 the winners go to map 8543 (cell 403, the third entry of the list), with any other
count they go to 8547 (cell 393, the seventh). The map has two fixed groups from the script: the one on cell 373 (four of 603 and two of 123, count
2, goes to room 4) and the one on cell 150 (three of 123 and three of 603, count 3, goes to room 8); the other groups of the map that come from the database (cells 123,
164 and 359, three of 123 each) also give count 3.

**What changed.** `masmorras.txt` gains the record `R<map>:<model>:<count>:<destination map>:<cell>`: with exactly that count of monsters of the
model defeated, the winners go to the `R` destination; otherwise the room's `S` applies (the `else` branch, `S8545:8547:393`). Server: `Dungeons` reads the `R`
(two identical rules refuse the text) and `win_destination_after(map, defeated)` chooses; the end of fight in `session/combat.rs` counts the monsters of
team 1 by model and uses that function. Rust importer: `count_rule_of` reads the function (count, model, the two list entries by position and the map
of `v.mapId ==`) and `convert` writes the `R` after the `S`. Converter in the dirty room: `regra_de_contagem` does the same. The two outputs are identical
byte by byte and the installed package received the only new line (`R8545:123:2:8543:403`; copy `.bak-t223`).

**Proofs.** New tests: `a_room_rule_depends_on_the_monsters_killed` (server), `a_count_rule_picks_between_two_list_entries_by_the_monsters_defeated`
(importer) and `test_regra_de_contagem_escolhe_entre_duas_entradas_da_lista` (converter).

**Pending (socket play not done).** The Dragão Porco dungeon has no default-form guardian: the entry requires the labyrinth key (7511)
and the dungeon's key (8320), both in the shop of NPC 786 (map 10121, 2000 kamas each), the crossing of the labyrinth (maps 9371 to 9394, entry through map 1413 exit 210)
and only then NPC 784 of map 9395 leads to room 1 (8541). The conversations of 784 on maps 9397, 9396 and 9395 (labyrinth key, slab, two keys) have no script in the package nor a test, and the route from Incarnam to
10121 and 1413 passes through more than fifty maps; rooms 1 to 3 ask for a group above level 30 (603 is level 30 to 38, 300 to 420 life). The two branches of 8545 stay
proven only in unit tests (the real end-to-end play is left for the round that models the entry).


## T224 (the list dungeon's entry: the shop of NPC 786, guardian 784 and the labyrinth, played by sockets)

**Rule of the reference.** The entry asks for two keys: the labyrinth's (7511) and the dungeon's (8320), sold by NPC 786 on map 10121 (the hall with
2000 kamas each). The hall and the eight maps around it have no exit to the world: the way out is the zaap of map 10114 (object on cell
268, zaap point on 282). NPC 784 speaks on all the maps of the path, and each talk function is chosen by the map:
- **9397 (labyrinth entry):** question 3216 shows answer 2847 only to whoever holds key 7511 (the other, 2849, opens the explanation of seven
  questions); 2847 leads to map 9396, cell 387.
- **9371 to 9394 (inside the labyrinth):** question 3220 offers to leave (2853, back to 9396 cell 387) or the explanation (2852).
- **9396 (slab):** 3221, 2854, 3222 and 2855, which returns to 9397 cell 90.
- **9395 (labyrinth exit):** question 3223 shows answer 2856 only to whoever holds both keys; the answer spends one of each and leads to room 1
  (map 8541, cell 336).
The labyrinth itself is the teleport cells of maps 9371 to 9395, and the database dump keeps them with action 979 (0 is the plain teleport).
The four teleports that the Lua script puts on 9395 are the exact inverse of four of these cells, which shows that 979 is the same
teleport; the reference server does not read the old table, only the scripts, so without action 979 the labyrinth would have no internal exits.
The keyring (`hasKeyChainFor`) is not ported: the package does not have the item for the labyrinth key (the case of the second dungeon's keyring stays as
it is).

**What changed in the package and the converters.**
1. `gerar_tabelas_servidor.py` reads the action cells 979 as teleport (test `test_celula_de_teletransporte_do_labirinto_vale_como_a_de_acao_zero`,
   seen failing before). Effect: `saidas.txt` gains 108 lines (the 96 labyrinth cells the script does not cover and the 12 of map 9396 that were missing).
2. Sixteen labyrinth maps were not in the package (9372, 9373, 9376, 9380, 9382 to 9386, 9388 to 9394): decoded with `decifrar_mapas.py`
   from the macOS client and installed in `mapas/`; `chaves-mapas.txt` and `posicoes-luta.txt` gain 16 lines each.
3. `gerar_roteiros_masmorra.py` gains `converte_chave` and readers of constants, branches and map loops: 257 rules of 784 in `roteiros-masmorra.txt`
   (item spending as `take` steps, `item:` condition to show the answer). Only 784 uses the new reading (`NPCS_DE_CHAVE`); the functions of the same
   form of 783 stay for the round that plays them. Three new converter tests, seen failing before.
4. Copies `.bak-t224` of `chaves-mapas`, `posicoes-luta`, `saidas` and `roteiros-masmorra`; the 40 tables come out identical from the generator again.

**Engine.** No new part: the script grammar (`item:`, `map:`, `take`, `tp`, `ask`) already covered the two-key door, and the NPC's shop
(`ER0`) opens any NPC with sales. So the new unit test (`a_key_door_takes_both_keys_and_moves_the_character_only_when_the_bag_holds_them`)
passed at first try (not seen failing: there was no code to write); it fixes the rule.

**Socket play (no stand-ins).** `saved_level_30_party_buys_the_keys_crosses_the_maze_and_enters_the_first_room_over_sockets` (copy of
`party-level30.redb`, release mode): the four of the saved state, which already hold 208 to 246 thousand kamas earned in the climb's fights (no kama
written, no sale needed), learn the zaap of Astrub (7411) and of the hall (10114), walk the real exits, buy the two keys from 786
(2000 kamas each, kamas sheet checked), leave through the hall's zaap to 7411 (the trip costs by coordinates), walk the 49 map changes to 1413
and through exit 210 to 9397; 784 shows the key (3216, answer 2847), the group crosses the labyrinth (9396, 9373, 9375 and 9395) and 784 of 9395 (3223,
2856) spends the two keys (notices 022) and leads the four to cell 336 of room 1 (8541). Playing the rooms is left for the next round.


## T225 (the rooms of the list dungeon played by sockets: both branches of 8545 proven; the strong rooms ask for a group of level 60 or more)

**Play (copies of the saved state, no stand-ins, nothing written).** `saved_party_plays_the_rooms_of_the_list_dungeon_taking_both_branches_of_room_8545_over_sockets`
and `..._taking_the_direct_branch_of_room_8545_over_sockets` enter through the two-key door (the same entry as T224, now in the helper
`party_in_the_first_room_of_the_list_dungeon`) and play the rooms in a group of four. Each room's group is the package's (two or more
marks per room; the group nearest the path is the one faced).
- **Room 1 (8541, five of 123) and room 2 (8542, five of 603):** won by the level 30 group and by the level 40 one; the win leads to cell 198 of 8542 and to 320 of 8545.
- **Room 8545, count 2 branch:** the group of cell 373 (four of 603 and two of 123) wins and leads the four to **8543, cell 403** (rule `R8545:123:2:8543:403`).
- **Room 8545, opposite branch:** a group of three of 123 (any other than the one on 373) wins and leads to **8547, cell 393** (the room's `S`). The second test proves that
  direct branch; the first, through 8543, returns to 8545 after 8544 and 8546, but only gets there with a group that wins room 8543.
- **Room 8543:** the group (one mark of 601 plus five of 123, or three of 601 and three of 123) falls entirely, both at level 30 and at 40; in 8547 (two or three of 600 and six or five of 123), too.
  601 is level 60 to 72, 700 to 900 life, and its spell deals 100 to 150 damage per cast; 600, level 60; the boss 113, level 100 to 120, 2250 to 2650 life.
  No missing engine piece was found: the defeat is one of strength, not of rules (the four earlier rooms and the two destinations work).
  The tests stop at the first lost room (`play_list_dungeon_rounds`) and require the rounds of `LIST_ROUNDS_MIN` (default 3); with a stronger group, `LIST_ROUNDS_MIN=10` requires the whole dungeon.

**Climb in stretches.** New test `saved_party_climbs_on_past_level_30_by_real_fights_over_sockets` (`PARTY_STATE` copy, `PARTY_GROW_TO`, `PARTY_CHECKPOINT_DIR`,
`PARTY_GROWN_STATE`): a stretch of about 35 min from level 30 to 40, only real fights (10,841 fights, always on map 7805), control points at levels 35 and 40. The pace falls
with the level (143 s for 31, 250 s for 36, about 500 s for 40), and the group spends almost all its time on groups of a single monster of 101, which pay little:
reaching 60 by the same path would cost many hours (several stretches of 75 min). The climb's map picker (`pick_map`/`beatable`) stayed on map 7805 the whole stretch;
checking whether it stops looking for stronger maps is what the next round should look at before spending more hours.

**Engine.** Nothing new ported (the engine already covered the count rule, the two-key door and the end of fight by destination); only the socket tests and this section changed.
**Strongest saved state:** level 40, `checkpoint-L40.redb` in the session's scratch area.

## T226 (the group's climb: why it stays on map 7805, and what the pace says about reaching level 60)

**The map picker (test helper only; the engine did not change).** Findings, with `GRIND_RANK` on and copies of the level 40 state:
- Two faults of the visit model (`visit`) corrected. (1) It counted, for each size from 1 to 3 monsters, *all* the groups of the map; but the size of each group
  is drawn from `minSize` to `maxSize` (spec 46 §6.20), so a map of 3 groups with size 1 to 8 has on average 3/8 of a group of each size. Maps 2057 to 2060 (and 742)
  appeared 3 times better than they are. (2) It counted candidates up to level+2, but `beatable` only lets the highest be the level's one (from 12 on).
  With the right model map 7805 (ten fixed groups of a single monster 101) is indeed the best within reach of the level 40 group: 350 to 600 experience per second measured, against 50 to 60 estimated for the others.
- Tested with a low `STAY_FACTOR` (the group leaves 7805 when another map promises only 2 times more): the group went to maps 2057 to 2060, where there were only groups of 6 to 8 monsters
  (the map's three groups, size 1 to 8), the exit was closed by them (`map ... is closed`) and the climb stopped without any fight. It is not a fault of `pick_map`.
- Tested with a larger permitted level sum (3 times the level): the group lost all four against **a single** monster 447 (level 40, 270 life, 8 AP, spells that add up to strength
  of 1 to 100 and summon): the monster's level does not measure strength, and `beatable` only knows level and sum. With the lower level cap (0.75 of the level) the group only wandered among maps 96xx for lack of small groups.
  Nothing of this became code: the limit is the group's strength (four copies of the same character, without equipment), not the choice of map.
- Why the pace falls: the experience gain of a group with level sum `s`, against the group of four of level `n`, is `(4,3 + s/4n) * (4n/s)^-1 / 4` when `4n/s > 3`: on 7805 (monster 101,
  levels 3 to 15) each fight pays about 30 to 200 and falls with 1/n, while the experience per level rises about 12 % per level.

**Measured climb (copy of the level 40 state, real fights only, map 7805 the whole time; `climb.sh` in the scratch area):** level 41 in 583 s (2244 fights), level 42 in 677 s (2642 fights), with 0.26 s per fight.
Extrapolation: level 43 about 13 min, level 44 about 15 min, and after that more than 15 min per level. Reaching 60 (11.65 million experience against 1.8 million at 40) by this path takes more than 10 hours.
So the stretch stopped at level 42, and the group did **not** reach level 60 to 70; rooms 8543 and 8547 remain lost (group of level 40 and of 30; see T225) and the whole dungeon (`LIST_ROUNDS_MIN=10`) was not played.
**Operational care:** the `ps` of the `rtk` hook scrambles the output; to see processes use `/bin/ps -eo pid,etime,args`. Two climbs at the same time in the same log (and on the same machine) already gave a false "lost" fight (three connections without seeing the end of the fight).

**For the next round.** What is missing for level 60 is not time, it is strength and a source of experience: (a) equip the group with what falls from fights (today no character wears anything) and diversify the classes;
(b) a risk criterion from the monster's sheet (life, AP, spell damage, summons and reinforcements) instead of only level and sum; (c) experience from quests (those of Astrub and Incarnam pay in large blocks).
**Engine.** Nothing new ported. **Strongest saved state:** the level 40 one (`checkpoint-L40.redb` from T225); the one at 42 was not kept (the climb was interrupted on purpose).

## T227 (worn objects reach the fights: the class spell changes, the group equipped by the hall shops, and a risk criterion from the monster's sheet)

**Worn objects in the fight (proven).** Two new tests in `session/combat/tests.rs`: `worn_objects_change_the_fighter_life_damage_and_resistances_in_the_fight` (life, vitality, strength, fixed damage
and resistances of worn objects appear in the fight, in `FightStats` through the path `worn_bonus`, `hero_of`, `Hero.stats`; it already passed) and `class_pieces_worn_on_the_armour_positions_give_the_spell_changes_and_a_spell_keeps_the_first_one`.

**Engine ported: the class spell changes (object effects 281 to 291).** They were missing entirely: the class hat and cape changed no spell. The tests were written and **failed before**
(log `class-mods-fail-first.log`, in the scratch area): cost, range, damage plus critical dice, wait and per-turn limit, critical rate and line of sight in `fight/class_mods/tests.rs`.
- `fight/class_mods.rs`: `Fight::class_mod` and `Fight::modified_level` apply to the spell's level (before the cast validation) the AP (285, takes points), the range (281 adds, 282 makes the range modifiable),
  damage (283) and healing (284) summed in each effect and in the critical dice, wait (286), critical (287, takes from the rate), straight line (288), line of sight (289), per-turn limit (290) and per-target (291).
  `Hero.class_mods` and `Fight.class_mods` (per fighter) keep the changes; `Bonus::class_mods_of` reads the value from the **model text** (`id#spell#_#value`, field 3): the object's already rolled text loses the value.
  `worn_bonus` reads only positions 2 to 7 (rings, belt, boots, hat, cape); a spell keeps the first change it receives.
- **Recorded divergence:** the reference ties these changes to the object's set 81 to 92; the package does not carry `conjuntos.txt`, and we port them by the effect range and by the position.
- **Gap:** the weapon strike (GA303) is not ported and the test fighter only casts spells: weapons and shields do not serve the group in the simulations.

**Equipment bought (sockets, playable path only, the characters' own kamas).** New test `saved_party_buys_and_wears_the_gear_of_the_hall_shops_over_sockets`
(`PARTY_STATE` and `PARTY_GEAR_STATE`): copy of `checkpoint-L40.redb`, learns the zaaps 297 (7411) and 268 (10114), walks to the hall (10117 and 10122), buys and wears (`OM`), returns by the zaap to 7411
and saves `checkpoint-L40-geared.redb`; checks the worn objects in the saved state. Each of the four bought: the **class hat 8619** from NPC 958 (10117) at 10,000 kamas
(changes spells 141, 145, 154 and 155; the one on 154 takes 1 AP) and **three capes 958** from NPC 1158 (10122) at 200,000 each (600,000), wearing the one with the highest intelligence (the build is fire). Total per character:
610,000 kamas; left 161,937, 190,860, 258,721 and 318,871. The worn cape gave intelligence 36, 49, 46 and 42 (the other two rolled less). The familiars from the shop of NPC 812 (7415, 7518, 7711, 7712)
were bought and worn in the test rounds (1 kama each), but the new familiar's text comes without a characteristic (spec 52 §6): they give no stats, and they left the list. Shields, weapons and rings were not bought: the fight player only casts spells and the set rings are not in the hall shops. Sheet after wearing: life 404, 415, 412 and 378; AP 6, MP 3.

**Risk criterion from the sheet (`PartyGrind::risk` and `beatable` in the test helper).** It replaces the level and sum check when the group is assembled (the old one stays as a fallback before the first
sheet). On the monster side, it reads from `monstros-fichas.txt` and `feiticos.txt`: life, AP, the average damage of effects 91 to 100 of each spell (cast by the best damage per AP), the largest of the sheet's
characteristics as a multiplier, and a fifth more per summoning spell (180, 181). On the group side, each member's sheet (maximum life, AP, element characteristic and the chosen spells with their
limits). Estimate: rounds = monsters' life / group damage per round (with `FIGHT_EFFICIENCY` 0.35, measured in fights); damage taken = monsters' damage per round x rounds x `FOE_UPTIME` 0.4;
it is "beatable" only if `damage taken x 1.5 <= group life` (1609). Result in the rooms played (rounds, damage taken): 8541 (12 to 13, 711 to 770), 8545 (26 to 30, 680 to 970), won for real;
8544 (60, 4717 to 7016) and 8547 (43 to 57, 8786 to 22,401), lost for real; 8543 estimates 2374 to 6842 and was won (the criterion is conservative with monsters 601: the characteristic 100 of the sheet doubles the damage).
Each round of `play_list_dungeon_rounds` now prints each group's estimate. The long climb (the exit from level 1) was not run again: it uses the old criterion until the first sheet and this one after.

**Rooms, with the equipped group (level 40, four characters, sockets):**
- 8541, 8542, 8545: won. **8543: won now** (before, lost). Direct branch (8545 -> 8547): loses in **8547** (monsters 600, of level 60, two to three of them with five to six monsters 123).
  Branch through 8543: loses in **8544** (monsters 601 and 603, six to seven).
- Numbers per round of four turns (`FIGHT_LOG`): **8547**, monsters' life 2510 -> 2127 in 5 rounds (about 77 per round, 22 per character turn); the group took about 300 per round
  and fell in 5 rounds (group life 1609). **8544**, 3530 -> 1182 in 7.75 rounds (about 300 per round), six monsters fall to three; the group fell in the 8th round, 2 life short of the last one.
  **8543** (won): 1450 -> 278 in 8.75 rounds (134 per round), six monsters to two, the group went down to 37 life.
- Gap for the next round: the group's damage is 20 to 35 per character turn with 6 AP (spell 154 has about 23 of average damage); 8547 needs about 5 times more damage per round, or
  much more life and resistance. Paths: the level (each level gives characteristic and spell points), the weapon strike (GA303, not ported today) and the set rings and belts, which are not for sale within the group's reach.

## T228 (the group fight that failed on its own, the weapon strike ported, and the weapon bought by the group)

**The test that failed on its own (`four_newborns_grow_to_level_5_by_real_fights_alone_over_sockets`).** Reproduced only with three full batteries at the same time (one in every three, on average),
never alone. Proof: the server sent everything right (the monsters' life reached 0 and the end of the fight came), but in the **client's** fight state, for three of the four connections (those that enter the fight of the
leader) the leader appeared in the monsters' team; `foes_down` counted the leader as a living enemy. Cause: the fight's leader starts on the group's cell, and that cell is in the placement list of the **other**
team; the client deduced the team from the cell the first time it saw the fighter and kept it for ever (`FightState::put`). Whoever comes in later sees the leader before receiving the lists
(or receives them with the leader still on the group's cell) and the team was wrong; when the leader placed itself on its own team's cell, nothing corrected it. Fixed in `retro-game/src/fight.rs`:
during placement, a list cell gives the fighter's team (the last one counts); with the fight under way the cells no longer say anything and the team stays. New test, seen **failing before**
(`retro-game/tests/fight.rs`, `a_fighter_that_starts_on_a_cell_of_the_other_side_takes_its_team_from_the_cell_it_places_on`: `left: Some(1) right: Some(0)`).

**Weapon strike (GA303), ported.** It was missing entirely (T227: gap). Layers:
- Package: `servidor/armas.txt` (new, `modelo:pa:alcance_min:alcance_max:taxa_critico:taxa_falha:bonus_critico:duas_maos`), generated from the weapon field of the dump by the generator (`monta_armas`, with a test).
  `ItemTable::with_weapons` and `WeaponSheet` read it; without the file, no weapon strikes (it falls back to the fist, spell 0).
- Protocol: `GA303<cell>` from the client (`UseWeapon`) and, from the server, `GA;303` (strike on the cell), `GA;301` (critical) and `GA;305` (critical failure), in `FightAction`.
- Engine (`fight/strike.rs`): `Fight::strike` charges the weapon's AP (`Im1170` if missing), checks the weapon's range (`Im1171`, without line of sight), draws the critical failure (the strike does nothing and the turn ends)
  and the critical (the weapon's rate minus the character's critical, reduced by agility as in the spells), and applies the weapon's damage lines (effects 91 to 101 and 108 of the object's text) to the cell's first presence
  by the same calculations as the spells (`apply_spell`), with one more factor: `(100 + weapon mastery) x class factor with that weapon` (class 8: sword 100, hammer 95, the others 90; the mastery comes
  from the effects of spells 390 to 397). The critical adds the weapon's bonus to each line's minimum and maximum (except the one that takes AP). With no weapon worn, the strike casts the fist (spell 0).
  `worn_bonus` builds the weapon from position 1 (`Bonus.weapon`), `hero_of` hands it to the fight (`Hero.weapon`) and `session/combat.rs` handles `UseWeapon`.
- **Recorded divergences and gaps:** the weapon range of hammer and staff hits the weapon's area (cross or line) and here only the aimed cell; the shovel and the soul stone have no special strike;
  the factor table covers classes 1 to 10 and 12 and puts 90 on the others.
- Tests (written before, seen **failing** with the strike returning `ActionRefused`: 10 of 11 red; then green): lines of the text, order 303 / 100 / 102 and AP spent, refusal without AP and out of range,
  out of turn, critical failure (305, turn ends, nothing applied), critical (301 after 303, bonus added), agility raises the rate, class and mastery scale the damage, the element's characteristic, empty cell and fist.
  In the session, `the_weapon_worn_strikes_with_ga303_and_the_fight_ends_when_the_last_foe_falls` and `a_model_without_a_weapon_sheet_strikes_with_the_fist_spell`.
- The test fight player (`play_fight_for`) counts the worn weapon among the spells (`weapon_as_spell`, AP and range from the sheet, damage of the object's lines times the class factor) and strikes (`C::UseWeapon`)
  when it yields more per AP than the spells.

**Weapon bought by the group (sockets, playable path only, the characters' own kamas).** New test `saved_party_buys_and_wears_a_weapon_of_a_shop_over_sockets`
(`PARTY_STATE` and `PARTY_GEAR_STATE`): copy of `checkpoint-L40-geared.redb`, the four walk from 7411 to map 7511 (by the real exits), buy from NPC 482 (shop of `lojas.txt`) the **hammer 493**
at 150 kamas each (600 in total; left 161,567, 190,490, 258,351 and 318,501), wear it in position 1 (`OM`) and return to 7411; the state goes to `checkpoint-L40-weapon.redb` and the test checks the weapon
worn by each in the saved state. **Why this one and not another:** the hall's shops (NPC 816, map 10122) only sell weapons of level 107 and up (`itens.txt`), which level 40 cannot wear
(the level refusal already exists in `move_item`); the shops within reach sell, up to level 40, only the level 1 hammers and daggers (150 kamas, damage 2 to 4 neutral, 4 AP, range 1) and a level 10 hammer
(NPC 792, no map). The package does not carry a better weapon within reach of someone at level 40 on the playable path.

**Rooms with the weapon (same level 40 group, sockets, `FIGHT_LOG`):** the weapon is worth 2.85 damage per 4 AP (hammer at 95 %) against about 23 of the best spell, and the fight player, which weighs the
damage per AP, **never uses it** (the strike is tested in the units and in the session; in the rooms it does not come in). Result the same as T227: the direct branch wins 8541, 8542, 8545 and **loses 8547**; the branch through 8543 wins
up to 8543 and **loses 8544**. Damage per round in 8547 (monsters' life 2510): from 2510 to about 2160 in 5 rounds (about 70 per round, 20 to 35 per character turn); the group, with 1609 life,
falls in the 5th round (the risk estimate gave 43 to 57 rounds and 8786 to 14,934 damage taken). In 8544 the result repeated (6 to 7 monsters, the group falls first).
- Gap for the next round: the weapon strike only weighs with a high-level weapon, and the weapons of level 100 or more cost 25,000 to 334,000 kamas (shop 816) but require level; what changes 8547 is
  level (characteristic and spell points) or set equipment, not the weapon. The hammer's and staff's area in the strike remains unported.

## T229 (the group's points: what was already spent, what was missing in the engine, the build by strength, and what still separates the group from rooms 8547 and 8544)

**1. The group already spent the points.** Read from the saved state (`saved_party_build_is_read_from_the_store_rows`, in `checkpoint-L40-weapon.redb`): the four, level 40, class 8,
had **127 vitality points and 39 intelligence** bought and the spells 146, 154 and 150 at grade 5, all the same; `PartyGrind::spend` already spent at each level. What was missing
was not spending, it was **how**: (a) the old rule capped the element at the character's level (`base < level`, 39 of 195 points) and put the rest into vitality; (b) the element came from the sum of the
averages of the three best spells, without their AP nor the cost of the points: intelligence (cost 1 up to 19, 2 up to 39, 3, 4...) reached only 78 base with the 195 points, and the strength of class 8 (cost 1 up to 99, 2 after)
reaches 147.

**2. Engine.** The `AB` packets (cost and gain by band, by class and attribute) and `SB` (grade, points equal to the grade, level required from `feiticos-nivel.txt`) were already ported and covered
(`boost_stat`, `boost_spell`, spec 46 §6.21). **Gap found and ported:** the **unspent** points (`capital` and `spell_points`) were not kept: the character loaded with zero and lost what was left over on
leaving the game. The character record moves to version 7 (two `u32` at the end; old versions load with zeros). Tests written before and seen **failing**:
`unspent_characteristic_and_spell_points_survive_a_save` (`left: (0, 0) right: (195, 39)`) and `a_version_6_character_record_loads_with_no_unspent_points_and_version_7_keeps_them` (the decoding did not read the fields); then green,
with the cuts of the `store`'s old-version tests adjusted (8 more bytes).

**3. Build (test helper, `PartyGrind`).** The element now comes from the **damage of a 6 AP turn** (pack over the element's spells at grade 5, by each one's AP) times
`(100 + base reached with all the level 40 capital) / 100`, always planned for level 40 or more (every stretch of a climb chooses the same element). For class 8: **strength** (spells 141 and 143, base 147) beats
fire (146, 154, 150, base 78). The element receives the capital while one of its points costs the same as one of vitality (strength up to 99) and the rest goes to vitality; `PARTY_ELEMENT_CAP` swaps the rule for a base cap. The damage-gain spell (effect 112, 144: +6 to 11 for 5 turns, 3 AP) rises with it and is cast
on the first turn (`BUFF_SPELL`; the group fight threads receive it as they receive the spells). The `spend` helper is still called at each level and on loading a state, so **every climb spends the points as it rises**.

**4. Experiment (not the playable path).** A whole climb with the new build takes hours (level 22 after 62 min of clock, 3809 fights, in a test that was started and interrupted) and the saved state has the old build.
To measure what the build changes, `saved_party_gets_its_points_back_for_a_new_build` copies the level 40 state (with the three pieces worn) and **gives back all the points** (traits and spells zeroed, 195 capital and 39 spell per character); the group
spends them through the sockets on loading. This writes the record and does **not** count as play: it only serves to weigh the build.

**5. Rooms (returned state, sockets, `FIGHT_LOG`, copy of the state, nothing written during play).**
- Direct branch: wins 8541, 8542, 8545 and **loses 8547** (monsters' life 2510): 24 character turns (6 rounds) took 889, about **148 per round** (37 per character turn; before 70 per round, 20 to 35 per turn): **2.1 times more**;
  about 2.8 times still missing (the group falls in the 6th round, with 1105 life against 1609 before: the vitality bought was 127 and is now about 96 of what remains above strength 99).
- Branch through 8543: wins 8541, 8542, 8545, **8543** and **loses 8544** (monsters' life 3530): 1055 of 3530 left (70 % of the damage dealt, 28 turns, about 88 per character turn; the old state was not measured in numbers, only "loses"). Variations of `PARTY_ELEMENT_CAP` (no cap 1491, 40, 70, 99, 150, and 99 with and without the buff) gave **1491, 988, 1007, 1072/1062, 1366** life left: the build stopped being the difference,
  the three caps from 40 to 99 are equal within the noise and the cap of 150 (no vitality) gets worse.
- Rest of the dungeon (`LIST_ROUNDS_MIN=10`): **not played**; rooms 8547 and 8544 remain lost.

**Gap for the next round.** The group is short about 1.4 times the damage in 8544 and 2.8 times in 8547 (and level 40 does not have the 6th grade of the spells, which requires level 101). Options left: (a) the climb played for real with the new build (level 22 in 62 min; reaching 40 takes hours),
(b) level 40 equipment with strength or damage (the shops within reach only sell the three pieces already worn), (c) the fight player choosing target and position to stay out of the monsters' reach (today it only weighs damage per AP).


## T230 (the test fight player: where the turns were lost, the group's focus, the life buff, and the line of a spell cast on oneself)

State used: `respec40.redb` from T229 §4 (state rewritten by experiment, with the points returned and spent by the strength build). **Not the playable path**: it only serves to weigh the player. Measured with `FIGHT_LOG`, which now prints per character turn
`TURN n: ap a->b mp m->k cell c->d casts [...] refused [...] foe life taken x` (the `ap` includes the cost of the buffs cast at the start of the turn).

**1. Where the turns were lost (room 8547, before).** The AP were **not** lost: 6 of 6 spent in almost every turn, no cast refused (neither by range, sight, AP, wait nor per-turn limit). What was missing was the **order of targets and the sum of effects**:
(a) each character hit whatever was in range, so the two monsters 600 (threat per round 171 each; spell 596 steals life and 598 heals) took split damage and healed: the 600 that starts on cell 152 fell from 750 to 266 in 7 rounds and the one on cell 221 stayed at 850 to 900;
(b) the player only moved when nothing was in range, and then went to the nearest enemy on foot and the weakest, even if it was a small creature 123 on the other side of the map (turns 4 and 5 of one character lost, 6 AP idle);
(c) the first buff (144) was cast, but **the class's life buff (155, 4 AP, +81 to +90 life for 20 turns at grade 1) was never used**;
(d) with 3 MP left every turn, no rule of use (the only useful one, fleeing, does not exist: a monster 600 has 3 MP and range 1, and leaving a cell next to an enemy risks the hold, which cuts the step and takes AP; see `tackled`).
Measure of room 8547 (24 character turns, 8 rounds): **1449 life taken, 181 per round, 60 per turn**, 1621 of 2510 left. The round counted here is that of one character (each of its turns), not the group's total.

**2. The player (test helper, `play_fight_for`).** It stays deterministic and with the same exchange of messages; what changes is the turn's decision:
- *Plan per cell*: for each cell the MP reach, the turn is simulated (greedy, the targets' life falling, the level's limits respected) and the cell of highest value is chosen; the value of a cast is the fraction of the target's life it takes (plus one for a kill) times the target's threat per round (read from the monsters' sheets and spells, `FOE_THREAT`), per AP; a target too far from any ally (more than 4 cells) is worth 0.3.
- *Hold*: walking from one cell next to an enemy costs, in expected value, half the plan (probability 0.5, 40 % of the value lost); with nothing to cast there, it walks anyway.
- *Group focus*: the four threads of a fight share the target (the most dangerous one within 5 cells of some ally, kept until it falls) and its value is multiplied by 1.5 (`FOCUS_WEIGHT`; 1 to 1.5 give the same, 2 to 10 worsen 8547 by a few points).
- *Approach*: with no target in reach from anywhere and with AP, it walks to the enemy whose distance on foot minus threat/20 is smallest (distant weak creatures stop drawing the character).
- *Life buff*: the class's long-lasting life gain spell (effect 125 with 10 turns or more; the 155) is cast on oneself once per fight, from the 2nd turn on, when there are AP.
Measured variations (room 8547, life taken): without the damage buff 1036 (with it 1586); without the focus 1449 to 1586; fleeing with the MP left 1618 (worse than 1918: the character leaves the combat); `KILL_BONUS` 0, 0.3 and 1 give the same.

**3. Engine: gap ported, with a test seen failing.** The 155 was refused with `Im1173` when cast on the character itself: the spell is marked `line` and the caster's cell is not on the four diagonals. In the reference game the line check gives **true for two equal cells** (the same cell), so a line spell casts on oneself. `direction_rules` (`fight/effects.rs`) now accepts `from == cell`. Test written before and seen **failing** (`a_line_spell_cast_on_the_casters_own_cell_is_not_refused`:
`[Info { code: "1173" ...}]`), then green. It also applies to the monsters (598, healing on oneself, is a line spell and is now cast), so the rooms got a little harder and even so improved with the new player.
The other limits the player respects (range, sight, wait, per turn, per target) the server already applied as the reference does; no cast was refused afterwards.

**4. Result (`respec40` state, copied, sockets, three to four runs per point; the deviation between runs is small: 1709 or 1918 life taken in 8547 depending on the order of the threads).**
| room | before | after |
|---|---|---|
| 8544 (branch through 8543) | loses, 8 character rounds, 1064 taken from 3530, 133 per round, 1055 left | **wins**, 14 rounds, 1884 taken, 135 per round (the gain is survival and damage that is not wasted on the monsters that heal) |
| 8547 | loses, 1449 taken (181 per round), 1621 left | loses, 1918 taken (160 per round, more live rounds: 12 against 8), about 940 left; **one of the two 600 falls and the other gets close (about 190 left), the six weak creatures 123 remain (860 life)** |
Rooms won by the branch through 8543: 8541, 8542, 8545, 8543, **8544**, 8546, 8545 (2nd visit): 7 of 10; by the direct branch: 3 of 6 (8541, 8542, 8545). 8547 still lacks about 1.3 times what the group does; rooms 8548 and 8549 were not played.
Left for the next round: the 155 at grade 5 (+151 to 180 life; requires spell points, today in the three damage spells and in buff 144), the flight of characters with little life (weak creatures flee combat and heal, the 600s do not), and the starting position (the leader chooses the cell farthest from the enemy; the companions stay where the server puts them).

## T231 (the real climb with save points, the starting position, the 155 with spell points and the flight: what was measured and what remained)

**1. The real climb from level 1 (part A).** New test `four_newborns_climb_with_checkpoints_over_sockets` (ignored): four level 1 characters born in Incarnam, only real fights, the T229 build rule (strength up to base 99, the rest in vitality, buff), save points every 5 levels in `PARTY_CHECKPOINT_DIR` (`checkpoint-L<level>.redb`), resumption with `PARTY_RESUME`. The 75-minute limit is now changed with `CLIMB_LIMIT_MIN` (the real climb goes past an hour). It ran in the background for the whole round, with its own log; the levels and the time per level are in the round's report. The climb is only good with the machine free: each room measurement in parallel delays it.

**2. The starting position: what was wrong in T230.** In T230 I wrote that the leader chose the cell farthest from the enemy. **It never did:** at placement time the client's state still had no fighters (the `GP` arrives before the `GM` and the `GIC`, and the test only waited for the `GP`), so `foe` was empty and no character sent the placement packet; all stayed on the first free cells of the server's list. Now `settle_join` also waits for the `GIC` and each character, the leader first and each companion after joining, can send its own `Gp` (`member_start_cell`, free cells of the team that the group has not yet taken). **The server accepts a companion's placement like the reference does** (the change of cell is valid for whoever is in the fight, in the team, before ready, on a free cell of the list): there was no refusal, so there is no engine port and no engine test seen failing. Measured in room 8547 by the direct branch (life taken, remaining; the result is deterministic per configuration, repeated twice where it matters):
| starting policy | room 8547 | result |
|---|---|---|
| cells of the server's list (no packet) | 1918 taken, 937 left | loses |
| the nearest to the nearest enemy (`PLACE_MODE=near`) | 1640, 1322 left | loses |
| the farthest (`far`) or the nearest outside the 4-cell reach (`edge`) | room 8545 stalls: the group starts 8 to 21 cells away and **no walking path connects its cells to the monsters** (`find_path` empty), 78 turns without walking | loses 8545 |
No policy beats the list's cells, so the room test **does not send placement by default** (`PLACE_MODE=near|far|edge` turns it on). The capacity is proven by the sockets (four different cells accepted by the server). Data for the next round: before choosing a cell the player would need a walking distance (a path exists), not the air distance.

**3. The 155 with the spell points (part B.3).** The playable state (`respec40`) already had 9 spell points left per character after grade 5 in the three spells (141, 143, 144); the build now spends them on the class's long-lasting life spell (`life_spell`, effect 125 of 10 turns or more, chosen by life per AP, and **before the damage buff 144**). The 155 rises from grade 1 to 5 (it requires level 36, the state is 40), and 144 falls to grade 4. No state rewritten: these are the points the character earned by level.
| build | room 8547 |
|---|---|
| T230 (155 at grade 1, 144 at 5) | 1918 taken, 937 left |
| 155 at grade 4 with the points that were left (after 144) | 1962 taken, 877 left |
| **155 at grade 5, 144 at grade 4 (adopted)** | **2077 taken, 16 character rounds alive (against 12), 750 left** |

**4. The flight of the wounded character (part B.2): measured and not adopted.** Implemented in `play_fight_for`: at the end of the turn, with nothing to cast, the character whose life is less than or equal to what the monsters within 4 cells take in one round (the threat from the sheets) and which finishes no monster from anywhere in reach, walks to the cell of least exposure (`RETREAT=1` turns it on; `RETREAT_SURVIVE=1` requires that it survives the exposure of the new cell). Result in 8547: **worse in every case**: flight alone 1439 taken (1533 left), with the 155 at grade 4 1749 (1154 left), with the survival requirement the same 1749. The character that leaves stops hitting (the monster 600 has 3 MP and range 1: walking three cells away from someone next to it leaves it at 4 cells, still in reach) and those who stay take what he would have taken. It stays off.

**5. Result and rooms.** Room 8547 by the direct branch with the final player: **2077 life taken (130 per round, 16 character rounds), 750 of 2510 left** (T230: 1918 taken, 937 left); by the branch through 8543: 2082 taken, 750 left. The result is the same in repeated runs of this configuration. Rooms won by the branch through 8543: 8541, 8542, 8545, 8543, 8544, 8546, 8545 (2nd visit): **7 of 10, as in T230**; by the direct branch: 3 of 6. **8547 remains lost** (one of the 600s falls, the creatures 123 and the other 600 with little life remain), the shortfall is about a third of what the group does; therefore the continuation to 8549 with `LIST_ROUNDS_MIN=10` (part C) was not attempted.

**6. For the next round.** (a) The starting player needs a walking distance (a path exists and is short) before choosing a cell; only then is it worth measuring `far`/`edge` again. (b) What the level 40 group lacks in 8547 is damage and life, not position nor flight: the state comes from an experiment; the real climb (part A) shows what the game really gives. (c) With the real state, repeat 8547 and only then touch points (the 155 at grade 5 has to cost less than a damage spell at grade 6, which requires a higher level).

## T232 (why the real climb was 20 times slower: a 5 s wait per turn, and the save point at every level)

**1. Measure.** With the machine only for the climb (from the `checkpoint-L5` of T231, the same build, the same per-cell planner, the map selector of T226), the spending was as follows, looking at the T231 log (792 fights, 4313 s): the median of a fight was 0.85 s, but 316 of the 792 fights had an interval of 5.9 s or 21.4 s before the next, and those fights added up to almost all the time (about 3900 s of 4313). The CPU time of the whole process (server, four clients and planner) stayed at 13 % of one core throughout the climb (1 min 40 s of CPU in 14 min of clock): **the per-cell planner is not the bottleneck**. The map selector stayed at 10295 the whole time, in both cases, and the fights per level were similar (T231 needed 97, 236 and 445 fights for levels 6, 7 and 8 counting from level 5; the corrected run, 85, 219 and 437); the difference is only in the seconds per fight.

**2. Cause.** The class's damage bonus spell (144) lasts 5 turns but can only be cast again every 6 (the grade's wait). The fight player's routine recast it at the first turn in which the bonus ended (turn 6); the server refuses a cast within the wait **with no answer at all** (as the reference does), and the test waited for `TIMEOUT` (5 s) for a reply that did not come. Since the failed attempt did not mark the turn, it repeated **at every turn**; the four characters wait in parallel, so each turn of a fight of 6 turns or more cost 5 s (fights of 5.9 s, of 21.4 s with four such turns). It is not an engine fault: the silent refusal is the server's documented behaviour, and the engine's unit test that covers the wait already exists; the error was in the test helper. T221 (`4 newborns of level 1 to 30 in 2340 to 2466 s, 3859 fights`, 0.6 s per fight) climbed without this damage bonus; T229 brought it together with the strength build.

**3. Correction (test helper only).** `BUFF_SPELL` now also takes the spell's wait, read from `feiticos-nivel` at the grade the character has; the bonus is only recast when it has ended **and** the wait has passed (`turn_no >= last + max(duration, wait)`), and a refused cast marks the turn, so it is not repeated at every turn. No effect on the game: before, the cast at turn 6 failed and the one at turn 7 counted; now the one at turn 7 is the first.
| measure | before (T231) | after (T232) |
|---|---|---|
| level 5 to 6 | 135 s | 76 s |
| level 6 to 7 | 868 s | 123 s |
| level 7 to 8 | 1188 s | 193 s |
| list room, branch through 8543, nine rounds | 379 s | 29 s |

**4. Rooms checked.** The branch through 8543 on `respec40` (the copy of `t229/respec40.redb`) won the same 7 of 10 rooms in T231 and T232: 8541, 8542, 8545, 8543, **8544**, 8546 and 8545 again won, 8547 lost in round 7; the gains of the T230 player stand. The room test's time dropped from 379 s to 29 s.

**5. Save point at every level.** `PARTY_CHECKPOINT_EVERY=<n>` (default 5; 1 saves at every level) in `grow_in_stretches`; `CHECKPOINT_EVERY` remains the size of a modelled stretch, not a timed one.

**6. The real climb with the fix** (from level 5 on, only real fights, map 10295 the whole time, a save point at each level in `scratchpad/t232/cp/checkpoint-L<level>.redb`): level 6 in 76 s (85 fights), 7 in 123 s, 8 in 193 s, 9 in 262 s, 10 in 369 s, 11 in 444 s, 12 in 568 s (2505 fights since level 5; stopped right after the level 12 save point). The cost per level rises about 1.3 times per level, with 0.6 to 0.8 s per fight, but each fight pays only 5 to 11 experience points for the band (monsters 972, 973, 974, 982), so the number of fights per level grows with the experience required.

**7. For the next round.** (a) The map selector does not leave 10295 (`STAY_FACTOR` 12): turn on `GRIND_RANK=1` when resuming from a save point to see what map 7411 and its neighbours are worth from level 8 on, and test a smaller factor; that is what makes the number of fights per level grow above 8 (about 600 to 760 fights per level from 10 on). (b) Resume from `checkpoint-L12` with `PARTY_RESUME` and `PARTY_CHECKPOINT_EVERY=1`.

## T233 (why the real climb stayed on map 10295: the stay factor 12; the group of four reaches level 40 by real fights)

**1. Measure.** With `GRIND_RANK=1` from a copy of `checkpoint-L12` (T232), the map selector listed, at level 12: map 10295 yielded 2 to 19 experience per second (the rate measured in the run itself, 5 to 11 per fight) and the best candidates were maps 8612 and 8613 with 24 to 81 (estimate still unmeasured), then 10346 and 10287 with 10 to 33. The ratio between the best and the current map stood at 4 to 5, and the staying rule (`h * STAY_FACTOR >= b`, `STAY_FACTOR` 12) always said stay: factor 12 was set in T210 for the case of a map that yielded 500 per second against 15 for a walk, and it no longer held when the rates are of the same order.

**2. Correction (test helper only).** `STAY_FACTOR` went from 12 to 3; the `STAY_FACTOR` environment variable overrides it to measure (function `stay_factor`). No change in the engine or the server; the rest of the risk estimate (`beatable`, `cap_sum`) stayed as it was, and the chosen maps only have groups that the group beats. Result from level 12 to 14: 29 s and 10 fights (before, 124 s for level 11 to 12 alone on map 10295, and growing).

**3. The real climb** (from the copied `checkpoint-L12`, only real fights, a save point at each level in `scratchpad/t233/cp/checkpoint-L<level>.redb`; `L40` is the final saved state):
| level | s (from the previous) | fights accumulated (since 12) | map |
|---|---|---|---|
| 13 | 20 | 5 | 7856 |
| 14 | 11 | 10 | 7454 |
| 15 | 14 | 18 | 7454 |
| 16 | 14 | 25 | 7454 |
| 17 to 19 | 24 to 25 | 42, 56, 72 | 7454 |
| 20 to 24 | 39 to 46* | 98, 123, 152, 185, 221 | 7454 |
| 25 to 28 | 59, 66, 77*, 105* | 265, 319, 355, 447 | 7454 |
| 29 | 104 | 89 (count restarted at 28) | 7454 |
| 30 | 122 | 187 | 7454 |
| 31 | 135 | 287 | 7454 |
| 32 | 128 | 390 | 7454 |
| 33 | 185 | 546 | 7454 |
| 34 | 157 | 672 | 7454 |
| 35 | 230 | 846 | 7454 |
| 36 | 256 | 1057 | 7454 |
| 37 | 400 | 1324 | 7454 |
| 38 | 615 | 1749 | 7454 |
| 39 | 610 | 2174 | 7454 |
| 40 | 718 | 2653 | 7454 |
(* for levels 20 to 28 the seconds are inflated: by mistake three runs ran at the same time over the same save point directory; the states are valid, the fights counted are those of the original run. From 29 to 40 it was a single run, `finished in 3665 s`, from `checkpoint-L28`; the fights of that part count from level 28.)
From level 12 to 40: about 3100 fights, almost all on map 7454 (the selector passed through 7856 once and through 8580 and 8612 in short visits); from 12 to 30 less than 20 minutes, from 30 to 40 about 50 minutes. The cost per level grows because the experience per fight on map 7454 holds while the experience needed per level rises; from 36 on it is 6 to 12 minutes per level.

**4. For the next round.** (a) With `checkpoint-L40` (copy), play the list rooms (8541 to 8549) again through the room test and see whether 8547 falls: the group now arrives with about 1.78 million experience, each character at level 40, but the build (characteristic and spell points) is that of the T229 rule applied at each level. (b) From level 36 on, map 7454 pays little; turn on `GRIND_RANK=1` there to see what the neighbouring maps are worth and whether a smaller `STAY_FACTOR` helps further. (c) Run only one execution at a time over the save point directory.

## T234 (the real level 40 group in the list rooms: the pets' clock, the life pet, and room 8547 still lost by 170 life)

Starting state: `checkpoint-L40.redb` from T233, copied (`scratchpad/t234/l40.redb`); nothing of the original was touched.

**1. The level 40 state checked** (`saved_party_build_is_read_from_the_store_rows`, which now also prints the capital, the spell points, the kamas and, with `BAG=1`, the backpack). The four characters are at level 40 (class 8), with 100 bought strength and 90 vitality, spells 141, 143 and 144 at grade 5 and 155 at grade 4, and **5 characteristic points and 3 spell points unspent** (those of the last climb; 155 at grade 5 requires 4 points, so the 3 stay). Kamas: 593,027, 595,067, 602,749 and 631,902; the backpack carries the climb's loot (it weighs more than the 10,000 capacity and the server does not refuse it for that). On loading, `PartyGrind::spend` spends through the sockets what is left (strength up to base 100, the rest in vitality: 100 and 95; capital 0). The state **carries no equipment**: the `respec40` of the rounds T230 to T232 carried the hat, the cape and the hammer.

**2. Without equipment, the real group wins 5 rooms** (8541, 8542, 8545, 8543, 8544) and loses 8546 (3640 life of the monsters, 174 left; the branch through 8543). With the class hat 8619 (10,000 kamas), the cape 958 (200,000 each, the best of 3 by strength; the test used to buy three and the third went over the kamas: now the last refused order ends the purchase and the cost is that of those bought) and the hammer 493 (150 kamas): **7 of 10 rooms** (the same seven as T231), loses 8547 (2510 life, 750 left, five creatures 123; both 600s fall).

**3. The pet from the NPC 812 shop (1 kama) gives characteristics with meals, and the meal required the real clock.** The new object carries no characteristic (spec 52 §6); feeding the worn pet (`OM<food>|8`) raises a characteristic by a `gain` per meal, with its line's interval (5 to 72 hours). The server measured the interval by the **system clock** and not by the server's clock (`Clock`, which the tests advance so the group can sit and heal): the second meal, even "six hours later", counted as too early (notice 027, corpulence 2, one point of the pet's life less). Corrected in `session/pet.rs` (`pet::now(world)`, the server's `clock_ms`, which in production is the system clock plus the advance): entering the game, the meal, the lost fight and the souls use that time. Test written before and **seen failing** (`the_meal_interval_runs_on_the_server_clock`: notice `027`, life 9), then green; the aging test on entry now sets the server clock to the real time (the base of the unit tests' clock is 0). The mounts and the enclosures stay on the system clock (not touched).
New test `saved_party_feeds_its_pets_over_sockets` (`PARTY_STATE` and `PARTY_GEAR_STATE`): each member buys the pet in the equipment test (`PET_MODEL`, default 7518), the four eat from the backpack's loot (model 366, of type 47 that the pet's line names) every 5 hours and 1 minute of the server's clock (the clock advances, as in the group's rest; it is the only stretch where time passes by the test's help) ten times: pet life 15, 30, ... **150**. The strength pet 7712 (food: models 287, 288 and 300; 8 meals, 80) was also measured (`PET_MODEL=7712 PET_FOODS=287,288,300 PET_KEY=118 PET_MEALS=8`).
There is only one pet place. Room 8547, same group, same rules (the monsters' life left on losing; the player rule the same as T231):
| equipment | left | characters still alive | character turns |
|---|---|---|---|
| hat, cape and hammer | 750 (5 creatures) | the four fall | 40 |
| plus the strength pet (+80 strength) | 640 | fall | 48 |
| plus the life pet (+150 life) | 470 (3 creatures) | fall | 61 |
The life one is worth more (each point of strength adds about 0.4 % of damage, the group's life rises 30 %).

**4. The wounded character's flight, dropped in T231, now pays off.** With the life pet, the `RETREAT` rule (the character with less life than the cell's exposure, with no way to finish a monster, leaves reach) takes 8547 to **170 monster life (one creature 123 of 170)**: 80 character turns; with the strength pet it gets worse (750); the starting position `near` added to it stalls room 8545 (10,000 turns, defeat by time). The buttons `FOCUS_WEIGHT`, `KILL_BONUS` and `RETREAT_SURVIVE` do not change the result. Flight became the default in the list rooms (`RETREAT_ON`; `NO_RETREAT` turns it off); in the climbs it stays off as before.
**The capes' luck decides:** the capes roll each characteristic from 0 to 50 when bought, and the deviation between chains is large. The full chain from start to end with the final rules (level 40 state, hammer, hat and cape, life pet, ten meals, rooms) left **552** life remaining in 8547 (strength capes 41, 46, 21 and 24) and the previous chain, **170** (strength 25 to 48). The 170 state was kept as the best save point.

**5. The rooms, branch through 8543, best state (cape strength 15 to 48, life pet, flight):** 8541 won (10 rounds), 8542 won (22), 8545 won (26), 8543 won (15), 8544 won (11), 8546 won (18), 8545 on the second visit won (17), **8547 lost in round 22** (170 of 2510 left); 8548 and 8549 not played. Direct branch: 8541, 8542, 8545 won (10, 22, 20 rounds), 8547 lost (552 in the final chain). The "round" is that of the longest turn a character played.

**6. For the next round.** (a) Little is missing in 8547 (7 % to 22 % of the monsters' life): what takes the group out of the fight is the end, when the last creature 123 flees with the group at 10 to 100 life per character. (b) Real levers not yet used: a third cape for those who sell the loot (about 23,000 kamas in the backpack, enough for the third cape of three of the four), and **going up a level**: level 48 opens spell 153 (a bonus of 20 to 70 per cent of damage for 3 to 5 turns, 5 AP at grade 5) and level 54 opens 149 (40 per cent of damage plus fixed damage); on the T233 curve reaching level 48 costs about 3.5 hours of climbing (840 s at 41, 2540 s at 48). (c) Recipes: none with wearable pieces is made only with what the backpack carries.

## T235 (the regression of quest 44's test and room 8547 once more: what the level 40 group does not reach)

**1. Quest 44 is green again: the farm test rested too little, and the bisection was misled by a build reason.** `character_plays_quest_44_to_the_end_over_sockets` (with the data package) failed with "the group [(118, 2), ... (118, 2)] was defeated: ended, alive no, monsters down no". Bisection by commit, each built in a separate work tree over the **same** `CARGO_TARGET_DIR`: `24aea84` and `f452f53` pass, `53e93b7` (T230) and all the following fail. **Trap measured:** with the shared build directory, cargo reuses the newest test binary when the source files of the other tree are older than the dependency file (the test binary stays in `target/release/build/server/<hash>/out/`, without the path in the hash). Running the test in the main tree right after a bisection, it "passed" (105 tests filtered, the binary of `f452f53`) and the result was only reliable after touching the file or running in the same tree. The "the test passes alone" results of rounds T230 to T234 may have come from this.
**Cause.** With the T230 fight player (per-cell planner, group focus) the same group of eight monsters 118 of map 1051 is no longer beaten from the life at which the test found it: the previous fight ends with the character at 330 of 1740, and `farm_item` rested **once** (the hour and a half the clock advances gives about a thousand life), so the next fight, precisely the group of eight, started with 1229 of 1740 and the character fell in round 9. Not an engine bug (the server gave the healing the rule gives). **Correction** (test only, `farm_item`): it rests three times (three half hours) after each fight, and the character starts each fight with full life, like a player who sits down until healed. The group filter (`max_members`, `SAFE_GROUP_LIFE`) stayed as it was: a change to choose by the product life×members still left the group of eight as the only one remaining at the end of the farm. Measured: quest 44 closes in 52 s.

**2. Room 8547 with the level 40 group (state `e-pets`, same rules as T234): nothing tried wins it, and 8548 and 8549 are far above the group.** Rooms by the branch through 8543: 8541, 8542, 8545, 8543, 8544, 8546 and 8545 (2nd visit) won, **8547 lost (170 of 2510 left, one creature 123)**, 8548 and 8549 not played; by the direct branch: 8541, 8542, 8545 won, 8547 lost (400 left). The result of one configuration repeats, but **any minimal change of route or rule moves the leftover from 170 to 650** (the fights are deterministic by the order of the fights, not by the rule): one run cannot judge a tactical change.
Why 8547 asks for more than the group has: the two monsters 600 of the group (900 and 750 life) **heal** (spell 596 steals 71 to 100 life each blow and 598 heals 71 to 100 on itself), so the group's net damage on them is about 110 per round, not 280; the creatures 123 (spell 312: 4 AP, range 1 to 6, **without line of sight**, 11 to 15 air damage) hit from 6 cells and walk 3, that is, they reach from 9 cells: neither the retreat nor the pursuit (3 MP and range 2 of each character, 5 cells) catches them; the group spends about a third of its character turns walking without casting. The group's life (4 x about 600) runs out before the last creature falls.
**Measured, all on state `e-pets` (direct branch, monsters' life left; baseline 400):**
| change | left | reading |
|---|---|---|
| percentage-damage pet 7522 (10 per meal, ten meals: +100 per cent; food 301, 366, 367) in place of the vitality one | 750 | worse: the pet's life is worth more than the damage |
| 1-MP cape (953, 3075 kamas) in place of the six-characteristic cape | 1736 | much worse: loses strength and life; the extra MP does not reach the creatures |
| monsters' exposure reach taken from their spells' range (123: 9 cells, not 4) in the retreat and the exposure | 630 and 658 (branch through 8543 and direct; before 170 and 400) | worse, and it reorders the focus of the earlier rooms; dropped |
| `PLACE_MODE=near`, `NO_RETREAT=1`, `FOCUS_WEIGHT=0.5` | 618, 555, 400 | no gain |
Equipment that the **package world's** shops offer a level 40 character: the fixed damage rings (model 2420, plus 4 to 5 damage), the percentage damage boots (2422), the strength amulet (2425) and the belt come from vendors 792 and 794, **which no map in the package carries** (`npcs.txt` has no NPC with those models); the shields of vendor 816 only give resistance against characters (effects 250 to 264); the good weapons (1934 to 1943) are craft tools of vendors off the path; what is left are the capes of 1158 and the class hat, which the group already uses. The group has 21,000 to 192,000 kamas and about 4,700 from selling the loot per character: no further cape (200,000 each). Points: 3 spell points (155 at grade 5 requires 4) and no characteristic point.
**Going up to level 48 was not done, and the count shows it does not solve it:** spell 153 adds 20 to 70 per cent of damage (effect 138) for 3 to 5 turns, which on a base blow of 10 is worth about 7 more damage, the same as 144 (fixed addition of 6 to 11) does for 3 AP, and 153 costs 5 AP; eight levels give about 40 life and 40 strength each (something like 10 per cent of damage and 7 per cent of life): less than what 8547 needs and far from what the next rooms need. (The T234 count, "20 to 70 per cent of total damage", was wrong: the bonus adds to the characteristic, it does not multiply the damage.)
**8548 and 8549 are out of reach of four level 40 characters:** summed life of the fixed groups (average of the grades, `grupos-fixos.txt` and `monstros-fichas.txt`): 8541, 750; 8542, 1800; 8545, 1530 to 1740; **8547, 2500 and 3150; 8548, 4070 and 4430; 8549, 6520** (the boss 113 with the 600s and the 601s and 603s); the test's risk model gives 38 to 51 rounds for 8547 and the level 40 group does about 65 net damage per round on the monsters 600. These groups ask for eight level 60 players (the dungeon is for eight). What is missing for 8549 by the real path is **a real climb of more characters** (eight in the group: the group test has four fixed accounts, `party_accounts`, and a whole climb of eight takes more than two hours per part) or level 60 (from 40 to 60, dozens of hours of fighting through the map selector), not a tactic.
**State and tools.** Best save point: `scratchpad/t234/e-pets.redb` (copied to `scratchpad/t235/p-base.redb`; the leftover is 170 on the branch through 8543, 400 on the direct one). Two new buttons of the equipment test (the group state is not redone; the capes, which are a draw, stay): `PET_ONLY=1` changes only the pet (`PET_MODEL`) and `CAPE_ONLY=<model>` changes only the cape for a model from the same vendor.

## T236 (the list dungeon with eight level 40 characters: seven of the nine rooms won up to 8548, room 8549 lost by 433 life)

**1. What T235 asked for.** The list dungeon (rooms 8541 to 8549) is made for eight players; four level 40 players lost 8547 and did not reach 8548 nor 8549. The largest group in the game is eight (`TEAM_MAX`). This round puts eight level 40 characters in the same store.

**2. Test tools (only `crates/server/tests/incarnam_birth.rs`; no engine touched).** (a) `party_accounts` gives eight accounts; `PARTY_FIRST=5` numbers the four newborns of a climb as 5 to 8 (accounts `acct5` to `acct8`, names `Grupo5` to `Grupo8`), without touching the first four. (b) The group loaded from a saved store becomes **all the characters of the state, by number** (four or eight): accounts, experience, spell grades, names and kamas come from the store's rows (`kamas_of_members`), and the weapon helper reads the last member, not the fixed name `Grupo4`; the equipment and pet tests apply to eight. (c) `eight_characters_form_one_party_over_sockets`: the first invites the other seven by name, each accepts (`PI`, `PA`), each new arrival receives the panel with all the members so far, and the ninth invitation is refused with code `f` (group full). Entering the fight was already for any size (`JoinFight` of the leader and the companions, `Gp` of each); with eight, the placement cells of the dungeon's maps are enough and the server accepted the eight. (d) `two_saved_parties_are_merged_into_one_store` (`PARTY_MERGE_A`, `PARTY_MERGE_B`, `PARTY_MERGE_OUT`): to the rows of a copy of the first store, the rows of the second are added (characters, backpacks, pets, zaaps, crafts, mounts), **without changing any characteristic**; only the object numbers of the second are raised above those of the first (the object number is the pet's key, and two stores count objects separately). It refuses if numbers or names repeat. (e) The room player prints per room `ROOM <room>: won|lost after <rounds> rounds, foe life left <life>, <alive> of <n> characters alive` (`MateOutcome` gained `turns` and `foe_left`).

**3. The climb of the four newcomers** (`four_newborns_climb_with_checkpoints_over_sockets`, `PARTY_FIRST=5`, `PARTY_CHECKPOINT_EVERY=1`, `STAY_FACTOR` 3, only real fights, a single run, **4321 s and 2473 fights** from level 1 to 40; same class 8 and same build rule, which applies without change). Seconds per level (from the previous) and accumulated fights:
| level | s | fights | map |
|---|---|---|---|
| 2 to 5 | 1, 3, 11, 37 | 1, 4, 15, 54 | 10295 |
| 6, 7, 8 | 13, 17, 12 | 70, 88, 101 | 10333 |
| 9 | 48 | 144 | 7422 |
| 10 to 16 | 3, 7, 11, 17, 7, 5, 9 | 145, 147, 150, 157, 160, 162, 167 | 7438 |
| 17 to 20 | 24, 26, 34, 19 | 179, 193, 210, 218 | 7438 |
| 21 to 25 | 33, 36, 55, 51, 53 | 234, 252, 278, 309, 342 | 7438 |
| 26 to 30 | 54, 68, 90, 80, 148 | 372, 413, 464, 508, 597 | 7438 |
| 31 to 35 | 97, 163, 175, 256, 226 | 655, 754, 855, 1009, 1142 | 7438 |
| 36 | 252 | 1292 | 7438 |
| 37 | 381 | 1494 | 7438 |
| 38 | 553 | 1793 | 7438 |
| 39 | 542 | 2086 | 7438 |
| 40 | 702 | 2473 | 7438 |
The four arrive with 1,781,289 experience each. The selector chose map 7438 from level 10 to 40 (T233 stayed on 7454: different draw groups per session), and the whole climb fits in a little over an hour. Save points at each level in `scratchpad/t236/cp/checkpoint-L<level>.redb` (2 to 40; 40 is the final state, `scratchpad/t236/new4-l40.redb`). Points spent by the rule through the sockets: strength 100, vitality 95, spells 141, 143, 144 at grade 5 and 155 at grade 4, 3 spell points left, as the first four.

**4. The equipment of the four newcomers, by the same tests as T234** on the copy of the level 40 state, with their real kamas: hammer 493 from the 150-kamas shop, class hat 8619 and cape 958 (the best of three by strength) and the life pet 7518 (10 meals with the backpack's loot, one every 5 h and 1 min of the server's clock). Kamas left: 177,985, 194,212, 137,233 and 176,026.

**5. The merge.** `p-base.redb` (the four from T235, state `e-pets`) and the equipped state of the newcomers became one copy, `scratchpad/t236/e8.redb`: eight level 40 characters in the same store; the originals were not touched.

**6. The rooms with eight** (each branch with a copied store; one configuration repeats, as in T235):
| room | branch through 8543 | rounds | monsters' life left | alive |
|---|---|---|---|---|
| 8541 | won | 4 | 0 | 8 |
| 8542 | won | 20 | 0 | 8 |
| 8545 (1st) | won | 14 | 0 | 8 |
| 8543 | won | 6 | 0 | 8 |
| 8544 | won | 8 | 0 | 8 |
| 8546 | won | 12 | 0 | 7 |
| 8545 (2nd) | won | 10 | 0 | 8 |
| **8547** | **won** | 11 | 0 | 7 |
| **8548** | **won** | 17 | 0 | 8 |
| 8549 | **lost** | 43 | **433** | 1 |
Direct branch: 8541, 8542, 8545 (10 rounds), 8547 (11, 7 alive) and 8548 (17, 7 alive) won; **8549 lost** in 36 rounds with **625** of the monsters' life remaining and 2 alive. 8547, lost by four by 170 to 650 of life, falls in 11 rounds with eight; 8548 (4070 to 4430 of group life) too. 8549 (about 6520 of life, the monster 113 with 600, 601 and 603) is what is missing: the group takes about 85 to 90 per cent of it.

**7. For the next round.** (a) 8549 asks for a little more: the third cape, spell 153 (level 48), or two characters of a different class with healing/shield for the eight; the deviation between runs (433 and 625 in two branches) is that of the capes' luck and the order of the fights. (b) Going up to level 48 costs about 3.5 h per part.

## T237 (room 8549 won: the life buff recast every 5 turns, and the end of the list dungeon)

Starting state: `e8.redb` from T236 (eight level 40 characters, copied; nothing of the original was touched). **All the list's rooms are won by the real path, on both branches of 8545, and the group leaves the dungeon through the guardian.**

**1. Room 8549 (survey with the new `CAST_LOG` record).** Fixed groups (grade drawn): monster 113 (2250 to 2650 life) with the 600s (700 to 900, they heal), the 601s (700 to 900), the 603s (300 to 420, summoned) and a 123; about 6700 life. Who casts what in a lost fight (40 rounds, 8 characters, group life 4255):
| caster | spell | casts | life taken from the group | life given to the monsters |
|---|---|---|---|---|
| 601 | 593 (4 AP, range 1 to 6, **circle of radius 2**) | 23 | **2377** (about 103 per cast: hits several characters together) | 0 |
| 113 | 229 (earth theft and push) | 66 | 1446 | 0 |
| 600 | 596 (steals life) and 598 (heals on itself) | 12 and 7 | 934 | 457 and 260 |
| 123 | 312 | 11 | 144 | 0 |
The 603s never cast. The group casts about 4.6 casts of 141 per round against the 16 that the 6 AP of eight characters would give (the back ones stand still when the front ones occupy the cells next to the monsters); the race is by a small margin: **the lost fight took 6700 life from the monsters and healed 700 in 40 rounds, while the group lost 4900 of life: the same number as its life (4255 plus the buff).** Any minimal change (a character that casts the damage buff one turn later, `JITTER`) changes the result: the baseline wins **3 of 8**, and so a tactic only counts if it moves the count; it is not won in one run.

**2. Test tools (only `crates/server/tests/incarnam_birth.rs`).** `ROOM_SAVE_AT=<room>` and `ROOM_SAVE_TO=<file>` copy the store when the group, which arrived through the earlier rooms of the real path, is in the room; `saved_party_replays_one_room_of_the_list_dungeon_over_sockets` (`ROOM_NO`, `ROOM_FROM`, `ROOM_NEXT`, `ROOM_RESTS`) plays only that room again in about 7 s (the characters recover life with rests, because the copy carries the life of the row saved at the end of the previous fight). `CAST_LOG=1` prints at the end of each fight the casts by caster and spell, the life taken from the group and the life given to the monsters (`log_casts`, the first fighter of the group only). `JITTER=k` delays by one turn the damage buff of member number k modulo 8, to get another fight of the same strength. The determinism: the fight's draw is fixed, repeating the same configuration gives the same result (3 runs with 3, 4 or 5 rests gave the same leftover).

**3. What was measured in 8549 (8 runs per line, `JITTER` 0 to 7, from the state saved at the room).**
| tactic | wins of 8 | reading |
|---|---|---|
| baseline (life buff once per fight) | 3 | |
| threat of the circle spells multiplied by the radius | 2 | no gain; dropped |
| the character with no target on foot chooses the flank cell by straight-line distance | 2 | no gain; dropped |
| kill the 601s first (threat ×4) | 0 | worse: the 600s heal while the group walks to the 601s |
| kill the 600s first (threat ×3) | 3 | equal to the baseline, with smaller leftovers |
| the 601s last (threat ×0.3) | 0 | worse |
| **the life buff 155 each time the wait passes (5 turns)** | **7** | **adopted** |

**4. The cause of the gain: buff 155 adds up.** Spell 155 (4 AP, grade 5) gives +151 to 180 vitality (effect 125) for 20 turns, with a **wait of 5 turns** (`feiticos-alvos.txt`, the recharge column). The player cast it **once per fight** (T230). The game's buff list only adds (`add_buff` does not replace the buff of the same spell: the Rust server already did so, read from the buff function, spec 43 group 4), so each cast adds to the caster's maximum and current life: a character's maximum life goes from 660 to over 1000 in the middle of the fight. The cost is 4 of 6 AP every 6 turns (about 11 % of the AP); the gain covers the damage that 593 and 229 take away, and the characters stay alive long enough for their damage to close the account. There is no engine bug here: the server applied what the game applies, and no effect came out different from the reference. The room player (`LIFE_RECAST`, 5 turns, on through `play_list_dungeon_rounds`; `NO_LIFE_RECAST=1` returns to single use) recasts the buff when the wait ends; the climbs keep using it once, as before.

**5. The whole chain, played from the start and without intermediate state** (the group of eight from `e8.redb`, the final player, single run; the fights are deterministic by the configuration):
| room | branch through 8543 | rounds | alive | direct branch | rounds | alive |
|---|---|---|---|---|---|---|
| 8541 | won | 4 | 8 | won | 4 | 8 |
| 8542 | won | 22 | 8 | won | 22 | 8 |
| 8545 (1st) | won | 16 | 8 | won | 11 | 8 |
| 8543 | won | 6 | 8 | | | |
| 8544 | won | 9 | 8 | | | |
| 8546 | won | 12 | 8 | | | |
| 8545 (2nd) | won | 11 | 8 | | | |
| 8547 | won | 12 | 8 | won | 12 | 8 |
| 8548 | won | 18 | 8 | won | 19 | 7 |
| **8549** | **won** | 42 | 6 | **won** | 42 | 7 |
Ten rooms of ten by the branch through 8543 and six of six by the direct branch (before: 9 of 10 and 5 of 6). The eight leave at level 44 (3,024,245 and 3,025,176 experience from the rooms, against 1,781,289 at entry): it was not necessary to go up a level to close 8549.

**6. The end of the dungeon, verified.** The victory destination of 8549 is `S8549:9989:422` (`masmorras.txt`): the end of the fight leads the winners to the **treasure room, map 9989, cell 422**, as in any room of the table. On that map is the guardian (NPC 784, cell 284); his script (`roteiros-masmorra.txt`: `784|map:9989|0|ask:3231:2855` and `784|map:9989|2855|tp:9397:90`) asks 3231 with the only answer 2855, which takes the character **to map 9397, cell 90** (the labyrinth's entry room, where the dungeon started; the exit in the exit table of 9989, `404>9397:90`, is the same). The test `leave_the_list_dungeon` runs the dialogue with the eight (`DialogStart`, `DQ` 3231 with answer 2855, `DialogAnswer`, `GDM` of 9397, cell 90): green on both branches. **Reward:** there is no chest nor end-of-dungeon table in the package (`baus.txt` does not carry map 9989); what the group receives is what the last fight gives: experience (level 44 at the end of the chain) and the drawn loot (in that run, model 10741 for one member and models 901 and 8391 for another). The keys were already spent at entry (`take:7511` and `take:8320` in 9395).

**7. State and commands.** The store saved at the entry to 8549 (the T236 chain played by the real path): `scratchpad/t237/best-at8549.redb`; the starting one, `scratchpad/t237/base.redb` (copy of `e8.redb`). To run the room: `PARTY_STATE=<copy> DOFUS_RETRO_DADOS=~/DofusDados cargo test --release -p server --test incarnam_birth saved_party_replays_one_room -- --ignored --nocapture`. The tactic is a behaviour of the test player, not of the server.

## T238 (the buff life sum rule checked in the reference: the Rust server is right; and the next step on the playable path)

**1. When the same caster recasts a buff spell whose previous buff still holds, the new buff ADDS: it does not replace it and has no cap.** Checked in the reference (dirty room, behaviour reading only; nothing copied):
- The function that places a buff only adds a new item to the fighter's buff list; it does not look for nor replace the buff of the same spell, the same effect or the same caster. The only cleanup of the list is the one at the end of the fighter.
- Vitality (effect 125) is not stored as a number: the maximum life is the base plus **the sum of all effect 125 buffs** minus the erosion, and the current life is the raw life plus that same sum. Two times +170 are therefore +340 while both last; when the first ends, only its value leaves. The Rust server keeps the sum in the life and in the maximum life when placing the buff and removes it at the end (`drop_buffs`): the visible result is the same.
- The recast limit belongs to the **spell**, not the buff: 155 has a recharge of 5 turns and no per-turn nor per-target limit (`feiticos-alvos.txt`, lines 932 to 937, all grades: `PaPa:0:1:0:0:0:5:0`, that is, per turn 0, per target 0, recharge 5). Spells 141, 143 and 144 are not vitality buffs (143 and 144 are attacks with a per-turn damage sum; 141, a ranged attack with recharge 0). No field of the spell table gives a cap on the sum per spell; no per-effect rule does it for 125.
- Conclusion: the maximum life of over 1000 in the middle of the fight in 8549 is what the game gives whoever recasts 155 every 5 turns (4 AP, 20 turns of duration: at most four buffs together, about 4 x 165 of vitality). The 7 wins of 8 in T237 **do not** depend on an engine error. No engine was touched; the outcome of the 8 runs of 8549 does not change and was not redone.

**2. Test fixing the rule** (there was none): `a_vitality_buff_cast_again_by_the_same_spell_adds_to_the_first_and_each_goes_with_its_own_turns` (`crates/game-server/src/fight/buffs/tests.rs`): two 125 buffs of the same spell (155) on the same fighter both stay in the list, vitality and maximum vitality rise by the sum (50), and after two end-of-turn events only the first (1 turn, plus 1 from the caster on itself) left: 30 remain.

**3. What is missing on the playable path (spec 31 §3 and T225 to T237) and the next step.**
- **Proven, in pieces:** (a) the newborn class 8 character does the Incarnam quests 172 to 193 through the sockets, one per test and in a chain (`a_newborn_character_chains_the_first_eleven_incarnam_quests`), receives key 8545 and enters the first room (map 10360) at level 3; (b) the exit to Astrub (`newborn_breed_8_walks_the_real_exits_from_incarnam_to_astrub_7411_over_sockets`); (c) the climb of four characters from level 1 to 40 by real fights, 4321 s and 2473 fights (T236); (d) the nine list rooms, 8541 to 8549, won by eight level 40 characters on both branches of 8545, and the exit through guardian 784 to map 9397 cell 90 (T237).
- **Not proven: the link of (a) to (d) in a single run.** The dungeon was won from saved stores (`e8.redb`), assembled by hand from four separate pieces (the four's climb, the other four of T235, equipment and pet bought in the T234 and T236 tests, merge `two_saved_parties_are_merged_into_one_store`). No test does the whole path (newborn, 11 quests, key, climb, equipment, group of eight, nine rooms); the tests that do the climb and the rooms are `#[ignore]` and need `PARTY_STATE`. The dungeon is for eight, and the game needs eight accounts playing at once: the server accepts it (`eight_characters_form_one_party_over_sockets`), but the test player that drives eight is a test one, not the game's.
- **Known gaps along the middle of the path (from Incarnam to Astrub):** 189 only closes with a friend from a second account (a two-account test exists); 198 is empty in the reference. In Astrub, of 65 quests surveyed only **2** (43 and 53) start and close for real by the reference; 11 are blocked by the `QE!=` condition (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151), 4 start and do not close (4, 44, 45, 152) and 11 belong to the board of wanted monsters 606 (T215). Level 30 to 44 comes, in the test game, from the farm climb on map 7438, not from quests.
- **Gaps after the dungeon:** (i) the end-of-dungeon reward does not exist in the package (`baus.txt` does not carry map 9989): the group only receives what the last fight gives (experience up to level 44, loot); it must be decided whether the reference pays nothing there or the package lost the table; (ii) the package has 26 dungeon entries and 317 rooms in `masmorras.txt`; only the list 8541 to 8549 was won end to end; (iii) the keys of the other dungeons (the source of each in `drops.txt` and `lojas.txt`) were not surveyed.
- **Next step (T239), the shortest that closes the main gap:** a single end-to-end `#[ignore]` test with a save point, `newborn_party_climbs_and_clears_the_list_dungeon_over_sockets`: eight newly created accounts do the 11 quests and key 8545 (no saved state), climb to level 40 with the T233 build rule (about 2 h 20 min for eight, 4321 s for four), equip themselves at the hall shops of T224 and win 8541 to 8549 with the room player of T237 (7 of 8 runs with `JITTER` 0 to 7); the result to measure is the number of wins of 8 with the group made from scratch, not from a known store. Then (T240) choose the second dungeon by the smallest list in `masmorras.txt` whose key has a source in the package, and settle the end-of-dungeon reward (item i).

## T239 (the whole path in a single chain: eight new characters, from Incarnam to room 8549)

- New test, ignored because it is long: `newborn_party_climbs_and_clears_the_list_dungeon_over_sockets` (`crates/server/tests/incarnam_birth.rs`). It runs through the sockets, with the data package, in a single run:
  1. eight characters are born at level 1 and do the Incarnam quests; each takes quest 193 and keeps key 8545;
  2. they climb to level 40 in two groups of four, with a resume point at each level (group A: 3526 s and 5861 fights; group B: 2873 s and 4371 fights, on map 10340);
  3. they buy the equipment (8619, cape 958 and pet 7518) with the kamas earned in the climb;
  4. they form a group of eight and play rooms 8541 to 8549.
- Result: passed in 6457 s. All the rooms were won; 8547 and 8548 with all eight alive, 8549 in 46 rounds with six of eight alive.
- The playable path is proven end to end to the end of the first dungeon, without any stored state from before.
- The win-rate measurement of 8549 with variation (JITTER) was not redone this round; the one from T237 (7/8) stands.
- Next (T240): the second dungeon and the end-of-dungeon reward; the Astrub quests that still do not start.

## T240 (the next dungeon: the one of guardian 780, seven rooms won by three characters; and the end of the dungeon in the reference)

**1. Survey.** `masmorras.txt` has 26 `E` entries (one per guardian model) and 317 `S` rooms. For each one, the chain of rooms, the level of the monsters of the first fixed group (`grupos-fixos.txt` with `monstros-fichas.txt`), the source of the key (`lojas.txt`: NPC 786, of the hall 10121, sells most of the keys; `drops.txt` only carries key 8545 of the first dungeon) and the distance of exits from Astrub (7411) to the guardian's map:
| guardian | key | rooms in the table | monster levels (first room, min to max) | exits from 7411 | note |
|---|---|---|---|---|---|
| 174 | 1568 | 11 | 1 to 3 (the last room reaches 21) | 19 | **already played** (quest 151, T208) |
| 780 | 8143 | 8 (7 fights) | 2 to 6 (the last, 9 to 14) | **9** | linear and complete chain |
| 777 | 7918 | 4 | 2 | 23 | the table's chain stops at room 9525 (no `S` line; it is a hole room, of a larger script): only 3 rooms reachable by the table |
| 798 | 8437 | 10 | 2 to 6 | 18 | the key has no source in the package (neither in `lojas.txt` nor `drops.txt`) |
| 775, 772, 781, 797 | 8135, 7927, 8139, 7557 | 4, 9, 2, 3 | 17 to 50 | 28, 7, 39 and no route | 797 has no route by exits from 7411 |
| the others | | | above 40 or no key | | |
**Choice: guardian 780** (NPC model on map 7453, cell 187): it is the lowest level with a complete chain and a buyable key, 9 exits from Astrub. The table line is `E780:3178:8143:2802:6602:9768:306:1`: question 3178, key 8143, answer 2802 (key) and 6602 (key ring), destination room 9768, cell 306; standard form (the NPC's first question is already the dungeon's). Rooms: `S9768:9769:415`, `S9769:9770:308`, `S9770:9771:293`, `S9771:9772:394`, `S9772:9773:289`, `S9773:9774:276`, `S9774:9786:276`; one fixed group per room (cells 199, 266, 241, 270, 179, 240 and 215, of 3, 4, 5, 4, 6, 6 and 8 monsters) and room 9786 with no group, from where cell 260 is the real exit `9786:260>7452:292`. Key 8143 costs **500 kamas** (shop of NPC 786, map 10121).

**2. The server already did everything.** Entry (question, answer, key spending and notice `022`), chained rooms, exit through cell 260 and the purchase of the key at the hall's shop are covered by the general rules of sections 2 and 3: **no engine change was needed**, nor of the data package. Data finding: the starting cells of team 0 (`posicoes-luta.txt`) are **9** in 9768, 9 in 9769, **3 in 9770**, 8 in 9771, **4 in 9772**, 10 in 9773 and 9 in 9774. A fight does not take more characters than starting cells (the reference does the same): a group of eight **does not enter** the fight of 9770 (the seventh `JoinFight` does not receive `GJK`, and the dungeon is not playable by eight). The dungeon is, therefore, for a group of up to three.

**3. Socket test** (`crates/server/tests/incarnam_birth.rs`, `#[ignore]`): `saved_party_buys_the_key_and_plays_the_rooms_of_dungeon_780_over_sockets`. It reads the saved store `PARTY_STATE` (used: the `chain-fed.redb` of T239, eight level 40 or more characters, equipped), takes the first `PARTY_SIZE` (default 3), and does everything through the sockets: walks from Astrub to the hall by the exits and the zaap, buys one key 8143 per member at NPC 786's shop (price 500 and the kamas checked after the purchase), returns by the zaap to Astrub, walks the real exits to map 7453, answers 3178/2802 to guardian 780 (key notice `022`, arrival at cell 306 of room 9768), forms a group, plays the seven rooms (`DUNGEON_780_ROUNDS`, the room player of T237) and leaves through cell 260 of 9786 to map 7452, cell 292. Command: `PARTY_STATE=<store> DOFUS_RETRO_DADOS=~/DofusDados cargo test --release -p server --test incarnam_birth saved_party_buys_the_key_and_plays -- --ignored --nocapture`.

**4. Result** (group of three, group life 1596; two identical runs, 12 s each): **seven of seven rooms won, three of three alive in all.** Rounds: 9768, 3; 9769, 5; 9770, 9; 9771, 9; 9772, 13; 9773, 5; 9774 (the group of eight monsters, with 799), 21. All leave on map 7452, cell 292. The total experience of each member at the end is 1,813,412. (The first attempt, with eight, stopped at 9770 because of the starting-cell limit above.)

**5. The end of the dungeon in the reference.** The reference's scripts (read only) have no chest, table nor end-of-dungeon action: the last room's map script (9774) has no end-of-fight hook, and the exit room (9786) only has the teleport on cell 260 (`onMovementEnd`). The reward is the **loot of the monsters of the last fight**: the boss 799 has `12762` with chance 100 in `drops.txt` (all three members received it: `12762` in each one's final list, plus `519`, `2269`, `2270`, `6818` and others drawn, such as `8126` with chance 25). In dungeons where there is a chest (the one with key 1569, room 2163, a group with a single monster 252 as the last fight) the chest **is a monster** and its loot is the reward; in the list dungeon (8541 to 8549) there is no chest, and the boss's loot is all of it, as T237 and T238 concluded. **Nothing is missing to port**: the Rust server already pays the loot of the last fight to each winner.

**6. Missing and next step (T241).** (i) The other dungeons with a complete chain and a buyable key (775, 772 and 781; levels 20 to 50) ask for the same test with `DUNGEON_780_ROUNDS` changed; the room player and the key purchase already serve. (ii) Dungeon 777 has a hole room that the table does not link (no `S` line beyond 9525): the importer must read the hole room first. (iii) In dungeon 798 the key has no source in the package. (iv) The Astrub quests that still do not start (T238). (v) A group of eight does not fit in the rooms of three to four cells: the test game with eight only counts for the list dungeon; dungeon 780 is played by three.

## T241 (the quest conditions were already ported; quests 10 and 13 of Astrub played end to end by sockets)

**Finding.** The premise of T238 ("the server does not evaluate `QE!=`") is out of date: the condition evaluator (`conditions.rs`) reads `QE`, `QT`, `Qa` and `QEt` since T217, and the result is that of the table in §26 of spec 41. Checked again in the reference (dirty room, read only): `QE` returns "equal" without the quest and "completed" with it; `QT` and `Qa` return the negation without the quest and "not completed" with it; `QEt` only holds with `==` and the quest at the step. The port makes `QE!=n` hold only for whoever never had the quest (the T217 decision, which the tests already fix). The reference's other operators (`NPC`, `Ce`, `TiT`, `Ti`, `RA`, `RO`, `Mph`, `PN`, `DV`, `PX`, `PR`, `SI`, `MA`, `PB`, `CF`, `CM`, `PW`, `PSB`) **do not appear** in any dialogue question of the Astrub quests: in the package's `dialogos.txt` only `NPC` (2 questions) and `Ce` (1) remain outside the evaluator, and they are questions of other zones (the reference makes `NPC` hold only on two fixed cells of two maps). No new operator was ported; a fact with no reader still makes the condition false.

**What in fact blocked the quests.** It was not the conditions, but the generic objectives (`later`) with no written stand-in, which the package's quest table does not resolve. The pattern of quests 3, 9, 12 and 27 serves: a test NPC rule confirms the objective (`obj:<quest>:<objective>`), the table starts the quest and the rest is the engine's.

**Done.**
- Quest **10** (NPC 463 on 7546; questions 1903, answers 1648 and 1641 `M10`, the condition `QE!=10` holds): four deliveries of item 6788 (NPC 464, 482, 467, 453), the talk, the generic objective 59 (rule), the delivery of 6787 and the last of 6788 to 477; pays 1000, 2000 plus 500 kamas, 2000 plus 250 kamas and 5000 XP, and ends (056). Test `character_plays_quest_10_to_the_end_over_sockets`, 14 s in debug.
- Quest **13** (NPC 468 on 7391; question 1895, answer 1642 `M13`, the condition `QE!=13` holds): generic objective 65 (rule), the talk, objective 67 and the delivery of 6862 to 497 (7545) and the last talk; pays 750, 3000, 3000 and 9000 plus 2500 kamas, and ends. Objective 67 ("discover the creature's lair") got a stand-in in `quests.rs`: map 7323, the only fixed group of monster 453 (the same that gives 6862 with chance 100 in `drops.txt`). Engine test `the_lair_objective_of_quest_13_reads_the_map_of_its_fixed_group`; socket test `character_plays_quest_13_to_the_end_over_sockets`, 14 s.
- Stand-ins of the two tests: the generic objective (59 and 65), the NPCs' delivery and step-passing rules (no package script reads them) and the items in the backpack (6787 and 6788 with no source in the package; 6862 falls from monster 453). Real steps: the start by the table, real exits and grades, notices 054, 055, 056, 08, 045.
- Side finding: when the next step's talk is already marked in the dialogue's opening (a talk objective), the next step appears with the talk marked (`62,1`) and the payment of the previous step comes out in the same talk.

**Astrub quests that now really start and close by sockets** (in addition to those already listed in T215 to T220): 10 and 13. **Still blocked:** 24 (three discover-path objectives 127, 128 and 129 and 132, "find the chest", with no map in the package, and the fight of monster 470; 7555, 7553), 3 and 4 (generic objectives 32, 148, 315, 35, 39, 41 with no known action; 3 only discovers the area), 152 (the talk with NPC 813, no map) and the 11 of board 606.

## T242 (quests 24, 152 and 4 of Astrub played end to end by sockets; 3 up to the talk with NPC 488)

**Finding.** Dirty room and data package checked. Objectives 127, 128 and 129 (quest 24) are of type 4 in the language file: only a text («path to the forest edge, north of Astrub», «to the cave entrance, northeast» and «to the southeast»); 132 is a generic («find the chest»). No dump nor objective table of the reference carries a map for them. NPC 813 only exists as a model (question 3379, no answers) and in no cell of the reference: its only sheet is under «untested» and no map places it. NPC 488 (quest 3) has no map nor initial question in the package (the reference's model carries `-1`). The generics 35, 39 and 41 (quest 4), 32, 148 and 315 (quest 3) have only text, and the reference does nothing for them (the scripts of NPCs 449 and 457 only carry the mark "linked to quest"). The names of the four places of quest 4 (objectives 36, 37, 38 and 40) are also only text.

**Done (documented stand-ins, spec 41 §26).**
- `quests.rs`: 127 = the 44 maps of subarea 97 (forest) with an exit; 128 and 132 = the 11 maps of the mines (subarea 96); 129 = maps 7432, 7433, 7448, 7449, 7464 and 7612 (southeast of the city); 2 (quest 3) = map 7396 of NPC 449; 36, 37, 38 and 40 (quest 4) = maps 7410, 7412, 7395 and the zaap map 7411; the generics 35, 41 and 39 = open the dialogue with NPCs 502, 457 and 464; 32 (quest 3) = open the dialogue with 449. Engine test `the_text_only_objectives_of_quests_3_4_and_24_read_their_stand_ins`.
- `npcs.rs`: table of substitute NPCs (`STAND_INS`): NPC 813 is on cell 371 of map 7429, beside 811 who starts quest 152, and only enters when the package's table does not place it anywhere (`with_stand_ins`, on in the server and in the binary only when there is an NPC table). Engine test `stand_in_npcs_are_placed_only_when_the_table_has_no_such_model`.

**Quests that now start and close by sockets** (in addition to those already listed up to T241):
- **24** (`character_plays_quest_24_to_the_end_over_sockets`, 17 s): starts with the real answers 1638 and 1639 (`M24`) of NPC 454 on 7553; the talk with 455 and the delivery of 2 of item 6818 (rule of NPC 454; items in the backpack) pay 1500 XP and 500 kamas; the talk with 454 marks objective 131 in the same opening, the three paths pay 1500 XP and 250 kamas, the next map of the mines (132) with a group of one monster 470 written into the test (monster 470 is in no group of the package) pays 4000 XP, and the last talk pays 5000 XP and ends (056).
- **152** (test `character_plays_quest_152_first_step_over_sockets`, 20 s, now plays step 281): after the three fights, back on map 7429, the talk with NPC 813 (question 3379) pays 10000 XP and ends the quest.
- **4** (`character_plays_quest_4_to_the_end_over_sockets`, 14 s): starts with the real answers 1602 and 1724 (`M4`); delivery of item 6765 (rule of 457; 1220 XP), dialogue with 502 (1220 XP), the four maps and the dialogue with 457 (1500 XP) and the dialogue with 464 (3060 XP, ends).
- **3, partial** (`character_plays_quest_3_up_to_the_talk_of_npc_488_over_sockets`, 13 s): starts with the real answer 1637 (`M3`), completes steps 2, 3 and 4 (3000, 6000, 6500 XP and 500 kamas) and stops at step 5.

**Still blocked, and why.** **3**: step 5 asks for the talk with NPC 488, which has no map nor question in the package (placing one would be inventing the question's text), and step 32 asks for the generics 148 and 315 (sow and wait for growth, with no known action) and the fight with monster 482, which is in no group (it would make a fight test like the one for 24). The **11 of board 606** remain as in T241. This round's stand-ins (places of quest 4's walk, quest 24's path, generics by opening a dialogue) are estimates and are replaced when a source exists.

## T243 (board 606: six of the eleven quests played end to end by sockets)

**Finding.** The premise "the 11 of board 606 remain blocked" was out of date. In the reference (dirty room, read only) the board is NPC 606 (map 7601, question 2450) plus the plates on map 7460, interactive objects with no skill: finishing the walk on the cell opens the document (`dCK`), the document's link sends `GA034<quest>` and the quest starts only if the document lists it and the minimum level holds. All of this was already ported since T171 (`documentos.txt`, `DocumentOpen`, `DocumentQuest`, `DocumentClose`) and the trophy delivery since T164 (`roteiros-npc.txt`, step `ask:...:held`); the conditions since T217. The engine has a session test for the eleven (`the_wanted_board_of_606_starts_takes_the_trophy_and_pays_each_of_the_eleven_quests`) and the socket ones were only 34 and 30 (plus the refusal of 118 by level). No engine change was needed.

**Done.** The test helper `wanted_at_606` gained the pair (monster, level): the wanted one beats the level 80 character that casts only spell 141, so the stronger ones use the mounted character as player (`real_leveled_session`, level 200). Real steps: real exits and grades from 7411 to 7601, a forced fight against the wanted one (the only stand-in, because no package group carries it and the trophy drop is action 4), the trophy from the drop, reading the plate on 7460 with the link that starts the quest (`Im054`), question 2450 only with the trophy's answer in the bag, the delivery, the payment in kamas (no experience) and the end of the quest (055, 056, 045). New tests, 13 to 17 s each: 115 (monster 550, answer 2550, trophy 7351, 6000 kamas, plate 299), 33 (464, 2112, 6874, 33600, plate 179), 32 (481, 2111, 6873, 19200, plate 150) and 35 (462, 2114, 6876, 32000, plate 180).

**Board quests that now start and close by sockets:** 34, 30, 115, 33, 32 and 35 (six of eleven).

**Still blocked.** 119 (monster 446): the wanted one beats even the level 200 test character (the character dies in 25 s); a better fight player is needed, not an engine change. 117, 116, 29 and 118 (monsters 554, 552, 555 and 459 to 464 depending on the order, levels 50, 61, 81 and 91) were not tried and must pass level 80 and the wanted one's strength; their engine is covered by the session test. The trophy drop is still not drawn (action 4), and the wanted one's group does not exist in the package.

## T244 (the wanted ones of board 606 exist in the world; the eleven board quests played end to end by sockets)

**Finding (dirty room, read only).** There is no appearance rule for the wanted ones: no random or fixed group of the maps table nor of `mobgroups_fix` carries monsters 463, 460, 550, 464, 481, 462, 554, 552, 555, 459 and 446, and no script makes them appear (the board's script only creates the eleven quests and changes the guard's talk). The NPC models 510 to 516 and 685 to 689 are only the faces on the posters. The trophy, on the other hand, is already a real rule: the action 4 drop line with the condition `QE=<quest>` gives it with no draw at the end of a won fight, while the quest was never held or is already finished (the drop holds before reading the plate, not with the quest open); the reference reads it later in the equipment's roleplay space (`gearAt`), here it stays in the bag. The appearance code and the end-of-fight code were already ported (`items_for` with `quest_holds`); what was missing was a wanted one to fight.

**Done.** `monsters.rs`: table of stand-ins `WANTED_STAND_INS` (monster, map, cell) and `Table::with_wanted_stand_ins`, linked to `Table::load`: each wanted one that no table group carries (and that has a grade 1 sheet) gets a fixed group of one monster, of grade 1, on an Astrub field map (463 on 7444, 460 on 7445, 550 on 7461, 464 on 7463, 481 on 7457, 462 on 7458, 554 on 7609, 552 on 7610, 555 on 7608, 459 on 7474 and 446 on 7464), on a free cell the character reaches from the map's entry, and returns 600 s after being beaten (`WANTED_RESPAWN_MS`). As the game's rule says a map with a fixed group loses its random groups, the wanted one stands alone on the map. Engine tests: `a_wanted_monster_in_no_group_stands_alone_on_its_map_and_comes_back` and `a_wanted_monster_already_in_a_group_or_with_no_sheet_gets_no_stand_in`. Stand-ins (spec 41 §26): maps, cells and return time (the reference does not give them); grade 1 (the five grades have the same sheet).

**Socket tests.** `wanted_at_606` no longer forces the fight: the character walks the real exits from 7411 to the wanted one's map, beats the group, the trophy falls from the action 4 drop, reads the plate on 7460 (the quest starts), goes to guard 606 and delivers. It gains the third number of `(wanted one, level, group)`: a character alone (level 80 with spell 141, or level 200 mounted as player) beats 463, 460, 550, 464, 481, 462 and 554; the wanted ones 552, 459, 555 and 446 resist one (life left: 776 of 800, 778 of 3000, 519 of 1000 and 1438 of 2000 when the character falls) and are beaten by a group of four level 200 characters (`fight_group_together`; the leader alone follows to the guard; a fallen companion counts as a winner if someone is still standing, as in the reference).

**Board quests that now start and close by sockets:** all eleven (34, 30, 115, 33, 32, 35, 117, 116, 29, 118 and 119), each in 13 to 26 s, all without `#[ignore]`.

**Still stand-ins.** Where the wanted ones live and when they return; the fight against 552, 459, 555 and 446 by a group of four, not one character alone (a better fight player or better spells would solve it, not the engine); the trophy in the bag and not in the equipment's roleplay space.

## T245 (quest 3 of Astrub played end to end by sockets)

**Finding (dirty room and package, read only, again).** NPC 488 (step 5 of quest 3 asks for the talk with him) only appears in the package as the target of objective 26: no line of `npcs.txt` places it on a map (the line starting with 488 is map 488's, another model), there is no `N488` in `dialogos.txt` (the only occurrence is a loose number in a question of another zone) and no script cites him. Generic objectives 148 and 315 (step 32: sow and wait for growth) are only text in the reference, with no action nor map; monster 482 has a grade 1 sheet but no group, fixed or random, carries it (the same finding as T244 for the wanted ones). None of this changed since T242.

**Done (documented stand-ins, spec 41 §26).**
- `npcs.rs`: NPC 488 enters the `STAND_INS` table on map 2060 (cell 198), a field on the path that the same step asks up to the prison (the map has no other NPC; the actor is -1). It only enters when the package does not place him anywhere.
- `dialogs.rs`: `STAND_IN_DIALOGS` and `Dialogs::with_stand_ins`: model 488 gains question 90488, with no answer nor condition (it only opens the dialogue, which is enough to mark the talk). Linked on the server and in the binary only when there is a dialogue table, as for the NPCs. Engine test `the_stand_in_dialog_opens_for_a_model_with_no_question_and_leaves_a_real_one`.
- `quests.rs`: 148 and 315 = open the dialogue with NPC 449 (the talk that comes right after the step 5 delivery, which marks both in the same opening); engine test `the_text_only_objectives_of_quests_3_4_and_24_read_their_stand_ins` extended.
- `monsters.rs`: monster 482 enters `WANTED_STAND_INS` (now 12 lines) as a fixed group of one monster of grade 1 on map 7402 (an Astrub field the character already crosses in step 4, cell 397), with the same 600 s return. Engine test `the_monster_of_quest_3_step_32_stands_alone_on_its_fields_map`.

**Quest 3 by sockets, start to end** (`character_plays_quest_3_to_the_end_over_sockets`, 17 s, without `#[ignore]`; replaces the test that stopped at step 5): starts with the real answer 1637 (`M3`); steps 2, 3 and 4 as in T242 (3000, 6000 and 6500 XP plus 500 kamas); step 5: talk with 488 on 2060, the real walk of 24 map changes to the prison (area 3, objective 284, is only marked at 1048), back to 7396 and the delivery of item 6864 to 449 (12500 XP); step 32: objectives 148, 315 and 314 are marked in the delivery itself, the level 120 character beats monster 482 alone on 7402 and the quest pays 15000 XP and 2500 kamas and ends (056). Real steps: start by the dialogue table, real exits and grades, notices 054, 055, 056, 08, 045, 022. Test stand-ins: the delivery rules of NPC 449 and items 306 and 6864 in the bag.

**Astrub quests that now really start and close by sockets:** quest 3 joins those of T241 to T244. **Still stand-ins:** the map and question of NPC 488, what completes 148 and 315 (no seed nor growth exists in the server), the map, cell and return of monster 482. In Astrub no quest remains blocked in the rounds T241 to T245; what remains are the stand-ins listed in them.

## T246 (the other dungeons with a buyable key played by sockets; the hole in 777 was NPC 778, not the chain of rooms)

**Finding for 777.** The table's chain "stopping at room 9525" was not a fault of the room importer: 9525 is a passage room, and the continuation comes from the exits by cell (cell 67 leads to room 9527, the other cells lead to 9526, which goes back), which the exit table already carries. The real hole was NPC 778 of room 9527: its script is of flat form (no maps table) and builds the answers with `table.insert`, a form that no converter read, so the package had no rule for him. The dirty room's converter (`gerar_roteiros_masmorra.py`) gained the branch `converte_guarda_plano_de_chave` (test `test_guarda_plano_de_chave_oferece_duas_salas_com_a_chave_e_a_terceira_sem_ela`): key 8142 opens one of two rooms (9528 and 9529), the answer 2800 without the key leads to room 9530; the key ring branch stays out, as with the other guards. The regenerated `roteiros-masmorra.txt` table (five new rules, 292 to 297 lines) was installed in the package. In Rust, engine test `a_gate_with_two_key_rooms_and_a_keyless_way_picks_by_the_key_held` fixes the choice of rules by the key in the bag.

**Helper and tests.** The test for 780 became `play_dungeon_over_sockets` (key bought from NPC 786, entry with the guardian's own question when there is one, room stages, walks by the real exits and NPC answer stages, and exit); 780 repeats the 7 of 7 of T240. The walk to the guardian does not fight groups of more than three times the group's size (waits for them to leave and goes around the blocked exit). New tests, all `#[ignore]`: 775, 772, 781 and 777, with the `PARTY_STATE` store of T239 and the group size given by the starting cells (`posicoes-luta.txt`).

| dungeon | key (price) | group | fight rooms | result |
|---|---|---|---|---|
| 775 | 8135 (NPC 786) | 8 | 8 | **8 of 8**, end in room 9767 cell 403; 6 to 8 alive of 8 |
| 777 | 7918 (NPC 786) | 8 | 7 (room 9525 is only a passage) | **7 of 7**, by answer 2800 of NPC 778, exit on map 524 cell 360; 8 of 8 alive |
| 781 | 8139 (NPC 786) | 8 | 7 | 6 of 7 (rooms 9775, 9778 to 9782 won); **lost at 9784 (boss)**: 60 rounds, monsters' life left 2577, 0 of 8 alive |
| 772 | 7927 (1000 kamas) | 2 | 9 | 3 of 9; **lost at 9583**: 49 rounds, life left 1784, 1 of 2 alive |
Test times: 775, 40 s; 777, 38 s; 781, 48 s; 772, 26 s (`--release` build).

**Missing.** (i) 781 and 772: the saved level 40 group loses the boss of 781 and room 9583 of 772; 772 only accepts two characters in room 9586 (two starting cells), which is why it is the hardest. (ii) 777 by the other route (key 8142, rooms 9528 and 9529) and 778 with the key ring. (iii) 798 (key with no source in the package) and 797 (no route).

## T247 (room 9784 of 781 won: the test player did not know the summons' resistances; 772 stays lost at 9583)

**1. Check against the reference (read only, of behaviour).** The sheets of the boss (monster 797: life 1500 to 1900, 8 AP, 3 MP, resistances of 20 to 24 %), of monsters 194, 198, 240, 241 and 795 and of spells 786 to 790 and 368 in the package match those of the reference. The reference's AI 3 (monsters 795 and 797) attacks and then **flees** (`moveFarIfPossible` in the movement turn); the Rust server already does the same (spec 44), and the boss indeed runs around the room. Spell 790 summons a creature 798 per cast (the five lines 181 are grades 1 to 5), of 150 life; **each grade of 798 is immune (100 %) to one element** (grade 1 earth, 2 fire, 3 water, 4 air, 5 neutral) and monsters 194, 198, 240 and 241 are too (100 % to one element, -50 % to the opposite). There is no server error.

**2. The cause of the defeat was in the test player.** The characters are earth (141 is earth, 143 is neutral, range 1). The player read the resistances only from the map's actor lines (`note_monsters`, type -2); the summons arrive on the summoner's action 181 and never entered the table, so the player took the summons' resistances as zero and cast 141 without stopping at the three grade 1 summons (immune to earth), 0 life taken (59 casts in a row in rounds 21 to 50 of the log), until the 8 died with 2577 of the monsters' life left. Corrections, only in `crates/server/tests/incarnam_birth.rs`: (a) `note_monsters` also reads action 181 (fields: summoner, cell with sign, 1, 0, id, monster, -2, appearance, grade); (b) a cast that takes 0 life is no longer chosen (`usable`); (c) whoever cannot hurt an enemy (no spell takes life from it) is not the group's common target nor the walk's target while there is an enemy that can be hurt.

**3. Result for 781** (group of eight from `chain-fed.redb`, level 41 to 42, `JITTER` 0 to 7): **8 of 8 dungeons complete**, 7 of 7 rooms, exit on map 1298 cell 148; room 9784 in 35 to 82 rounds (53 without variation), 7 to 8 of 8 alive. Room 9784 alone (saved state, 8 of 8 alive, 53 rounds) confirms it. The `server` crate's suite (104 tests) passes.

**4. 772 stays lost at 9583** (3 of 9 rooms; 0 of 4 runs with `JITTER` 0 to 3; life left 1747 to 1794, 0 to 1 of 2 alive). The two starting cells of 9586 are correct: the map's places field in the reference's maps table carries 2 cells for team 0 and 8 for team 1 (package data equal to the reference's), so the room requires a group of 2. The cause of the loss is the AP and MP block: monsters 293 (spells 206 and 470, effect 101 with 1 to 2 AP for 1 to 4 turns) leave the two characters with 0 to 1 AP and 0 MP for dozens of turns, and they take only 20 to 30 life per cast; the variables `NO_RETREAT`, `RETREAT_SURVIVE` and `NO_LIFE_RECAST` do not change the result at 9583 (the last one makes it worse at 9578). A group of 3 does not reach the dungeon: the walk from the entry meets a group of 8 on map 2060 (limit of 3 times the group) and loses.

**5. Missing.** 772: characters of higher level (the climb with a resume point of two characters) or equipment with AP and MP dodge; the kamas (about 600,000 each) were already almost all spent on the capes. The other dungeons of T246 (775, 777, 780) were not redone with the new player.

## T248 (772 with two characters: wisdom wins room 9583; the climb stopped early)

**Finding.** The monsters 293 cast spell 470 (loss of 1 to 2 AP for 4 turns, across the whole map, wait of 5 turns); the chance of losing each point is (total AP / maximum AP) × the caster's dodge / the target's dodge × 50 %. With wisdom 4 the target's dodge is 1 and the loss is certain (start-of-turn AP 2 to 3 of 6). No object in the package gives AP or MP dodge; there are only capes with +1 AP or +1 MP (the +1 AP one in place of cape 958 is worse: 0 of 9 rooms). NPC 794 (hat +1 AP, level 45) is not in the world.

**Experiment** (state with points returned, as in T229, not the playable path; level 48 given in the lines; characters 2 and 3, all of class 8): base wisdom 0, 30, 45: 3 of 9 rooms (9583 lost, 1789 to 1904 life left); **55, 60, 65: 6 of 9 rooms, 9583 won**, 9586 lost with 756, 891 and 585 life left; 75 and 100: worse (strength too low). Going up a level without changing the build (level 48): 9583 lost with 1870.

**Tools** (only `incarnam_birth.rs`): `PARTY_PICK` (characters by number), `PARTY_WISDOM` (points first in wisdom), `PARTY_PLAN` (level of the build plan), the player's threat counts the AP loss (`AP_WORTH`), and the experiment test `saved_party_is_given_the_experience_of_a_level_for_a_trial`. The climb of the pair with wisdom 60 yielded about 760 experience per second (level 41 in about 5 min); it was stopped at level 41 by priority order.

**Missing.** Winning 9586 and rooms 9587, 9588 and 9580; climbing the pair for real (level 45 to 48) with the wisdom build from the start.

## 8. The 26 dungeons proven by data (T267, 18/12/2026)

**What the server serves.** Each of the 26 `E` lines of `masmorras.txt` (guardian by NPC model) opens a dungeon: the entry rule of §2 (key, key ring, direct form or with an opening), the chain of rooms of §3 (`S` and `R`, fixed group per room in `grupos-fixos.txt`), the return of whoever loses from §4 (common fight rule) and the exit by the exit maps, by the cells with a script and by the talks of `roteiros-masmorra.txt`.

**The proof (no socket, no fight).** The test `the_real_pack_serves_each_dungeon_from_the_door_to_the_way_out` (`crates/game-server/src/dungeons.rs`, runs with `DOFUS_RETRO_DADOS`; without the package it exits silently) checks, per guardian: the guardian is on a map; the key is an item of the catalogue; the talk opens (direct form, script or start of dialogue); the arrival map and cell exist in the grid; every map reachable inside the dungeon (victories, exits, cells that teleport, talks that teleport; the set of rooms comes from `mapas-masmorra.txt`) that is a room has a fixed group whose cell is in the grid and whose monsters have a sheet in at least one grade; each victory destination is a package map with the cell in the grid; each `R` rule fires with some group of the room; and the dungeon has an exit (some map of the chain leads outside). Result: 26 of 26 doors and 198 rooms with a group.

**`R` rules per defeated monster (new).** The 16-room dungeon whose script chooses the path by the defeated monster (one monster leads down, another to the right, the boss to the treasure room) has no `S` destination per room. The importer reads the rooms table (`down`, `right`), the three models (`downMobId`, `rightMobId`, `bossMobId`), the boss's destination and the amount of each model in the group list that contains it, and writes three lines `R<map>:<monster>:<amount>:<map>:<cell>` per room (48 lines). The server already applied `R` (T223): with exactly that amount of the model defeated, the winners go to the destination. The NPC placed inside the rooms gains, in the converter, the question's opening and an answer that only closes (the hint depends on where the boss is, a state the server does not have), and the treasure room's NPC gives the item and leads to the entry.

**Exit talks (converter, dirty room).** `gerar_roteiros_masmorra.py` now reads the flat talks of the exit NPCs (branches `answer == N` with a question, item and teleport, including chained questions and two answers in the same branch) and those given by `p:mapID()`. Learning a spell or a gesture does not exist in the server: the branch holds without that step (whoever already knows the spell does not exist in the package, the branch of whoever does not know it holds). The package's `roteiros-masmorra.txt`, which came from a version of the converter outside the repository, with a `spell:` state that the server refuses on loading, was replaced by the converter's output (copy `.bak-t267`).

**Monster sheets.** 85 grade sheets and 5 models that the importer generates and the package did not have were added (monster 607 was of a room of the dungeon of guardian 706 and had no sheet at any grade).

**Gaps that the test freezes by number (state after T295, §9).** P-M7: 1162 (the treasure room has only one NPC who speaks; the reference does not take the player anywhere), the only dungeon with no exit, and 707 with no room; the other three exits (758, 783, 797) and the drawn boss of 774 (P-M8) closed in §9.

## 9. The rest of the dungeons (T295, 18/12/2026)

**Result.** 26 of 26 dungeons served by the data test (`the_real_pack_serves_each_dungeon_from_the_door_to_the_way_out`, 212 rooms with a group): the door, the chain of rooms, the destination of each victory and the exit. 707 is door and first map (the reference lists no rooms for it) and 1162 ends in a room where the only NPC only speaks (the reference does not move the player; the test lists it in `NO_WAY_OUT_IN_REFERENCE`, the only one).

**The boss of 774 (P-M8, closed).** The dungeon's script puts the boss's group in a room drawn from the list of 16 when the server starts and again every time a fight against him begins. In the package: the converter (`gerar_tabelas_dados.py`, table `masmorras`) writes the record `B<monster,grade,grade|...>:<room>,<room>...` (the members of the boss's group and the rooms of the list, in the script's order; at most one per file) and the 48 `R` lines per room (down, right, boss) that used to come from a version of the converter outside the repository. On the server: the boss is a fixed group **dormant** (cell `-3`, `monsters::BOSS_CELL`) in each room of the list, the last of the room's fixed ones and taking no place from the drawn groups, like the group of the bandits (`-2`); the state `dungeons::RoamingBoss` wakes him in a drawn room (`mix(count of draws)` by the list, the same sequence in every match) on the first turn of the clock and, afterwards, **as soon as the fight against him is won** (the reference places him again when the fight against him begins; here the next one is born at the end of the won fight, so that the boss never exists twice if the group loses and returns to the room). No boss with a fight under way leaves the room. The group's cell is drawn among the free ones at the moment (`respawn_cell`). The NPC's hint inside the rooms (where the boss is) depends on the room where the boss is: the boss's room is already in `Presence::boss` (`active()`), and the hint's question is now linked to the NPC, showing the boss's room dialogue with answer 7655 to close.

**The exits (P-M7, three of the four closed).** The converter (`gerar_roteiros_masmorra.py`, function `conversas_lidas`) takes the talks that the scripts write with item and room conditions, read one by one (behaviour only): 760 (the exit of the four-brooch dungeon asks for the four brooches and the key, spends the five and gives item 8072) and 759 (the gate of the boss's room, which only opens with the four brooches); 783 (the labyrinth's entry asks for the labyrinth key without spending it, the slab room, the 24 rooms of the labyrinth, the central room with the relics, the labyrinth's exit and the dungeon's, which spends key 8307); 797 (the entry with the opening question, which had no talk at all in the dialogue table, the slab room that only opens standing on cell 142, and the second dungeon's entry with key 8436); and 1277 (the farewell of 1162, which only speaks). The key ring branch of these talks stays out: the rule format has no key-ring state; the real key counts (the rule of §2 still holds at the common entry).

**Cell state (`cell:N`).** New in the rule format (`scripts::State::OnCell`, read from the character's live place like `map:`): the slab room of 797 only speaks to whoever is on cell 142. The reference also asks for the character's direction (7); the server does not keep the direction, so the cell is enough (stand-in written here).

**P-M1 to P-M6, one by one.**

- **P-M1 (closed).** Every guardian of form with an opening (772, 797) speaks on each map where he is: by a map rule (`map:` in the state, answer 0) or by the dialogue table. The test checks this map by map; 797 had no talk on map 9127, and now has one (the opening question, then the dungeon's one with the key's answer only for whoever carries it).
- **P-M2 (already closed, T184).** Doors and levers: `portas.txt` and the machine in `doors.rs`.
- **P-M3 (closed by what the reference does).** The transformation rooms of 797 and of 748 carry in the script the transformation note as pending: the reference only teleports, without transforming nor restoring the character; the Rust server does the same (teleport rules). The teleports that only check the item (the labyrinth of 783) do not spend the key: the new rules have no `take`.
- **P-M4 (closed, T186) and the map restart.** The return time comes from the dump; the reference has no hook that restarts the dungeon map when everyone leaves, so the server does not either.
- **P-M5 (closed by what the reference does).** The current scripts send no "no key" nor "wrong map" message: the answer is just not offered (or the talk ends). The new rules do it this way.
- **P-M6 (closed).** The converter reads the files in name order and the map that two scripts give as a room keeps the last one's, with a warning (DragonPig on 8545, OtomaiArk and TynrilLab on 11235); the server refuses a table with a repeated room, so the result is the same every time.

**Lost rooms.** 781 was won whole in T247 (8 of 8 dungeons complete by socket; room 9784 was the test player's). 772 stays lost at room 9583 for the group of two that the test assembles (wisdom, T248): it is game balance, not a missing rule, and it is left for the playing phase (pending list of `PORTE.md`).

**Data.** `roteiros-masmorra.txt` went from 383 to 483 lines and `masmorras.txt` from 392 to 393 (no line lost; copies `.bak-t295` in the package).

## T304 (the stand-ins 1 to 6 of quests checked against the reference)

Each stand-in in list (b) 1 to 6 of `PORTE.md` was looked for in the dump's tables (`quest_objective`, `npcs`, `npc_template`) and in all of the reference's data scripts (maps, NPCs, quests, the wanted board). Result, item by item:

1. **NPC 813 and the wanted ones' groups: no data.** The dump does not place 813 (nor 488) on any map and no map script lists him; his script is in a folder of untested scripts, with no position. The twelve monsters of the board also have no position: the board only trades the trophy for a reward (the character wears the trophy in the disguise slot and answers guard 606). They remain as marked stand-ins (`STAND_INS`, `WANTED_STAND_INS`).
2. **Discover a map: only two objectives have a map in the reference, and both are already on the server.** 264 (quest 45, map 7571) and 750 (quest 173, map 10307, in the package as a coordinate). The other type-4 objectives only carry a place name in the dump; with no data, they stay as stand-ins.
3. **NPC of the generic objectives: no data.** The dump carries the 748 type-0 objectives with no NPC, item, monster or condition; the data scripts only fulfil objectives of the Incarnam quests, 43, 45, 230 and the board (already translated by the script converter, which marks these objectives as scripted). Objective 940 (quest 230) is fulfilled by a script of NPC 928 (answer 3610 after a questionnaire with sex, emote and carried weight) outside the converter's primitives; it is postponed, with the stand-in.
4. **Duel (104, 105): the reference has no condition.** The duel objective's class has no parameter (the script's comment asks what it would be) and no hook checks it; it stays "any duel won".
5. **Escort.** The destination now comes from the dump: the converter `gerar_missoes.py` writes `O<objective>:escort:<x>:<y>` with the coordinate that the table keeps in the description of the type-10 objective (14 of 16; the two with no coordinate, 208 and 339, come out as `later:10`), and `parse_table` reads the line directly, with no dependence on the language hint (which stays only as a reserve). Test: `an_escort_with_a_coordinate_in_the_table_needs_no_language_hint`. The escorted one has no NPC in the data (the type-10 NPC column is 0); in the board's quests the reference represents him by the worn trophy. The reserve appearance is still marked.
6. **Test rules `avail:<n>`: no source.** The hand-written rules that start quests 7, 8, 12, 15, 16, 20, 21, 25, 27, 37, 38, 39, 147 to 150 and 493 repeat what the reference does not define (`quest.npc` and `condition` empty, no answer carries `M`); those of the Incarnam NPCs repeat the generated scripts. Changing the socket tests' rules requires running them, which the port does not do now (PENDENTES-DE-JOGO).

**Package.** Regenerate `missoes.txt` (without deleting the copy): `python3 ~/Documents/dev/dofus-codigo/dofus-retro-descompilado/ferramentas/servidor/gerar_missoes.py --saida ~/DofusDados/servidor/missoes.txt`. Until it is regenerated, the server uses the language hint, as before.

## 10. The 14 dungeons with no list keeper (21/12/2026)

Wabbit, Castelo do Wa Wabbit, Ratos do Castelo de Amakna, Dreggon, Tynril, Otomai, Gruta Hesque, Goulet do Rasboul,
Kimbo, Koolich, Blop Real and the three of Nowel have no `E` record in `masmorras.txt`: their door is an NPC's own
talk (Lua scripts with answers built by item, worn set or cell and direction) or a map cell
that asks for keys. The rooms (`S`) were already in the package; the entry was missing.

1. **NPC rules** (`roteiros-masmorra.txt`, +84 lines, generator `gerar_entradas_masmorra.py`): 943, 942, 945, 946
   and 941 (the key's answer only with the key; the entry does not spend it; the guardian of the treasure room spends it, gives the
   items and leads back), 754 (cell 213, spends key 7908), 1034 on 11891 (spends 9254), 818 on 9638 (spends 8476 and
   8477), 147 (helmet 969, cape 971 and staff 970 worn: new state `wear:<model>`) and 795 (9946: 4613 free,
   4614 with 9460, 4615 with 9459; and the talk of 9468/9979).
2. **Cells** (`acoes-celula.txt`, +3 lines): 822:356 leads to 1767:394 with 961, 962 and 963 (does not spend); 9788:110 and 125
   lead to 10098 with 8342 and 8343 (spends both). New effects: `need:<model>` (without the item the action does not run) and
   `take:<model>:<n>` (without the amount the action does not run).
3. **The server now reads `acoes-celula.txt`** (before, only a test read it): 86 of the 1,003 cells were not in
   `saidas.txt` and never ran. The map's exit is still decided before the cell's action.

**Deliberate deviations.** Otomai and Gruta Hesque send to 10360:364 in the Lua (the Incarnam dungeon, a copy error);
the destination of action 15 in the dump stands (11067:245 and 10814:436). The key ring stays out. Koolich's guardian also asks for
direction 5, which the server does not keep (§9).

**Tests.** `the_real_pack_opens_the_fourteen_dungeons_without_a_keeper_record` (real package: each door leads to the
first room), `a_door_with_keys_lets_in_only_who_holds_them_and_takes_them` and
`a_wear_rule_holds_only_for_an_item_the_character_wears`.
