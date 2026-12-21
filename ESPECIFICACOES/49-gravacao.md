# 49 — Saving the players' state (embedded database)

Author's decision (27/11): player state now lives in an embedded database, written in pure Rust, with no C dependency:
**redb**. The game data (spells, monsters, maps, recipes, world zaaps… read only, produced by the importer) keep living in text files
and do not change place.

## 1. What exists today

| State | Where it is today | Who writes it | Who reads it |
|---|---|---|---|
| login accounts (`conta:senha:apelido`) | text read at startup | nobody (read only) | login |
| characters (account, name, class, sex, level, colors, place, experience, kamas, life, energy, save point) | `characters.txt`, rewritten whole through a temporary file | create, delete, walk, fight, zaap, shop, bank, craft | server startup |
| character crafts (craft, experience) | `j…` suffix of the character's line | whoever saves characters | server startup |
| character bags | `inventarios.txt`, owner = character name | fight, shop, trade, bank, craft, creation | startup |
| account bank items | same file, owner `@<conta>` | bank | startup |
| bank kamas | `banco.txt` | bank | startup |
| known zaaps | memory only (lost on shutdown) | zaap | zaap |

The write points are in `characters.rs` (saving places, creating, deleting), `inventories.rs`, `bank.rs` and in the sessions
(`combat`, `movement`, `zaap`, `shop`, `bank`, `jobs`, `login`). Today one action writes up to three files at different moments;
a crash in the middle leaves the state half-done.

## 2. Single file and single transaction

- One file (`--store FILE`, by default next to the characters file, `estado.redb`) stores all the tables.
- **Each player action becomes exactly one write transaction.** Either all tables change, or none. There is no
  half-saved state, and a process crash between two writes leaves the last confirmed state.
- The server keeps the live state in memory (as before); the transaction writes a snapshot of it. The
  database is read at server startup.
- Without a file (unit tests, characters given as text), nothing is written, as today.

## 3. Tables

redb keys and values. The values are bytes in the format of section 4.

| Table | Key | Value |
|---|---|---|
| `meta` | text | bytes (`formato` = schema version, 1) |
| `account` | account name | password, nickname |
| `character` | character number (u64, from creation order; the server keeps numbering from 1 and pulling numbers on deletion, as before) | account, name, class, sex, level, three colors, place (optional), experience (optional), kamas, life (optional), energy, save point (optional) |
| `jobs` | character number | list of (craft, experience), in the order the character learned them |
| `item` | order in the list (u64, from 0; keeps the order of the bags) | owner, object number, model, quantity, position (optional), effects. The owner is the character's name, or `@<conta>` for the account's bank |
| `bank` | account | bank kamas (i64, always positive; no line = zero) |
| `zaaps` | character number | list of maps of the known zaaps, in the order they were learned |
| `friends` | account | list of friend accounts, in the order they were added (spec 23 §4; no line = empty list) |
| `enemies` | account | list of enemy accounts, same format (spec 23 §4) |

The character number follows the current behavior (its position in the list): deleting a character renumbers the following ones, and the
save of the same act rewrites `character`, `jobs`, `zaaps` already renumbered. The items stay under the **name**, which does not change.

## 4. Value format (versioned)

No serialization library: a writer and a reader of a few lines, in `crates/store/src/codec.rs`.

- First byte: **record version** (today 1). A reader refuses a version it does not know, with a clear message.
  A new field becomes version 2; the version 2 reader still reads 1.
- Unsigned and signed integers: fixed-width little-endian (u8, u16, u32, u64, i32, i64).
- Text: u32 with the size in bytes, then UTF-8.
- Optional: a byte 0 (absent) or 1 (present) followed by the value.
- List: u32 with the quantity, then the elements.
- Bytes left over after the last field are an error (corrupted record).

Records: `account` = password, nickname. `character` = account, name, class u16, sex u8, level u32, colors 3×i32, place
opt(u32 map, i32 cell), experience opt(u64), kamas u64, life opt(i64), energy i64, save point opt(u32, i32).
Version 4 of the character record appends, at the end, the quest book: list of (quest u32, step u32, list of
objectives done u32, completed u8). A record without that end (version 3 or earlier) reads an empty book (spec 41 §26).
Version 8 of the character record appends, at the end, the alignment: side u8, honor u32, dishonor u32, wings u8 (spec 41 §28); an older record reads neutral, without honor and without wings.
`jobs` = list(u32 craft, u64 experience). `item` = owner text, object u32, model u32, quantity u32, position opt(u8), effects text.
Version 2 of the item record appends the forge-magic well (i32) after the effects; version 1 reads well 0 (spec 48 §8).
`bank` = i64. `zaaps` = list(u32).

