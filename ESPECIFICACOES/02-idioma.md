# 02 — Language files

Implementation: `crates/retro-data` (`swf`, `avm1`, `lang`, `typed_lang`).

## 1. Where they are

- `versions_<língua>.txt`: one line `&f=` followed by items `tipo,língua,versão` (type, language, version) separated by `|`. It says which version
  of each type applies to the language. There are 38 types (spells, items, maps, dialogs, classes...).
- `swf/<tipo>_<língua>_<versão>.swf`: one Flash file per type, language and version.

## 2. Flash container

- 8-byte header: signature `FWS` (no compression) or `CWS` (the rest compressed with zlib), version, total size
  (u32, little endian).
- Then: the screen rectangle (the first 5 bits say how many bits each of the four numbers has; the rectangle takes
  `teto((5 + 4 × bits) / 8)` bytes), frame rate (2 bytes) and number of frames (2 bytes).
- Blocks: u16 LE header; type = high 10 bits, size = low 6 bits; size 63 means the real size is in a u32 LE right after it.
  Type block 0 ends the file. Type block 12 carries code.

## 3. Code

The language and map files use only a subset of the client language's stack machine: there are no jumps
or defined functions. Instruction: 1 byte of code; if ≥ 0x80, a u16 LE follows with the size of the data.

| Code | Effect |
|---|---|
| 0x00 | end |
| 0x88 | defines the constant table: u16 count, then zero-terminated texts |
| 0x96 | pushes values; each with 1 byte of type: 0 text (up to zero), 1 number of 4 bytes, 2 null, 3 undefined, 4 register (1 byte), 5 boolean (1 byte), 6 number of 8 bytes **with the two 4-byte halves swapped**, 7 integer of 4 bytes, 8 constant (index of 1 byte), 9 constant (index of 2 bytes) |
| 0x17 | discards the top |
| 0x1C | reads variable (pops the name, pushes the value) |
| 0x1D | writes variable (pops the value, pops the name) |
| 0x4E | reads field (pops the field name, pops the object) |
| 0x4F | writes field (pops value, field name, object) |
| 0x42 | builds list (pops the count and the elements; the first one popped is element 0) |
| 0x43 | builds object (pops the count and the pairs; in each pair the value comes out first, then the name) |
| 0x40 | creates new object (pops the type name, the count and the arguments) |
| 0x47 | sum (text if one of the sides is text) |
| 0x52 | calls method (pops name, object, count and arguments; pushes undefined) — appears once per file, for the domain permission |
| 0x3D, 0x4A, 0x4B | calls function, converts to number, converts to text (rare) |

Objects are references: `X = new Object()` and then `X[1] = {...}` changes the same object. Numeric keys become
text. Any other instruction is an error (so that wrong data is never silently returned).

Checked against the real files (without copying anything): the 532 files use only the instructions above.

## 4. Content

Each file writes control variables (`VERSION`, `FILE_BEGIN`, `FILE_END`) and one or more data variables (for
example, one letter for the type: an object whose keys are the entry numbers). The meaning of the fields of each
type is in the client dossier (outside this repository) and will be specified here type by type when the port
reaches it.

## 5. Types read with named fields (C9)

The port types only what the window uses now; the rest stays as a generic value. The files stay in the package at
`idioma/<tipo>_<língua>.json` (`idioma-1`). Reading rule: each entry is a numbered object (or a list with holes); an entry
with a required field missing or of another type is **skipped and counted** (`ignoradas`), and never breaks the
reading. An optional field that is missing becomes a neutral value (empty text, zero, empty list).

