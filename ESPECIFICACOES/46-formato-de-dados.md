# 46. Laboratory data format

The repository cannot carry game data.
Today the server reads text tables that an external generator, outside the repository, writes into a data folder.
The rule is: the laboratory defines its own format, documented here; whoever produces the files is an importer in Rust
that reads the user's own data, and the repository keeps only the format, the validator and an invented synthetic sample.

This document has no code. It has four parts: the inventory of what the server reads today (§1), the format
proposal (§2), the synthetic sample for tests (§3) and the work order (§4). The last section lists the pending items (§5).

Conventions: "reader" is the function that reads the file, with `file.rs:line` from our repository. "Mandatory" means
that the absence of the file refuses the server (with the folder given); without the folder, the table stays empty. The field names
are those of each file's table, and the validator uses these same names.

## 1. Inventory of what the server reads today

### 1.1 Data tables

The paths come from the command-line options (`--spells DIR`, `--monsters DIR`, `--items FILE`, `--shops FILE`,
`--npcs FILE`, `--dialogs FILE`, `--map-keys FILE`, `--exits FILE`, `--pack DIR`). The binary `server`
(`crates/server/src/main.rs:76` to `:86`) accepts all of them; the binary `game-server` accepts those of map, item, shop, NPC,
dialogue and monster (`crates/game-server/src/main.rs:62` to `:77`), but not `--spells`.

**`feiticos.txt`** — reader `SpellTable::parse` (`crates/game-server/src/spells.rs:236`), loaded by `spells::load`
(`spells.rs:472`, read line at `:478`). Mandatory. One line per spell and level (level from 1 to 6).

| Field | Meaning | Type |
|---|---|---|
| `spell` | spell number | unsigned integer |
| `level` | level, from 1 to 6 | integer |
| `AP` | cost in AP | integer |
| `min range` | minimum range | integer |
| `max range` | maximum range | integer |
| `LOS` | needs line of sight: `1` yes, `0` no | flag |
| `effects` | effects separated by `\|`, or `-` for none | text |

Each effect is `id,min,max,turnos,chance,dado` (six fields, the form written by the external generator) or
`id,min,max,terceiro,turnos,chance,dado` (seven fields). `id`, `min`, `max`, `terceiro`, `turnos` and `chance` are
integers; `min` and `max` may be lists with `:` (effect 181). `dado` is `<n>d<faces>+<sum>` or `0d0+0` (no dice).
The readers are in `parse_effects` (`spells.rs:494`) and `Dice::parse` (`spells.rs:86`). Without the third field, the value
`terceiro` is 0.

The sister tables (`feiticos-criticos.txt`, `feiticos-alvos.txt`, `feiticos-nivel.txt`) only carry the levels that `feiticos.txt` carries: the generator leaves out the level without AP in the dump (spell 365, for example) and the readers refuse the line of a level that `feiticos.txt` does not have.

**`feiticos-criticos.txt`** (optional) — `SpellTable::with_criticals` (`spells.rs:296`). One line per spell and level,
with nine fields separated by `:` (only the first eight `:` separate, because the critical effects may have `:`).

| Field | Meaning | Type |
|---|---|---|
| `spell`, `level` | spell and level (the pair must exist in `feiticos.txt`) | integers |
| `critical rate` | critical rate | integer |
| `failure rate` | failure rate | integer |
| `failure ends turn` | the failure ends the turn | flag |
| `sprite` | sprite number | integer |
| `sprite infos` | sprite text, or `-` | text |
| `critical targets` | number of targets per critical effect, separated by `,`, or `-` | integers |
| `critical effects` | critical effects, same syntax as `effects` | text |

**`feiticos-nivel.txt`** (optional) — `SpellTable::with_required_levels`. Three fields, `feitiço:grau:nível` (spell, grade, level): the character's level that the grade asks for; `SB` refuses (`SUE`) the grade whose level the character has not reached. Without the line, no level is asked for.

**`feiticos-alvos.txt`** (optional) — `SpellTable::with_targets` (`spells.rs:346`). Four fields, ten with the
six behavior ones below, or twelve with the two state ones (below).

| Field | Meaning | Type |
|---|---|---|
| `spell`, `level` | spell and level | integers |
| `area` | two characters per effect (criticals included), or `-` | text |
| `targets` | one number per effect, separated by `,`, or `-` | integers |
| `line only` | casts only in a line (5th field, only with ten fields) | flag |
| `needs empty` | requires an empty cell | flag |
| `per turn` | limit per turn | integer |
| `per target` | limit per target | integer |
| `cooldown` | cooldown in turns | integer |
| `modifiable range` | the maximum range adds the caster's effect 117 | flag |
| `needed states` | state numbers the caster must have, separated by `,`, or `-` (optional; only with twelve fields) | integers |
| `forbidden states` | state numbers the caster may not have, separated by `,`, or `-` (optional; only with twelve fields) | integers |

The two state fields are optional: without them (four or ten fields), the lists stay empty and the check refuses nothing. The reader is `with_targets` (`spells.rs`), and the use is in spec 47, §8.

**`feiticos-tipos.txt`** (optional) — `SpellTable::with_types` (`spells.rs:414`). Two fields: `spell:type`, with
`type` from 0 to 255. A repeated spell is refused.

**`feiticos-classe.txt`** — `ClassSpells::parse` (`spells.rs:440`), read at `spells.rs:488`. Mandatory (it may stay
empty). Four fields: `breed` (class number), `spell`, `level` and `place` (position on the bar, from 1 to 30). The order
of a class's lines is the order of the positions. A line with a fifth field, `breed:spell:1:126:from`, is a spell
learned on reaching level `from` of the character (position 126, no shortcut, as the reference sends); the server includes it in the
`SL` list of the character from that level onward and resends the list when a level-up teaches it.

**`monstros.txt`** — `Table::parse` (`crates/game-server/src/monsters.rs:193`), loaded by `Table::load`
(`monsters.rs:265`, read at `:273`). Mandatory. Eight fields, or nine with the optional ninth.

| Field | Meaning | Type |
|---|---|---|
| `monster` | monster number | integer |
| `grade` | grade, from 1 to 12 | integer |
| `figure` | figure (sprite) | integer |
| `size` | sprite scale in percent, greater than zero | integer |
| `color1`, `color2`, `color3` | colors in hexadecimal | text |
| `level` | level | integer |
| `ia` (ninth, optional) | number of the grade's AI; without it, `0` (not ported) | integer from 0 to 255 |

**`grupos-mapas.txt`** — second part of `Table::parse` (`monsters.rs:193`). Mandatory. Six fields:

| Field | Meaning | Type |
|---|---|---|
| `map` | map number | integer |
| `groups` | number of groups; `-1` when there is no data | integer |
| `minSize`, `fixedSize`, `maxSize` | group sizes; `-1` when there is no data | integers |
| `candidates` | pairs `monster,grade` separated by `\|`; each one must exist in `monstros.txt` | text |

Only one group per map is placed today (the header of `monsters.rs:9` to `:10` says so).

**`monstros-fichas.txt`** — `Table::with_sheets` (`monsters.rs:357`). Mandatory for each grade of `monstros.txt`.
Nine fields, or eleven with the two optional ones.

| Field | Meaning | Type |
|---|---|---|
| `monster`, `grade` | monster and grade (must exist in `monstros.txt`) | integers |
| `level`, `life`, `AP`, `MP`, `initiative` | sheet | integers |
| `r1..r7` | seven resistances, separated by `,` | integers |
| `spells` | `spell@level` separated by `,`, or empty | text |
| `c1..c5` (tenth, optional) | strength, wisdom, intelligence, luck, agility | five integers separated by `,` |
| `i1..i4` (eleventh, optional) | damage, percentage damage, healing (effect 178), summoning | four integers separated by `,` |

**`monstros-recompensas.txt`** (optional) — `Table::with_rewards` (`monsters.rs:288`). Five fields: `monster`,
`grade`, `xp`, `kamas-min`, `kamas-max` (the maximum cannot be less than the minimum). A grade line without a sheet is skipped.

**`drops.txt`** (optional) — `Table::with_drops` (`monsters.rs:318`). Six fields: `monster`, `item` (model),
`action` (`-1` always; `-2` once per fight; the others ask for a profession or condition that the server does not yet read),
`condition` (not read), `ceil` (minimum prospecting) and `chances` (five percentages, one per grade from 1 to 5, separated
by `,`). The reader keeps the chance in thousandths of a percent (doc of `DropRule`, `monsters.rs:90`).

**`experiencia.txt`** — `Levels::load` (`crates/game-server/src/experience.rs:19`), read from `--monsters`
(`crates/server/src/main.rs:114`). Mandatory when the folder is given: without the file, the reading refuses
(`experience.rs:23` to `:24`). One line `level:xp`, levels in order from 1, experience that does not fall
(`experience.rs:28`). It is the character table, not the profession one.

**`itens.txt`** — `ItemTable::parse` (`crates/game-server/src/items.rs:31`), loaded by `ItemTable::load`
(`items.rs:65`), via `--items`. Mandatory when data is given. Seven fields: `model`, `type`, `level`, `weight`, `price`,
`positions` (equipment positions separated by `,`; empty when it is not equipment) and `effects` (text of the base effect,
untranslated). There is no name: the name comes from the client's language pack.

**`lojas.txt`** — `Shops::parse` (`crates/game-server/src/shops.rs:16`), via `--shops`. One line per NPC that sells:
`npc:item,item,...`. The price comes from `itens.txt`. An NPC without a line sells nothing (`shops.rs:3` to `:4`).

**`npcs.txt`** — `Npcs::parse` (`crates/game-server/src/npcs.rs:24`), via `--npcs`. Twelve fields:
`map`, `cell`, `direction` (0 to 7), `model`, `figure`, `size`, `sex`, `color1..3` (hexadecimal), `accessories`
(hexadecimal separated by `,`, or empty) and `extraClip`. The NPC becomes an actor with a negative id, in the file's order
(`npcs.rs:6` to `:7`).

**`dialogos`** — `Dialogs::parse` (`crates/game-server/src/dialogs.rs:42`), via `--dialogs`. Only ids; the texts are in the
language pack. Three kinds of line, with `#` for comment:
- `N<model>:<question>`: first question of the NPC model;
- `Q<question>:<parameters>:<answers>[:<ifFalse>:<condition>]`: parameters separated by `,` (they may stay empty), answers separated by `;`. `ifFalse` and `condition` come together (spec 41 §4h); the condition is that of spec 48 §3 and may have `:`;
- `R<answer>:<action>`: `P<question>` shows another question, `F` closes, `X` is a complex action not yet done (also closes).

**`mapas/<id>_<data>.txt`** (map pack, `--pack DIR`) — `Resources::map` (`crates/retro-game/src/resources.rs:148`),
the name is read in `maps::parse_name` (`crates/game-server/src/maps.rs:177`) and the text in `PlainMap::read`
(`crates/retro-data/src/destination.rs:125`). Lines `field = value` for `id`, `width`, `height`, plus
`backgroundNum`, `ambianceId`, `musicId`, `bOutdoor` and `capabilities`, and a line `mapData = ` with ten symbols per
cell (`read_cells`, `crates/retro-data/src/map.rs:284`). The writer is the repository's converter
(`crates/converter`), from the user's client files, not the external generator.

**Map keys** — `parse_keys` (`maps.rs:185`), via `--map-keys`. One line `map:key`.

**Exits between maps** — `parse_exits` (`maps.rs:208`), via `--exits`. One line `map:cell>map:cell [side]`, with
side `top`, `bottom`, `left` or `right`. A cell cannot have two exits. There is no generator for this file; its origin
is a pending item (§5).

**Start** — `parse_start` (`maps.rs:245`), via `--start MAP:CELL`. It is not a file.

### 1.2 State written by the server (not game data)

These data do not come from the generator. The players' state (accounts, characters, professions, bags, bank of kamas
and items, known zaaps) lives in the embedded database of `--store` (redb, spec 49), and the server neither reads it nor writes it
as text. The texts below only enter through `server --import-text DIR`, once (spec 49, §7); there is no more writing to them.

**Accounts** (`accounts.txt`) — `Accounts::parse` (`crates/login-server/src/config.rs`). `conta:senha:apelido`. In the database:
table `account`.

**Characters** (`characters.txt`) — `Characters::parse` (`crates/game-server/src/characters.rs`). Eight, ten or thirteen fields:
`conta:nome:classe:sexo:nível:cor1:cor2:cor3`, and optionally `:mapa:célula` and `:xp:kamas:vida`. In the database: tables
`character` and `jobs`.