## 5. The module

`crates/store` (crate `store`, depends only on `redb`; `redb` 5.0.0 is the current version on crates.io). It does not know the
game's types: it offers simple records.

- `Store::open(caminho)` creates the file and the tables if missing; `Store::in_memory()` for tests.
- `Store::load()` reads everything in one read transaction and returns a `State` (accounts, characters, crafts, items, banks,
  zaaps).
- `Store::save_players(&Players)` deletes and rewrites the player tables (`character`, `jobs`, `item`, `bank`, `zaaps`)
  **in a single transaction**. The accounts are not touched.
- `Store::put_accounts(&[Account])` writes accounts (one transaction).
- Errors become `String` with the path/action, like the rest of the project.

Why rewrite the whole tables and not just the line that changed: the server already keeps the whole state in memory and
already rewrote the whole file on each action; a snapshot in one transaction keeps atomicity with the smallest change in
behavior. Writing only the changed lines is a possible optimization, without changing the format (pending item P1).

## 6. Change to the servers

- `game_server::persist::save(world)` joins characters, crafts, bags, bank and known zaaps into a snapshot and
  calls `Store::save_players`. All the session write points now call only this function (one transaction per
  action, instead of up to three files).
- The known zaaps are now read from the database at startup and written on each zaap learned (they **persist**).
- Login: accounts come from the database (`--store`); `Accounts::parse` remains for tests.
- The game data's text files do not change.
- Arguments: `server --store ARQUIVO` (login and game in the same process, a single file) replaces `--accounts` and
  `--characters`; `game-server --store ARQUIVO` and `login-server --store ARQUIVO` likewise. redb locks the file for one
  process only: the login and the game **separated** cannot open the same file at the same time (the login uses a file
  of accounts only, the game one of players); `server` is the normal mode.
- Creating a character writes only the new line, and deletion renumbers `character`, `jobs` and `zaaps` in the same
  transaction (the known zaaps are also renumbered in memory, which did not happen before).
- The old texts in specifications 21, 40, 41 and 46 (files `characters.txt`, `inventarios.txt`, `banco.txt`,
  `--accounts`) describe the import format; the write in use is this section (pending item P5: update those texts).

## 7. One-time import of the old texts

`server --store ARQUIVO --import-text DIR` reads `DIR/accounts.txt`, `DIR/characters.txt` (required) and
`DIR/inventarios.txt`, `DIR/banco.txt` (optional; if missing, empty lists) and writes everything to the database in a single transaction
(`Store::import`); refuses a database that already has characters (without overwriting) and a text with a bad line (writes nothing).
After importing, the command ends without serving. The old text is not deleted. The known zaaps did not exist in text: they start empty.

## 8. Tests

Storage: round trip of each record; unknown version refused; leftover bytes refused; a transaction that fails in the middle leaves
nothing (aborted); reopening the file returns the same state. Server: the tests that read the text of characters/inventories
now read the database; known zaaps survive reopening the database; text import.

## 9. Pending items

- P1. Write only the changed lines (today the whole snapshot).
- P2. Stable character number (today the position, which changes on deletion); it would require changing the deletion protocol.
- P3. Account passwords stored as the old text had them (no hash); password change does not exist.
- P5. Update the texts of specifications 21, 40, 41 and 46 that still talk about the text files.
- P6. The game's craft book does not renumber when a character is deleted (behavior that already existed in the files); only the
  database records follow the renumbering.
- P4. Backup of the file and migration to version 2 of the format when there are new fields.

## 10. Permanent character number (P2, P6)

The game gives each character a number at the moment of creation, drawn from a counter that only goes up; the number is never
reused and never changes, even when other characters are deleted. It is this number that the client receives in the list of
characters and returns when choosing or deleting. This section **replaces** the parts of sections 3, 6 and 9 that spoke of
renumbering on deletion.

- The `meta` table gains the key `next_character` (u64): the next number to give. It goes up together, in the same transaction, with every
  write that creates or writes a character line (it never goes down). On opening, the server uses the larger of this value and
  (highest existing number + 1); so the number of a deleted character, even the last one, does not come back.