| File | Variable | Entry | Fields used |
|---|---|---|---|
| `maps` | `MA.m` | world map | `x`, `y` (coordinates, required), `sa` (subarea, required) |
| `maps` | `MA.sa` | subarea | `n` name, `a` area, `m` list of music (use not yet confirmed) |
| `maps` | `MA.a`, `MA.sua` | area, superarea | `n` name, `sua` superarea; the superarea is just the name |
| `audio` | `AUM`, `AUE` | music, effect | `f` file, `l` loop, `v` volume 0–100 (default 100), `o` offset |
| `audio` | `AUA` | ambient | `bg` background sounds, `n` sporadic, `mind`/`maxd` interval in seconds |
| `audio` | `AUMC`, `AUEC`, `AUAC` | constants | readable name → number |
| `classes` | `G` | class | `sn` short name, `ln` long name, `d` description, `s` starting spells |
| `items` | `I.u`, `I.t` | item, item type | `n` name, `t` type, `g` graphic (links to the attachment), `l` level; type: `n` |
| `spells` | `S` | spell | `n` name, `d` description, `l1` to `l6` levels (table below) |
| `monsters` | `M` | monster | `n` name and `g` sprite (required), `b` race, `a` alignment (−1 none), `d`, `k`, `s` (indicators not decoded), `g1`…`g10` grades: `l` level, `r` 7 resistances, rare `lp`, `ap`, `mp` |
| `monsters` | `MR`, `MSR` | race, super race | `n` name, `s` the one above (number as text); the key can be −1 |
| `dialog` | `D.q`, `D.a` | question, answer | the text, by the number the server sends |
| `npc` | `N.d`, `N.a` | non-playable (NPC), action | `n` name, `a` actions offered; action: the name. The appearance comes from the server |

**Spell level** (`SpellLevel`): list of 21 positions. Meanings deduced from the values and from the level fields of
the real server; position 11 has not been decoded (0 in 97 % of the levels).

| Position | Field | Position | Field |
|---|---|---|---|
| 0 | normal effects | 11 | not decoded |
| 1 | critical hit effects (null = none) | 12 | casts per turn (0 = no limit) |
| 2 | cost in AP | 13 | casts per target per turn |
| 3, 4 | minimum and maximum range | 14 | turns between casts |
| 5 | critical hit, "1 in N" (0 = never) | 15 | zone of each effect, two letters each (`12`) |
| 6 | critical failure, "1 in N" | 16, 17 | required states, states that prevent |
| 7 | only in line | 18 | minimum character level |
| 8 | requires line of sight | 19 | critical failure ends the turn |
| 9 | requires free cell | 20 | unique level number |
| 10 | range can be increased | | |

Each effect: `[efeito, parâmetro 1, parâmetro 2, parâmetro 3, turnos, chance %, condição, dados]` (missing parameter =
null; data such as `1d3+8`). A level in another format is skipped and counted.

"Área (Subárea)" and the world map coordinates give the map label in the interface. Check on the real files (behind
`DOFUS_RETRO_IDIOMA`, test `typed_lang`): the counts of maps, subareas, areas, classes, items and spells match the
dossier; 9,569 spell levels read, none skipped; 1,553 monsters (7,909 grades), 78 races, 20 super races, 1,191
non-playable characters and 8 actions. Questions and answers: 7,459 and 6,857 (the dossier gives 7,365 and 6,842, from
an earlier reading; the test only requires more than 7,000 and 6,500).

## 6. Own translation on top of the language

- The data pack may have `idioma/traducao_<língua>.json` (format `traducao-1`): `{"itens": {"<id>": "<nome>"}, "tipos": {...}, "profissoes": {...}}`. When the language is opened, each name there replaces the official language's; numbers the language does not have are ignored. An unreadable file is an error (better to fail than to show half).
- `monstros` too: the monster names change with the same glossary as the items, so that the item and the monster it drops from have the same name.
- The file stays only in the package, never in the repository: the names belong to the game. It is generated by a translation tool outside this repository.
- Measurement in the `pt` language (23/11): professions all in Portuguese; of the 11,641 items, the names already come in Portuguese, but they leave the proper names of creatures and places in English (664 words; the most common ones appear 30 to 64 times). The first translation replaces 20 of those names with Portuguese forms, decided by the meaning of the original French name (420 items change); the second, 10 more (462 items and 133 monsters). Agreement: when the glossary name becomes masculine and is the core of the name (at the start), the feminine adjective right after it passes to masculine through a small table ("Craquelador Polido"); in "Perna de X Conservada" the adjective agrees with "Perna" and does not change. Class names and words that are already Portuguese stay.
