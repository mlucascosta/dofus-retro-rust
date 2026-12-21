# 31. Tutorial: the new character's path in Incarnam

Goal: play, through the Rust client against the real server, the same path that a newly created character takes in Retro, and note each difference.

Only numbers (map, cell, NPC, quest, objective, monster, item) and the behavior described in our own words belong here.

## 1. What Retro calls the tutorial

- **There is no separate guided tutorial.** The start of the game is the quest chain of the starting island; the "tutorial" is following that chain.
- The scenery package (`TC<id>|<data>` from the server; `TV<0|1>|<casa>|<direção>` from the client) exists, but in the game it is only used in minigames (dungeon chests, dice). The scenery table of the database stores minigames (staged fights), not the start of the character. It stays outside this script and gets its own item.

## 2. Where the character is born

- When the character is created, the server puts it on the map of the class statue, in a cell fixed per class (the local configuration does not force another map).
- Test class of the script: **8** (melee warrior). It is born on map **10294**, cell **309**.
- On that map there is a guide NPC (**875**, cell 461). Dialogue: question 3766 with two answers; 3397 closes, 7659 takes the character to map 6825, cell 252.
- A map exit cell (405) teleports to 10327, cell 349.
- Test character name: neutral and changed in each round (e.g. `Ensaio` + number). Never the account name.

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
| 12 | 193 | 884 (10332, 387) | Step 365, question 3813. Defeat alone 1 of model 984 (objective 793) and talk again with 884 (objective 794). No requirement of another quest. | 55 XP + 1× item 8545 (the key to the first dungeon, spec 50 §2). Result (chain test): the newborn plays quest 193 for real after the 11 quests (accepts at 884, defeats 984 alone walking up to it, returns to 884), receives the key 8545 from the reward and enters the first room of the dungeon (map 10360) through the guardian 886; the key is spent. |

The first quest of the chain that delivers an item is 174 (quests 172 and 173 give only experience and kamas): the reward item is model 8536, quantity 1. The data package line is the model's line in `itens.txt`: `8536:10:1:1:1:3:e1#1#0#0#0d0+1` (model 8536, type 10; source: `~/DofusDados/servidor/itens.txt`, line 7708). The package has no quest reward file: the reward (370 XP + item 8536) comes from the script table above. In the session tests of 174 (`crates/game-server/src/session/quests.rs`) the bag comes to contain `(8536, 1)` when the quest is concluded (`Im021`). Model 8536 is wearable: the fifth field of the line is the list of accepted positions (`3`, the belt; spec 48 §1) and the level is 1, with no condition (spec 48 §2). The effect `e1` (id 0xe1 = 225) is not among the effects that give stats (spec 48 §1: 110, 111, 115, 117 to 119, 123 to 126, 128, 174, 176), so `OM<objeto>|3` is accepted (`OM` and then `As`), but the `As` sheet does not change: the bonus of the reward of 174 is zero for the sheet (session test in `session/login.rs`).

NPCs 857, 859 and 860 are not in the list of Incarnam maps of the script; their map will be read from the database in the round that reaches them.

In the Rust server the start of this path is already played in a session test: a newly created character (`AA`) is born on the Incarnam map, starts quest 172 through the class dialogue (question 3540), defeats monster 973 of the class alone with the low-level class spell (two casts of 3 AP, without rewriting the monster's life) and, on returning to NPC 843, concludes the quest and levels up (spec 41 §26, spec 43).

The quest that requires another is also played end to end on this server: in a session test quest 181 is really concluded (starts at 856, talks with 857, delivers 1 of item 8528 to 858) and only then quest 182, which requires 181, starts at 859, delivers 1 of item 8529 and concludes — the prerequisite chain is proven without forcing progress (spec 41 §26, spec 31 §3).

The same newborn character chains the first eight links of the table in a single session: from quests 172, 173, 174, 179, 180, 181 and 182 (seven) up to 183, which starts at 868 (question 3706, answer 3248) and, on talking again with 868, concludes the quest (`Im056`) and pays 20 experience (`Im08`), without forcing progress (spec 41 §26, spec 31 §3, §18; test `a_newborn_character_chains_the_first_eight_incarnam_quests`).

NPC 810 (quest 151) uses the real package script, with no rule written in the test: question 3353 shows answers 2987 (`M151`, starts the quest) and 2988, and the second opening of the dialogue marks conversation 569 (spec 50, T194; test `character_plays_quest_151_to_the_end_over_sockets`).

The fight of 172 is also proven against a monster that really plays: in a session test monster 973 has real AI (ia 1) and takes its turn instead of blank AI (0) — the low-level character survives the monster's turn and knocks it down with the class spell, without rewriting the monster's life (spec 31 §3, §11; spec 41 §26; test `the_seeded_incarnam_catalog_wins_the_172_fight_against_a_monster_that_fights_back`).

The fight of 188 is also proven against a monster that really plays: in a session test monster 999 has real AI (ia 1) and takes its turn instead of blank AI (0) — the low-level character survives the monster's turn and knocks it down with the class spell, without rewriting the monster's life (spec 31 §3, §18; spec 41 §26; test `the_seeded_incarnam_catalog_wins_the_188_fight_against_a_monster_that_fights_back`).

The fight of 172 is also proven with the low-level spell of the script's test class (breed 8, spec 31 §2): in a session test a breed 8 character is born, starts 172, defeats 973 alone (real life 9) with three casts of 3 AP of its class spell (3 damage each, from the populated table, without rewriting the monster's life) and, on returning to NPC 843, concludes the quest and levels up — the class path is driven by the character's breed and its spell, not by breed 2 used in the other tests (spec 41 §26; test `the_seeded_incarnam_catalog_wins_the_172_fight_with_the_test_class_spell`).

The same fight of 172 is proven with the script's test class (breed 8) against a monster that really plays: in a session test 973 has real AI (ia 1) and takes its turn instead of blank AI (0) — the breed 8 character survives the monster's two turns and knocks it down with three casts of 3 AP of its class spell (3 damage each, from the populated table), without rewriting the monster's life or its own (spec 31 §3, §11; spec 41 §26; test `the_seeded_incarnam_catalog_wins_the_172_fight_with_the_test_class_against_a_monster_that_fights_back`).