- `Characters::create` uses the counter; `Characters::parse` (text) keeps numbering by the lines and starts the counter
  after the last one.
- Deleting a character in a single transaction: the `character` line, the `jobs` line, the `zaaps` line and the objects in its bag
  go away (owner = character name; the game deletes the character's objects along with it). Nothing is renumbered: neither characters, nor
  crafts, nor zaaps, nor objects. The account's bank is not touched. In memory, the craft book, the known zaaps, the
  bag and the saved place of the deleted character are forgotten; the others are not touched (P6 resolved).
- The name of a deleted character can be used again, and the new character starts with an empty bag (before, it inherited
  objects that were left orphaned).
- Files already written remain valid (the `character` keys were already numbers); the counter is computed from the highest
  number on the first opening.
- Tests: the number of a character created after deleting the last one is new; deleting the first does not change the number of the others
  (line, crafts, zaaps, place); the objects of the deleted one vanish and the others' stay; the counter survives reopening the
  file.

## 11. Write only what changed (P1)

Each action is still **one** transaction, but it now only writes the lines that changed. This section replaces the
paragraph "Why rewrite the whole tables" in section 5.

- `Store::save_players` receives the server's snapshot as before, and inside the transaction compares it with what the database already
  has, table by table: an identical line (same bytes) is not touched; a new or different line is written; a line that vanished from the
  snapshot is deleted. The tables are no longer deleted and recreated.
- The comparison reads the tables in the write transaction itself (the file belongs to a single process, so nobody changes the lines
  in the middle). The cost of reading is small next to rewriting; the gain is that the file pages of other characters are
  not touched and one character's action does not rewrite anyone else's bag.
- The reply is a `Changes` summary (lines written and deleted per table) for the tests and for the server to record.
- **Format 2 of the `item` table:** the key becomes the **object number** (unique in the world), and not the order in the list.
  With the order as the key, removing an object from the middle shifted and rewrote all the following ones, of all owners. When read, the
  objects come in ascending number order. The order inside the bag, which used to be the list's, becomes that of the number;
  this only differs when an object with a lower number entered after a higher one (a swap, for example). It is pending item P7 if the game
  shows another order.
- Migration: when opening a format 1 file, the `item` table is read again in the old order and rewritten with the new key, in the
  same transaction that changes `formato` to 2. Two objects with the same number refuse the opening (corrupted file).
- Tests: writing the same snapshot again changes no line; changing a character's kamas changes exactly one line of `character` and none
  of `jobs`, `item`, `bank`, `zaaps`; removing an object from a character does not touch the other's objects; a line that vanished is
  deleted; migrating format 1 to 2 preserves the objects; one character's action on the server does not touch the other's lines
  (`Changes` summary).

## 12. Passwords stored hashed (P3)

**What the login requires.** The client sends the password encrypted with the connection key (`#1` and pairs of symbols), and the key is
the one the server itself sent. The cipher is reversible by whoever has the key: the login decrypts it, obtains the password in plain text and
compares. So the server **needs the password in the clear for a moment, only in memory, during the check**, but
**does not need to keep it**: what stays in the file can be just a hash. There is no restriction requiring the password to be stored
readable. (The client's cipher protects nothing on the wire; the login only listens on 127.0.0.1.)

**Choice.** Argon2id, via the `argon2` crate (RustCrypto, pure Rust, no C code), with the crate's default parameters
(19 MiB memory, 2 passes, 1 lane, the recommended minimums for passwords), a random 16-byte salt per password. Reasons:
it is the algorithm recommended today for storing passwords, it costs memory (making GPU attacks more expensive), the parameters and the
salt stay inside the `$argon2id$v=19$m=...,t=...,p=...$sal$hash` chain itself, so the cost can be raised in the future
without changing the format, and the check is already constant-time in the crate. A fast function (SHA-256) was discarded: it lets
billions of passwords be guessed per second.

- The `store` crate now also depends on `argon2` (section 5 said only `redb`).
- Module `store::password`: `hash(clear)` returns the chain; `verify(clear, cadeia)` says whether it matches (an invalid chain
  becomes "does not match", never a panic).
- `account` record: version 2 (the password field is now called `password_hash`). The reader still understands version 1 (the
  old plain-text password), but the server never hands it to the login: when opening a format 2 file, the migration to
  **format 3** rereads each version 1 account, swaps the password for the hash and rewrites it as version 2, in the same transaction that
  changes `formato`. After that the file has no readable password left.
- `Store::put_accounts` and `Store::import` refuse a password that is not an Argon2 chain (so nobody writes plain text by mistake).
  Whoever has plain text calls `store::password::hash` first.
- Import of the old texts (`--import-text`): the text read from `accounts.txt` is turned into a hash on the way to the
  database. The text file is not changed (it stays readable on disk; deleting it after importing is up to whoever
  uses it).
- Login: the account read from the database carries the hash; the check decrypts the client's password and calls `verify`. Accounts read from
  text (`Accounts::parse`, only for tests and the import) still compare in the clear; they never come from the database.
- Speed-up: in the development tests the `argon2` crate is compiled with optimization (`[profile.dev.package.argon2]`),
  otherwise each hash would take more than a second.
- Tests: round trip of `hash`/`verify`; two equal passwords generate different chains (salt); wrong password, invalid chain
  and empty chain do not match; `put_accounts` refuses plain text; migration of format 2 hashes the accounts and the
  login with the old password still gets in; import writes a hash; login flow with an account from the database.
- Pending items: P8. Password change (the game has no command for it). P9. Redo the hash at login when the parameters
  change. P10. The check of an account that does not exist does not spend the time of a hash, which lets a local attacker
  discover account names by timing; irrelevant while the login only listens on 127.0.0.1.

## 13. Marriage, paddocks, gifts and eaten objects (T281, format 11)

The file format goes from 10 to 11 (older files open: the new tables are born empty). Four new tables,
each with its own record version (1), written only for the lines that changed (`sync_numbers`/`sync_texts`) and read in
`Store::load` for `persist::load`:

| Table | Key | Value |
|---|---|---|
| `marriages` | character number | the spouse; one line per married character, so a pair takes two (spec 41 §35). The replies of a marriage in progress are not written: restarting cancels the ceremony. The end of a marriage (`Marriages::end`) writes the removal of both lines |
| `paddock_states` | paddock map | owner (optional), guild (optional), asking price (optional), creation objects (cell, model, who put it, durability, maximum) (spec 52 §7.1). An untouched paddock has no line; the paddock table (`cercados.txt`) is data and the mounts placed stay in `mounts` (version 4) |
| `gifts` | account | list of (model, quantity, perfect) in the order they came in; an account without a gift has no line (spec 41 §3c) |
| `eaten` | number stored in effect 969 of the host | model and effects of the object eaten by the mimibiote (spec 48 §12b); the number counter restarts after the highest number written |

Who writes: `persist::save_marriages` (after the marriage), `save_paddocks` (buying, putting up for sale, removing an object; and the clock
of the paddocks, which spends durability, through `save_paddocks_of`), `save_gifts` (after `AG`) and `save_eaten` (after
`AEi1` and `AEi0`). Tests: one round trip per table in `store` (writes, repeats without writing, changes, removes, corrupted record
refused) and one restart-per-state test on the server (`persist::testing::reload` reads what the file stored).
Pending items: those of section 14.

## 14. Nickname, secret question, channels, shortcuts, craft options, public workshop and average price (T282, format 12)

The format goes from 11 to 12 (older files open: the new tables are born empty). The account record goes to version 3, which ends with the secret question (version 2 records read the question as empty). Five new tables, each with its own record version (1), written only for the lines that changed and read in `Store::load`:

| Table | Key | Value |
|---|---|---|
| `channels` | character number | the chat channels turned on, in the order they were turned on (`cC+`, `cC-`; spec 41 §4f); a character who never touched them has the starting channels and no line |
| `shortcuts` | character number | the bar's places: place, model and effects (`OrA`, `OrM`, `OrR`; spec 41 §33); an empty bar has no line |
| `job_options` | character number | by craft number, options (bits 1, 2 and 4) and public places (`JO`, spec 45 §15); a craft without an option does not enter |
| `workshops` | character number | just the key: the public workshop is open (`EW+`/`EW-`) |
| `market_sales` | object model | units sold and kamas paid, from which the average price of `EHP` comes (spec 41 §32) |

Login: `Accounts::attach(store)` links the login to the recording. `Accounts::set_nickname` (reply to `AlEr`) writes the account's nickname right away (`Store::set_account_nickname`, a transaction that reads and rewrites the record, without touching the hash) and `Accounts::set_question` writes the question (`Store::set_account_question`); `from_store` reads both on startup. The game has no package that changes the question, so only the API writes it.

Game: `persist::save_channels`, `save_shortcuts`, `save_job_options`, `save_workshops` and `save_sales` write after the action (`cC±`, `Or*`, `JO`, `EW±`, market purchase). On startup, `persist::load` delivers the rows and `main` applies them: `Chat::with_rows`, `Shortcuts::with_rows`, `Merchants::with_public`, `Markets::with_sale_rows` and, after `restore_jobs`, `JobBook::restore_options` (the option returns to the craft by its number, not by its place; a craft the character no longer knows is ignored).

Custom sets: the server does not store them (Retro 1.39 has no package for them; they stay in the client, `CustomSet*`).

Tests: one round trip per table in `store` (writes, repeats without writing, changes, removes, corrupted record refused), nickname and question in `store`, and a restart-per-state test: login (nickname via `AlEr` and question, reread by a new login), channels (`cC-*`), shortcuts (`OrA`, `OrM`, `OrR`), craft options (`JO`), public workshop (`EW+`/`EW-`) and average price (`EHB`).

Exact list of what remains of P1 to P4 and P6 (section 9): P1, P2, P3 and P6 are done (sections 10 to 12); P4 (file backup), P5 (update the old texts of specs 21, 40, 41 and 46), P8 (password change), P9 (new hash when the parameters change) and P10 (time of the nonexistent account) remain.

## 15. Prisms and sides of the conquest (T284, format 13)

The format goes from 12 to 13 (older files open: the new tables are born empty). Two tables, each with its own
record version (1), written only for the lines that changed:

| Table | Key | Value |
|---|---|---|
| `prisms` | absolute value of the prism number (the numbers are negative, `-105`, `-108`, ...) | side, level, map, cell, honor of whoever placed it, sub-area, area taken (-1 if the area already had a side) and the second of the clock when it was placed |
| `conquest_sides` | sub-area number, or of the area with 1 in the high half | the side that holds it (0 nobody); one line per sub-area in the table and per area already touched, so the dump's starting side does not come back after a prism falls |

Game: `persist::save_conquest` writes both after placing a prism (and after removing it). On startup, `main` reads `subareas.txt`
(spec 46 §32), creates the `Conquest` and applies the lines on top (`Conquest::with_rows`: first the sides, then the prisms; a prism
of a sub-area that the table does not know is left out). The prism's state (new for one hour, normal afterwards) comes from the stored second;
"in fight" is not stored (the fight does not survive a restart).

Tests: round trip per table in `store` (writes, repeats without writing, changes, removes, corrupted record refused) and a
restart test on the server (`session/prism.rs`: the object places the prism, the recording is reread and the `Conquest` comes back the same).

## 16. Secret answer and account points (T294, format 14)

The format goes from 13 to 14 (older files open). The account record (`account`) goes to version 4 and ends with the
answer to the secret question (text) and the account points (number); version 3 is read with an empty answer and zero points.

- The answer is asked when deleting a character of level 20 or more (`AD<id>|<resposta>`, spec 41 §3); an account with an empty answer refuses. Whoever
  writes it is `Store::set_account_answer` (the reference has it on the account; here no package changes it, it comes from the database or from `Accounts::set_answer`
  when the login gets the command).
- The points are the shops' currency `-2` (`lojas.txt`, spec 41 §4t): `Characters::spend_points` reads and writes in the same turn
  (`Store::account_secrets`, `Store::set_account_points`) and only deducts when there is enough. No command adds points yet.
- Tests: round trip in `store` (answer and points written, read on their own, account that does not exist) and, in the game, deleting with the
  right, wrong and no stored answer, and buying with points (charges, refuses and takes nothing when they are missing).

## 17. Last appearance of the bandit gang (T297, format 15)

The format goes from 14 to 15 (older files open). The time (milliseconds since 1970) of the bandit gang's last appearance is kept in the `meta` table, under the key `bandit_last` (an `i64`; absent: it never appeared here). `Store::put_bandit_last` writes only if it changed; `State::bandit_last` reads it. The server writes when the gang appears (`respawn_tick`) and, on startup, `Bandits::restore` keeps the later of the file's time and the catalog table's time, so the 6 to 18 hour wait is not drawn again on each restart. Test: `store` (write once and read) and `bandits.rs` (restore).