**Inventory and bank** (`inventarios.txt` and `banco.txt`, optional) — `Inventories::parse_text` and `BankKamas::parse_text`
(`crates/game-server/src/inventories.rs` and `bank.rs`). Six fields per object: `owner`, `object id`, `model`, `quantity`,
`posição` (empty for none) and `efeitos`; the owner `@<account>` is the account's bank. In the database: tables `item` and `bank`.

### 1.3 Fields the reader has and the generator does not yet fill

| Field or table | Where it is in the reader | Status | Origin |
|---|---|---|---|
| `terceiro` of the effect (seven fields in `feiticos.txt`) | `parse_effects`, `spells.rs:494` to `:530` | The reader accepts the seven-field form; the generator does not write the value, so `terceiro` is 0. | Spec 42, R8-N1, pending item 1 |
| Dice of effect 108 (healing) in `feiticos.txt` | `Dice::parse`, `spells.rs:86`; `middle_jet` in `fight/ai.rs` | Without the dice, the influence of healing falls back to the current calculation (`min` and `max`). The change depends on the dice. | Spec 42 §4; spec 44, item 4 of the healing jet |
| Ninth field `ia` in `monstros.txt` | `monsters.rs:193` to `:200` | The reader accepts it. Spec 44 records that the table carried eight fields and asks that the generator export the AI. Not confirmed whether it already exports it. | Spec 44, "The data path" |
| Gathering skill table (id, profession, object or graphic, minimum level, item, XP, minimum and maximum respawn) | no reader; `jobs.rs:1` to `:4` says the generated data does not carry it | Missing. | Spec 45, §4, item 1 |
| Tool per profession | no reader | Missing. | Spec 45, §4, item 2 |
| Animation times per graphic (`in_use`, `readying`) | no reader | Missing. | Spec 45, §4, item 3 |
| XP of the profession table | none; `experiencia.txt` is the character one | Missing. | Spec 45, §4, item 4 |
| `groups`, `minSize`, `fixedSize`, `maxSize` in `grupos-mapas.txt` | `monsters.rs:193` | They arrive as `-1` when there is no data. | Header of `monsters.rs:4` to `:10` |
| Fields `c1..c5` and `i1..i4` in `monstros-fichas.txt` | `monsters.rs:357` | Optional. Not confirmed whether the generator writes them. | Reader |

### 1.4 Notes from the reading

- The header of `shops.rs:2` says `npc model:item model,item model`, with spaces, but the reader uses `npc:item,item`
  (`shops.rs:19` to `:24`). The reader's form applies; the header comment should be corrected.
- The headers of `monsters.rs:4` and of `npcs.rs:3` say that `-1` is "no" color, but the color reading uses
  `Color::from_hex` (`monsters.rs:219`). Not confirmed whether `-1` passes. Check before the validator.
- The header comment of `spells.rs` describes the six-field effect form that the generator writes today. The reader accepts it.

## 2. Format

### 2.1 Principles

1. The laboratory format is the text that the readers already accept. No line valid today changes meaning.
2. An absent optional field receives the same value the reader uses today (§2.4).
3. The data stays in a folder outside the repository. The repository keeps the format (this text), the validator and the
   synthetic sample (§3). No data file enters git.
4. The importer is the only producer of the files. The external generator goes out of use when the importer covers the same tables.

### 2.2 Version

A file `formato.txt` at the root of the data folder, with the line `formato:1`. No reader opens this file, so
it does not affect today's server. The validator reads the version: without the file, it warns and assumes `1`.

The version goes up when a line changes shape in an incompatible way (field removed, new required field, change of
separator). A new optional field does not raise the version, because the old reader ignores what it does not know, provided the
new field is at the end of the line.

### 2.3 What changes, per file

| File | Changes? | Detail |
|---|---|---|
| `feiticos.txt`, `feiticos-criticos.txt`, `feiticos-alvos.txt`, `feiticos-tipos.txt`, `feiticos-classe.txt` | Not in the format | The generator (or the importer) starts to fill the third value and the healing dice when they exist (§1.3). |
| `monstros.txt`, `grupos-mapas.txt`, `monstros-fichas.txt`, `monstros-recompensas.txt`, `drops.txt` | Not in the format | Fill `ia` (ninth field). `-1` still means "no data". |
| `experiencia.txt`, `itens.txt`, `lojas.txt`, `npcs.txt`, `dialogos` | No | Only correct the header of `lojas.txt` (§1.4). |
| `mapas/<id>_<data>.txt`, `--map-keys`, `--exits` | No | Same text. See §2.6. |
| `formato.txt` | New | Line `formato:1`. |
| `coleta-pericias.txt` | New, proposed | Eight fields: `skill:job:object:min_level:item:xp:respawn_min:respawn_max`. Proposal only; spec 45 decides the content. |
| `experiencia-oficios.txt` | New, proposed | Same form as `experiencia.txt` (`level:xp`), read by the same `Levels::parse` (`experience.rs:28`). |

Nothing else changes. The profession tool and the animation times stay out until spec 45 closes their form.

### 2.4 Value of an absent optional field

| Field | Absent | Effect | Reader |
|---|---|---|---|
| `ia` of `monstros.txt` | `0` | Not ported; uses the current behavior. | `monsters.rs:77` |
| `monstros-recompensas.txt` (line) | Zero reward | No XP nor kamas. | `monsters.rs:81` to `:86` |
| `drops.txt` (line) | Empty list | No drop. | `monsters.rs:119` |
| Fields `c1..c5` and `i1..i4` | `None` | Uses the default characteristics and numbers. | `monsters.rs:115` to `:117` |
| `feiticos-criticos.txt` (line) | Default result values | No special critical nor failure. | `spells.rs:131` to `:135` |
| `feiticos-alvos.txt` (line) | Area and targets empty; flags false; counts zero (the defaults of `feiticos.txt`) | Default spell behavior. | `spells.rs:266` to `:282` |
| `feiticos-tipos.txt` (line) | No type | Spell with no type. | `spells.rs:191` |
| Effect dice (`0d0+0` or absent) | No dice | `effect.dice` is `None`. | `Dice::is_none`, `spells.rs:93` |
| `terceiro` of the effect | `0` | Same as the current reader. | Spec 42, R8-N1 |
| Class without a line in `feiticos-classe.txt` | Empty list | No starting spells. | `spells.rs:465` |
| `lojas.txt` (NPC without a line) | Nothing for sale | | `shops.rs:3` to `:4` |
| `grupos-mapas.txt` (`-1`) | No data | One group only, as today. | `monsters.rs:8` to `:10` |
| `experiencia.txt` absent with folder given | Error | The reader refuses (`experience.rs:23`). There is no default value. | |
| Optional file absent | Not an error | The reader uses the table's empty value. | `spells.rs:478` to `:486` |

### 2.5 Validator errors

Each error comes out on one line in the format `file:line:field: message`, for example
`monstros.txt:12:level: not a number`. For errors between files (a `monster,grade` of `grupos-mapas.txt` without a sheet),
the line is that of the file that references it, and the field is that of the reference.

- All errors are listed, not only the first. The readers keep refusing at the first failure with the line number.
- Exit code `0` with no error and `1` with an error. Absence of a mandatory file is an error; absence of an optional one is a warning.
- Warning and error come out in the same format; the warning starts with `warning:` before the message.
- Field names are those of the table in §1.1, so that the error points to the same field as the documentation.

Checks between files: each `monster,grade` of `grupos-mapas.txt` has a sheet and a line in `monstros.txt`; each
sheet has a line in `monstros.txt`; each level of `feiticos-criticos.txt`, `feiticos-alvos.txt` and `feiticos-tipos.txt`
exists in `feiticos.txt`; each spell of `feiticos-classe.txt` exists; each item cited by `drops.txt` or
`lojas.txt` exists in `itens.txt`, when that file is in the folder (otherwise, a warning); each map of `--map-keys`,
`--exits` and `--start` exists in the pack.

### 2.6 Maps

The pack `mapas/<id>_<data>.txt` does not change. The validator checks: `id` matches the file name; `mapData` has ten
symbols per cell, all from the alphabet of `map.rs`; and the number of cells is the product of `width` by `height`
(rule to confirm, §5). The repository's converter remains the way to generate the pack. The importer should
reuse it or say why not.

## 3. Synthetic sample for tests

All numbers and names are invented. The sample copies no game data and is not a reference for
real values. It has: one map, two monsters, three spells and one gathering skill. The ids use ranges far from the
real ones. It stays in a test folder in the repository, with `formato.txt`.

- **Map** `900001`, date `0101000000`, 2 by 2 cells: four cells of ten symbols, generated by the test.
- **Monsters** `9001` (eight fields, no AI) and `9002` (nine fields, AI `1`), both at grade 1.
- **Spells** `9101` (neutral damage, level 1), `9102` (healing, level 1, dice `1d3+0`) and `9103` (no effect, level 1).
- **Gathering skill** `9201` (profession `7`, object `9301`, minimum level 1, item `9401`, XP 10, respawn from 30 to 60).

Content of the files (each line follows the format of §1):

```
# formato.txt
formato:1

# feiticos.txt
9101:1:3:1:4:1:100,4,6,0,0,0d0+0
9102:1:3:1:3:1:108,2,4,0,0,1d3+0
9103:1:2:0:0:1:-

# feiticos-classe.txt
90:9101:1:1
90:9102:1:2
90:9103:1:3

# monstros.txt
9001:1:9001:100:112233:445566:778899:1
9002:1:9002:100:112233:445566:778899:2:1

# monstros-fichas.txt
9001:1:1:20:4:3:0:10,10,10,10,10,10,10:-
9002:1:2:30:5:2:1:5,5,5,5,5,5,5:9101@1:0,0,0,0,0:0,0,0,0

# grupos-mapas.txt
900001:1:1:1:2:9001,1|9002,1

# monstros-recompensas.txt
9001:1:5:1:3

# drops.txt
9001:20001:-1:0:0:1000,1000,0,0,0

# experiencia.txt
1:0
2:100
3:300

# coleta-pericias.txt (proposto, §2.3)
9201:7:9301:1:9401:10:30:60
```

Notes on the sample:
- The sample spells use effect 100 (neutral damage) and 108 (healing), which are the numbers the server already recognizes.
  Effect 108 carries dice `1d3+0` to test the dice field.
- The `drops.txt` line cites item `20001`, which does not exist in the sample. The validator must give a warning, not an error, when
  `itens.txt` is not in the folder.
- The skill cites item `9401` and object `9301`, which are also not in the sample. The same warning applies.
- The sample has no `itens.txt`, `lojas.txt`, `npcs.txt`, `dialogos` nor map pack. These are left for step 2,
  if they need their own test.

## 4. Implementation order

Each step is tested on its own. No user data enters the repository in any step.

1. **Validator.** Command-line tool that reads a data folder and follows §2.2 to §2.6. It uses the same field rules as the
   readers, without copying the rules in two places: the step decides whether it extracts the fields or calls the readers.
   Tests with the sample of §3 (must pass) and with wrong lines, one per rule (each one must come out as
   `file:line:field`).
2. **Synthetic fixtures.** Create the folder of §3 in the repository, with the same bytes, and make the current readers
   load the sample in the server's tests. The validator runs over the same folder in the tests.
3. **Importer.** Tool in Rust that receives, as an argument, the folder of the user's data (outside the repository, never versioned), reads the
   source files and writes the format of §2. At the end, it runs the validator over the output and refuses to
   write if there is an error. It covers first the tables of §1.1 that the generator already covers and, then, those of §1.3.

The sample is the input of the importer's tests.

## 5. Pending items

- **P1.** Confirm with the output of the generator which fields of §1.3 it already writes (`ia`, healing dice, third value, `c1..c5`, `i1..i4`).
- **P2.** Decide the meaning of `-1` for colour in `monstros.txt` and `npcs.txt`. It is not confirmed whether the colour reader accepts `-1` (§1.4).
- **P3.** Correct the header comment of `lojas.txt` (`shops.rs:2`).
- **P4.** Spec 45 closes the content of `coleta-pericias.txt`, the profession tool, the animation times and the profession XP table (§2.3).
- **P5.** The skill `161` appears twice in the miner (spec 45, §6). The generated table has to say which one counts.
- **P6.** The origin of the exits file (`--exits`) has no generator. Define who writes it.
- **P7.** Confirm that the number of cells of `mapData` is `width` times `height` before the rule enters the validator (§2.6).
- **P8.** Decide whether the importer reuses the repository's converter for the map pack, or replaces it.
- **P9.** The validator repeats or calls the readers' rules (§4, item 1). Decide.

## 6. Importer