The same fight, with the sheet and the low-level spell of the table (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `973:1:1571:100:-1:-1:-1:1` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1` (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1); `feiticos-classe.txt` `8:143:1:1`; `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (4 AP, range 1, 1 to 2 neutral damage) and `259:1:3:1:1:0:100,1,5` (the monster's attack, range 1). Map 10295 does not fix the group's cell (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`). In a session test the breed 8 character walks, on the fight grid, to the cell where 973 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life (spec 31 §2, §3, §11; test `the_test_class_walks_the_fight_grid_to_the_973_and_wins_172`).

The same path, from start to end, with a newborn character: a new character (breed 8) is created on the account, is born on the Incarnam map, starts 172 through the class dialogue (question 3540) and walks, on the fight grid, to the cell where 973 (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; `monstros.txt` `973:1:1571:100:-1:-1:-1:1`, `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`) was placed, without rewriting the cell or the monster's life; knocks it down with 143 (1 to 2 damage per cast, 4 AP) and, on returning to NPC 843, concludes 172 and levels up — nothing here is a number chosen by the test (spec 31 §2, §3, §52; test `the_newborn_walks_to_the_real_973_and_wins_172_to_level_two`).

The first fight of 174 (a 976 alone) uses the sheet and the same low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `976:1:1567:100:-1:-1:-1:5` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1` (life 25, 4 AP, 2 MP, spells 212 and 213 at level 1); `feiticos.txt` `212:1:3:1:5:1:101,1,-1|96,1,2` and `213:1:3:1:1:1:97,2,4`; the class 8 spell remains 143 above. Map 10338 does not fix the group's cell (`grupos-mapas.txt` starts with `10338:3:1:0:5:` and lists `976,1` among the candidates, with no `@casa`). In a session test the breed 8 character walks, on the fight grid, to the cell where 976 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life; objective 1741 is done and the other three of 174 remain open (spec 31 §3, §14; test `the_test_class_walks_the_fight_grid_to_the_976_and_marks_174`).

The second fight of 174 (a 974 alone) uses the sheet and the same low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `974:1:1572:100:-1:-1:-1:1` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1` (life 10, 3 AP, 5 MP, spell 325 at level 1); `feiticos.txt` `325:1:3:1:1:1:97,1,5` (3 AP, range 1, 1 to 5 earth damage); the class 8 spell remains 143 above. Map 10288 does not fix the group's cell (`grupos-mapas.txt` `10288:3:1:0:5:982,1|972,1|974,1|973,1`). In a session test the breed 8 character walks, on the fight grid, to the cell where 974 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life; objective 1742 is done and the other three of 174 remain open (spec 31 §3, §14; test `the_test_class_walks_the_fight_grid_to_the_974_and_marks_174`).

The third fight of 174 (a 971 alone) uses the sheet and the same low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `971:1:1566:100:-1:-1:-1:3` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1` (life 20, 5 AP, 3 MP, spell 247 at level 1); `feiticos.txt` `247:1:3:1:1:1:97,1,4` (3 AP, range 1, 1 to 4 earth damage); the class 8 spell remains 143 above. Map 10277 does not fix the group's cell (`grupos-mapas.txt` `10277:3:1:0:5:972,4|972,5|972,3|971,4|973,3|972,1|973,2|972,2|973,5|971,2|971,3|984,5|971,1`, with `971,1` among the candidates, with no `@casa`). In a session test the breed 8 character walks, on the fight grid, to the cell where 971 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life; objective 1743 is done and the other three of 174 remain open (spec 31 §3, §14; test `the_test_class_walks_the_fight_grid_to_the_971_and_marks_174`).

The fourth fight of 174 (a 980 alone) uses the sheet and the same low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `980:1:1561:100:-1:-1:-1:4` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1` (life 10, 4 AP, 3 MP, spells 220 and 219 at level 1); `feiticos.txt` `220:1:4:1:1:1:100,2,5|101,1,-1|127,1,-1` (4 AP, range 1, 2 to 5 neutral damage) and `219:1:4:1:3:1:97,3,-1` (4 AP, range 1 to 3, earth damage with minimum 3 and maximum -1 in the line); the class 8 spell remains 143 above. Map 10303 does not fix the group's cell (`grupos-mapas.txt` starts with `10303:3:1:0:5:` and lists `980,1` among the candidates, with no `@casa`). In a session test the breed 8 character walks, on the fight grid, to the cell where 980 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life; objective 1744 is done and the other three of 174 remain open (spec 31 §3, §14; test `the_test_class_walks_the_fight_grid_to_the_980_and_marks_174`).

The fight of 188 (a 999 alone) uses the sheet and the same low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `999:1:1219:100:-1:-1:-1:1:0` (9 fields; the ninth, the AI, is 0: passive, as on the reference server); `monstros-fichas.txt` `999:1:1:10:0:0:0:0,0,0,0,0,0,0:` (life 10, 0 AP, 0 MP, empty spell field); `monstros-recompensas.txt` `999:1:0:0:0`; the class 8 spell remains 143 above. Map 10327, the one of the fight in §18, has no line in `grupos-mapas.txt` and no group lists 999, so the cell does not come from the table. In a session test the breed 8 character walks, on the fight grid, to the cell where 999 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life; objective 778, the only one of the stage, is done, the quest is concluded at the moment of victory (`Im056`) and pays the 25 experience (`Im08`), without talking again with 876 (spec 31 §3, §18; test `the_test_class_walks_the_fight_grid_to_the_999_and_wins_188`).

The group fight of 174 is also proven against monsters that really play: in a session test the four (976, 974, 971 and 980) have real AI (ia 1) and take their turn instead of blank AI (0) — the low-level character survives the monsters' turns and knocks one down per turn with the class spell, without rewriting the monsters' life (spec 31 §3, §14; spec 41 §26; test `the_seeded_incarnam_catalog_wins_the_174_fight_against_monsters_that_fight_back`).

The chain is also proven end to end with one newborn character: in a session test a new character (AA) is born in Incarnam, starts 172 through the class dialogue, defeats 973 alone with the real class spell (without rewriting the life), concludes 172 leveling up and, in the same session, starts 173 at NPC 846, delivers 3 of item 384 (120 XP + 150 kamas), moves on to the next stage and discovers 10307 on foot, concluding 173; still in the same session, already on 10307, starts 174 at NPC 847 (accept answer, `Im054`), defeats the group of the four monsters with the low-level class spell and concludes 174 (370 XP + item 8536); with 174 concluded, starts 179 at NPC 855 (question 3636, answer 3208), talks with the guards 860, 861 and 862 and returns to 855, concluding 179 (230 XP); with 179 concluded, starts 180 at 855 (question 3637, answer 3240, which requires 179), talks with 858, 859 and 848 and returns to 855, concluding 180 (150 XP + item 8535); with 180 concluded, starts 181 at 856 (question 3646, answer 9101), talks with 857 and delivers 1 of item 8528 to 858, concluding 181 (50 XP + 75 kamas), proving that the quest chain holds for real in one character up to the sixth link, without forcing progress (spec 31 §3, §11, §13, §14, §16, §17; spec 41 §26; test `a_newborn_character_chains_the_first_six_incarnam_quests`).

## 4. Protocol used in each step

- Create character: `AA` (already in the client). Enter: `AS`, `GC1`.
- Walk and change map: `GA001` with the path; map change through the exit cell, `GKK`, then `GDM`/`GDK` of the new map.
- Talk to NPC: `DC<id do ator no mapa>` → server answers `DCK<id>` and `DQ<pergunta>|<respostas>`; answer `DR<pergunta>|<resposta>`; close `DV`.
- Quests: `QL` lists; `QS<id>` steps; the server announces progress with information messages (`Im`) and sends the list when asked.
- Fight: the messages of specification 15 (`GA`, `GKK`, `GT`, `GE`).
- Gathering and delivery: specification 28 and the NPC's delivery dialogue.

## 5. Known blockers in the construction site

- **Monsters do not appear** on the real server (the loading of monster groups on the map is turned off). Steps 1, 3 and 11 depend on defeating monsters: until that changes, the script records "blocked by the server" and moves on to the next step that does not depend on a fight. The staged fight of map 10277 (specification 30) remains the fight proof.
- Items to deliver (384, 289, 421, 311, 8528, 8529) come from monsters or gathering; without monsters, only gathering can be proven.

## 6. How the script records

- For each step: map and cell at the start, messages sent, messages received, messages the client did not understand (with a sample) and the result (done, blocked, failed).
- The visual client records one PNG frame per step in `~/quadros/tutorial/<nn>-<passo>.png`, with the same drawing as the window, without opening a window.
- Difference from the official game: any message not understood, any dialogue that does not open, any quest whose state does not appear in the quest window.

## 7. Recording without a window (done)

- `client --headless SEG --enter --record PASTA [--every MS]`: runs the client without opening a window; `--enter` confirms the entry, the server and the character by itself (again every 3 s while the screen does not change, for the server that is still starting); `--record` saves a PNG of the same frame as the window at each step change and, with `--every`, also every MS milliseconds (0 = only per step); at the end, a frame `-fim`.
- The step is named by the screen, the map, the question of the open dialogue and the phase and turn of the fight (e.g. `0005-game-mapa10277.png`, `game-mapa10295-pergunta3540`).

## 8. Differences found and fixed

- **Server messages (`Im`) came out raw** in the chat ("189", "0152 (...)"). The first digit of the code is the type (0 information, 1 error, 2 PvP) and the rest the number; the text comes from the main language by the key of the type and the number, with `%1`, `%2`... replaced by the parameters separated by `~`, with no markup and on one line. Without known text, the raw code stays.
- **The server online was out of the screen**: the screen has five places and the list came with the closed ones first. Now the servers online come first (without changing the order among them) and the default chosen is one that accepts entry.

## 9. Script in the client (done for the start)

- `client --headless SEG --enter --character NOME --script tutorial --record PASTA`: plays as a player, only with clicks (map cell, NPC, answer box in the balloon), one attempt every 2 s at most, 30 s per step. Records each attempt, each completed step and all the traffic (`>` sent, `<` received); at the end, the messages not understood.
- Resumes from where the character is: on the map of an exit, starts with it; on the map an exit leads to, after it.
- The start of the tutorial (class 8): exits 10294 (cell 405) → 10327 (434) → 10273 (459) → 10337 (447) → 10258 (463) → 10295; talk to NPC 843; answer 3135 to question 3540 and 3120 to 3557; the dialogue closes.
- Real arrival on map 10295: cell 218 (exit 10258 cell 463; exit table of the package).
- **Proven against the real server (23/11):** the five map changes and the whole dialogue; the server answered `Im054;172` (quest 172 started) and removed the quest mark from the NPC (`GX-|<ator>`).
- **Finding:** map 10295 has monster groups (among them model 973, target of the class 8 quest). Monsters do not appear on every map, but they appear on this one; the fight of step 1 is possible (§5 holds for maps without groups).

## 10. More differences found and fixed

- `GX<clipe>|<ator>` (or `-` in place of the clip) was not understood: it is the extra clip over the NPC (the quest marks), which also comes in the field after the accessories in the NPC's `GM`. Now the actor keeps the clip and the message changes it. The drawing of the mark came out in section 21c.
- The HUD chat showed the oldest lines and cut the newest (the notice of the quest started did not appear). The chat area now shows the last lines that fit.

## 11. Fight of quest 172 and return to the NPC (done)

- Step `Fight { monster }`: clicks the group that has the monster; in the fight, ready in the placement and, on the turn, the spell that reaches the nearest enemy, otherwise a step in its direction, otherwise passes; ends when the map returns, with victory or defeat in the record. Step `Leave`: clicks the X of the balloon. `--from N` starts at step N.
- **Proven against the real server (23/11):** the class 8 character defeated monster 973 alone on map 10295 (the server sent the objective completed, `Im055;172`, and the challenge completed, `GdOK21`); then it talked to NPC 843, which answered with the final line, and the server ended the quest (`Im056;172`) with 105 XP (`Im08;105`) and raised the character to level 2 (`AN2`).

## 12. Differences found in this part and fixed

- **Clicking a monster group did nothing** (the path to the occupied cell failed). Now it takes the character to the group, on its cell or on the nearest neighbor; the server starts the fight.
- **After the end of the fight the map did not return**: the server waits for the client to create the game again (`GC1`) after the `GE`. The client now sends `GC1` when it receives the end of one of its fights; the fake server was changed to do the same (the map only returns after the `GC`). The state keeps the last fight ended (`last_fight`), so the result is not lost when the map arrives together with the end.
- **Plural marks in messages** (`ponto{~ps}`): the message number decides; `{~p…}` only in the plural, `{~s…}` only in the singular, `{~f…}` disappears.
- **`AN<nível>` was not understood**: it stores the new level and puts in the chat the new-level text of the language (the official game opens a frame; here it is a line).
- **The script clicked the exit cell again with the character standing on it**, which is a click on the character itself and opens the Emotes (this was the case of the previous return). The script no longer clicks the cell it is already on.

## 13. Quest 173 (in progress)

- Item 384 of the quest drops from monster 971 (the Incarnam groups are drawn by map among the monsters each map accepts; 971 enters maps 10277, 10278, 10280, 10281, 10282, 10286, 10287, 10293 and others).
- Step `Collect { monster, item, count }`: fights one time after another until the bag has the quantity; without a group of the monster on the map, fights against the smallest group (up to two monsters) of another type, so the map replaces groups; if the character is on the group's cell, first it leaves it (clicking there would be clicking the monster itself).
- Real wool drop from 971 (`drops.txt`, `monstro:item:ação:condição:teto:chances por grau`): `971:384:-1::0:60,65,70,75,80`, that is 60 % at grade 1. Client test (`newborn_breed_8_plays_quest_173_to_the_end_over_sockets`): with the fixed seed of the draw, the class 8 character needs 4 fights against groups of 971 on map 10286 to have the three wools; the route to map 10307 is the real chain 10290 → 10286 → 10282 → 10281 → 10306 → 10307 (no direct exit) and the dialogue of 846 is 3567/3150 → 3568/3152 → 3569/3154. The answer that advances the stage of discovering the map (`A173`) has no real number in the test (the reference server advances without a dialogue answer); the test uses the synthetic number 9102. T189: the real script of 846 in the package (`bring:173;ask:3571`) advances the stage when the wool is delivered, so 9102 is only for the test and there is no missing real data; the discovery of 10307 is already real (coordinate 5,1, objective 750, same as the reference script).
- Routes: 10295 → 10288 (cell 26) → 10290 (115); 10290 → 10286 (24) → 10282 (115) → 10281 (231) → 10306 (405) → 10307 (260); return 10286 → 10290 (459).
- **Proven against the real server (23/11):** route to NPC 846, whole dialogue (3567/3150 → 3568/3152 → 3569/3154) and quest started (`Im054;173`); route to map 10307. Three fights won in a row on map 10286 against groups of two monsters (972 and 973), with items gained; the fourth lost. **Not proven:** item 384 — no group with 971 appeared on 10286 in that time.
- **Script error fixed:** the resumption skipped a step that was not an exit (the `Collect`) when the character was on a map from which an exit leaves further on. Now only a trip that does not start from the current map is advanced.

- **Second attempt (23/11): quest 173 concluded.** `Collect` gained a round of maps (`roam`: 10286 → 10282 → 10281 → 10282 → 10286): without a group of the monster on the map, it goes to the next one of the round instead of fighting another group. In two fights won against groups with 971 the three wools came; the delivery to NPC 846 removed the items (`Im022;3~384`), fulfilled the objective and gave 150 kamas (`Im045;150`); the arrival on map 10307 ended the quest (`Im056;173`). The character went up to level 3.
- The resumption now applies at each step: an exit that does not start from the current map jumps to the first exit ahead that starts from it or leads to it (the round may end on any of its maps).
- **Open:** after a defeat the server returns the character to the class statue map, and the script does not have the route back from there (only through the start of the tutorial).

## 14. Quests 174 (accepted) and 179 (concluded)

- 174: NPC 847 (10307, cell 294), question 3573 → answer 3156 (the data package has only this pair; 3158, 3575 and 3159 do not appear); the server confirms (`Im054;174`). The four fights (monsters 976, 974, 971 and 980, each alone) are left for another round.
- 179: NPC 855 (10307, cell 251), question 3636 → answer 3208. Guards: 860 on map 10317 (cell 183), 861 on 10281 (cell 401), 862 on 10341 (cell 52); each answers with a line with no answers and fulfills the objective (`Im055;179`); back at 855, the quest ends (`Im056;179`). Routes: 10307 → 10308 (376) → 10309 (455) → 10314 (453) → 10317 (451); return 10317 → 10314 (16) → 10309 (18) → 10308 (20) → 10307 (363) → 10306 (247) → 10281 (392); 10281 → 10306 (405) → 10311 (455) → 10312 (456) → 10332 (453) → 10333 (452) → 10341 (457); return 10341 → 10333 (22) → 10332 (17) → 10312 (18) → 10311 (19) → 10306 (20) → 10307 (260).
- **Proven against the real server (23/11):** the 22 map changes, the four conversations and quest 179 concluded; 174 accepted.
- **Script error fixed:** an answer counted as given without an open dialogue (with the previous conversation skipped, the answers "passed" in 0 ms). Now it only counts after the click on it.

## 15. Fights of quest 174 (in progress)

- The four monsters are in different regions: 980 in 10303 and 10306 to 10314; 971 in 10277 to 10293; 974 in 10288, 10290, 10295 and 10338 to 10351; 976 in 10338 to 10351. The script goes through each region with a step `Hunt { monster, roam }`: fights only against groups with the monster, runs the round of maps when there is none and ends with the first fight won against one of them.
- **Finding:** the groups of a map only change when one of them is defeated; running through the maps does not bring a new group. After a full round without the target, `Hunt` (and `Collect`) fight against the smallest group of the map to force the replacement.
- **Difference fixed:** the click on a monster group stopped beside it (the shortest path between the group's cell and the neighbors), and the server only starts the fight when the character steps on the group's cell. Now the path goes to the group's cell; the neighbor only when there is no path to it.
- **Not proven:** the fight against the group of 970 started and was lost (the level 3 character only has a melee spell and the monster stays far). None of the four monsters has been defeated yet.

- **Strong test character (author's request, 23/11):** the class 8 character was taken to level 200 through the server's administrator console (`BA<linha>`, new client message; `headless-client --admin`), which learns the class spells; through the local database, with the server stopped: spells at level 6 on the bar, strength 499 and 101 in the other attributes, fourteen top items worn (amulet, two rings, belt, boots, hat, cape, weapon and six Dofus) with each attribute at the maximum of the model (penalties at the minimum, weapon damage as in the model), return point on map 10307.
- **Proven against the real server:** with it, the fights against 980, 971 and 974 were won (`Im055;174` in each). 976 did not appear on maps 10338 and 10339 in ten replacement fights (all won); it still needs to be searched on its other maps (10343, 10346, 10348, 10351).
- **Differences fixed:** the client did not respect the spell limits (casts per turn, per target and wait between turns), which the official game uses to end the spell; now the fight counts the confirmed casts in my turn and refuses before sending. The script prefers damage spells, tries each spell at most twice per turn and passes the turn after twelve actions (a spell refused by the server was repeated forever).
- **Message not understood:** `OS+<n>|<itens>|<efeitos>` (item set bonus).
- **976 (23/11, second round):** in two rounds 976 did not appear on its maps. Decision: in the construction site, the script asks for a group through the administrator console (step `Console("SPAWN 976,1,1")`, only on the test server; the line waits for the map and the character standing still). The fight was won and NPC 847 answered with the quest-completed line (3578). The completion message (`Im056;174`) did not appear in this round; the real server's database does not keep quests in the character's quest table, so the completion is confirmed only by the NPC's line.
- **Difference fixed:** the console's answer (`BAT<tipo>[|..||]<texto>`) was not understood; now it goes to the chat.

The fight of a 972 alone uses the sheet and the same low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `972:1:1570:100:-1:-1:-1:1` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1` (life 15, 4 AP, 2 MP, spells 249 and 259 at level 1); `feiticos.txt` `249:1:4:1:2:1:101,1,-1` and `259:1:3:1:1:0:100,1,5`; the class 8 spell remains 143 above. Map 10295 does not fix the group's cell (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`, with `972,1` among the candidates, with no `@casa`). In a session test the breed 8 character walks, on the fight grid, to the cell where 972 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life (spec 31 §3, §15; test `the_test_class_walks_the_fight_grid_to_the_972_and_wins`).

The fight of a 982 alone follows the same script as 972, with the sheet and the low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `982:1:1564:100:-1:-1:-1:1` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1` (life 10, 4 AP, 3 MP, spell 213 at level 1); `feiticos.txt` `213:1:3:1:1:1:97,2,4`; `monstros-recompensas.txt` `982:1:50:50:70`; the class 8 spell remains 143 above (`feiticos-classe.txt` `8:143:1:1`). Map 10295 does not fix the group's cell (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`, with `982,1` among the candidates, with no `@casa`). In a session test the breed 8 character walks, on the fight grid, to the cell where 982 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life (spec 31 §3, §15; test `the_test_class_walks_the_fight_grid_to_the_982_and_wins`).

The fight of a 984 alone follows the same script as 972, with the sheet and the low-level spell (spec 41 §4l, §4m; spec 44 §1). Sources, grade 1: `monstros.txt` `984:1:1573:100:-1:-1:-1:10` (8 fields, no AI: the AI stays 0); `monstros-fichas.txt` `984:1:10:80:6:4:35:2,2,-10,-10,2,32,32:202@1,253@1` (life 80, 6 AP, 4 MP, spells 202 and 253 at level 1); `feiticos.txt` `202:1:4:1:1:1:100,4,9` and `253:1:3:1:5:1:112,6,15`; `monstros-recompensas.txt` `984:1:900:50:90`; the class 8 spell remains 143 above (`feiticos-classe.txt` `8:143:1:1`). Map 10286 does not fix the group's cell (`grupos-mapas.txt` `10286:3:1:0:5:973,3|973,2|972,4|972,3|972,2|972,5|984,1|973,4|973,1|972,1|971,2|971,5|971,3|971,4|973,5|971,1`, with `984,1` among the candidates, with no `@casa`). In a session test the breed 8 character walks, on the fight grid, to the cell where 984 was placed (the monster's cell is not rewritten) and knocks it down with 143, without rewriting the life (spec 31 §3, §15; test `the_test_class_walks_the_fight_grid_to_the_984_and_wins`).

The AI of 973 from the sheet: `monstros.txt` does not bring the ninth field, so the AI stays 0 (the fallback that does not play, spec 44 §1). On the reference server 973 receives **AI 1**: the grade brings the model, and the model of 973 brings the number 1 (spec 44 §1). So the 973 of the sheet uses AI 1 in the fight (ninth field `ia`, spec 44 §1), with the real sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`) and the type of spell 259 (attack, type 0) from `feiticos-tipos.txt` (spec 44 §28). In a session test 973 takes its turn and casts 259 (1 to 5 damage, `feiticos.txt` `259:1:3:1:1:0:100,1,5`) against the character, which walks up to it through the fight grid and knocks it down with 143, without rewriting the monster's cell or life (spec 31 §3, §11; test `the_test_class_walks_the_fight_grid_to_the_973_and_wins_172`).

The same AI applies to monsters 976, 974, 971 and 980 of 174 (§14) and 999 of 188 (§18): on the reference server each one receives **AI 1** (the grade brings the model, and the model brings the number 1, spec 44 §1), so each sheet uses AI 1 in the fight (ninth field `ia`, spec 44 §1), with the real sheet and low-level spell (spec 41 §4l, §4m). One data line per monster, grade 1: `monstros.txt` `976:1:1567:100:-1:-1:-1:5:1` (sheet `976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1`); `974:1:1572:100:-1:-1:-1:1:1` (sheet `974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1`); `971:1:1566:100:-1:-1:-1:3:1` (sheet `971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1`); `980:1:1561:100:-1:-1:-1:4:1` (sheet `980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1`); `999:1:1219:100:-1:-1:-1:1:1` (sheet `999:1:1:10:0:0:0:0,0,0,0,0,0,0:`, no spell). In a session test each one takes its turn instead of the blank AI (0), and the character walks up to it through the fight grid (spec 31 §3, §14, §18; test `the_sheets_976_974_971_980_and_999_take_their_turn`).

The group fight on map 10295 (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`, with the four among the candidates, with no `@casa`) is also proven: in a session test a newborn character (breed 8, level 1) walks to the group through the fight grid and fights against the four; on the reference server each one receives **AI 1** (ninth field `ia`, spec 44 §1; spec 31 §165, §167), with the real sheets (grade 1: `974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1`; `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`; `972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1`; `982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1`) and the class 8 spell remains 143 above. The level 1 character **loses** the fight (the test asserts the defeat: `GE`, the loss of 10 energy of level 1 and 1 remaining point of life; spec 41 §15), without rewriting the life or the cell of the monsters. **What is missing to win:** more **level** (life and AP rise with the level, spec 41 §4n), a **spell** stronger (143 does only 1 to 2 damage per cast, 4 AP) and **equipment items** (life and attribute bonuses, spec 48) — none of that the newborn character has (spec 31 §3, §15; test `the_test_class_walks_the_fight_grid_to_the_10295_group_and_loses`).

