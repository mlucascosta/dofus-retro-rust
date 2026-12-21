# 31. Tutorial: the new character's path in Incarnam

Goal: play, through the Rust client against the Rust server, the path that a newly created character takes in the reference game, and record each difference.

Only numbers (map, cell, NPC, quest, objective, monster, item) and the behavior described in our own words belong here.

## 1. What the reference calls the tutorial

- **There is no separate guided tutorial.** The start of the game is the quest chain of the starting island; the "tutorial" is following that chain.
- The scenery package (`TC<id>|<data>` from the server; `TV<0|1>|<casa>|<direção>` from the client) exists, but in the game it is only used in minigames (dungeon chests, dice). The scenery table of the database stores minigames (staged fights), not the start of the character. It stays outside this script and gets its own item.

## 2. Where the character is born

- When the character is created, the server puts it on the map of the class statue, in a cell fixed per class (the local configuration does not force another map).
- Test class of the script: **8** (melee warrior). It is born on map **10294**, cell **309**.
- On that map there is a guide NPC (**875**, cell 461). Dialogue: question 3766 with two answers; 3397 closes, 7659 takes the character to map 6825, cell 252.
- A map exit cell (405) teleports to 10327, cell 349.
- The test character name is neutral and changes in each run. It never uses the account name.

## 3. The quest chain (script order)

| Step | Quest | NPC (map, cell) | What it asks | Reward |
|---|---|---|---|---|
| 1 | 172 | 843 (10295, 427) | Dialogue per class (class 8: question 3540, answer 3135, then 3557 → 3120 accepts). Defeat **alone** 1 monster of the class model (class 8: 973). Return and talk to 843 (objective 713). | 105 XP |
| 2 | 173 | 846 (10290, 169) | 3567 → 3150 → 3568 → 3152 → 3569 → 3154 accepts. Deliver 3 of item 384. Then discover map 10307. | 120 XP + 150 kamas; 25 XP |
| 3 | 174 | 847 (10307, 294) | Defeat alone 1 of each: 976, 974, 971, 980. | 370 XP + item 8536 |
| 4 | 179 | 855 (10307, 251) | Talk, in order, with 860, 861 (10281, 401), 862 (10341, 52) and return to 855. | 230 XP |
| 5 | 180 | 855 | Requires quest 179 finished. Talk with 858 (10286, 269), 859 and 848 (10302, 220); then again with 855. | 150 XP + item 8535 |
| 6 | 181 | 856 (10295, 214) | Talk with 857; deliver 1 of item 8528 to 858. | 50 XP; 75 kamas |
| 7 | 182 | — | Requires 181. Deliver 1 of item 8529 to 859. | 150 XP |
| 8 | 183 | 868 (10337, 225) | Talk with 868. | — |
| 9 | 184 | 869 (10282, 433) | Deliver 6 of item 289 and 6 of item 421 (gathering). | 250 XP + 2× item 6897 + item 8537 |
| 10 | 185 | 870 (10258, 271) | Deliver 4 of item 311. | 75 XP + 25 kamas |
| 11 | 188 | 876 (10331, 236) | Defeat alone 1 of model 999. | 25 XP |
| 12 | 193 | 884 (10332, 387) | Step 365, question 3813. Defeat alone 1 of model 984 (objective 793) and talk again with 884 (objective 794). No requirement of another quest. | 55 XP + 1× item 8545 (the key to the first dungeon, spec 50 §2) |

After the eleven quests of the table above, the character can play quest 193 to the end: it accepts at 884, defeats 984 alone and returns to 884, receives key 8545 from the reward and enters the first room of the dungeon (map 10360) through guardian 886; the key is spent.