This section describes the tool `retro-importer` (crate `crates/importer`). It reads a MySQL SQL dump that the
user owns and writes the tables of §1 and §2. The repository keeps no game data: the tests use synthetic SQL
written by hand, and reading a dump runs only with the variable `DOFUS_RETRO_SERVER_DATA_DUMP`, which points to an
output folder outside the repository.

The order of the importer's parts is given in §6.8.

### 6.1 Input

- `--dump FILE`, repeatable. The files are applied in the order given. The first is the initial load; the following
  are update scripts (INSERT, UPDATE, DROP TABLE, CREATE TABLE). Tables that the importer does not read are skipped.
- `--out DIR`. The folder is created if missing. The output files have the name and the format of §1 and §2.
- `--only LIST`, separated by commas. Chooses the tables to write (`spells`, `monsters`, `experience`). Without the
  option, writes all of them.

### 6.2 SQL reader

The reader is generic: it does not know the game's tables. It reads as a stream, one byte at a time from a `BufRead`,
and processes one statement at a time. Memory grows only with the largest statement, never with the whole file.

Lexicon:
- whitespace is ignored;
- a line comment starts with `--` or `#` and goes to the end of the line;
- a block comment `/* ... */` is ignored, including `/*! ... */`;
- an identifier between backticks (`` `name` ``) and a bare word (`INSERT`, `NULL`) are word tokens;
- a single-quoted string: `''` inside it is one quote; the backslash escapes `'`, `"`, `\`, and the
  characters `n`, `r`, `t`, `0`, `Z` are worth the corresponding control (`\n`, `\r`, `\t`, byte 0, `\x1a`); any
  other character after the backslash is worth itself;
- number: integer with optional sign, or real with point and exponent. `NULL` is a value of its own.

Statements handled:
- `INSERT [INTO] table [(columns)] VALUES (…), (…), …;` adds one line per tuple. Without a column list, the
  order comes from the table definition.
- `UPDATE table SET column = value, … WHERE column = value [AND column = value …];` changes the rows that match the
  filter. The filter accepts only equalities joined by `AND`, with optional parentheses. Any other form is an error.
- `DROP TABLE table;` and `CREATE TABLE table (…);` empty the table. The `CREATE` also keeps the order of the columns:
  each item of the body that starts with a backtick and is not `PRIMARY`, `UNIQUE`, `KEY`, `INDEX` or `CONSTRAINT` is a column.
- Any other statement is skipped up to the semicolon that is outside a string.

Errors: the reader stops at the first error and states the file and the line (counted in the file, from 1). An `UPDATE` or
`INSERT` of a table that the importer reads, with an unknown column or a different number of values, is an error. A table
not read by the importer does not generate an error: the statement is skipped without being interpreted beyond what is necessary.

### 6.3 Spells

Source: the spell table of the dump. Each line carries the id, the sprite, the sprite text, the target (the normal and the
critical part separated by `:`), the type, the two state texts (caster must have / must not have) and six level texts.
A level `-1` in levels 5 and 6 means that the level does not exist; in levels 1 to 4 it is an error.

Level text: at least 20 fields, separated by `,`. Fields 0 to 15 are read by position, except 11, and 19 is the end-of-turn flag, also by
position (the reference reads it this way, whatever the size of the text). The next-to-last field is the required character level (written in
`feiticos-nivel.txt`, P-S1). Field 16 is not read (it is not required to be `-1`), and neither are fields 17 and 18; the required level is read from the next-to-last field, wherever it is. A
text with a comma inside the effects is read shifted, exactly as the reference reads it. AP that is not a number is worth 6, as in the reference. Text
that the reference itself cannot read (fewer than 20 fields, or a range, rate, limit, cooldown or level that is not a number) leaves the level
empty there too: it is not an error; the level is left out and counted as an expected skip (P-S6).

| Index | Content | Goes to |
|---|---|---|
| 0 | normal effects | `feiticos.txt`, `effects` |
| 1 | critical effects | `feiticos-criticos.txt`, `critical effects` |
| 2 | AP cost; empty is worth 6 (reference rule) | `feiticos.txt`, `AP` |
| 3 | minimum range | `min range` |
| 4 | maximum range | `max range` |
| 5 | critical rate | `critical rate` |
| 6 | failure rate | `failure rate` |
| 7 | line only | `feiticos-alvos.txt`, `line only` |
| 8 | needs line of sight | `LOS` |
| 9 | requires an empty cell | `needs empty` |
| 10 | changes the maximum range by effect 117 | `modifiable range` |
| 12 | limit per turn | `per turn` |
| 13 | limit per target | `per target` |
| 14 | cooldown in turns | `cooldown` |
| 15 | area, two characters per effect (criticals included); empty becomes `-` | `area` |
| last | the failure ends the turn | `failure ends turn` |

Flags: only the text `true` (case-insensitive) is true; any other text is false, as in the reference.

Effects: each effect is `id;min;max;terceiro;turnos;chance;dado` and the effects are separated by `|`. The importer swaps
`;` for `,`, keeps `|`, and applies these rules, all from the reference:
- an effect with five values after the id (no dice field) receives the dice `0d0+0`;
- dice written as `0` is also `0d0+0`;
- a chance that is not a number becomes `0` (the case of a dice written in the place of the chance);
- an empty item between `|` is discarded; an empty list is `-`; `-1` as the whole list is `-`.

Targets: `targets` is the normal part, one number per effect separated by `,`; the part after `:` is `critical targets`.
A number that is not a number becomes `0`, and an empty list is also `0` (reference). The two state texts of the spell
go to the last two fields of `feiticos-alvos.txt` in all its levels: empty becomes `-`, otherwise numbers separated
by `,`.

Writing, one line per level of each spell:
- `feiticos.txt`: `spell:level:AP:min:max:LOS:effects`;
- `feiticos-criticos.txt`: nine fields; the sprite text comes from the spell's sprite column, and `-` when empty;
- `feiticos-alvos.txt`: twelve fields: `spell:level:area:targets:line:empty:perTurn:perTarget:cooldown:modifiable:needed:forbidden`;
- `feiticos-tipos.txt`: `spell:type`, one line per spell. A negative type is "no type" and has no line (P-S7);
- `feiticos-classe.txt`: written empty, because the server reads the file and the dump does not carry the class table (P-S2).

A type above 255 is an error, and a repeated spell is an error. Any error prevents the writing of all the spell files.

### 6.4 Monsters and grades

Source: the monster table of the dump. Each line carries the id, the name, the sprite number, the alignment, and lists per grade
separated by `|` (level and resistances; attributes; spells; life; AP and MP; initiative; experience). It also carries
whole-monster fields: colours, the damage and summoning text, the AI, the minimum and maximum money, and the marks for capture,
boss and archmonster.

Each grade is an item of the grade list, in the format `nível@r1;r2;…;r7`. Grade `n` (from 1 to 12, starting at 1) takes the
item `n` of each list separated by `|`. If an item is missing in some list for a grade, the grade is skipped and appears in the
report as an error.

- `monstros.txt`: `monstro:grau:sprite:tamanho:cor1:cor2:cor3:nível:ia`. The size is `90 + 5 × grau`, a grade size rule that the
  laboratory's reference code applies. The colour `-1` means no colour and is written as it is
  (whether the colour reader accepts `-1` is open; see P2). The AI is the monster's, between 0 and 255.
- `monstros-fichas.txt`: `monstro:grau:nível:vida:PA:PM:iniciativa:r1..r7:spells:c1..c5:i1..i4`, separated by `:`;
  within each field, `,` separates the values. Resistances: the item `r1;…;r7` becomes `r1,…,r7`. Spells: `spell@level;…`
  becomes `spell@level,…`; `-1` becomes empty. `c1..c5` come from the grade's attribute list (five values). `i1..i4` come from the
  monster's damage and summoning text (four values separated by `;`, swapped for `,`).
- `monstros-recompensas.txt`: `monstro:grau:xp:kamas-min:kamas-max`. The `xp` comes from the grade's experience list; kamas
  come from the monster. A minimum greater than the maximum is an error.

### 6.5 Experience

The character's experience table is not in the dump: the update script that removed it (`DROP TABLE`) replaced it
with a table in the script data. The importer reads it from there (§6.11). The profession experience comes out through the same reading,
in `experiencia-oficios.txt` (§8).

### 6.6 Applying the updates

The root dump is the version later than most of the updates; the update scripts apply point changes.
The tests of §6.8 compare the output with the dump alone and with the dump plus the scripts. If the two outputs are equal
for the tables read, the order is recorded here; if they are not, the order of `--dump` decides and the report lists
what changed.

### 6.7 Report and refusal

The importer prints a summary per table (rows read, rows written, grade or spell skipped with reason) and exits with
code `1` when there is an error. With an error, it does not write the affected file. A final check calls the server's
readers over the output and refuses if any of them fails.

### 6.8 Order of the importer

| Step | Scope |
|---|---|
| 1 | Generic SQL reader with synthetic tests (§6.2) |
| 2 | Spells: `feiticos*.txt`, with `feiticos-classe.txt` empty (§6.3). The server loads the generated output |
| 3 | Monsters and grades, with rewards (§6.4 and §6.10). The map group is open (P-S4) |
| 4 | Character experience (§6.5 and §6.11) |
| 5 | Command line with script tables (§6.12) |

### 6.9 Rules settled by the reading

- **P-S1.** The character's required level (next-to-last field of the level text) goes to `feiticos-nivel.txt`, one line
  `feitiço:grau:nível` per level written. The server reads that table, and `SB` refuses the grade the character does not yet reach.
- **P-S2.** Open: find the table that links class to spell, to write `feiticos-classe.txt`.
- **P-S3.** The character's experience curve is read from the literal table of the script data, without a formula (§6.11).
- **P-S4.** Drops are written to `drops.txt` (§34). Map groups are covered in §6.14, and gathering skills in §8.
- **P-S6.** The levels of the dump in which the effects have commas between groups are read by position, as the
  reference reads them. Only a level that the reference itself does not read (fewer than 20 fields, or a number that does not read) stays out, counted as an
  expected skip. No such level occurs in the dump.
- **P-S7.** Open: a negative spell type (the dump has `-1` and `-2`) is treated as "no type". The reference keeps the
  type, but no rule of this table reads it. To be confirmed.
- **P-S8.** The format accepts a negative sprite (`-1` = cast without animation) and an effect with a negative id. The server reads such an effect as id 0 and keeps its position, because the zone and target of each effect
  are counted by position. Targets beyond the last effect are ignored. A short zone leaves the last effects without
  zone, and the game skips them. A spell type without levels is kept and never consulted.
- **P-S5.** The local check folder (outside the repository) receives the output of the dump. The server's load test
  runs only with the variable `DOFUS_RETRO_SERVER_DATA_DUMP` defined, and never enters the default test set.

## 7. Reader of the game script data tables

The game's data scripts (those that define professions, objects, animations and the XP table) are text in a
script language. The importer (§4, item 3) needs to read only the values from them, without running the code. This section fixes what the reader reads,
what it skips and what it returns. The reader sits in a module of its own in the importer (`scripts.rs`) and does not depend on a C library.

**What it reads** (only literals and names):
- tables `{...}` with a field by name (`id=6`), a field by key (`[ESTADO.PRONTO] = ...`) and positional (`{6000, 10000}`);
- texts between single or double quotes, with the usual escape backslashes (`\n`, `\t`, `\\`, `\"`, `\'`);
- integer and decimal numbers, with a minus sign, and `true`, `false`, `nil`;
- comments `-- ...` and `--[[ ... ]]`, including the `---@` annotations;
- assignments `local name = value` (valid for the file where they are) and `name = value` (globals, valid for the files
  read later in the same order);
- targets with a dot or bracket (`Objeto.Nome = ...`, `TABELA[1] = 0`);
- names already defined (`TABELA_XP`, `ESTADO.PRONTO`), which are worth the stored value. An undefined name is worth `unknown`,
  without an error: whoever uses the value decides whether that is enough.

**What it does not execute**: function calls (of object registration, of animation, of profession) are recorded as data,
with the name and the arguments already evaluated, in the order they appear. The importer interprets these calls; the reader
does nothing with them.

**What it skips**: function definitions (`function ... end`, `local function`), `for`, `while`, `if` and `do` blocks (up to the
matching `end`), and any expression outside the list above (operators such as `+`, `..`, `and`). A command that cannot be read
becomes a warning with the line; the reader goes on to the next command that starts on a new line, at the same level. A text
error (unclosed quotes) refuses the whole file.

**Known limit**: the reader does not run functions, so a value that exists only after a function call is not
read: it is worth `unknown`.

**Open items**
- The data files come from a copy of the game outside the repository: the importer decides which files to load and in
  what order. The order will be confirmed in the game's own startup script.