**Minimum level to win the group (T022):** a session test takes the class 8 character from level 3 to the desired level by fighting against 973 alone (XP rule of spec 41 §4n, with the group replaced between the fights), spends all the capital on vitality (`AB11`, spec 42 §3) and one spell point on 143 (`SB143`, level 2 as spec 41 §4l cites; from level 3 of 143 there is no cited line) and fights the group of 10295 without touching life or cell. **At level 4 it wins** (level 3 loses, as above): the minimum level is 4. With the life recovered between the fights by the rule of spec 41 §15b (the test clock advances 10 minutes between one fight and the next, standing), levels 5, 6, 7 and 8 also win (test result: 4 to 8, all win). The group replaces itself on a free cell, never on the character's cell (spec 41 §25). The test's XP table is the real one (`experiencia.txt`, spec 41 §4n): the character starts from the floor of 650 XP of level 3 and needs 1500 for level 4.

## 16. Quest 180 (concluded)

- NPC 855 (10307): question 3637 → answer 3240 (line 3681 with no answers; closes with the X). People to visit: 858 (10286, cell 269), 848 (10302, cell 220; two lines in a row), 859 (10317, cell 208); back at 855, quest concluded with a reward item.
- **Proven against the real server (23/11):** `Im054;180`, three `Im055;180`, `Im021;1~8535` and `Im056;180`.
- **Finding:** on map 10302, the server cuts the path before cell 281, which has a scenery object (graphic 2895) without the interactive mark, but which the server counts as an obstacle, and then refuses the same path (`GA;0`). The official client, which also walks through the movement field of the cell, would fall into the same cut; the client does not change. The script, like a player, makes a detour through a cell three steps away after three attempts without leaving the spot.
- **Differences fixed:** `OS` (set bonus: worn pieces and active effects, per set) is now understood; the messages of item received or lost and of quest new, updated or concluded show the name of the item and of the quest instead of the number.