The first quest of the chain that delivers an item is 174 (quests 172 and 173 give only experience and kamas). The reward item is model 8536, quantity 1. The data package line of the model is `8536:10:1:1:1:3:e1#1#0#0#0d0+1` (model 8536, type 10; in `itens.txt` of the data pack's server folder). The package has no quest reward file: the reward (370 XP + item 8536) comes from the table above. When 174 is concluded the bag holds `(8536, 1)` (`Im021`). Model 8536 is wearable: the fifth field of the line is the list of accepted positions (`3`, the belt; spec 48 §1) and the level is 1, with no condition (spec 48 §2). Effect `e1` (id 0xe1 = 225) is not among the effects that give stats (spec 48 §1: 110, 111, 115, 117 to 119, 123 to 126, 128, 174, 176), so `OM<objeto>|3` is accepted (`OM` and then `As`), but the `As` sheet does not change: the bonus of the reward of 174 is zero for the sheet.

NPCs 857, 859 and 860 are not in the list of Incarnam maps of the script; their map is read from the database at the step that reaches them.

A newborn character of the test class chains the first eight links of the table in one session: quests 172, 173, 174, 179, 180, 181 and 182, and then 183, which starts at 868 (question 3706, answer 3248) and concludes when 868 is spoken to again (`Im056`), paying 20 experience (`Im08`). No progress is forced (§11, §13 to §18).

NPC 810 (quest 151) runs the package script with no rule written by hand: question 3353 shows answers 2987 (`M151`, starts the quest) and 2988, and the second opening of the dialogue marks conversation 569 (spec 50).

### Fight data of the script

The fights of the quest chain use the monster sheets and the class spell of the test class. Each row below is the data of the table, grade 1, as it is read from the package. The monsters of these fights have AI 1, taken from the model (spec 44 §1): their line in `monstros.txt` carries 1 in the ninth field. The class 8 spell is 143 (`feiticos-classe.txt` `8:143:1:1`; `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1`: 4 AP, range 1, 1 to 2 neutral damage).

| Monster (quest) | `monstros.txt` | `monstros-fichas.txt` | `feiticos.txt` | Group line (`grupos-mapas.txt`) |
|---|---|---|---|---|
| 976 (174, map 10338) | `976:1:1567:100:-1:-1:-1:5:1` | `976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1` (life 25, 4 AP, 2 MP) | `212:1:3:1:5:1:101,1,-1\|96,1,2`; `213:1:3:1:1:1:97,2,4` | starts `10338:3:1:0:5:` and lists `976,1` (no `@casa`) |
| 974 (174, map 10288) | `974:1:1572:100:-1:-1:-1:1:1` | `974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1` (life 10, 3 AP, 5 MP) | `325:1:3:1:1:1:97,1,5` | `10288:3:1:0:5:982,1\|972,1\|974,1\|973,1` |
| 971 (174, map 10277) | `971:1:1566:100:-1:-1:-1:3:1` | `971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1` (life 20, 5 AP, 3 MP) | `247:1:3:1:1:1:97,1,4` | starts `10277:3:1:0:5:` and lists `971,1` (no `@casa`) |
| 980 (174, map 10303) | `980:1:1561:100:-1:-1:-1:4:1` | `980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1` (life 10, 4 AP, 3 MP) | `220:1:4:1:1:1:100,2,5\|101,1,-1\|127,1,-1`; `219:1:4:1:3:1:97,3,-1` | starts `10303:3:1:0:5:` and lists `980,1` (no `@casa`) |
| 999 (188, map 10327) | `999:1:1219:100:-1:-1:-1:1:1` | `999:1:1:10:0:0:0:0,0,0,0,0,0,0:` (life 10, no spell) | none | none: map 10327 has no line in `grupos-mapas.txt`; the cell is not from the table |
| 973 (172, map 10295) | `973:1:1571:100:-1:-1:-1:1:1` | `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1` (life 15, 4 AP, 2 MP) | `259:1:3:1:1:0:100,1,5` (attack, 1 to 5 damage; type 0 in `feiticos-tipos.txt`, spec 44 §28); spell 250 drains AP | `10295:3:1:0:5:974,1\|973,1\|972,1\|982,1` |
| 972 (map 10295) | `972:1:1570:100:-1:-1:-1:1:1` | `972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1` (life 15, 4 AP, 2 MP) | `249:1:4:1:2:1:101,1,-1`; `259` as above | `972,1` among the candidates of `10295` (no `@casa`) |
| 982 (map 10295) | `982:1:1564:100:-1:-1:-1:1:1` | `982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1` (life 10, 4 AP, 3 MP) | `213:1:3:1:1:1:97,2,4` | `982,1` among the candidates of `10295` (no `@casa`); `monstros-recompensas.txt` `982:1:50:50:70` |
| 984 (map 10286) | `984:1:1573:100:-1:-1:-1:10` (8 fields) | `984:1:10:80:6:4:35:2,2,-10,-10,2,32,32:202@1,253@1` (life 80, 6 AP, 4 MP) | `202:1:4:1:1:1:100,4,9`; `253:1:3:1:5:1:112,6,15` | `984,1` among the candidates of `10286` (no `@casa`); `monstros-recompensas.txt` `984:1:900:50:90` |

The AI of 984 is not set in this section: its line keeps the eight fields.

In each fight the character walks, on the fight grid, to the cell where the monster was placed, and casts the class spell until the monster falls. The monster's cell and life are not rewritten. The results are:

- 976, 974, 971 and 980 (quest 174): objectives 1741, 1742, 1743 and 1744 are done, one per fight; the other three of 174 remain open until their own fight.
- 999 (quest 188): objective 778, the only one of the stage, is done. The quest is concluded at the moment of victory (`Im056`) and pays 25 experience (`Im08`), without talking again with 876.
- 973 (quest 172): the monster takes its turn and casts 259 (1 to 5 damage) against the character, which walks up to it and knocks it down with 143. The rest of the quest is in §11.

The group fight of 174 is won against the four monsters together: each one takes its turn, and the low-level character survives the turns and knocks one down per turn. The fight of the group of map 10295 (§15) is the same kind of fight.

## 4. Protocol used in each step

- Create character: `AA` (already in the client). Enter: `AS`, `GC1`.
- Walk and change map: `GA001` with the path; map change through the exit cell, `GKK`, then `GDM`/`GDK` of the new map.
- Talk to NPC: `DC<id do ator no mapa>` → server answers `DCK<id>` and `DQ<pergunta>|<respostas>`; answer `DR<pergunta>|<resposta>`; close `DV`.
- Quests: `QL` lists; `QS<id>` steps; the server announces progress with information messages (`Im`) and sends the list when asked.
- Fight: the messages of specification 15 (`GA`, `GKK`, `GT`, `GE`).
- Gathering and delivery: specification 28 and the NPC's delivery dialogue.

## 5. Known blockers

- **Monsters do not appear** on the server when the loading of monster groups on the map is turned off. Steps 1, 3 and 11 depend on defeating monsters: while that holds, the script records "blocked by the server" and moves on to the next step that does not depend on a fight. The staged fight of map 10277 (specification 30) is the fight proof.
- Items to deliver (384, 289, 421, 311, 8528, 8529) come from monsters or gathering; without monsters, only gathering can supply them.

## 6. How the script records

- For each step: map and cell at the start, messages sent, messages received, messages the client did not understand (with a sample) and the result (done, blocked, failed).
- The visual client records one PNG frame per step in a screenshots folder, with the same drawing as the window, without opening a window.
- Differences from the reference are any message not understood, any dialogue that does not open, and any quest whose state does not appear in the quest window.

## 7. Recording without a window

- `client --headless SEG --enter --record PASTA [--every MS]`: runs the client without opening a window. `--enter` confirms the entry, the server and the character by itself (again every 3 s while the screen does not change, for a server that is still starting). `--record` saves a PNG of the same frame as the window at each step change and, with `--every`, also every MS milliseconds (0 = only per step). At the end, a frame `-fim`.
- The step is named by the screen, the map, the question of the open dialogue and the phase and turn of the fight (e.g. `0005-game-mapa10277.png`, `game-mapa10295-pergunta3540`).

## 8. Server messages and the chat

- **Server messages (`Im`).** The first digit of the code is the type (0 information, 1 error, 2 PvP) and the rest is the number. The text comes from the main language by the key of the type and the number, with `%1`, `%2`... replaced by the parameters separated by `~`, with no markup and on one line. Without a known text, the raw code stays.
- **Server list.** The screen has five places. The servers online come first (without changing the order among them), and the default chosen is one that accepts entry.

## 9. Script in the client

- `client --headless SEG --enter --character NOME --script tutorial --record PASTA`: plays as a player, only with clicks (map cell, NPC, answer box in the balloon), one attempt every 2 s at most, 30 s per step. Records each attempt, each completed step and all the traffic (`>` sent, `<` received); at the end, the messages not understood.
- Resumes from where the character is: on the map of an exit, it starts with that exit; on the map an exit leads to, it starts after that exit.
- The start of the tutorial (class 8): exits 10294 (cell 405) → 10327 (434) → 10273 (459) → 10337 (447) → 10258 (463) → 10295; talk to NPC 843; answer 3135 to question 3540 and 3120 to 3557; the dialogue closes.
- Arrival on map 10295 is at cell 218 (exit 10258 cell 463; exit table of the package).
- **Observed:** the five map changes and the whole dialogue run; the server answers `Im054;172` (quest 172 started) and removes the quest mark from the NPC (`GX-|<ator>`).
- **Monster groups:** map 10295 has monster groups (among them model 973, target of the class 8 quest). Monsters do not appear on every map, but they appear on this one, so the fight of step 1 is possible (§5 applies only to maps without groups).

## 10. NPC mark and chat area

- `GX<clipe>|<ator>` (or `-` in place of the clip) sets the extra clip over the NPC (the quest marks). It also comes in the field after the accessories in the NPC's `GM`. The actor keeps the clip, and the message changes it. The drawing of the mark is in §21c.
- The chat area shows the last lines that fit, so the newest line is always visible (the notice of a quest started appears).

## 11. Fight of quest 172 and return to the NPC

- Step `Fight { monster }`: clicks the group that has the monster. In the fight, the character is ready in the placement phase and, on its turn, casts the spell that reaches the nearest enemy; otherwise it takes a step in that enemy's direction; otherwise it passes. The fight ends when the map returns, with victory or defeat in the record. Step `Leave`: clicks the X of the balloon. `--from N` starts at step N.
- **Observed:** the class 8 character defeats monster 973 alone on map 10295. The server sends the objective completed (`Im055;172`) and the challenge completed (`GdOK21`). The character then talks to NPC 843, which answers with the final line, and the server ends the quest (`Im056;172`) with 105 XP (`Im08;105`) and raises the character to level 2 (`AN2`).

## 12. Fight and map return rules

- **Clicking a monster group** takes the character to the group, on its cell or on the nearest neighbor; the server starts the fight.
- **Map return after a fight.** The server waits for the client to create the game again (`GC1`) after `GE`. The client sends `GC1` when it receives the end of one of its fights. The state keeps the last fight ended (`last_fight`), so the result is not lost when the map arrives together with the end.
- **Plural marks in messages** (`ponto{~ps}`): the message number decides. `{~p…}` is used only in the plural, `{~s…}` only in the singular, and `{~f…}` disappears.
- **`AN<nível>`** stores the new level and puts the new-level text of the language in the chat (the reference opens a frame; here it is a line).
- **Exit cell.** The script does not click the exit cell it is already standing on, because a click on the character itself opens the Emotes.

## 13. Quest 173

- Item 384 of the quest drops from monster 971. The Incarnam groups are drawn by map, among the monsters each map accepts; 971 enters maps 10277, 10278, 10280, 10281, 10282, 10286, 10287, 10293 and others.
- Step `Collect { monster, item, count }`: fights one time after another until the bag has the quantity. Without a group of the monster on the map, it fights against the smallest group (up to two monsters) of another type, so the map replaces its groups. If the character is on the group's cell, it first leaves that cell, because clicking there would be a click on the monster itself.
- Real wool drop from 971 (`drops.txt`, `monstro:item:ação:condição:teto:chances por grau`): `971:384:-1::0:60,65,70,75,80`, that is 60 % at grade 1.
- Step `Collect` gained a `roam` route (the steps of maps 10286 → 10282 → 10281 → 10282 → 10286): without a group of the monster on the map, it goes to the next map of the step instead of fighting another group.
- **Observed:** the route to NPC 846 and the whole dialogue (3567/3150 → 3568/3152 → 3569/3154) start the quest (`Im054;173`). Two fights against groups with 971 bring the three wools. The delivery to NPC 846 removes the items (`Im022;3~384`), fulfills the objective and gives 150 kamas (`Im045;150`). The arrival on map 10307 ends the quest (`Im056;173`). The character goes up to level 3.
- **Discovery of map 10307.** The answer that advances the discovery stage (`A173`) has no number in the package. The script uses the synthetic answer 9102 for the test only. The real script of 846 (`bring:173;ask:3571`) advances the stage when the wool is delivered, so the test number is not used in the game. The discovery itself is real (coordinate 5,1, objective 750, the same as the reference script).
- **Routes:** 10295 → 10288 (cell 26) → 10290 (115); 10290 → 10286 (24) → 10282 (115) → 10281 (231) → 10306 (405) → 10307 (260); return 10286 → 10290 (459).
- **Resumption.** An exit that does not start from the current map jumps to the first exit ahead that starts from it or leads to it; the step may end on any of its maps. A trip that does not start from the current map is the only kind advanced.
- **Open:** after a defeat the server returns the character to the class statue map, and the script has no route back from there (only through the start of the tutorial).

## 14. Quests 174 (accepted) and 179 (concluded)

- **174:** NPC 847 (10307, cell 294), question 3573 → answer 3156 (the data package has only this pair; 3158, 3575 and 3159 do not appear). The server confirms (`Im054;174`). The four fights (monsters 976, 974, 971 and 980, each alone) are in §3 and §15.
- **179:** NPC 855 (10307, cell 251), question 3636 → answer 3208. Guards: 860 on map 10317 (cell 183), 861 on 10281 (cell 401), 862 on 10341 (cell 52). Each answers with a line with no answers and fulfills the objective (`Im055;179`). Back at 855, the quest ends (`Im056;179`).
- **Routes:** 10307 → 10308 (376) → 10309 (455) → 10314 (453) → 10317 (451); return 10317 → 10314 (16) → 10309 (18) → 10308 (20) → 10307 (363) → 10306 (247) → 10281 (392); 10281 → 10306 (405) → 10311 (455) → 10312 (456) → 10332 (453) → 10333 (452) → 10341 (457); return 10341 → 10333 (22) → 10332 (17) → 10312 (18) → 10311 (19) → 10306 (20) → 10307 (260).
- **Observed:** the 22 map changes, the four conversations and quest 179 concluded; 174 accepted.
- **Answers.** An answer counts as given only after its click, and only when a dialogue is open.

## 15. Fights of quest 174

- The four monsters are in different regions: 980 in 10303 and 10306 to 10314; 971 in 10277 to 10293; 974 in 10288, 10290, 10295 and 10338 to 10351; 976 in 10338 to 10351. The script goes through each region with a step `Hunt { monster, roam }`: it fights only against groups with the monster, runs the step of maps when there is none, and ends with the first fight won against one of them.
- **Finding:** the groups of a map change only when one of them is defeated; moving through the maps does not bring a new group. After a full step without the target, `Hunt` (and `Collect`) fights against the smallest group of the map to force the replacement. A `Hunt` without a step fights at once against the smallest group when the target is not on the map.
- **Path to a group.** The click on a monster group takes the character to the group's cell. The neighbor is used only when there is no path to the cell. The server starts the fight only when the character steps on the group's cell.
- **Minimum level to win the group of 10295.** The class 8 character is taken from level 3 to the desired level by fighting against 973 alone, with the group replaced between the fights. The character spends all the capital on vitality (`AB11`, spec 42 §3) and one spell point on 143 (`SB143`). Level 3 loses the fight of the group of 10295, and **level 4 wins**: the minimum level is 4. With the life recovered between the fights by the rule of spec 41 §15b, levels 5, 6, 7 and 8 also win. The group replaces itself on a free cell, never on the character's cell (spec 41 §25). The XP table is the one of the reference (`experiencia.txt`, spec 41 §4n): from the floor of 650 XP of level 3, level 4 needs 1500.
- **The group of 10295 without the level rule.** A level 1 character loses (the defeat is `GE`, with the loss of 10 energy of level 1 and 1 point of life left; spec 41 §15). What is missing to win is level (life and AP rise with the level, spec 41 §4n), a stronger spell (143 does only 1 to 2 damage per cast, 4 AP) and equipment (life and attribute bonuses, spec 48).
- **Strong test character.** For the tests of the groups of 174, the class 8 character is taken to level 200 through the server's administrator console (`BA<linha>`, a client message that the test client sends with `headless-client --admin`), which learns the class spells. Through the local database, with the server stopped, it receives spells at level 6 on the bar, strength 499 and 101 in the other attributes, fourteen top items worn with each attribute at the maximum of the model (penalties at the minimum, weapon damage as in the model), and return point on map 10307.
- **Observed with that character:** the fights against 980, 971 and 974 are won (`Im055;174` in each). Monster 976 did not appear on maps 10338 and 10339 in ten replacement fights, all won; it is still to be searched on its other maps (10343, 10346, 10348, 10351).
- **976 by console.** Where the monster does not appear, the script asks for a group through the administrator console (step `Console("SPAWN 976,1,1")`, only on the test server; the line waits for the map and for the character to stand still). The fight is won and NPC 847 answers with the quest-completed line (3578). The completion message (`Im056;174`) did not appear at this step: the server's database does not keep quests in the character's quest table, so the completion is confirmed only by the NPC's line.
- **Spell limits.** The client respects the spell limits (casts per turn, per target and the wait between turns) that the reference uses to end a spell. The fight counts the confirmed casts in the character's turn and refuses before sending. The script prefers damage spells, tries each spell at most twice per turn, and passes the turn after twelve actions (a spell refused by the server is not repeated forever).
- **Messages.** The client understands `OS+<n>|<itens>|<efeitos>` (item set bonus) and the console answer `BAT<tipo>[|..||]<texto>`, which goes to the chat.

The group of 10295 is the set `974,1|973,1|972,1|982,1` (no `@casa`). The character walks to the cell where each monster is placed; the monsters' cells and lives are not rewritten.

## 16. Quest 180

- NPC 855 (10307): question 3637 → answer 3240 (line 3681 with no answers; closes with the X). People to visit: 858 (10286, cell 269), 848 (10302, cell 220; two lines in a row), 859 (10317, cell 208). Back at 855, the quest is concluded with a reward item.
- **Observed:** `Im054;180`, three `Im055;180`, `Im021;1~8535` and `Im056;180`.
- **Path on map 10302.** The server cuts the path before cell 281, which has a scenery object (graphic 2895) without the interactive mark but which the server counts as an obstacle, and then refuses the same path (`GA;0`). The reference client walks through the same movement field of the cell and would be cut the same way, so the client does not change. The script, like a player, makes a detour through a cell three steps away after three attempts without leaving the spot.
- **Messages.** `OS` (set bonus: worn pieces and active effects, per set) is understood. The messages of item received or lost, and of quest new, updated or concluded, show the name of the item and of the quest instead of the number.

## 17. Quest 181

- NPC 856 (10295, cell 214): 3646 → 3213, 3647 → 3216, 3648 → 3217, 3649 → 3218, 3650 → 3219, 3651 → 3221, 3652 → 3222 (accepts). NPC 857 (10297, cell 220): 3655 → 3223, 3656 → 3224, 3657 → 3226 (delivers the recipe, item 8528). NPC 858 (10286): the recipe leaves the bag and the quest ends.
- **Observed:** `Im054;181`, `Im021;1~8528`, `Im022;1~8528`, `Im045;75`, `Im056;181`.
- **Exit cells.** The server stops the character on any exit cell that the path crosses and takes it to that cell's map (on 10286, cell 225 leads to Astrub). The script has the list of exit cells of the island's maps (numbers only). When the direct path crosses an exit that is not the one of the step, the script first clicks a cell of a path that avoids them.
- **Compass.** `IC<x>|<y>` (the compass pointing to the next map; `IC|` clears it) is understood and stored.
- **Note.** Map 10337 (quest 183) has no path through the exits of the island's east side; only the west side (the statues) leads there. The construction site uses the administrator console's `TP` for it.

## 18. Quests 183 and 188

- The west side of the island (maps 10273, 10327, 10331, 10337 and the statues) cannot be reached through the exits of the east side, because several exits there are one-way. The script uses the administrator console's `TP` to go to 10337, 10331 and 10327.
- **183:** NPC 868 (10337, cell 225): 3706 → 3248 (starts), 3707 → 3249, 3708 → 3251, 3709 → 3253 (ends, with 20 XP). NPC 868 has a script: the script asks 3706 without reading the conditions of the package lines. On their own, `QE!=183` and `QT==183` would take the newborn character to 3707 without starting the quest. `NPC` and `Ce` in the package conditions are valid only on maps outside Incarnam (NPCs 439, 748 and 754).
- **188:** NPC 876 (10331, cell 236; also in 10327, cell 277) starts the quest when spoken to (3771 → 3398). Defeat 999 alone: the fixed group of 10327, cell 308, grade 5 (`grupos-fixos.txt`; objective 778, the only one of the stage, 358). The victory concludes the quest (`Im055`, `Im056`) and pays the 25 XP. There is no objective of speaking, because the package has none and the reference marks none. Back at 876, the concluded line (3773). Maps 10327 and 10331 have movement end cells that teleport. Map 10331 has a real exit coming from 10300 (cell 434).
- **Observed:** `Im054;183`, `Im055;183`, `Im056;183`, `Im054;188`, `Im055;188`, `Im056;188`.

## 19. Deliveries 182, 184 and 185

- **182:** after 181, NPC 857 (10297) has another conversation: 3660 → 3227, 3661 → 3229, 3662 → 3230, 3663 → 3231; it delivers item 8529 and starts the quest. NPC 859 (10317, cell 208) receives the item and answers 3666 (answer 3232 closes). Route 10297 → 10344 → 10343 → 10338 → 10332 → 10319 → 10317.
- **184:** NPC 869 (10282, cell 433): 3710 → 3262, 3724 → 3269, 3723 → 3263, 3725 → 3266 (accepts). Deliver 6 of 289 and 6 of 421; reward: 2 of 6897 and 1 of 8537.
- **185:** NPC 870 (10258, cell 271): 3718 → 3258 (accepts). Deliver 4 of 311; when spoken to again, 3719 → 3259.
- **Items of 184 and 185.** They come from gathering with professions that the test character does not have. The test console gives them (`ITEM`) and the delivery is played. Gathering against the real server is not yet proven (§22).
- **Observed:** `Im054`, `Im055` and `Im056` of the three quests, with the items leaving the bag (`Im022`) and the rewards (`Im021`, `Im045`). The detour of the script unblocks a path that was cut on the way to 10317.

## 20. Last quests of the island

- **189:** NPC 879 (10354, cell 241): 3791 → 3328, 3792 → 3330 (accepts, `Im054;189`). The objective is to have a friend on the account. A friend request to a character of the same account is refused (`FAEf`) and the NPC answers 3795. The quest does not close with a single account. In the Rust server: one stage (361, objective 782 `Later`, 20 XP, no question). Answer 3330 starts the quest without requiring a friend, as the reference script does. The next dialogue, with `friends:1` (rule `open:189+friends:1`), marks the objective and shows 3793. Without a friend it shows 3795 and the quest stays open. A socket test with two accounts covers it.
- **191:** NPC 880 (10303, cell 225): 3798 → 3335, 3801 → 3333. The NPC itself starts the fight against 1002. Won, then `Im056;191`. In the server catalog: one stage (363) with objective 786, defeat one 1002 alone, 500 XP and item 8534. The game's minimum level is not verified.
- **193:** NPC 884 (10332, cell 387): 3813 → 3349. The NPC starts the fight against 984. Won; when spoken to again (3815), `Im056;193`.
- **198:** empty on the server (marked as to do); out.
- **199:** NPC 887 (10304, cell 283): 3832 → 3363; deliver 2 of 884 (through the test console); `Im056;199`, 75 kamas.
- **200:** NPC 891 (10273, cell 222, west side, through `TP`): 3850 → 3389, 3851 → 3391, 3852 → 3393, 3853 → 3394; `Im056;200`. In the server catalog: one stage (373, question 3854) with objective 811, which only the script of NPC 891 concludes (`obj:200:811`), and 10 XP of reward.
- **Exit from 10280 to 10303.** The exit at cell 347 falls on a cell that the client's map does not let be walked, so the script goes through 10306 (cell 22).
- **Friend step.** `Friend(nome)` asks for friendship, as the friends window does.

## 21a. Screen layout rules

- The `//` mark in front of the sub-area names is removed when reading the language (`player_name`, in `retro-data/src/typed_lang.rs`). The top of the screen shows "Incarnam (Saída do Templo) [0,3]" on map 10295. The emote that the language does not name (32) keeps an empty label instead of `[texto 32]` (`emote_name`, in `retro-game/src/character.rs`).
- Long chat lines break into several lines within the width of the box, and the newest lines keep going underneath (`break_line` and the drawing of the `ChatArea`, in `retro-game/src/template.rs`; the chat's line window goes from 5 to 20, in `retro-game/src/ui.rs`).
- **Four-digit life in the game bar.** The life label box (editable text of the heart) is wider than the heart art, so the number came out of the figure. The width of the widest heart art (`clipe`, in the `Heart` template, function `art_width` in `retro-game/src/template.rs`) limits the box, centered on the heart (`Fill::Width`, `narrow`, filled in `game_bar_from_pack` of `retro-game/src/ui.rs`). The label then goes down in size by the `fit_size` rule. The number 3311 fits in the heart at size 15.
- **Red fill around the heart.** The heart art has the shape of a mask (the clip `simbolo-1260`, with `mascara_ate` 7 in the `Heart` template). The red fill was the art rectangle "Rectangle" (color 216,1,1, scale 0.4 × -0.36 in the template), which came out at the corners. The mask with art now gives the shape of the art: each piece under it only shows where the mask art is opaque (`Piece.shape` in `retro-game/src/scene.rs`, read in the `silhouette` of `retro-game/src/compositor.rs`; the mask is assembled in `template` of `retro-game/src/template.rs`, with `art_piece` separate from `art`).
- **Height by life.** The game puts `Fill::Gauge` (current life / maximum) on the role `Role::Gauge(gauge::LIFE)`, on the path `_hHeart/@5` (`retro-game/src/ui_roles.rs`, filled in `game_bar_from_pack` of `retro-game/src/ui.rs`). The heart fill is a composite template (`Rectangle` with an art child), and `Fill::Gauge` held only for a direct art piece, so the partial life did not change the height. The composite that receives `Fill::Gauge` on its own path now grows from the base: the art scales around the edge of the base (below, when the scale is negative), and the base does not leave its place (`gauge_piece` and the `gauge` field of the `Pass`, in `retro-game/src/template.rs`). With 1200 of 3311 life, the red occupies the last ~13 of ~36 lines of the heart and the top stays gold.
- **Entry screen.** The "Registrar" band (`_mcSubscribe`, a single frame with no other frame to rest on, anchor not checked) came out 46 px to the left of its label, because the package draws the piece shifted by the anchor. The measured shift is `REGISTER_BAND_SHIFT` in `retro-game/src/ui_roles.rs`, applied by `Fill::Shift` in `retro-game/src/template.rs`: the band is centered under the label, and the text appears on top of it. The click on the button only stores the intention (`register_requested`). **Pending decision:** create an account in the offline game (there is no site).
- **Vantagens da Assinatura** stays on the entry screen.

## 21a-2. Entry, servers and creation

- **Registrar.** The offer is on the entry screen: it is the create-account button, and it is meant to exist. The click only stores the intention (see §21a).
- **Server mark.** The mark goes to the first available server (state 1), in the order the server sends, and not to the first of the list. The saved server is only valid if it is available (`first_online` and `AccountServers` in `retro-game/src/ui.rs`). A click on a closed card does not change the mark, and "Selecionar" on a closed one does not ask for entry (`server_click`, `select_server`). A click on an empty card does not change the choice (`click` in `retro-game/src/ui.rs`).
- **Double click.** Two clicks on the same available card within 400 ms enter, as "Selecionar" does (`DOUBLE_CLICK_MS` and `event_at`; the shell uses `event`, with the real clock).
- **Criar um personagem.** With an available server marked, the button chooses that server and, when the character list arrives, opens the creation (`create_after_select`, in `CharacterList`). On a closed server it asks for nothing.
- **Card illustrations.** The interface package in the data pack does not bring the server art: there is no server art folder, and `interface/clips` has only `challenges`. The cards come out without a figure. Extracting that art from the reference client, and checking the id of each one, is open.
- **Button without role.** The "Criar um personagem" button appears on the server screen but has no role there.
- Tests in `retro-game/tests/pack_ui.rs` cover the band under its label, the intention of the click, the first server up, the closed card, the double click, and the creation after the chosen server or on a closed one.

## 21b. Server illustration

- The profile `ilustracoes` generates `ilustracoes/<sub>/<n>/` in the package; the servers are in `ilustracoes/servers/<id>`.
- Each card on the server screen draws its server's illustration in the `GAPILoader` box (`_css<i>/GAPILoader#0`, in `ui_roles.rs`), by `windows::server_art` (frame 0 of the `raiz` animation, origin at the corner of the box, no centering or scaling).
- With the real package, the servers 601, 612, 613 and 614 have art; 616 has no art and no figure.
- `client --shot ... --only servidores` records only the frames whose name contains the word (the frame is still computed in full).
- **Highlight of the chosen card.** The `clipe#1` of the `ChooseServerSprite` template (`ui_roles::SERVER_SLOT_HIGHLIGHT`) appears only on the chosen card; the others hide it (`ui_roles::server_card_hides`). The thin yellow outline is no longer drawn.

## 21c. Quest mark over the NPC

- **Source.** The NPC's `GM` brings, after the accessories, the extra clip (`GX<clipe>|<ator>` changes it; `GX-|<ator>` removes it). The quest table gives three numbers: 4 (simple quest available, green "!"), 6 (account quest, purple "!") and 7 (repeatable quest, blue "!"). The server sends a mark only for a quest the player can still accept; on accepting it, the mark disappears (`GX-`). The server has no delivery "?": the reference's question mark does not appear here.
- **Art.** Clip 4 is `clips/extra/4.swf` of the reference client (a `raiz` animation at 60 frames per second, with repeated frames). It is converted with the `interface` profile (`--so clips/extra`) to `<data-pack>/interface/clips/extra/<n>` (family `icones`). Clips 0 to 3 and 8 to 10 are trade icons, not marks; 5 (white star with blue "!") is not used by the server.
- **Drawing.** `render2d::quest_mark` centers the mark over the NPC. The measuring point is not the frame of the figure, which has transparent margin above the head, but the first line with visible art (`Resources::visible_rows`: alpha above 16, measured once per frame and kept in the cache). The base of the mark also counts only up to the last visible line of its own frame, and sits 2 pixels above the head. Without a figure, the mark falls on the cell. It applies only to `ActorKind::Npc` with a clip. The mark uses the actor's clock, so it blinks at the rhythm of the animation.
- **Tests.** `retro-game/tests/quest_mark.rs`: an NPC with clip 4 has one piece of the mark, centered and 2 pixels above the figure; an NPC without a clip has none; `GX4|-1` puts the mark and `GX-|-1` removes it. The synthetic package has `interface/clips/extra/4` (one frame).
- **Open.** The purple and blue colors come from the server's code only, not from a frame. The mark sits a little high (about 6 visible pixels). The mark of a quest really available has not been seen against the real server.

**Dungeon with the real group.** A character of breed 8 reaches level 14 fighting in the real groups of Incarnam, spends the capital on strength and the spell points on 141 (`SB141`; the cost equals the current level: level 5 costs 3 AP and gives two casts per turn, level 4 costs 4 AP and gives one), and wins rooms 10360 and 10361 through the socket with the real data. Room 10362 still loses at levels 14 and 16. The `feiticos.txt` table does not bring a minimum character level per spell level, so the server does not impose that rule.

## 21d. Level-up frame

- **Source.** `AN<nível>` (`LevelUp`): the state stores the level in `level_up`, and the client opens the frame until the "OK" button is clicked. The line in the chat stays.
- **Template.** The package has no template of its own for the level-up (nothing by the names `Level`, `Up`, `Gain`, `NewLevel`, `Popup`). The generic template `UI_AskOk` (OK button) exists, but the client does not yet open it in a window. The frame is drawn by hand (`dialog::draw_level_up`), in the dialogue box, with the title and the button of `texts.rs` and the text of `NEW_LEVEL` in the language (with `%1` replaced by the level and the paragraphs kept). **The reference uses other art.**
- **Click.** The "OK" button closes the frame. A click outside it follows the normal path; the frame does not lock the screen.
- **Position.** Measured on a frame with a test NPC beside the character: the last green line of the "!" is line 174, and the first line of the head art is 177, with two empty lines between them (175 and 176). The base of the mark counts the transparent line below the frame itself, so the first version left three empty lines; the base now stops at the last visible line.
- **Test.** `real_server_differences.rs::a_new_level_opens_a_box_that_its_ok_button_closes`.
- **Open.** Not seen against the real server; the reference may show a frame with other art and another position.

## 22. Gathering

- Numbers used: NPC 849 on map 10302 (cell 293); questions and answers 3596→3182, 3597→3185, 3599→3190; console `TP 10302 18` to reach the NPC; map with wheat 10312 (wheat on cells 65, 78 to 81, 94, 110, 123, 136 to 139, 153, 168, 182, 196), `TP 10312 77` (walkable cell beside the wheat); skill 45 (trade 28); wheat item 289.
- New steps in the script: `Console`, `Talk`, three `Answer`, `Leave`, `Console`, `Harvest { item: 289, count: 3 }`. `Harvest` clicks the nearest object cell that the character now knows how to use, and waits for the bag to have the quantity.
- **Observed:**
  - Trade learned: "Você aprendeu a profissão: 28." and "Você recebeu 1 'Gadanha de Fazendeiro Aprendiz'".
  - The `TP` works on both maps. The server's `JS` brings trade 28 with skill 45.
  - The walk to the wheat cell is accepted (`GA0`), but the request `GA500 78;45` gets no gathering answer: the server does not send the `GA` of type 501 (start of use), only a `BN`, and no wheat enters the bag.
  - Most likely cause: the server requires the tool (the scythe) to be equipped, and the client does not yet know how to equip an item. This is not proven, because there is no way to see the server's rule.
- **Equip step.** `Goal::Equip { model: 8540, position: 1 }` (the scythe in the weapon position) is confirmed by the server: the client sends `OM70|1`, the server confirms with `OM70|1` and returns the sword to the bag (`OM23|`). A fake-server test covers it.
- **Open.** Gathering is not yet confirmed: `TP 10312 77` does not run, because map 10312 does not load from the data package (`mapas/10312_*.txt` does not read the `mapData`, and the same holds for the other maps tested). Without the map, `Console` does not leave and `Harvest` does not start. The next step is to rebuild the data package with the decoded maps and repeat the `Harvest` from the `TP` step of the script.
- **Gathering messages.** The server sends four messages that the client did not understand: `EW` (public craftsman of a profession, on or off), `JO` (options and public places of a profession), `OT` (profession tool in hand) and `Oa` (what an actor wears). The four are read and written back, and the state stores each one (`public_craftsman`, `job_options`, `job_tool` and the actor's accessories). `Oa` changes the actor's accessories the same way the `GM` reads them; the screen does not yet show them.

## 23. Exit from Incarnam to Astrub

- **Finding.** Map 666 is a moderation map and nothing leads to it; the link `666:268>7411:311` comes only from the console command `ASTRUB`. The link `10286:225>2196:328` is right: it comes from the script of map 10286, and 2196 is an Astrub map.
- **Exit 1, by NPC.** NPC 888 (map 10318, cell 198) takes the character, on answer 3373 of question 3840, to the class statue in Astrub (one destination per class; class 8: 7427, cell 267). The answer is a complex action (`X`) in `dialogos.txt`, so the script generator emits a rule `breed:<classe>` with `tp:` per class in `roteiros-npc.txt` (12 rules, NPC 888). The saved position and the exit animation are not reproduced.
- **Exit 2, by cell.** On 10318, cells 198 and 320 lead to 7395:371 (Astrub); on 7395, cell 260 leads to 7411:262 (zaap map). Arriving at 10318 by cell 320 puts the character already on an exit cell: it has to leave it and come back.
- **Result over the network.** A socket test takes the character from the birth map to 7411 only through the real exits, with no console, and another takes it out of Incarnam through NPC 888 (answer 3373 takes it to 7427).
- **Fight in Astrub.** The character leaves 7411 through the real exit 22, enters 7410 and defeats the weakest group of the real line (491 grade 2, 491 grade 5 and 236 grade 5) with spell 141 at level 5 (the state the dungeon walk reaches; a level 1 character loses to every group of 7410). The end of the fight brings experience and an object, and the bag receives `OAKO` or `OQ`.

## 24. Quest coverage in the engine

A test (crate `game-server`, only with `DOFUS_RETRO_DADOS`) builds the catalog as the server does (the quests written by hand, then `missoes.txt`) and plays the 362 quests from start to end, calling the engine directly (`begin`, `talk`, `deliver`, `defeat`, `arrive`, `answer`, `complete`, `advance`). It uses no socket: the items come given, the monster groups count as defeated, and a script objective (`Complete` in `roteiros-npc.txt`) counts as fulfilled by the script. It runs in under a second. Without the new types the first measurement fulfilled 168 quests. The engine changes below bring it to all 362, through the rules and stand-ins listed here.

Engine changes:

- **Types 12 (souls) and 2 (show item).** The generator `gerar_missoes.py` writes `souls:<npc>:<monstro>:<qtd>` and `show:<npc>:<modelo>:<qtd>` (before, `later:12` and `later:2` came out, 655 objectives). `BringSouls` and `Show` enter `ObjectiveKind`, and `deliver` fulfills both. `Show` appears in `due_items` with `keep`: the bag only needs to have the item, and nothing leaves it (the session checks it). `BringSouls` does not appear in `due_items`, because the game does not yet have the soul stone in the bag (spec 48), so the session does not fulfill that type.
- **Generic objective (type 0) with no rule of its own** (347 in the package; the reference fulfills them only through scripts that the package does not bring). It opens the dialogue with an NPC (`OnOpen`), chosen this way: the NPC that the objective's text cites (names and texts read in `idioma/npc_pt.json` and `idioma/quests_pt.json` at the start, by `GenericHints`; none of that stays in the repository; the whole name counts first, then the longest, or one word of a name that at most four NPCs share); else the NPC of the objective nearest the quest (the same stage, the following ones, the previous ones); else the NPC that the quest's and objectives' text cites most; else the NPC that gives the quest (field of the `Q` line). An objective that an NPC script completes (`Complete`) is not touched. With no NPC at all, it stays `Generic` and does not fulfill.

**The 42 quests that the first rules did not fulfill, by cause:**

- Generic objective with no NPC in any text nor in the quest (12): 6, 63, 70, 78, 83, 86, 211, 222, 271, 401, 470, 492.
- Discover a place only by text, with no coordinate nor map in the package (21): 18, 42, 134, 137, 153, 158, 161, 177, 208, 246, 248, 259, 264, 265, 270, 276, 278, 286, 299, 310, 490.
- Escort (type 10, no NPC nor map in the package; only the coordinates of the text) (4): 31, 99, 120, 274.
- Duel (type 11, no data) (2): 104, 105.
- Speak with no NPC (type 1 with number 0) (2): 101, 129.
- Kill from a list of monsters (type 6 with more than one pair) (1): 130.

**The rules that fulfill them, in the same order:**

- **Generic objective with no NPC in the objective's text** (6, 63, 70, 78, 83, 86, 211, 222, 271, 401, 470, 492). `GenericHints` also reads the description of the stage (`quests_pt.json`, field `d` of the stage) to find the NPC: the stage's own first, then the most cited of the quest. This fulfills 70, 83, 86 and 211, because the stage's description cites the NPC. For 271 (objective 1086) the description cites the strategist in lowercase, so the rule is the objective's (`OnOpen` of NPC 969). For 6, the two `discover` objectives with no coordinate (189, 190) take the map of NPC 450 (7573), which the objective's texts cite; the `later:0` and the `later:2` (objective 248, show item of model 0) fall on NPC 450. When the quest cites no NPC at all (63, 78, 222, 401, 470, 492), the objective means **open the dialogue with any NPC** (`ObjectiveKind::OnAnyOpen`, in place of staying `Generic`). The reference fulfills them through scripts the package does not bring, so this is the weakest stand-in.
- **Speak, show or deliver with no NPC in the dump** (`later:1`, `later:2`, `later:3`: 101, 129). They are read as generic and resolved by the same path: the NPC the stage cites, the neighbor, the most cited, the giver, or any one.
- **Monster list with more than one pair** (130, objective 468). The package keeps only the type. The pairs (776/1, 777/1, 778/1) come from the language file at the start (`GenericHints::pairs`) and become `ObjectiveKind::DefeatAll`: a won fight must kill all the pairs, with the count.
- **Duel** (type 11, 104 and 105). `ObjectiveKind::Duel`, fulfilled by `QuestBooks::duel_won`, called when the character wins a duel against another (`GA` of challenge, fight type 0), without leaving the fight. The package does not say against whom; the stand-in means any duel won.
- **Discover a place only by text** (21 quests, 23 objectives of type 4). `GenericHints` reads the text of each objective of type 4 (`quests_pt.json`) and the sub-areas that have a map (`maps_pt.json`; those with a name containing `//` are not a place). `place_for` ties the text to the sub-area: the whole name equal wins; else each word of four letters or more in the text (weight 6), in the stage's description (2) and in the quest title (1) that is also in a sub-area name adds the weight divided by the number of sub-areas that have it. The largest sum (of at least 1) wins, with the tie broken by the sub-area of lower number. The objective becomes `ObjectiveKind::DiscoverSub(sub-area)`, fulfilled by `QuestBooks::arrive` on arriving at any map of the sub-area (`set_subareas`, `load_subareas`, hooked in the server). 15 objectives found a sub-area. The 8 whose text names no place (for example 208, 246, 299, 310, 490) become `ObjectiveKind::DiscoverAnyMap`, fulfilled by any map change: the weakest stand-in. The word-tying is a data guess, not the rule of the reference, which fulfills these objectives through scripts the package does not bring.
- **Escort** (type 10: 31, 99, 120, 274). The language file gives the destination coordinates in 31 (7,-18), 120 (-30,-53 and 3,-2) and 274 (-23,38). The objective becomes `ObjectiveKind::Escort { x, y }`, fulfilled on arriving at the map of those coordinates (as `DiscoverAt`). 99 has no coordinate and becomes `DiscoverAnyMap`. The accompanying NPC exists in the engine (`escort.rs`: `WalkingNpc`, `Escorts`, a route with steps, movement `GA`, following the character and changing map with it), and is hooked to the session (spec 41 §39): the NPC appears on the map, walks behind the character and disappears on arriving.

**Result: 362 of 362.** A test covers the four escort cases and the batch (`done >= 362`), and prints how many objectives stayed by sub-area, by any map and by escort.