- The value `-1` as color (P2) is not handled here; the reader only reads the number.

## 8. Gathering files generated by the importer

The importer reads the game's profession tables with the reader of §7 and writes four text files (`bancadas-oficios.txt`, §10.2, comes with them). The names and the
form are proposed here; spec 45 closes the content. None of them has comments: one line per record, fields
separated by `:`, no spaces.

**`coleta-pericias.txt`**: `skill:job:object:min_level:item:xp:respawn_min:respawn_max`
- `skill`: number of the gathering skill (what the client sends in `GA500`).
- `job`: number of the profession (woodcutter 2, miner 24, alchemist 26, farmer 28).
- `object`: number of the interactive object that carries the skill in its own skill list (the object on the cell is what
  decides whether the skill counts, not the profession table).
- `min_level`, `item`, `xp`, `respawn_min`, `respawn_max`: the fields of the profession's list.
- One line per pair (skill, object). A skill that appears twice in the same profession keeps only the last
  one registered, as the game does (§5, P5). A skill without an object in the game does not generate a line; the importer warns.
- Sorted by skill and then by object.

**`ferramentas-oficios.txt`**: `job:type:N` or `job:none`
- `type:N` is the type of weapon that the profession requires (woodcutter 19, miner 21, farmer 22).
- `none` means that the gathering does not check a tool. This is the case of the alchemist: his list of ids goes into the craft, but
  in gathering the game only copies the type and a unique id field, which the list does not fill (spec 45, §9, pending item 1).

**`animacoes-coleta.txt`**: `graphic:object:in_use_ms:readying_ms`
- `graphic`: the graphic of the object on the map (the number the map carries in the object layer).
- `object`: the interactive object that the graphic represents (the game's graphics table).
- `in_use_ms`: duration of the transition to `inuse`; `readying_ms`: duration of the transition to `readying`.
- Only graphics of objects that have a line in `coleta-pericias.txt` enter. If the graphic has two animations, the last one counts.
- When the animation has no duration in one of the two frames, the line is not written and the importer warns.

**`experiencia-oficios.txt`**: `level:xp`
- The same form as `experiencia.txt` (§1.1), read by the same reader. Levels from 1 to 100, `xp` is the total experience
  that the level requires (the same convention as the character table).

**Pending items of this step**
- **P10.** The alchemist has no tool check in gathering (spec 45, §9, pending item 1).
- **P11.** The respawn and reward lists of the woodcutter carry a "fix" comment in the data itself; the
  table comes out as it is, and the check in the game is left for later.
- **P12.** The fisherman stays out of `coleta-pericias.txt`: his skills have another rule (success chance and time
  halved on a hit) that has not yet been ported.
- **P13.** The items and objects that the table cites are not checked against `itens.txt` in this step (the cross-file validation is in §2.5).
- **P14.** Object names that do not match the skill list (spec 45, §9, pending item 6). The generator follows the object's list
  and warns in each case; the table should only be used after the check in the game.
- **P15.** Object without animation time (spec 45, §9, pending item 7): the generator warns.

## 9. Fishing in the gathering format

**Fishing (P12, §8).** The fisherman enters `coleta-pericias.txt`, in the same table as gathering, with a rule
type of its own. This way fishing does not stay in a separate file.

**Extra, optional fields in `coleta-pericias.txt`.** Fishing has rules that the 8-field line does not keep (list of
items, list of rods and the rule type). Instead of a new file, the line gains three fields at the end. The old lines,
with 8 fields, remain valid: the reader accepts from 8 to 11 fields.

`skill:job:object:min_level:item:xp:respawn_min:respawn_max[:kind[:items[:rods]]]`
- `kind`: `fish` (common fishing: chance of success, time halved on a hit) or `fish-sure` (fishing that always succeeds,
  the right fish). Without the field, the line is gathering (rule of spec 45 §2 to §3).
- `items`: list of item ids separated by commas, without spaces; it is the list the game draws from. Without the field, or with the
  field empty, the `item` of the line applies. On the fishing line, the `item` field carries the first of the list.
- `rods`: list of rod ids separated by commas. A fishing line needs it. On gathering lines, without the field,
  the tool comes from the profession (`ferramentas-oficios.txt`).
- The reader refuses a `fish` or `fish-sure` line without `rods`, and a `kind` that is not one of the three.

**Writing by the importer.** The importer writes the new fields only on the fishing lines. The gathering lines come out with
8 fields, and the tests of §8 remain valid.

**Open items**
- **P16.** Reading order of the data. The fishing and gathering files use the same local names (the skill list and the
  rod list). The reading keeps only the last value of each name, so the fishing file has to be the last among those that
  define these names. The importer checks by the data field and warns if the fishing does not appear. Adjust when the
  reading has scope per file.
- **P17.** The fishing line uses the server's clock time (spec 45 §11, pending item 1). Time zone is left for the game clock.
- **P18.** The rare-fish constant of the data is not used. Not ported (spec 45 §11, pending item 3).
- **P19.** Rod distance (spec 45 §11, pending item 4). The line does not carry a distance; left for later.
- **P20.** Fish table by level: the data carries the item list, without the fish's level. It follows the data.
- **P21.** The rule for the sure hit of the right fish (skill 136) is in the body of a chance function, which the reader of §7 does not
  read. The importer marks `fish-sure` by that number, by hand. If the rule changes in the data, the mark has to change with it.
- **P22.** Two fishing objects have no animation in the data: object 100 (right fish, graphic 7544) and object 99 (strange
  shadow, graphic 7543). No animation is recorded for these graphics; the importer warns (as P15). Without the time,
  the transition does not return by itself: what the game does is pending.

## 6.10 Monsters, grades, sheets and rewards

Source: the monster table, read from the dump and the updates in the order of `--dump` (§6.6). It reads these columns: `id`,
`gfxID`, `grades`, `colors`, `stats`, `statsInfos`, `spells`, `pdvs`, `points`, `inits`, `minKamas`, `maxKamas`,
`exps` and `AI_Type`. Not read are `name`, `align`, `capturable`, `type`, `aggroDistance`, `isBoss` and `isArchmonster`
(P-M2). The aggro distance (`aggroDistance`) is not read by the importer; the converter outside this repository writes it to
`monstros-agressao.txt` (`monstro:distancia`, only greater than zero), read by the game server (spec 41 §27).

**Items and grades.** Each list per grade has one item per grade, separated by `|`. Item `n` (from 1 to 12) of `grades`
is `nível@r1;…;r7`; item `n` of `stats`, `spells`, `pdvs`, `points`, `inits` and `exps` is the rest of grade `n`. Items
beyond the 12th are ignored.

The rules below are those of the reference (reading per item, with the same fallback values), because the dump has
malformed grades and the reference server reads them this way:
- **Grade left out** (warning in the report, no error): the `grades` item has `@` and is wrong, or has no `@`
  and is not empty (for example `-1`, which is only the mark of a nonexistent grade and comes out without a warning); the level is not a
  non-negative integer; there are fewer than seven resistances (four to six are also left out, because the reference fails on them);
  the item's `stats` does not have five numbers (what comes after the fifth is ignored); the
  `spells` list does not have the item (except when the column is empty, `-1` or `||||`, in which case the grade has no spell).
- **Spell outside the spell table**: the pair `spell@nível` stays only if the spell table (§6.3) has that spell
  at that level. A pair that does not exist leaves the grade with a warning, and the others stay. The reference also leaves them out, without
  a warning, because the spell or the level does not exist for it. A pair that does not read as two numbers also leaves, with a warning.
  Empty or `-1` means no spell. As the spell table leaves out the levels of P-S6, such a pair leaves here
  too (P-M6).
- **Fallback value** (warning in the report): `pdvs` does not read, so life and initiative are worth `1`; the initiative is only
  read when the life is read. `points` does not read, so AP and MP are worth `3` and the experience is worth `10`; the experience is only
  read when AP and MP are read, and it is worth `10` when it does not read.
- **Error** (prevents the writing of the three monster files, §6.7): `id` or `gfxID` that is not a number; repeated `id`;
  `AI_Type` outside 0 to 255; color that is neither hexadecimal nor `-1`; minimum kamas greater than the maximum; `statsInfos` with
  fewer than four numbers (four values are read, whatever comes after is ignored).

**Numbering.** The grade that comes out in the file is counted from 1 among the grades written, without a gap: a grade left out
does not take a number, and the next one takes its number. This is the reference's rule. So the output grade is not
necessarily the source item.

**Outputs** (one line per grade written):
- `monstros.txt`: `monstro:grau:gfxID:tamanho:cor1:cor2:cor3:nível:ia`.
  Size is `90 + 5 × grau`, with the output grade. `ia` is the monster's `AI_Type`.
- `monstros-fichas.txt`: `monstro:grau:nível:vida:PA:PM:iniciativa:r1,…,r7:spells:c1,…,c5:i1,…,i4`. `spells` comes out
  as `spell@nível,…`. The numbers `i1..i4` come from `statsInfos`: damage, percentage damage, healing, summoning.
- `monstros-recompensas.txt`: `monstro:grau:xp:kamas-min:kamas-max`. Kamas come from the monster.

The three files come out together or not at all. A monster with no grade written does not enter any of them.

**Open items**
- **P-M1.** The server requires `grupos-mapas.txt` when loading `monstros.txt`. That file is written by §6.14. The load test
  reads the three monster files without it.
- **P-M2.** Capture, boss, archmonster fields and the monster type (`type`) are not written.
- **P-M6.** Monster spell pairs that point to spell levels left out by §6.3 (P-S6) also come out
  for lack of a spell. They come back without a code change if that level is read later.
- **P-M4.** The reference swaps the monster's wisdom for the sixth resistance value times three, when there are seven
  resistances. The importer writes `c1..c5` and `r1..r7` as they are; the rule is left for the server step that applies
  the monster attributes.
- **P-M5.** The reference has a short form of resistance (one, two or three entries, with commas and with effects
  of their own). The seven-value form of §6.10 does not represent it; the grades that use it are left out. Confirm
  what these grades are (to be confirmed against the reference data).

## 6.11 Character experience

Source: the `PlayerLevelExp` table of the script data, which is a literal list of values. This is the origin of the curve
(P-S3): the importer reads the values and computes no formula at all.

Rules:
- item `n` of the list is the total experience that level `n` requires. Level 1 is worth the first item (zero). The
  convention is the same as `experiencia.txt` (§1.1);
- the list must have the same size as `MaxPlayerLevel` (200 in the game); any other size is an error;
- each value is an integer, without a minus sign, and never falls below the previous one; a fall is an error;
- without the table, or with it not being a list, is an error.

Output: `experiencia.txt`, one line `nível:xp` per level, from 1 up to the maximum. It is written only if all the rules
pass.

## 6.12 Command line with the script tables

**New input: `--scripts FILE`.** The file is the user's data-script startup file; the paths it
loads are relative to its folder. The importer reads this file and follows its order:
- each load of a file (`requireReload`) reads that file;
- each load of a folder (`loadPack`) reads all the script files of the folder, in name order (P-I1);
- the calls of the startup file are data, they are not executed (§7).

**Tables.** `--only` accepts `spells`, `monsters`, `groups`, `experience`, `gathering`, `recipes`, `zaaps`, `catalogs` and `drops`. Without `--only`, it writes all those that have
an entry: `--dump` gives `spells` and `monsters`; `--scripts` gives `experience`, `gathering` and `groups`. Asking for a table without its input
is a usage error.

- `experience`: `experiencia.txt` (§6.11).
- `gathering`: `coleta-pericias.txt`, `ferramentas-oficios.txt`, `animacoes-coleta.txt` and `experiencia-oficios.txt`, and `bancadas-oficios.txt` (§10.2)
  (§8). The profession experience is the `JobLevelExp` table of the same reader.

**Errors.** Each table is written or refused on its own. A table with an error writes none of its files,
but the others go on. If any table had an error, the command exits with code `1`.

**Open items**
- **P-I1.** The order of the files of a whole loaded folder (`loadPack`) is by name. Confirm with the game; the
  order of `requireReload` is that of the startup file.
- **P-I2.** The command does not accept choosing the origin of the experience: the script table is the only one. If another origin
  is needed, a new step.

## 6.14 Monster groups of the maps

The groups are read from the map scripts (§6.16), which replace the source below. Source of this table: the `maps` table of the dump, read after the updates (§6.6). It gives, per map, the number of groups (`numgroup`),
the minimum size (`minSize`), the fixed size (`fixSize`), the maximum size (`maxSize`) and the candidate list
(`monsters`, pairs `monstro,grau` separated by `|`). The grade numbering comes from `monstros.txt` (§6.10): the importer
keeps, for each grade written, the output number it received.

**Output format** (what the server's reader already expects): one line per map,
`mapa:grupos:tamanhoMin:tamanhoFixo:tamanhoMax:monstro,grau|monstro,grau`. The four numbers come out as they are in the dump.

Rules:
- **Candidate.** Each pair of `monsters` becomes `monstro,grau` with the grade's output number (not the dump's). Empty and
  spaces are ignored. A pair that does not read as two numbers comes out with a warning. A pair whose grade was not written in `monstros.txt`
  (due to a grade error, or for being above 12) comes out with a warning and the others stay. The reference also leaves that pair
  out, without a warning, because the monster or the grade does not exist for it.
- **Map without candidate.** If no pair is left, the map comes out with a warning and no line. The reference does not create a group
  in that case either.
- **Error** (prevents the writing of this file, §6.7): the `maps` table or one of the columns read does not exist; `id`,
  `numgroup`, `minSize`, `fixSize` or `maxSize` that is not an integer; repeated `id`; the monster table has an error
  (without it there is no grade numbering, and the report says so).
- **Map numbering.** The order of the lines is by `id`, ascending.

**Output:** `grupos-mapas.txt`, one line per map with a candidate. The table enters `--only` as `groups`; it is read from the map scripts (`--scripts`, §6.16). It needs `monsters` in the same run, for the
grade numbering, even if `monsters` is not written in it.

**Open items**
- **P-M1.** The file is written, and the server reads it together with `monstros.txt`. Fixed-position groups stay out,
  which the `mobgroups_fix` table of the dump gives (map, cell, composition by monster,grade and level, and respawn
  time). The format above has no cell field nor fixed composition field; that calls for an extension of the format,
  with the server and with this section. Open as **P-G1**.
- **P-G2.** Number of groups zero or `-1`. The reference does not create a group when the number is zero (and not when it is
  less than one either). The server, today, puts a group when the number is less than one. The importer writes the number from the dump
  as it is, and the decision stays with the server. Divergence of the server, for a step of its own.
- **P-G3.** Fixed size. The reference draws the size of the groups that appear on the maps between `minSize` and `maxSize`,
  and does not use `fixSize` in that draw. Moreover, the group size is only taken as data when it is between 1 and 8; outside
  that it draws another. The server uses `fixSize` whenever it is at least one, up to 12. Divergence of the server,
  for a step of its own.
- **P-G5.** Extra monsters. The reference adds monsters to the group by draw, with a chance per monster, and these
  monsters are not in the dump. Left out.

## 6.15 Monster wisdom and resistance forms

**P-M4.** The rule is that of the reference: when the grade has resistances in the form of seven values, the grade's
wisdom is worth the sixth resistance value times three, and the value that came from the characteristic list is swapped. The server
already applies it in the calculation of the grade's attributes (`FightStats::of_monster_grade`, in the server's crate), coming from the
monster sheet step. The importer keeps writing `c1..c5` and `r1..r7` as they are. The test of
`crates/game-server/src/monsters.rs` (sheet with characteristics and numbers, and sheet without the two fields) confirms the value:
with the sixth value equal to 6, the wisdom gives 18, with or without characteristic.