## 17. Quest 181 (concluded)

- NPC 856 (10295, cell 214): 3646 → 3213, 3647 → 3216, 3648 → 3217, 3649 → 3218, 3650 → 3219, 3651 → 3221, 3652 → 3222 (accepts). NPC 857 (10297, cell 220): 3655 → 3223, 3656 → 3224, 3657 → 3226 (delivers the recipe, item 8528). NPC 858 (10286): the recipe leaves the bag and the quest ends.
- **Proven against the real server (23/11):** `Im054;181`, `Im021;1~8528`, `Im022;1~8528`, `Im045;75`, `Im056;181`.
- **Finding:** the server stops the character on any exit cell that the path crosses and takes it to that cell's map (on 10286, cell 225 leads to Astrub). The script has the list of exit cells of the island's maps (numbers only) and, when the direct path crosses an exit that is not the one of the step, first clicks on a cell of a path that avoids them.
- **Difference fixed:** `IC<x>|<y>` (compass pointing to the next map; `IC|` clears it) is now understood and stored.
- **Noted:** map 10337 (quest 183) has no path through the exits of the island's east side; only through the west (statues). For the construction site, use the console's `TP`.

## 18. Quests 183 and 188 (concluded)

- The west side of the island (maps 10273, 10327, 10331, 10337 and the statues) cannot be reached through the exits of the east side (several exits from there are one-way). In the construction site, the script uses the administrator console's `TP` to go to 10337, 10331 and 10327.
- 183: NPC 868 (10337, cell 225): 3706 → 3248 (starts), 3707 → 3249, 3708 → 3251, 3709 → 3253 (ends, with 20 XP). 868 has a script: the script asks 3706 without looking at the conditions of the package lines (on their own, `QE!=183` and `QT==183` would take the newborn character to 3707, without starting the quest); `NPC` and `Ce` in the package conditions are only valid on maps outside Incarnam (NPCs 439, 748 and 754).
- 188: NPC 876 (10331, cell 236; also in 10327, cell 277) starts the quest when spoken to (3771 → 3398); defeat 999 alone (fixed group of 10327, cell 308, grade 5, `grupos-fixos.txt`; real objective 778, the only one of the stage 358); the victory concludes the quest (055, 056) and pays the 25 XP, with no objective of speaking (the package has none, and the reference does not mark one); back at 876, the concluded line (3773). Maps 10327 and 10331 have movement end cells that teleport; 10331 has a real exit coming from 10300 (cell 434).
- **Proven against the real server (23/11):** `Im054;183`, `Im055;183`, `Im056;183`, `Im054;188`, `Im055;188`, `Im056;188`.
- **Script:** a `Hunt` without a round fights at once against the smallest group when the target is not on the map (before, it stood still).

## 19. Deliveries 182, 184 and 185 (concluded)

- 182: after 181, NPC 857 (10297) has another conversation: 3660 → 3227, 3661 → 3229, 3662 → 3230, 3663 → 3231; delivers item 8529 and starts the quest. NPC 859 (10317, cell 208) receives the item and answers 3666 (answer 3232 closes). Route 10297 → 10344 → 10343 → 10338 → 10332 → 10319 → 10317.
- 184: NPC 869 (10282, cell 433): 3710 → 3262, 3724 → 3269, 3723 → 3263, 3725 → 3266 (accepts). Deliver 6 of 289 and 6 of 421; reward: 2 of 6897 and 1 of 8537.
- 185: NPC 870 (10258, cell 271): 3718 → 3258 (accepts). Deliver 4 of 311; when speaking again, 3719 → 3259.
- **Decision (construction site):** the items of 184 and 185 come from gathering with professions that the test character does not have; the test console gives them (`ITEM`) and the delivery is played. Gathering against the real server remains unproven.
- **Proven against the real server (23/11):** `Im054/055/056` of the three quests, with the items leaving the bag (`Im022`) and the rewards (`Im021`, `Im045`). The script's detour unblocked a path that was cut on the way to 10317.

## 20. Last quests of the island

- 189: NPC 879 (10354, cell 241): 3791 → 3328, 3792 → 3330 (accepts, `Im054;189`); the objective is to have a friend on the account. The friend request to a character of the same account is refused (`FAEf`) and the NPC answers 3795; **does not close** in the construction site without a second account. In the Rust server (T112 round): one stage (361, objective 782 `Later`, 20 XP, no question); answer 3330 starts the quest without requiring a friend (as the reference script) and the next dialogue, with `friends:1` (rule `open:189+friends:1`), marks the objective and shows 3793; without a friend it shows 3795 and the quest stays open. Socket test with two accounts: `newborn_breed_8_plays_quest_189_with_a_friend_over_sockets`.
- 191: NPC 880 (10303, cell 225): 3798 → 3335, 3801 → 3333; the NPC itself starts the fight against 1002. Won; `Im056;191`. In the server catalog (T062 round): one stage (363) with objective 786, defeat one 1002 alone, 500 XP and item 8534; the game's minimum level is not verified.
- 193: NPC 884 (10332, cell 387): 3813 → 3349; the NPC starts the fight against 984. Won; when speaking again (3815), `Im056;193`.
- 198: empty on the server (marked as to do); out.
- 199: NPC 887 (10304, cell 283): 3832 → 3363; deliver 2 of 884 (through the test console); `Im056;199`, 75 kamas.
- 200: NPC 891 (10273, cell 222, west side, through `TP`): 3850 → 3389, 3851 → 3391, 3852 → 3393, 3853 → 3394; `Im056;200`. In the server catalog (T062 round): one stage (373, question 3854) with objective 811, which only the script of NPC 891 concludes (`obj:200:811`), and 10 XP of reward.
- **Finding:** the exit from map 10280 to 10303 (cell 347) falls on a cell that the client's map does not let be walked; the script goes through 10306 (cell 22).
- New step in the script: `Friend(nome)` asks for friendship like the friends window.