**P-M2.** Open. Capture, boss, archmonster fields and the monster type do not enter the format of
`monstros.txt` (eight or nine fields) and the server does not read them. Writing them first calls for an extension of the format, with the
server, and this section. Without use in the server, there is nothing to write.

**P-M5.** Open. The short resistance form (one, two or three entries) does not fit the server's seven-value
format, and the reference gives these entries a meaning of their own that the server does not yet model. The three grades
of the dump that use it stay out, as in §6.10, until the reference data confirms what they are.

## 6.16 Groups from the map scripts

This section is the source of the groups. It replaces the source of §6.14 and closes the data part of **P-G1**. **P-G2** and **P-G3** belong to the
server and are in `41-servidor-jogo.md`, §14b.

**Source.** The groups come out of the map scripts loaded by the startup file (`--scripts`), and not from the
`maps` table of the dump. Each map is a `MapDef(id, ...)` followed by assignments to the same local name, such as
`map.mobGroupsCount = 3`. What the script does not assign is worth the game's default for the map: **3** groups, minimum size
**1**, maximum size **8**, no candidate and no fixed group. The `maps` table of the dump stays in the dump, but the
importer does not read it for groups. It is still needed to number the grades, by the monsters (§6.10).

**Rules the importer follows** (the game does it this way):
- **Number of groups** (`mobGroupsCount`). Zero or less does not create a random group. The importer writes the number
  as it is; the server decides (§14b of `41-servidor-jogo.md`).
- **Candidates** (`allowedMobGrades`, pairs `monstro, grau`). The grade is the number the game gives the monster's grade, which is the
  grade's position in the monster's list, from 1 (§6.10). A pair whose grade was not written in `monstros.txt` comes out with a
  warning and the others stay. The script's list applies to every script map, with the pairs repeated (each entry is
  a chance of the draw); a script map without the list has no candidate.
- **Size** (`mobGroupsMinSize`, `mobGroupsMaxSize`). It goes as it is. The scripts have no fixed size for a random group:
  the `tamanhoFixo` field comes out `-1`.
- **Fixed group** (`staticGroups`). Each item is a cell and a list of `monstro, {graus}`. Each monster enters with one of the
  grades of its list, drawn with the same chance for each grade. Cell `-1` means a free cell drawn at
  load. A monster without a grade written in `monstros.txt` comes out with a warning; a group without a monster comes out with a warning.

**Output format.** The line of the random groups keeps six fields. A seventh, optional field was added
for the fixed groups (a reader without it treats the map as having no fixed group):

`mapa:grupos:tamanhoMin:tamanhoFixo:tamanhoMax:monstro,grau|monstro,grau[:grupos fixos]`

- Fixed groups: `celula@monstro,grau,grau|monstro,grau;celula@...`. Within a group, each monster carries the list of
  grades (the output numbers); the groups are separated by `;`, and each one starts with the cell.
- Map without candidate and without fixed group: no line, with a warning. Map with a fixed group and no candidate: a line with the sixth
  field empty.

**Errors** (prevent the writing of `grupos-mapas.txt`): the startup file does not read; a `MapDef` without a numeric id;
a repeated id; no `MapDef` in the scripts; `mobGroupsCount`, `mobGroupsMinSize` or `mobGroupsMaxSize` that is not an
integer; `allowedMobGrades` or `staticGroups` that is not a list; a fixed group item without a cell or without a list
of monsters; the monster table has an error (without it there is no grade numbering).

**Reading the script folders.** The loading of a folder (`loadPack`) also goes through the subfolders, as the game does.

**Candidate grade.** The number the scripts give the grade is the grade's position in the monster's list (from 1), the same numbering as the game (it reads the grade with `get(grau)` over the grades numbered from 1 upward). The level values of the dump (60, 65, 70...) do not appear in the scripts.