## 21a. Screen differences fixed (rounds 52 and 53)

- The `//` mark in front of the sub-area names comes out when reading the language (`player_name`, in `retro-data/src/typed_lang.rs`); the top of the screen shows "Incarnam (Saída do Templo) [0,3]" on map 10295. The emote that the language does not name (32) keeps an empty label instead of `[texto 32]` (`emote_name`, in `retro-game/src/character.rs`). New tests in both crates.
- Long chat lines break into several lines within the width of the box, and the newest keep going underneath (`break_line` and the drawing of the `ChatArea`, in `retro-game/src/template.rs`; the chat's line window went from 5 to 20, in `retro-game/src/ui.rs`). New test in `retro-game/tests/real_server_differences.rs`.
- Four-digit life in the game bar: the life label box (editable text of the heart) is wider than the heart art, so the number came out of the figure. Now the width of the widest heart art (`clipe`, in the `Heart` template, function `art_width` in `retro-game/src/template.rs`) limits the box, centered on the heart (`Fill::Width`, `narrow`, filled in `game_bar_from_pack` of `retro-game/src/ui.rs`); the label then goes down in size by the `fit_size` rule. Test in `retro-game/tests/real_server_differences.rs` (`the_life_number_is_kept_within_the_heart_art`). Checked frame: the number 3311 fits in the heart at size 15.

- Red square around the heart (round 60, map 10295): the heart art has the shape of a mask (the clip `simbolo-1260`, with `mascara_ate` 7 in the `Heart` template), and the mask was just a box. The red fill is the art rectangle "Rectangle" (color 216,1,1, scale 0.4 × -0.36 in the template), which came out at the corners. Now the mask with art is worth the shape of the art: each piece under it only shows where the mask art is opaque (`Piece.shape` in `retro-game/src/scene.rs`, reading in the `silhouette` of `retro-game/src/compositor.rs`; the mask is assembled in `template` of `retro-game/src/template.rs`, with `art_piece` separate from `art`). The height of the fill follows the life: the game puts `Fill::Gauge` (current life / maximum) on the role `Role::Gauge(gauge::LIFE)`, on the path `_hHeart/@5` (`retro-game/src/ui_roles.rs`, filled in `game_bar_from_pack` of `retro-game/src/ui.rs`), and the bar's art grows from the base. Test: `a_silhouette_hides_the_piece_where_its_art_is_transparent` in `retro-game/src/compositor.rs`. Checked frame round 61: the heart comes out entirely red, with no corners, and the 3311 stays inside it. Not proven: the height by life (no frame without the server has partial life) and the partial bar in a synthetic test. (Both were proven in round 63, just below.)

- Height by life, round 63: the heart fill is a composite template (`Rectangle` with an art child), and `Fill::Gauge` only held for a direct art piece, so the partial life did not change the height. Now the composite that receives `Fill::Gauge` on its own path grows from the base: the art scales around the edge of the base (below, when the scale is negative) and the base does not leave its place (`gauge_piece` and the `gauge` field of the `Pass`, in `retro-game/src/template.rs`). Test `the_heart_fill_grows_from_its_base` in `retro-game/tests/real_server_differences.rs`. Fight frame with 1200 of 3311 (`luta-10295-turno.png`, in `~/quadros/volta63`, map frame with no change): the red occupies the last ~13 of ~36 lines of the heart and the top stays gold. Not proven in a real frame: 0% and 100%.

- Entry screen and server choice (round 67, with no server on): the "Registrar" button came out misaligned with the OK button. The orange band (`_mcSubscribe`) is a single frame, with no other frame to rest on, and the template does not check its anchor (`ancora_conferida` false): drawn, the band is 46 pixels to the left of the label. As "Registrar" is the site's registration offer, and the offline game has nowhere to send the player, the band and the label are hidden (`UI_Login` in `retro-game/src/ui_roles.rs`; the text left `texts.rs`). Test `login_hides_the_registrar_offer` in `retro-game/tests/pack_ui.rs`. In the server choice, clicking an empty card (no server) removed the mark of the chosen server, and "Selecionar" did nothing: now the click on the empty card does not change the choice (`click` in `retro-game/src/ui.rs`). Test `servers_are_chosen_by_the_card_box` in the same file. Not done: double click to enter (the core enters only with "Selecionar"); the "Criar um personagem" button appears on the server screen but has no role there.

## 21a-2. Entry, servers and creation (round 68)

- **Registrar.** The offer comes back on the entry screen: it is the create-account button, and the author wants it to exist. The band `_mcSubscribe` (a single frame, sheet `simbolo-798`, anchor not checked) came out 46 px to the left of the label, because the package draws the piece shifted by the anchor. The measured shift is `REGISTER_BAND_SHIFT` in `retro-game/src/ui_roles.rs`, applied by `Fill::Shift` in `retro-game/src/template.rs`: the band is centered under the label and the text appears on top of it (frame `tela-entrada.png`). The click on the button only stores the intention (`register_requested`). **Pending, the author's decision:** create an account in the offline game (there is no site).
- **Vantagens da Assinatura** stays on the entry screen, as the author asked.
- **Server mark.** The mark goes to the first available server (state 1), in the order the server sends, and not to the first of the list; the saved server is only valid if it is available (`first_online` and `AccountServers` in `retro-game/src/ui.rs`). Clicking a closed card does not change the mark, and "Selecionar" on a closed one does not ask for entry (`server_click`, `select_server`).
- **Double click.** Two clicks on the same available card within 400 ms enter, as "Selecionar" does (`DOUBLE_CLICK_MS` and `event_at`; the shell uses `event`, with the real clock).
- **Criar um personagem.** With an available server marked, the button chooses that server and, when the character list arrives, opens the creation (`create_after_select`, in `CharacterList`). On a closed server it asks for nothing.
- **Card illustrations.** The interface package in `~/DofusDados` does not bring the server art: there is no server art folder, and `interface/clips` has only `challenges`. So the cards come out without a figure. Not done: extract that art from the official client and check the id of each one.
- Tests in `retro-game/tests/pack_ui.rs`: `login_keeps_the_registrar_band_under_its_label`, `registrar_click_keeps_the_intention`, `the_server_list_opens_on_the_first_one_up`, `a_closed_server_card_cannot_be_chosen`, `a_double_click_on_a_server_enters_it_in_time_only`, `create_character_opens_the_creation_after_the_chosen_server`, `create_character_on_a_closed_server_asks_for_nothing`. `servers_are_chosen_by_the_card_box` was adjusted to the closed card that does not receive the mark.

## 21. Differences noted, still open

- None open in this section. The level-up frame was done (see 21d).

## 21d. New level frame (24/11)

- **Where it comes from.** `AN<nível>` (`LevelUp`): the state stores the level in `level_up` and the client opens the frame until the
  "OK" button is clicked. The line in the chat stays as before.
- **Template.** The package has no template of its own for level-up (checked by name: nothing with `Level`, `Up`, `Gain`,
  `NewLevel`, `Popup`). There is the generic template `UI_AskOk` (OK button), but the client does not yet open it in a window. So the
  frame is drawn by hand (`dialog::draw_level_up`), in the dialogue box, with the title and the button of `texts.rs` and the
  text of the `NEW_LEVEL` of the language (with `%1` replaced by the level and the paragraphs kept). **The official game uses other art.**
- **Click.** The "OK" button closes the frame. A click outside it follows the normal path (the frame does not lock the screen).
- **Frame.** `mapa-10295.png` with a test NPC beside the character, read with an enlarged crop: the last green line of the "!" is on line 174 and the first line of art of the head on 177; between them, two empty lines (175 and 176). Before this adjustment, the first version (only the top visible) left three empty lines, because the base of the mark still counted the transparent line below the frame itself.
  of the frame, so the other frames do not change (the test `tests/shot.rs` got the name `nivel.png`).
- **Test.** `real_server_differences.rs::a_new_level_opens_a_box_that_its_ok_button_closes`.
- **Not done.** Not seen against the real server; the official game may show a frame with other art and another position.

## 22. Gathering against the real server (round 56)

- Numbers used: NPC 849 on map 10302 (cell 293); questions and answers 3596→3182, 3597→3185, 3599→3190; console
  `TP 10302 18` to reach the NPC; map with wheat 10312 (wheat on cells 65, 78 to 81, 94, 110, 123, 136 to 139, 153,
  168, 182, 196), `TP 10312 77` (walkable cell beside the wheat); skill 45 (trade 28); wheat item 289.
- New steps in the script: `Console`, `Talk`, three `Answer`, `Leave`, `Console`, `Harvest { item: 289, count: 3 }`.
  `Harvest` clicks the object cell nearest to the character that it now knows how to use and waits for the bag to have the quantity.
- Result against the real server:
  - Trade learned: "Você aprendeu a profissão: 28." and "Você recebeu 1 'Gadanha de Fazendeiro Aprendiz'" (frame
    `~/quadros/volta56/0012-game-mapa10312.png`).
  - The `TP` worked on both maps. The server's `JS` brings trade 28 with skill 45.
  - The walk to the wheat cell was accepted (`GA0`), but the request `GA500 78;45` got no gathering answer: the
    server did not send the `GA` of type 501 (start of use), only a `BN`, and no wheat entered the bag.
  - Most likely hypothesis: the server requires the tool (the scythe) equipped, and the client does not yet know how to equip an
    item (there is no message to move an item to the weapon slot). It was not proven: there is no way to see the server's rule.
- Round 57: step `Goal::Equip { model: 8540, position: 1 }` (scythe in the weapon position) proven against the real server:
  the client asks `OM70|1`, the server confirms with `OM70|1` and returns the sword to the bag (`OM23|`). Step done in
  42 ms. Test on the fake server (`equip_wears_the_bag_item_at_the_position`) passes.
- Gathering not yet proven in round 57: the `TP 10312 77` did not run because map 10312 does not load from the data package
  (`mapas/10312_*.txt` does not read the `mapData`, and the same holds for the other maps tested). Without a map, the `Console`
  does not leave and the `Harvest` does not start. Next step: redo the data package with the decoded maps and repeat the
  `Harvest` from step 258 (TP) of the script.
- In gathering, the server sent four messages that the client did not understand: `EW` (public craftsman of a profession on
  or off), `JO` (options and public places of a profession), `OT` (profession tool in hand) and `Oa`
  (what an actor wears).
- The four are now read and written back, and the state stores each one (`public_craftsman`, `job_options`,
  `job_tool` and the actor's accessories).
- `Oa` changes the actor's accessories the same way the `GM` reads them; the screen does not yet show any of that.
- New tests in `crates/retro-game/tests/real_server_differences.rs`.

## 21b. Server illustration (23/11)

- The profile `ilustracoes` generated `ilustracoes/<sub>/<n>/` in the package; the servers are in `ilustracoes/servers/<id>`.
- Each card on the server screen draws its server's illustration in the `GAPILoader` box (`_css<i>/GAPILoader#0`, in `ui_roles.rs`), by `windows::server_art` (frame 0 of the `raiz` animation, origin at the corner of the box, no centering or scaling).
- Frame with the real package: 601, 612, 613 and 614 with art; 616 with no art and no figure.
- `client --shot ... --only servidores` records only the frames whose name contains the word (the frame is still computed in full).
- Highlight of the chosen card: the `clipe#1` of the `ChooseServerSprite` template (`ui_roles::SERVER_SLOT_HIGHLIGHT`) appears only on the chosen card; the others hide it (`ui_roles::server_card_hides`, with test). The old thin yellow outline left. Frame with the real package: the chosen 601 shows the green border of the template, the others do not.

## 21c. Quest mark over the NPC (24/11)

- **Where it comes from.** The NPC's `GM` brings, after the accessories, the extra clip (`GX<clipe>|<ator>` changes it later; `GX-|<ator>` removes it). On the real server, the quest table gives three numbers: 4 (simple quest available, green "!"), 6 (account quest, purple "!") and 7 (repeatable quest, blue "!"). The server only sends a mark for a quest the player can still accept; on accepting it, the mark disappears (`GX-`). There is no delivery "?" on this server: Retro's question mark does not appear here.
- **Art.** Clip 4 is `clips/extra/4.swf` of the official client (a `raiz` animation, 60 frames per second, repeated frames). Converted with the `interface` profile (`--so clips/extra`) to `~/DofusDados/interface/clips/extra/<n>` (family `icones`). Clips 0 to 3, 8 to 10 are trade icons, not marks; 5 (white star with blue "!") is not used by the server.
- **Drawing.** `render2d::quest_mark`: the mark is centered over the NPC. The measuring point is not the figure's frame, which has transparent margin above the head, but the first line with visible art (`Resources::visible_rows`: alpha above 16, measured once per frame and kept in the cache). The base of the mark also counts only up to the last visible line of its own frame, and sits 2 pixels above the head. Without a figure, it falls on the cell. Only for `ActorKind::Npc` with a clip. The mark uses the actor's clock, so it blinks at the rhythm of the animation.
- **Tests.** `retro-game/tests/quest_mark.rs`: an NPC with clip 4 has one piece of the mark, centered and 2 pixels above the figure; an NPC without a clip has none; `GX4|-1` puts the mark and `GX-|-1` removes it. The synthetic package gained `interface/clips/extra/4` (one frame).
- **Frame.** `mapa-10295.png` with a test NPC beside the character: the green "!" appears over the NPC's head and not over the character (which has its name written). The mark sits a little high (about 6 visible pixels), acceptable for the first step.
- **Not done.** Not yet seen against the real server (the mark of a quest really available); purple and blue colors only from the server's code, not from the frame; the delivery "?" does not exist on this server.

**Dungeon with the real group (T098):** the test `newborn_breed_8_walks_the_first_dungeon_with_the_pack_groups_over_sockets` takes the class 8 character to level 14 fighting in the real groups of Incarnam, spends the capital on strength and the spell points on 141 (`SB141`, cost equal to the current level; level 5 costs 3 AP and gives two casts per turn, level 4 costs 4 AP and gives one) and wins rooms 10360 and 10361 through the socket with the real data; room 10362 still loses at levels 14 and 16. The `feiticos.txt` table does not bring a minimum character level per spell level, so the server does not impose that rule.

## 23. Exit from Incarnam to Astrub (T137)

- **Finding:** map 666 is a moderation map and nothing leads to it; the link `666:268>7411:311` is only from the console command `ASTRUB`. The link `10286:225>2196:328` is right (it comes from the script of map 10286; 2196 is an Astrub map, not a converter error).
- **Real exit 1, by NPC:** NPC 888 (map 10318, cell 198) takes the character, on answer 3373 of question 3840, to the class statue in Astrub (one destination per class; class 8: 7427 cell 267). The answer is a complex action (`X`) in `dialogos.txt`, so the script generator started to emit a rule `breed:<classe>` with `tp:` per class in `roteiros-npc.txt` (12 rules, NPC 888). The saved position and the exit animation are not reproduced.
- **Real exit 2, by cell:** on 10318, cells 198 and 320 lead to 7395:371 (Astrub); on 7395, cell 260 leads to 7411:262 (zaap map). On arriving at 10318 by cell 320 the character is already on an exit cell: it has to leave it and come back.
- **Proven over the network:** `newborn_breed_8_walks_the_real_exits_from_incarnam_to_astrub_7411_over_sockets` (from the birth map to 7411 only through the real exits, with no console) and `newborn_breed_8_leaves_incarnam_through_npc_888_over_sockets` (answer 3373 takes to 7427).
- **Fight in Astrub (T142):** `newborn_wins_a_real_astrub_group_with_xp_and_drop_over_sockets` leaves 7411 through the real exit 22, enters 7410 and defeats the weakest group of the real line (491 grade 2, 491 grade 5 and 236 grade 5) with spell 141 at level 5 (the state the dungeon walk reaches; a level 1 character loses to every group of 7410). The end of the fight brings experience and an object, and the bag receives `OAKO` or `OQ`.

## 24. Quests in batch in the engine (T273, 17/12)

The test `the_real_pack_quests_play_to_the_end_at_the_engine_level` (crate `game-server`, only with `DOFUS_RETRO_DADOS`) builds the catalog as the server does (the quests written by hand, then `missoes.txt`) and plays the 362 quests from start to end calling the engine directly (`begin`, `talk`, `deliver`, `defeat`, `arrive`, `answer`, `complete`, `advance`), with no socket: the items come given, the monster groups count as defeated and a script objective (`Complete` in `roteiros-npc.txt`) counts as fulfilled by the script. It runs in under a second. Result: **320 of 362 fulfilled**.

Engine changes that took it from 3 to 320 (the first measurement, without the new types, gave 168):

- **Type 12 (souls) and type 2 (show item)**: the generator `gerar_missoes.py` started to write `souls:<npc>:<monstro>:<qtd>` and `show:<npc>:<modelo>:<qtd>` (before, `later:12` and `later:2` came out, 655 objectives). `BringSouls` and `Show` enter `ObjectiveKind`; `deliver` fulfills both. `Show` appears in `due_items` with `keep` (the bag only needs to have the item, nothing leaves it; the session checks). `BringSouls` does not appear in `due_items`: the game does not yet have the soul stone in the bag (spec 48), so the session does not fulfill that type.
- **Generic objective (type 0) with no rule of its own** (347 in the package; the reference only fulfills them through scripts that the package does not bring): now it opens the dialogue with an NPC (`OnOpen`), chosen this way: the NPC that the objective's text cites (names and texts read in `idioma/npc_pt.json` and `idioma/quests_pt.json` at the start, by `GenericHints`; none of that stays in the repository; the whole name counts, the longest, or one word of a name that at most four NPCs share); else the NPC of the objective nearest the quest (the same stage, the following ones, the previous ones); else the NPC that the quest's and objectives' text cites most; else the NPC that gives the quest (field of the `Q` line). An objective that an NPC script completes (`Complete`) is not touched. With no NPC at all, it stays `Generic` and does not fulfill.
- New behavior, still with no session test: the package's quests with a generic objective now fulfill the objective on opening the dialogue with the chosen NPC.

**The 42 quests the engine still does not fulfill, and why**

- Generic objective with no NPC in any text nor in the quest (12): 6, 63, 70, 78, 83, 86, 211, 222, 271, 401, 470, 492.
- Discover a place only by text, with no coordinate nor map in the package (21): 18, 42, 134, 137, 153, 158, 161, 177, 208, 246, 248, 259, 264, 265, 270, 276, 278, 286, 299, 310, 490. Solving it requires tying the text to the map (map name or sub-area in the language file) or a rule per objective as in `discover_stand_in`.
- Escort (type 10, no NPC nor map in the package; only the coordinates of the text) (4): 31, 99, 120, 274.
- Duel (type 11, no data) (2): 104, 105.
- Speak with no NPC (type 1 with number 0) (2): 101, 129.
- Kill from a list of monsters (type 6 with more than one pair) (1): 130.

**T288 (18/12): 17 of the 42 start to fulfill, 337 of 362.** The causes and the rule of each:

- **Generic objective with no NPC in the objective's text** (6, 63, 70, 78, 83, 86, 211, 222, 271, 401, 470, 492): `GenericHints` now also reads the description of the stage (`quests_pt.json`, field `d` of the stage) to find the NPC, the stage's own first and then the most cited of the quest. This fulfills 70, 83, 86 and 211 (the stage's description cites the NPC). 271 (objective 1086): the description cites the strategist in lowercase, so the rule is of the objective (`OnOpen` of NPC 969). 6: the two `discover` with no coordinate (189, 190) take the map of NPC 450 (7573), which the objective's texts cite; the `later:0` and the `later:2` (objective 248, show item of model 0) fall on NPC 450. When the quest cites no NPC at all (63, 78, 222, 401, 470, 492) the objective now means **open the dialogue with any NPC** (`ObjectiveKind::OnAnyOpen`, in place of staying `Generic`): the reference game fulfills them through scripts that the package does not bring, so it is the weakest stand-in and is listed here.
- **Speak, show or deliver with no NPC in the dump** (`later:1`, `later:2`, `later:3`: 101, 129): read as generic and resolved by the same path (the NPC the stage cites, neighbor, most cited, the giver, any one).
- **Monster list with more than one pair** (130, objective 468): the package keeps only the type; the pairs (776/1, 777/1, 778/1) come from the language file at the start (`GenericHints::pairs`) and become `ObjectiveKind::DefeatAll`: a won fight must kill all the pairs, with the count.
- **Duel** (type 11, 104 and 105): `ObjectiveKind::Duel`, fulfilled by `QuestBooks::duel_won`, called when the character wins a duel against another (`GA` of challenge, fight type 0), without leaving the fight. The package does not say against whom; the stand-in means any duel won.

**T291 (18/12): the 25 that were missing start to fulfill, 362 of 362.** Rules:

- **Discover a place only by text** (21 quests, 23 objectives of type 4): `GenericHints` reads the text of each objective of type 4 (`quests_pt.json`) and the sub-areas that have a map (`maps_pt.json`; those with a name containing `//` are not a place). `place_for` ties the text to the sub-area: the whole name equal wins; else each word of four letters or more in the text (weight 6), in the stage's description (2) and in the quest title (1) that is also in a sub-area name adds the weight divided by the number of sub-areas that have it, and the largest sum (of at least 1) wins, tie broken by the sub-area of lower number. The objective becomes `ObjectiveKind::DiscoverSub(sub-area)`, fulfilled by `QuestBooks::arrive` on arriving at any map of the sub-area (`set_subareas`, `load_subareas`, hooked in the server). 15 objectives found a sub-area. The 8 whose text names no place (for example 208, 246, 299, 310, 490) become `ObjectiveKind::DiscoverAnyMap`, fulfilled by any map change: it is the weakest stand-in and is listed here. The word-tying is a data guess, not the rule of the reference game, which fulfills these objectives through scripts that the package does not bring.
- **Escort** (type 10: 31, 99, 120, 274): the language file gives the destination coordinates in 31 (7,-18), 120 (-30,-53 and 3,-2) and 274 (-23,38); the objective becomes `ObjectiveKind::Escort { x, y }`, fulfilled on arriving at the map of those coordinates (as `DiscoverAt`). 99 brings no coordinate and becomes `DiscoverAnyMap`. The NPC that accompanies exists in the engine (`escort.rs`: `WalkingNpc`, `Escorts`, route with steps, movement `GA`, following the character and changing map with it) and since T293 is hooked to the session (spec 41 §39): the NPC appears on the map, walks behind the character and disappears on arriving.

Test: `a_place_in_words_is_tied_to_a_sub_area_and_an_escort_to_its_coordinates`, the four of `escort` and the batch (`done >= 362`; prints how many objectives stayed by sub-area, by any map and by escort).