**Open items**
- **P-G1.** The format reads and writes the fixed group, but the server does not yet place it on the map (it stays for
  the server's next step). The respawn time of a fixed group stays out, which the scripts do not carry.
- **P-G5.** Extra monsters of the map are not in the map scripts; they stay out.
- **Alignment.** The game only draws, for a random group, a monster of neutral alignment, and a group
  with no neutral candidate stays empty and does not appear. `monstros.txt` does not carry the alignment; it stays open until it
  enters the format, with this section.
- **Fixed group at the group limit.** When checking the map's group limit, the game adds the fixed
  groups twice. The server does not model this yet; it stays for the server's fixed-group step.

## 6.17 Dialogue response actions

Extends the `R` line of the `dialogos` file (§1.1), without changing the lines that already exist. `R<answer>:P<question>`,
`R<answer>:F` and `R<answer>:X` stay valid. The `R` line has `<answer>:<action>`; the action is one of these:

| Action | Format | Optional fields | Effect |
|---|---|---|---|
| show question | `P<question>` | no | shows the question |
| close | `F` | no | closes |
| complex action | `X` | no | closes (not yet done) |
| learn profession | `J<job>[,<success>[,<failure>]]` | `success` and `failure` are question numbers | §16 of `45-coleta.md` |
| items | `G<item>,<quantity>` | no | gives (above zero) or takes (below zero) |
| kamas | `K<amount>` | no | adds; negative takes |
| teleport | `T<map>,<cell>` | no | not yet done: closes as `X` |
| start mission | `M<mission>` | no | starts at the first step (`Im054;<mission>`) and closes (spec 41 §26) |
| advance mission | `A<mission>` | no | moves to the next step when the objectives of the current one are done; closes, without `Im` (spec 41 §26) |
| alignment | `Y<side>[,<switch>]` | `switch` is `1` to switch sides | the neutral character enters side `1`, `2` or `3`; with `switch` `1` also whoever already has a side; sends `ZC` and the sheet; closes (spec 41 §28) |

Examples (invented numbers): `R9201:J2` learns profession 2 and closes; `R9202:J14,9209,9210` learns 14 and shows
question 9209, or shows 9210 if the level is not enough; `R9203:G9101,3` gives 3 of item 9101; `R9204:G9101,-2` takes 2;
`R9205:K-50` takes 50 kamas; `R9206:M1` starts mission 1; `R9207:A1` advances mission 1 to the next step; `R9208:Y1` puts a neutral character on side 1.

Reading rules:

- A quantity, amount or mission number that does not read, or a quantity equal to zero, refuses the line with its number.
- An action `J`, `G` or `K` without the mandatory fields refuses the line.
- An `R` line with an action that is not in the table above is refused with the number, like the other lines it does not understand.
- The generator must write `X` for the responses that do a bank, shop or other action not listed.
- Generator mapping (from the response's source action, with the first field before `;`): giving an object `id,quantity` becomes `G<id>,<quantity>`; kamas becomes `K<amount>`; learning a profession becomes `J<job>`; starting a mission becomes `M<mission>`; advancing a mission step (`mission;step`) becomes `A<mission>`. A quantity or amount of zero, or one that does not read, and any other type (teleport, dungeon, shop, bank...) stay `X`. When the response has more than one source action, the generator joins those it understands with `+`, in the source order, with the question (`P`) last.
- **Several actions in one response.** `R<answer>:<action>+<action>...`: each part is one of the actions of the table, and an empty part or one that does not read refuses the line. The server runs `G`, `K`, `J` (without success or failure question), `M` and `A` in order, with each one's warnings going before the response; the last part decides how the dialogue goes on (`P` shows the question, the others close as always). Example (invented numbers): `R9210:M1+P9211` starts mission 1 and shows question 9211. Parts that are not `G`, `K`, `J`, `M` or `A` outside the last position are ignored. What the generator does not understand (teleport, dungeon...) leaves only what remains; if nothing remains, `X` applies.
- **Question reached only by `ifFalse`.** The generator follows the `ifFalse` of the questions with a condition and writes their `Q` line. The `Q` line takes `:<ifFalse>:<condition>` when the question has a condition and `ifFalse`. The condition comes out already normalized to the form the server reads: `=` becomes `==`, `!` becomes `!=`, `~` becomes `==`, `&` becomes `&&` and `|` becomes `||` (what already has two characters stays); `QE!182` comes out `QE!=182` and `QEt=745` comes out `QEt==745`. The server reads `==`, `!=`, `&&` and `||` (and still `&`, `|`) and `QEt==<step>` holds when the character is on that step of a mission in progress (`QEt!=` never holds). A condition type that the server does not know (`NPC`, `Ce`) stays as it is and the condition does not hold.

## 6.18 Monster alignment

Source: the `align` column of the `monsters` table of the dump, which belongs to the monster. The importer writes the same value in each
of the monster's grades. By the game, `-1` is the neutral alignment; the other values (`1`, `2`, `3`, and whatever
else the dump brings) come out as they are, without interpretation. A value that is not an integer makes the
monster come out with an error, as already happens with the AI or with the colors (§6.10).

**Format of `monstros.txt`.** A tenth, optional field enters, after the AI:

`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível:ia:alinhamento`

- A line with eight fields (no AI) or nine (with AI, without alignment) continues to be read. The missing alignment is `-1`
  (neutral), which is the value the game uses for the monsters of a random group.
- The importer always writes all ten fields.

**Game rule for a random group (the server follows it).**
- The draw of a random group takes only among the candidates of neutral alignment (`-1`), with the same chance for
  each one of them.
- A map with no neutral candidate does not receive a random group: the game does not create an empty group, and the map stays as a
  map without candidate (no random group; the fixed groups, when there are any, do not depend on this).
- The alignment does not change the size of the group nor the count of groups of the map. It only filters who can be drawn.

**Fixed group.** The game does not filter the monsters of a fixed group by alignment: each monster comes out of its own list of grades.
The alignment applies only to the random draw.

**Open items**
- **P-A1.** After the neutral groups the server creates a Bontarian guard group and a Brakmarian one, from the candidates of alignment 1 and 2 of the map, each one only below the group limit (the fixed one counts double); ids after the fixed ones (`monsters::guard_alignments`). As the neutral fills the limit, the guard only appears on a map with no neutral candidate.
- **P-A2.** Open. The game changes the group's alignment to that of the drawn monster
  (in the random draw, the neutral one is always the group's, so there is no effect today). No effect while only the neutral is drawn.
- **P-A3.** Open. An alignment value outside the set the game knows (for example `0`) has no rule recorded here.
  It is kept and does not draw in a random group, because only `-1` draws.

## 6.19 Fixed groups on the map and respawn time

This section covers the data and format part of **P-G1**. The placement on the map is in `41-servidor-jogo.md` §17.

**Source of the time.** A fixed group returns after being defeated, in another composition, when its respawn time passes.
The time comes from the `mobgroups_fix` table of the dump, column `Timer` (in milliseconds), by the pair (map, cell). The map scripts
do not carry time. When the dump has no line for the pair, the importer uses **30 000 ms**, which is the default value of the
`Timer` column in the game's schema. That is the only default time source that the game carries; see P-G1c.
- `mobgroups_fix` table absent from the dump: a warning, and every fixed group comes out with 30 000 ms.
- Column `mapid`, `cellid` or `Timer` absent, a value that is not an integer, or a negative `Timer`: an error, and
  `grupos-mapas.txt` is not written. The key is (map, cell); the table has its own primary key, so there is no repeated pair.

**Format.** The seventh field of `grupos-mapas.txt` gains the time in each item, after the list of monsters:

`mapa:grupos:tamanhoMin:tamanhoFixo:tamanhoMax:monstro,grau|monstro,grau:celula@monstro,grau,grau|monstro,grau!tempo;celula@...`

- `!tempo` is the group's time in milliseconds, always written by the importer.
- An old line, without `!tempo`, continues to be read: the server uses 30 000 ms.
- Cell `-1` still means a free cell drawn at placement. For it there is no line in `mobgroups_fix` (the pair
  does not exist), so it comes out with the default.
- The rules of candidate, grade and monster without grade (§6.16) do not change.

**Rules the server follows.**
- **Group limit.** The game adds the fixed groups twice when checking the map's limit: once in the group list
  and again in the fixed group list. With `F` fixed groups placed and `N` the number of groups of the map: if `2F` is at least
  `N`, the map does not receive a random group; otherwise, it receives `N` random groups (up to 50), without checking the limit
  again. The total of the map is the number of random ones plus `F`.
- **Order.** The game places the fixed groups at loading, before the random ones. The server draws them first, with the
  cells given or drawn, and the random ones use the cells that remain.
- **Grade of each monster.** Each monster comes out with one of the grades of its list, each one with the same chance.
- **Orientation.** The fixed group receives an odd orientation (1, 3, 5 or 7), drawn; map 11095 uses 3, as in the game.
- **Return.** Once a fixed group is defeated, it returns after the time in another composition (the grades are drawn again), as the
  game does when respawning. A group that did not keep a monster is not placed and does not count toward the limit.

**Open items**
- **P-G1.** The data (time from the dump, default of 30 000 ms) and the format (`!tempo`) are here; the placement and the limit
  are in `41-servidor-jogo.md` §17.
- **P-G1b.** Open. In the game, the time of a fixed group of a drawn cell (`-1`) is looked up by the drawn cell, which
  has no line in `mobgroups_fix`. By what the game's code does, that group never returns. Here it returns with the default
  of 30 000 ms, because the project chose the game's default when the data does not carry the time. To be confirmed.
- **P-G1c.** Open. The same holds for a group of a given cell without a line in `mobgroups_fix` (the case of the scripts that do not
  have a pair in the dump): the game finds no time and does not bring the group back. Here it returns with 30 000 ms. Confirm
  whether the default applies, or whether the group should stay defeated.
- **P-G7.** Open, of the server. The orientation of random groups today draws from 0 to 7; the game gives only odd. The
  fixed groups already follow the game; the random ones stay for their own step, so as not to change today's output without a test.
- **Distinct cells (server rule, `41-servidor-jogo.md` §4i).** The server does not allow two groups on the same cell. The game does not check this
  at placement; it stays as our rule until a decision is made.
- **Alignment and guards.** See P-A1 (§6.18).

## 6.20 Fixed groups with a real cell (`grupos-fixos.txt`)

The `mobgroups_fix` table of the dump carries the fixed groups of the dungeon rooms (for example 10360 to 10363, spec 50 §3), with the
cell, the composition and the return time; the reference server does not read this table. What it places on the maps is the
`staticGroups` of the map scripts and of the dungeons: the server tables generator (`gerar_tabelas_servidor.py`,
outside the repository) adds these groups to those of the table, and the script's one is worth more than the table's one on the same (map, cell), with the
grades written in the script (the return time is that of the table, or 30000 if the cell was not in it). The generator also gives the
candidates of `allowedMobGrades` to the map that the dump's monster column left with none. The file is separate,
**optional**: without it the server runs with no fixed table.

**Format.** One line per (map, cell), numbers only: `mapa:casa:monstro,grau,grau|monstro,grau:tempo`.
- `casa` is the group's real cell (never `-1`); `tempo` is the return time in milliseconds (`Timer` column of the dump).
- The composition column of the dump is `monstro,nivelMin,nivelMax` per monster. The generator swaps each monster for its grades
  whose level (`monstros.txt`) falls in the range. A monster with no grade in the range stays out; a group with no monster, too.
- Every `monstro,grau` must have a line in `monstros.txt` (same check as §6.19).
- Example lines, for rooms 10360 to 10363 (room 10364 is a treasure room and has no group):

```
10360:238:978,1|982,1,2,3|975,1,2|974,1,2,3:30000
10361:256:981,1,2|998,1,2,3|979,1,2|971,1|970,1|980,1:30000
10362:373:983,1|977,2,3|976,1,2|984,1,2,3|972,3,4:30000
10363:213:971,1,2|996,1|1001,1,2,3,4,5|983,1|978,1|981,1|980,1,2:30000
```

**The server** (`Table::with_fixed_groups`) reads the lines after `grupos-mapas.txt` and puts each group among the
fixed groups of the map, on the given cell and with the given time. A map without a line in `grupos-mapas.txt` gets one with only the fixed groups
(zero random groups, no candidates). An existing group on the same cell of the same map is replaced by the file's. A line
that does not read is refused with its number (`grupos-fixos line N`). The step follows §6.19 and `41-servidor-jogo.md` §21.

## 6.21 Capital costs per class (`custos-capital.txt`)

Each class has, for each base attribute, bands of the attribute's current base value; each band says how many
capital points a spend costs and how many attribute points it gives. The server tables generator
(`gerar_custos_capital.py`, outside the repository) reads the client's class table (fields `b10` to `b15`) and writes this
**optional** file, in the folder of the monster tables (`--monsters`). Without it only vitality rises.

**Format.** One line per class and attribute: `classe:atributo:limiar,custo,ganho;limiar,custo,ganho`.
- `atributo` is the number of `AB`: 10 strength, 11 vitality, 12 wisdom, 13 luck, 14 agility, 15 intelligence.
- `limiar` is the base value from which the band is worth (the first starts at 0, the thresholds rise); `custo` and `ganho`
  are integers greater than zero. The client writes only `[limiar, custo]` when the gain is 1.
- A line with another form, a repeated class and attribute, or thresholds that do not rise: the file is refused with the line number.

Example, intelligence of class 8 (cost 1 up to 19 points, 2 from 20 to 39, 3 from 40 to 59, 4 from 60 to 79, 5 from 80 onward):

```
8:15:0,1,1;20,2,1;40,3,1;60,4,1;80,5,1
```

The only band with a gain greater than 1 is the vitality of class 11 (`11:11:0,1,2`: one capital point gives two vitality).

**The server** (`BoostCosts`) handles `AB<atributo>` of strength, wisdom, luck, agility and intelligence: it finds the band of the
attribute's current base value (the last one with a threshold less than or equal to it), refuses without response if the capital is less than the
cost (or if the class and the attribute have no line, or in a fight), and otherwise spends the cost, adds the gain to the base value and
answers the sheet (`As`) with the base part of the attribute. The base value is kept in the character's record in the bank (version
6 of the record: six numbers in the order of the groups of the `As` sheet, with the bought vitality in slot 1; an old record loads with
zeros); the character's text line does not keep it. Vitality follows the usual rule (one point per one, except class 11)
and does not read the file. The characteristic and spell points **not yet spent** are kept in the record (version 7: two more numbers, `capital` and `spell_points`; an older record loads with zeros), so that leaving the game with points left over does not lose them.
At the start of the fight, the base value of strength, wisdom, luck, agility and intelligence adds to what the worn objects give (the hero's `FightStats`), so the bought intelligence raises fire damage by the usual formula.

## 10. Profession recipes

The creation of objects (spec 45, §18) reads the recipes from a text file. The importer writes it from the game's tables,
and the server reads it. No real data enters the repository: the sample is synthetic.

### 10.1 File `receitas.txt`

- It stays in the same folder as the gathering texts (`--gather`, §8). Without the file, the workshop creates nothing, and the server
  starts anyway.
- One line per (profession, skill, created object):
  `ofício:habilidade:objeto:modelo*quantidade;modelo*quantidade`
- Fields separated by `:`; ingredients separated by `;`, with `*` between model and quantity. No comment, no
  space, no blank line in the middle.
- The order of the lines matters: the creation uses the first recipe of the skill that matches the ingredients (spec 45, §18.2).
  The importer writes in the order of the profession's list and, within it, in the order of the skill.
- A model appears once per recipe. Quantity 1 or more.
- Format error (one field fewer, a number that is not a number, zero quantity, model repeated in the same recipe): the server
  refuses the whole file and exits with an error, as the gathering does.

Sample (synthetic, no real data):

```
2:101:9001:9101*1;9102*2
2:101:9003:9101*3
```

### 10.2 Importer input

- Command: `--only recipes` with a `--dump` (without `--scripts`). The table `jobs_data` (columns `id` and `crafts`) and the
  table `crafts` (columns `id` and `craft`) must be in the dump. Without either of them: an error, nothing is written.
- The `crafts` column of `jobs_data` has the segments `habilidade;objeto,objeto,...` separated by `|`. It gives the list of
  objects of each skill, in order.
- The `craft` column of `crafts` has `modelo*quantidade` separated by `;`, per created object.
- **Workbenches** (`bancadas-oficios.txt`, written by `--only gathering` together with the gathering): one line per graphic of
  workshop object, `gráfico:objeto:perícia,perícia,...`, read from the profession tool objects and the graphics
  table. The server, when the file is there, only opens the workshop if the cell's graphic offers the skill; without the file,
  any interactive cell serves.

### 10.3 Reading rules

- Unreadable skill segment: a warning, and the segment is skipped. The same rule applies to an unreadable number within the
  list.
- Object in the list without a recipe in `crafts`: a warning, and the line is not written (the game does not create that object either).
- Unreadable recipe, with zero quantity or with a repeated model: a warning, and the recipe is not written. The game does not create by
  it, because the ingredient count never matches.
- Output: `receitas.txt` in the `--out` folder, with the summary (number of recipes and of warnings) in the report.

### 10.4 Open items

- **P-R1.** The list of workshop objects (the part before the `;` of the `skills` column of `jobs_data`) does not come out yet:
  the link between the map cell and the interactive object is not in the tables (spec 45, §18.9, P9).
- **P-R2.** An object that appears in two skills (or in two professions) generates one line per pair, in list order.
  The order between them has not been confirmed in the game.
- **P-R3.** Magic professions (forgemagia and the like) have another path; their lines come out in the file, but the server
  does not use them yet (spec 45, §18.9, P12).

## 11. Zaap table

The zaap list (spec 41, §24) needs a place per map with a zaap: the zaap cell and the coordinates and the superarea
of the map, to compute the cost and to filter the list. The importer takes them from the map scripts and from the sector
tables of the login dump; the server reads the file. No real data enters the repository: the sample is synthetic.

### 11.1 File `zaaps.txt`

- It stays in the `--out` folder, like the other texts. Without the file, the server starts and no map has a zaap.
- One line per map with a zaap, in ascending map order:
  `mapa:célula:x:y:superárea`
- Fields separated by `:`, all integers, no space and no blank line in the middle. `x` and `y` may be negative.
- A map appears once. A negative cell is not a zaap: the map does not enter the file.
- Format error (one field fewer, a number that is not a number, repeated map): the server refuses the whole file and exits with
  an error, like the recipes.

Sample (synthetic, no real data):

```
1001:282:-3:5:2
1100:330:4:-2:2
```

### 11.2 Importer input

- Command: `--only zaaps` with `--scripts` (the map data folder, with the input file) and the login `--dump`.
  Without `--only`, the importer chooses `zaaps` when both inputs are given.
- From the login dump come the tables `world_base_sub_areas` (columns `id` and `area`) and `world_base_areas` (columns `id` and
  `superarea`). Without either: an error, nothing is written.
- From the map scripts come the map creation calls (`MapDef`): the first argument is the map, the 7th and the 8th are
  `x` and `y`, the 9th is the map's sector. The zaap cell is the `zaapCell` field that the script puts on the map. A map without that
  field has no zaap.
- The map's superarea is that of the sector: sector → area (`world_base_sub_areas.area`) → superarea (`world_base_areas`).

### 11.3 Reading rules

- Map with no sector or with a sector without an area in the dump: a warning, and the map is skipped (the server does not know which superarea it is
  in, so it does not list it).
- Cell or coordinate that is not an integer: a warning, and the map is skipped.
- Map that appears in two creation calls: an error, and nothing is written for zaaps.
- No map creation call in the scripts: an error, as the groups. Calls without a zaap: empty file, with the summary
  "0 zaaps".
- Output: `zaaps.txt` in the `--out` folder, with the summary (number of zaaps and of warnings) in the report.

### 11.4 Reading by the server

- The server reads `zaaps.txt` from the gathering texts folder (`--gather`, like the recipes). Without the folder or without the file,
  the table is empty. A line with a format error: the server exits with an error, as the recipes do.
- For each map, the server keeps the cell, the coordinates and the superarea. The destination map of a trip and the map
  where the character is must be in the table for the list and the cost to exist.

### 11.5 Open items

- **P-Z-T1.** The table's cell comes from the map script (field `zaapCell`), which is what the game uses for the destination of the
  trip. The map's interactive zaap object does not enter the count; if the object's cell and the script's differ on
  some map, the difference is not yet checked.
- **P-Z-T2.** Zaapis (small object with alignment, table `zaapi`) do not enter `zaaps.txt`: they go to `zaapi.txt`,
  `mapa:alinhamento`, written by the same `zaaps` step of the importer (spec 41, §24, "Zaapi").

## 27. NPC scripts

Optional file `roteiros-npc.txt`, read by `scripts::Scripts::parse` (`crates/game-server/src/scripts.rs`) via `--scripts FILE` (in the binaries `game-server` and `server`). Absent file: no scripts. A line with a format error: the server exits with an error and the line number. Empty lines and lines starting with `#` are ignored. Semantics in spec 41 §4h2.

One line per rule, four fields separated by `|`, only numbers and the words below. The rules of the same NPC apply in the file's order.

```
<npc>|<estado>|<answer>|<passos>
```

| Field | Values |
|---|---|
| `npc` | NPC model (the NPC's numeric name, as in `N<model>` of `dialogos`) |
| `estado` | `-` (any), `avail:<mission>`, `open:<mission>`, `done:<mission>`, `todo:<mission>:<objective>`, `has:<mission>:<objective>`, `step:<mission>:<step>`, `breed:<class>`, `item:<model>` (the bag has at least one), `friends:<n>` (the character's account has at least `n` friends, spec 23 §4); several conditions together joined by `+` (all hold) and `!` in front of one negates it (`open:181+has:181:1811+!has:181:1812`) |
| `resposta` | `-` (any), `0` (conversation just opened) or the number of the clicked answer |
| `passos` | list separated by `;` of `ask:<question>[:<answer>,<answer>...]`, `quest:<mission>`, `bring:<mission>`, `end`, `obj:<mission>:<objective>`, `take:<model>:<quantity>`, `xp:<points>`, `tp:<map>:<cell>`, `give:<model>:<quantity>`, `compass:<x>:<y>`, `fight:<monster>:<grade>[,<monster>:<grade>...]`, `ask:<question>:<answer>,...:name`, `ask:<question>:<answer>=<model>,...:held` (shows only the answers whose item model the bag has, in the order given), `end`, and at most one `else` (only after a `bring` or `take`), whose following steps run if it fails |

The objective and step numbers are those of the server's mission catalog (`quests::incarnam`), which uses its own numbers in several cases; the generator translates those of the reference game through a table. Examples: `848|open:180+todo:180:1803|0|obj:180:1803;ask:3683` completes the objective and shows the thank-you line; `858|open:181+has:181:1811+!has:181:1812|0|take:8528:1;obj:181:1812;ask:3659;else;ask:3659` takes the item, completes and speaks, or only speaks if it is missing; `868|open:183|3250|xp:5;obj:183:1831;end` gives experience, completes and ends; `872|-|3286|tp:10302:296` ends and takes to the map.

Primitives: `857|open:181+has:181:1811+!item:8528|0|give:8528:1;compass:1:1;ask:3653` puts the item in the bag (only when it does not yet have it, by the state `!item`), points the client's compass to the world coordinates (`IC<x>|<y>`) and speaks; `880|-|3333|fight:1002:2` ends the dialogue and starts the fight against a monster of the given grade (`524|avail:43|1878|quest:43;fight:469:2,469:3,469:4`: the list separated by commas puts an enemy of each model and grade; mission 43, on map 7423); `875|-|0|ask:3766:3397,7659:name` shows the question with the character's name as a parameter (`DQ3766;<name>|3397;7659`; `ask:<question>::name` is the form without answers). The compass takes coordinates because the server has no map position; the generator reads them from the `maps` language.

Example (NPC 870, mission 185):

```
870|avail:185|0|ask:3718:3258,3257
870|avail:185|3257|end
870|avail:185|3258|quest:185;end
870|open:185|-|bring:185;ask:3719:3259;else;ask:3720
870|-|3259|end
870|done:185|-|ask:3721
```

## 28. Mission table

Optional file `missoes.txt`, read by `quests::parse_table` (`crates/game-server/src/quests.rs`) via `--quests FILE` on `game-server`. Absent file: only the hand-written catalog (`quests::incarnam`). When a mission is in both, the hand-written catalog's one counts (`QuestTable::merge_missing`). A line with a format error: the server exits with an error and the line number. Empty lines and lines starting with `#` are ignored. Only numbers and our own words; no text.

Three kinds of line, in order: an `Q` opens the mission, each `S` below it is a step (in file order, adjacent to each other) and each `O` below the `S` is an objective of that step.

```
Q<mission>:<npc>:<condition>
S<step>:<xp>:<kamas>:<model/qty,...>:<question>
O<objective>:talk:<npc>
O<objective>:bring:<npc>:<model>:<qty>
O<objective>:defeat:<monster>:<qty>
O<objective>:discover[:<x>:<y>]
O<objective>:escort:<x>:<y>
O<objective>:later:<type>
```

`npc` is the starting NPC (0 = none) and `condition` the condition text of the source table, kept as it came (it may have `:`, which is why it is the last field). The start through the table `missoes-inicio.txt` reads this condition (section 28.1); the dialogue answer `M` does not read it. `question` is the dialogue question of the step's action `1|<question>`, empty if there is none. `talk` (type 1), `bring` (type 3) and `defeat` (type 6, alone) are the types the server fulfills. `discover` (type 4) does not carry a map number in the table, only the world coordinates when the objective has them. With coordinates, the server reads `DiscoverAt { x, y }`: the objective is fulfilled on arrival, by a map change, at any map at those coordinates, and, when the superarea of both maps is known, in the same superarea as the map the character came from (1,5 exists in Incarnam and in Amakna). The map positions (x, y, superarea) come from the `maps` language (`maps_pt.json`) via `--map-positions FILE` (`quests::load_positions`); without the file, no `DiscoverAt` is fulfilled. `discover` without fields stays `later`. `later` keeps the source's type and is not yet fulfilled. Type 9 (talking again with an NPC) carries the NPC in the same column as type 1 (objective 784: NPC 878), so the generator writes it as `talk:<npc>` and the server fulfills it by speaking to that NPC, like any `talk` (mission 190 opens and closes). Only a type 9 without an NPC would come out `later:9`; in the current table, none. A mission without a known step is not written.

Example (mission 173):

```
Q173:0:
S332:120:150::
O720:bring:846:384:3
S346:25:0::
O750:discover:5:1
```

The generator is `ferramentas/servidor/gerar_missoes.py`. Differences from the hand-written catalog: it uses the mission number as the step number and its own objective numbers, and puts `Discover(10307)` where the file has `discover` without a map.

### 28.1. Missions without a start (`missoes-inicio.txt`)

A rule of this port, a project decision. It is not a rule of the reference. The generator `ferramentas/servidor/gerar_inicio_missoes.py` (lines 1–10 and 23–57) lists the missions that the dialogue (`M`), the script (`quest:`) and the documents (`missao:`) do not start; the file's comment says that the reference server does not start them. The port starts them.

Sibling file of `missoes.txt`, read by `QuestOpenings::load`. Absent: nothing starts by this rule. Empty line or `#` is ignored. Format: `<mission>:npc:<model>` or `<mission>:auto`. Repeated mission or a line that does not read: the server refuses the file with the line number. The file's order is the order of choice.

- `npc`: opening the dialogue of that model starts at most one mission of the table, the first in file order that has not yet started, is not done, and whose `Q` line condition holds. A model that already gives a mission through the dialogue starts none of this table: a reachable answer with action `M<mission>` in `dialogos.txt`, or a step `quest:` in `roteiros-npc.txt` of that NPC. Those NPCs stay exactly as they were. The conversation that starts the `npc` mission fulfills none of its objectives; speaking again, later, is what fulfills an objective of talking to that NPC.
- `auto`: the mission starts when the player does something that counts for an objective of the first step (kill, reach a map, duel, answer), and that same action counts. Starting does not end the mission in the same action, unless the step has only that objective. Several `auto` that the same action fulfills all start, in file order. In a conversation, `npc` and `auto` compete for the same single place. A generic objective that the catalog fulfills on opening any dialogue (missions 6, 63, 78, 222, 401 and 492) does not start the mission: the first conversation would start all six and 63 would pay 3000 experience at once. Reaching any map also does not start the mission.
- The condition of the `Q` line is read only at this start. Empty allows. A text that the condition reader does not read does not allow. The dialogue answer `M` does not read this condition. The mission's minimum level also applies.

## 29. Documents and plaques

`documentos.txt`, in the server tables folder, generated by `ferramentas/servidor/gerar_tabelas_servidor.py` from the map scripts (`onObjectUseOpenDocument`) and from `Wanted.lua` (`startFromDocHref`). One line per fact, `#` is a comment:

- `placa:<map>:<cell>:<document>:<date>`: the object of the cell opens the document (14 plaques: 13 on 7460, 1 on 7411).
- `missao:<mission>:<document>`: the document's link can start the mission (11 missions of the board of 606).

The server reads with `Documents::parse` (`crates/game-server/src/documents.rs`); a malformed line or a repeated cell refuses the file. Without the file there are no plaques.

## 30. The twelve tables that were missing

The importer (`retro-importer --only catalogs`, `crates/importer/src/catalogs.rs`) reads twelve tables from the dump and writes one file per table. A table that is absent or without the expected column is not written; the others go on. A line that does not read is left out, with a warning. Name columns are not written. The server (`catalogs::Catalog::load`, `--gather` folder) reads each file: an absent file is worth empty, a bad line refuses the file. A repeated id refuses the file where the id is unique (challenges, morphs, schemes, tutorial, announcements). None of this changes the fight, the map or the object: the files only stay loaded.

`mercados.txt` remains the six-field file that `Markets` already read (`mapa:categorias:taxa:nível:anúncios:horas`). The importer writes the same format and keeps the first line of a map. The live announcements remain in the record; `anuncios-mercado.txt` is only the seed.

| File | Fields |
|---|---|
| `bandidos.txt` | mobs:mapas:tempo (lists with comma; time in milliseconds) |
| `desafios.txt` | id:xp:drop:por monstro:condições (the fight draws from this table; the engine keeps no table of its own) |
| `acoes-fim-luta.txt` | mapa:tipo:ação:args:cond (args and cond without `:`; the same map may repeat) |
| `monstros-extras.txt` | monstro:superáreas:subáreas:chance (empty area is worth; chance `-1` stays) |
| `morfos.txt` | id:gfx:feitiços:args (`0` has no list; otherwise text `@` and numbers; gfx may be `-1`) |
| `grupos-heroicos.txt` | id:mapa:casa:grupo:objetos:estrelas (group is `monstro,nível,nível` separated by `;`) |
| `grupos-heroicos-fixos.txt` | mapa:casa:grupo:objetos (the source has no stars) |
| `acoes-objeto.txt` | modelo:tipo:args (several lines of the same model; args may have `:`) |
| `esquemas-luta.txt` | id:casas (teams with `|`; each cell is two symbols of the path) |
| `tutorial.txt` | id:início:prêmio1:prêmio2:prêmio3:prêmio4:fim |
| `anuncios-mercado.txt` | id:mapa:dono:preço:quantidade:item:data (the date is the last field and may have `:`) |

Synthetic sample of `monstros-extras.txt`: `253::4,5:-1`.

How the game applies each one is in §33. Open: the output generator (P6). The `.auction` queue is not one of these twelve. The count check of the dump is in §34.

## 31. Map position and subarea

`retro-importer --only catalogs` also writes `mapas-posicao.txt`, one line `mapa:x:y:subárea` per map, read from the `mappos` column
(`x,y,subárea`) of the `maps` table of the dump (the first line of each map counts; a position that does not read is left out, with a warning;
subarea 0 means no subarea). The server reads the file in the `--gather` folder (`collectors::load_map_positions`): an absent file
is worth empty, a bad line refuses the file. It serves the guild's one-collector-per-subarea limit (spec 53 §6.5), the
coordinates of the collector's warnings and of the house list and the `LISTMAP` (spec 51). Command to regenerate in the pack:
`retro-importer --only catalogs --dump 04-game.sql --dump 05-update_game_16.04.23.sql ... --out <data-pack>/servidor/` (the
same dumps as the other tables of the database, in order 04 to 09).

## 32. Subarea table

`retro-importer --only catalogs` also writes `subareas.txt`, one line `subárea:área:conquistável:lado:vizinhas` per subarea
of the table `world_base_sub_areas` of the login dump (number, area, and `nearest_sub_areas`, the numbers of the neighboring subareas
separated by commas, empty for none), joined with `subarea_data` of the game dump (`alignement` is the starting side;
`conquistable` with value 0 means conquerable, and becomes `1` in the file; a subarea with no line there is not conquerable and has no
side). The first line of a subarea counts; a line that does not read is left out, with a warning. The server reads the file in the
`--gather` folder (`Conquest::load`): an absent file is worth empty (the conquest starts empty and the map's area acts as the subarea), a bad line refuses the file. **Command to regenerate in the pack** (the login dump goes in besides the game's, because the
subarea and neighbor table lives in it):
`retro-importer --only catalogs --dump 02-login.sql --dump 04-game.sql --dump 05-update_game_16.04.23.sql ... --out <data-pack>/servidor/`
(order 02, 04 to 09, the same dumps as the other tables). Regenerating also rewrites `mapas-posicao.txt`, which is the link
of the map to the subarea.

## 33. How the game applies the tables of §30

The tables are not only loaded: each one changes the game. `Catalog` stays kept in `Presence::catalog`. The `--gather` folder is read
also before the monster table (`Table::with_catalog`), because three tables put monsters on the maps.

- **Challenges (`desafios.txt`).** The fight draws the challenge from the table it receives (`Fight::with_challenge_table`, lines
  `(id, xp, drop, por monstro, condições)`). Without a table it draws nothing; there is no built-in table.
  The conditions and the per-monster bonus of the group are applied as in the reference.
- **Bandits (`bandidos.txt`, the last line).** Each map in the list gets a fixed group asleep with all the monsters of the line
  (the last of the fixed ones, cell drawn on waking; does not take a place from the map's random groups). `Presence::arm_bandits` puts it
  to sleep. `Presence::bandit_pop`, called by the groups' clock (`respawn_groups`), wakes it on a map of the list when there is no
  one standing and the time of the last appearance plus 6 to 18 hours has passed (the same number for the same appearance; a time of `0` or less
  appears at once). Once defeated, it goes back to sleep; only the bandits' clock wakes it (`bandits::Bandits`). The instant of the last appearance
  is not recorded: on restart the file's `tempo` applies.
- **Extra monsters (`monstros-extras.txt`).** For each line, a map of its subareas (with random groups and without a fixed group) is
  drawn by the monster's number, and the first random group of that map carries the monster in every generation. A chance above zero gives the
  monster also to each random group of the subarea's maps, that percentage of the times. The table has no line with superarea.
- **Heroic and fixed groups (`grupos-heroicos*.txt`).** Fixed group on the line's cell; each member takes the grades whose level is between the
  two levels of the line; does not return after being defeated. The object numbers belong to a single world and are not used; the stars
  are not used either.
- **Fight schemes (`esquemas-luta.txt`).** A map with monsters and without its own places (`posicoes-luta.txt` decides where there is a line) takes the
  places of a scheme of two teams, chosen by the map's number, if the places walk on the grid of 479 cells
  (`MapIndex::with_schema_places`).
- **End-of-fight action (`acoes-fim-luta.txt`).** On concluding the fight, each winner who stayed to the end runs the lines of the fight's map
  and of its type (0 duel, 1 aggression, 4 monsters, 5 collector) whose condition holds, in table order: 0 and 2 teleport, 4 kamas,
  5 objects, 7 save point, 24 and 25 morph and return, 40 and 42 start and advance mission. A number outside this list does nothing.
- **Object action (`acoes-objeto.txt`).** `OU` of a model that has lines runs their types (separated by `;`, arguments by `|`):
  0 teleport, 1 save point, 2 kamas, 26 objects; spends an object. Also: 6 (learns the spell, at grade 6 on
  map 10129 and at 1 on the others; refuses a spell that does not exist or is already known), 9 (forgets a profession; refuses what is not known, `Im149<job>`
  and `JR<job>`), 13 (learns the emote; refuses the known one), 14 (learns the profession, with the rules of the profession master; 27 asks for object 966 in the bag)
  and 24 (teleports only whoever has a side, and only to a map whose subarea the side holds). A refusal does not spend the object and stops the following types. Types 22
  and 23 (prism) are served before the table (`prism_place`, `prism_recall`). Type 25 (monster group) is not read: the reference reads the group after
  an `@` that the table's lines do not carry. The other types do nothing yet; a consumable without a line goes by the object's own life and energy
  effect.
- **Morphs (`morfos.txt`).** Action 24 (`morfo <id>`) is the full morph (`catalog_actions::wear_full_morph`). It swaps the character's figure for the morph's (`Presence::show_morph`, kept
  in memory, valid at the map entry, and notified to the map). It keeps on the character (`Character::full_morph`) the morph's spell list (`Morph::spell_list`: the place is a letter of the 64-letter alphabet, `_` without a place, or a decimal number when it has more than one character or the letter goes past 30) and, when the line has the twelve characteristics (`Morph::imposed_stats`: life, AP, MP, vitality, wisdom, earth, fire, water, air, initiative, own-sheet mark, dungeon mark), the imposed sheet. It sends new `SL` and `As`. With the own sheet the objects do not count, life is full, initiative adds the characteristics and prospecting is 100. A ghost is refused with `Im1185`. 25 and `UNFULLMORPH` return the figure, the spells (the class list was never touched) and the sheet. The morph stays only in memory (the reference keeps it on the character), and the dungeon mark does not yet end the morph at the end of the fight. A sheet with mark 0 does not change the sheet.

The seed of the market announcements (`anuncios-mercado.txt`) is empty in the dump: the object of each line points to a stored object that the importer does not import, so no line can be put on the market.
The `T` action is a script scene (§34). The `W` (marry) and `D` (divorce) actions of the priest come from the dialogue generator: the answer's type 102 becomes `W` and 103 becomes `D`
(`acao_resposta` of `gerar_tabelas_servidor.py`). They exist only after `dialogos.txt` is regenerated.

## 34. Drops, required level, count check and script scene

**`feiticos-nivel.txt`.** `retro-importer --only spells` writes `feitiço:grau:nível`, the character level that the grade asks for (the next-to-last field of the
grade's text), one line for each grade written in `feiticos.txt`. The server reads it (`SpellTable::with_required_levels`).

**`drops.txt`.** `retro-importer --only drops` (needs `--dump`; also reads the monster table and the item model table) writes
`monstro:objeto:ação:condição:teto:chance1,...,chance5`, one line per monster with a sheet and per object with a model. The monster's own lines
come before those of monster 0, which are valid for all. Action `-1` always, `-2` once per fight, the others with the condition after `:`. A
repeated line (same monster and object) counts as the last. When a later file of the dump redoes the table (`DROP TABLE`), an action line with level 0 (which is not the hunter's) returns to the action it had before the redo, or becomes a common draw (`-1`) if it is new. The reader keeps the earlier table (`Store::before_drop`).

**`--check`.** `retro-importer --dump ... [--scripts ...] --check` reads the same tables and prints, for each table of the dump with a file, one line per record, how many lines it read, how many it wrote and whether it lost any (`check: <table> read N written M ok|DROPS k`), and at the end the ones that lose. It
does not count the item rules (the file keeps only the item that has a rule), the recipes (two tables together) nor the script tables. The
line also carries the **expected skips** (`expected skips N (reason)`): lines that the reference itself leaves out, which do not count as loss.
The causes of the losses found by the check are in §35. No table loses lines.

**Script scene (`TC`, `TV`).** The server sends `TC<scene>|<data>`; the client plays the scene and answers `TV<0 or 1>|<cell>|<direction>`; the server puts the
character on the cell and, if it went to the end, follows the script. The reference starts a scene only by script (the call of the start-of-game tutorial
is commented out): the script of the four blacksmiths of the dungeons (models 1278 to 1281). `DC` on them sends question 7674 with answers 7695 and 7696; 7695
ends the dialogue and plays the dice scene (94 to 97); a won die gives object 11525, `Im0207` and plays the chest scene (98 to 101); a won chest takes the
character to map 1113, cell 199. 7696 takes to the same map without a scene. A scene not won takes nowhere. Code: `session/scenario.rs`.

## 35. `--check` losses: the rule for each table

The check found 10 tables that lost lines against the dump. Each one was read against what the reference does with the table.
The importer keeps everything the reference keeps, and what the reference also leaves out is an **expected skip** in the `--check` output,
with its reason.

| Table | Cause | Rule |
|---|---|---|
| spell levels (`feiticos*`) | the importer required `-1` in field 16; the reference does not read that field and reads the level by position, with the comma shifting the fields (and AP that does not read is worth 6) | corrected: no `-1` is required in field 16 |
| monsters | monsters with the empty grade list: the reference creates an empty model that no fight uses, and the files write monsters per grade | expected skip |
| monsters grades | grade items without `@` (marker), without a sheet item, without a spell item, and the short form (`1@`), which the reference also does not read: the reference leaves the grade out | expected skip; the short resistance form (P-M5) stays open and is **not** an expected skip |
| drops | an object without a model (the reference also skips it), and a monster without a grade (empty model, see above) | expected skip |
| pets | the gain of a familiar has a third field after `|` (`d6|368#369|757`); the reference reads only the first two | the third field comes out of the written line, because the server's reader refuses it |
| world_base_trunks | the importer refused a number less than 1; the reference accepts any number, and the dump has the chests with numbers -1 to -12, without a cell | the importer writes the number as it is; the server's reader keeps the negative number as its two's complement (it never collides with those the game creates) |
| extra_monster | list of subareas with a trailing comma (`8,71,`); the reference cuts the empty item at the end | the empty item at the end is discarded in every list of numbers |
| full_morphs | line break or space at the end of the spell text (ids 7, 8, 9 and 12) | the text is trimmed |
| objectsactions | type `-1` (the reference's empty effect), and a line break in the arguments | type `-1` is accepted (the server's reader too; no step comes out of it, and the object keeps going by its own effects); the line break at the end is trimmed |
| schemafights | line break at the end of the cell code (id 34) | the text is trimmed |

The package files that the server loads also differ in shape: Rust writes the format of this document, and the package keeps the converter's Python format. The `masmorras.txt` table of the package has edits from later changes and is not replaced. `mercados.txt`, `experiencia.txt` and `feiticos-tipos.txt` have the same data and differ only in the header.

## Spell tables from the importer

The tables `feiticos.txt`, `feiticos-criticos.txt`, `feiticos-alvos.txt` and `feiticos-nivel.txt` come from `retro-importer --only spells --dump 04-game.sql ... --dump 09-...sql --out <separate folder>`. The effect is written as `id,min,max,terceiro,turnos,chance,dados` (§6.3). An effect with six fields and no dice keeps its duration, and the effects 950 and 951 keep their state number; an earlier generator dropped both. `feiticos-classe.txt` is written empty (P-S2).

The server's tests (`game-server` and `server`) pass with these tables.
