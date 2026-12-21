# 49 — Saving the players' state (embedded database)

The player state lives in an embedded database written in pure Rust, with no C dependency: **redb**. The game data
(spells, monsters, maps, recipes, world zaaps: read only, produced by the importer) stays in text files and does not
change place.

## 1. What is saved, and where

| State | Table (§3) | Written by | Read by |
|---|---|---|---|
| login accounts (password hash, nickname, secret question and answer, points) | `account` | the login's commands (§12, §14, §16) | login |
| characters (account, name, class, sex, level, colors, place, experience, kamas, life, energy, save point) | `character` | create, delete, walk, fight, zaap, shop, bank, craft | server startup |
| character crafts (craft, experience) | `jobs` | whoever saves the character | server startup |
| character bags | `item` (owner = character name) | fight, shop, trade, bank, craft, creation | server startup |
| account bank items | `item` (owner `@<conta>`) | bank | server startup |
| bank kamas | `bank` | bank | server startup |
| known zaaps | `zaaps` | zaap | zaap, server startup |

All the writes go through `persist::save` (§6). Each player action is one write transaction (§2).

## 2. Single file and single transaction

- One file (`--store FILE`, by default next to the characters file, `estado.redb`) stores all the tables.
- **Each player action becomes exactly one write transaction.** Either all tables change, or none. There is no half-saved
  state: a process crash between two writes leaves the last confirmed state.
- The server keeps the live state in memory. The transaction writes a snapshot of it. The database is read at server
  startup.
- Without a file (unit tests, characters given as text), nothing is written.

## 3. Tables

redb keys and values. The values are bytes in the format of §4.

| Table | Key | Value |
|---|---|---|
| `meta` | text | bytes (`formato` = schema version, 1), and the keys of §10 and §17 |
| `account` | account name | password hash, nickname (§12, §14, §16) |
| `character` | character number (u64, permanent: §10) | account, name, class, sex, level, three colors, place (optional), experience (optional), kamas, life (optional), energy, save point (optional) |
| `jobs` | character number | list of (craft, experience), in the order the character learned them |
| `item` | object number (u64, unique in the world: §11) | owner, object number, model, quantity, position (optional), effects. The owner is the character's name, or `@<conta>` for the account's bank |
| `bank` | account | bank kamas (i64, always positive; no line = zero) |
| `zaaps` | character number | list of maps of the known zaaps, in the order they were learned |
| `friends` | account | list of friend accounts, in the order they were added (spec 23 §4; no line = empty list) |
| `enemies` | account | list of enemy accounts, same format (spec 23 §4) |

The items stay under the character's **name**, which does not change. The other tables of the player state are described
in §13 to §16.

## 4. Value format (versioned)

No serialization library: a writer and a reader of a few lines, in `crates/store/src/codec.rs`.

- First byte: **record version** (today 1). A reader refuses a version it does not know, with a clear message. A new
  field becomes version 2; the version 2 reader still reads 1.
- Unsigned and signed integers: fixed-width little-endian (u8, u16, u32, u64, i32, i64).
- Text: u32 with the size in bytes, then UTF-8.
- Optional: a byte 0 (absent) or 1 (present), followed by the value.
- List: u32 with the quantity, then the elements.
- Bytes left over after the last field are an error (corrupted record).

Records: `account` = password hash, nickname. `character` = account, name, class u16, sex u8, level u32, colors 3×i32,
place opt(u32 map, i32 cell), experience opt(u64), kamas u64, life opt(i64), energy i64, save point opt(u32, i32).
Version 4 of the character record appends, at the end, the quest book: list of (quest u32, step u32, list of objectives
done u32, completed u8). A record without that end (version 3 or earlier) reads an empty book (spec 41 §26).
Version 8 of the character record appends, at the end, the alignment: side u8, honor u32, dishonor u32, wings u8 (spec 41
§28). An older record reads neutral, without honor and without wings.
`jobs` = list(u32 craft, u64 experience). `item` = owner text, object u32, model u32, quantity u32, position opt(u8),
effects text. Version 2 of the item record appends the forge-magic well (i32) after the effects. Version 1 reads well 0
(spec 48 §8). `bank` = i64. `zaaps` = list(u32).

## 5. The module

`crates/store` (crate `store`, depends on `redb`, and on `argon2` for §12). It does not know the game's types: it offers
simple records.

- `Store::open(caminho)` creates the file and the tables if missing. `Store::in_memory` is for tests.
- `Store::load` reads everything in one read transaction and returns a `State` (accounts, characters, crafts, items,
  banks, zaaps).
- `Store::save_players(&Players)` compares the snapshot with the player tables (`character`, `jobs`, `item`, `bank`,
  `zaaps`) and writes only the lines that changed, **in a single transaction**. The accounts are not touched (§11).
- `Store::put_accounts(&[Account])` writes accounts (one transaction).
- Errors become `String`, with the path or the action, like the rest of the project.

## 6. Changes to the servers

- `game_server::persist::save(world)` joins characters, crafts, bags, bank and known zaaps into a snapshot and calls
  `Store::save_players`. All the session write points call only this function: one transaction per action.
- The known zaaps are read from the database at startup, and written on each zaap learned. They **persist**.
- Login: accounts come from the database (`--store`). `Accounts::parse` remains for tests.
- The game data's text files do not change.
- Arguments: `server --store ARQUIVO` (login and game in the same process, a single file). `game-server --store ARQUIVO`
  and `login-server --store ARQUIVO` work the same way. redb locks the file for one process only: the login and the game
  **separated** cannot open the same file at the same time, because the login uses a file of accounts only and the game
  one of players. `server` is the normal mode.
- Creating a character writes only the new line. Deleting a character removes its lines, with no renumbering (§10).
- The texts of specifications 21, 40, 41 and 46 (files `characters.txt`, `inventarios.txt`, `banco.txt`, `--accounts`)
  describe the import format. The write in use is this specification (§9, P5).

## 7. One-time import of the old texts

`server --store ARQUIVO --import-text DIR` reads `DIR/accounts.txt` and `DIR/characters.txt` (required), and
`DIR/inventarios.txt` and `DIR/banco.txt` (optional; if missing, the lists are empty). It writes everything to the
database in a single transaction (`Store::import`). It refuses a database that already has characters (it does not
overwrite), and a text with a bad line (it writes nothing). After importing, the command ends without serving. The old text
is not deleted. The known zaaps do not exist in the text: they start empty.

## 8. Tests

Storage: round trip of each record; unknown version refused; leftover bytes refused; a transaction that fails in the middle
leaves nothing (it is aborted); reopening the file returns the same state. Server: the tests that read the characters and
the inventories read the database; known zaaps survive reopening the database; text import.

## 9. Pending items

- P4. Backup of the file, and migration to a later version of the format when there are new fields.
- P5. Update the texts of specifications 21, 40, 41 and 46 that still talk about the text files.
- P7. The order inside a bag is the object number (§11). If the game shows another order, the key changes.
- P8. Password change: the game has no command for it.
- P9. Redo the hash at login when the Argon2 parameters change.
- P10. The check of an account that does not exist does not spend the time of a hash, which lets a local attacker
  discover account names by timing. It is irrelevant while the login listens only on 127.0.0.1.

## 10. Permanent character number

The game gives each character a number at the moment of creation, drawn from a counter that only goes up. The number is
never reused and never changes, even when other characters are deleted. It is this number that the client receives in the
list of characters, and returns when choosing or deleting.

- The `meta` table has the key `next_character` (u64): the next number to give. It goes up together, in the same
  transaction, with every write that creates or writes a character line, and it never goes down. On opening, the server
  uses the larger of this value and (highest existing number + 1). So the number of a deleted character, even the last
  one, does not come back.
- `Characters::create` uses the counter. `Characters::parse` (text) keeps numbering by the lines and starts the counter
  after the last one.
- Deleting a character is one transaction: the `character` line, the `jobs` line, the `zaaps` line, and the objects in its
  bag go away (owner = character name; the game deletes the character's objects along with it). Nothing is renumbered:
  neither characters, nor crafts, nor zaaps, nor objects. The account's bank is not touched. In memory, the craft book,
  the known zaaps, the bag, and the saved place of the deleted character are forgotten. The others are not touched.
- The name of a deleted character can be used again, and the new character starts with an empty bag.
- Files already written remain valid (the `character` keys were already numbers). The counter is computed from the
  highest number on the first opening.

Checked by tests: the number of a character created after deleting the last one is new; deleting the first character does
not change the number of the others (line, crafts, zaaps, place); the objects of the deleted one vanish, and the others'
stay; the counter survives reopening the file.

## 11. Write only what changed

Each action is one transaction, and it writes only the lines that changed.

- `Store::save_players` receives the server's snapshot, and inside the transaction compares it with what the database has,
  table by table. An identical line (same bytes) is not touched. A new or different line is written. A line that vanished
  from the snapshot is deleted. The tables are not deleted and recreated.
- The comparison reads the tables in the write transaction itself. The file belongs to a single process, so nobody changes
  the lines in the middle. The gain is that the file pages of other characters are not touched, and one character's action
  does not rewrite anyone else's bag.
- The reply is a `Changes` summary (lines written and deleted per table), for the tests and for the server to record.
- **Format 2 of the `item` table:** the key is the **object number** (unique in the world), not the order in the list. With
  the order as the key, removing an object from the middle shifted and rewrote all the following ones, of all owners. When
  read, the objects come in ascending number order. The order inside the bag is therefore that of the number. It only
  differs when an object with a lower number entered after a higher one (a swap, for example).
- Migration: when opening a format 1 file, the `item` table is read again in the old order and rewritten with the new key,
  in the same transaction that changes `formato` to 2. Two objects with the same number refuse the opening (corrupted file).

Checked by tests: writing the same snapshot again changes no line; changing a character's kamas changes exactly one line of
`character`, and none of `jobs`, `item`, `bank`, `zaaps`; removing an object from a character does not touch the other's
objects; a line that vanished is deleted; migrating format 1 to 2 preserves the objects; one character's action on the
server does not touch the other's lines (`Changes` summary).

## 12. Passwords stored hashed

**What the login requires.** The client sends the password encrypted with the connection key (`#1` and pairs of symbols).
The key is the one the server itself sent. The cipher is reversible by whoever has the key: the login decrypts it, obtains
the password in plain text, and compares. So the server **needs the password in the clear for a moment, only in memory,
during the check**, but it **does not need to keep it**: what stays in the file can be just a hash. The client's cipher
protects nothing on the wire; the login only listens on 127.0.0.1.

**Choice.** Argon2id, via the `argon2` crate (RustCrypto, pure Rust, no C code), with the crate's default parameters (19 MiB
of memory, 2 passes, 1 lane, the recommended minimums for passwords), and a random 16-byte salt per password. The
parameters and the salt stay inside the `$argon2id$v=19$m=...,t=...,p=...$sal$hash` chain itself. So the cost can be
raised in the future without changing the format, and the check is constant-time in the crate. A fast function (SHA-256)
was not used: it lets billions of passwords be guessed per second.

- The `store` crate depends on `argon2`.
- Module `store::password`: `hash(clear)` returns the chain. `verify(clear, cadeia)` says whether it matches. An invalid
  chain becomes "does not match", never a panic.
- `account` record: version 2 (the password field is called `password_hash`). The reader still understands version 1 (the
  old plain-text password), but the server never hands it to the login. When a format 2 file is opened, the migration to
  **format 3** rereads each version 1 account, swaps the password for the hash, and rewrites it as version 2, in the same
  transaction that changes `formato`. After that, the file has no readable password left.
- `Store::put_accounts` and `Store::import` refuse a password that is not an Argon2 chain, so nobody writes plain text by
  mistake. Whoever has plain text calls `store::password::hash` first.
- Import of the old texts (`--import-text`): the text read from `accounts.txt` is turned into a hash on the way to the
  database. The text file is not changed; deleting it after the import is up to whoever uses it.
- Login: the account read from the database carries the hash. The check decrypts the client's password and calls `verify`.
  Accounts read from text (`Accounts::parse`, only for tests and the import) still compare in the clear. They never come
  from the database.
- Speed-up: the `argon2` crate is compiled with optimization in the development profile (`[profile.dev.package.argon2]`).
  Otherwise each hash would take more than a second.
- Pending: P8, P9 and P10 (§9).

Checked by tests: round trip of `hash` and `verify`; two equal passwords generate different chains (salt); a wrong
password, an invalid chain and an empty chain do not match; `put_accounts` refuses plain text; migration of format 2 hashes
the accounts, and the login with the old password still gets in; import writes a hash; login flow with an account from the
database.

## 13. Marriage, paddocks, gifts and eaten objects (format 11)

Format 11 adds four tables, each with its own record version (1). They are written only for the lines that changed
(`sync_numbers` and `sync_texts`), and read in `Store::load` for `persist::load`. Older files open, and the new tables start
empty.

| Table | Key | Value |
|---|---|---|
| `marriages` | character number | the spouse. There is one line per married character, so a pair takes two (spec 41 §35). The replies of a marriage in progress are not written: restarting cancels the ceremony. The end of a marriage (`Marriages::end`) writes the removal of both lines |
| `paddock_states` | paddock map | owner (optional), guild (optional), asking price (optional), creation objects (cell, model, who put it, durability, maximum) (spec 52 §7.1). An untouched paddock has no line. The paddock table (`cercados.txt`) is data; the mounts placed stay in `mounts` (version 4) |
| `gifts` | account | list of (model, quantity, perfect) in the order they came in. An account without a gift has no line (spec 41 §3c) |
| `eaten` | number stored in effect 969 of the host | model and effects of the object eaten by the mimibiote (spec 48 §12b). The number counter restarts after the highest number written |

Who writes: `persist::save_marriages` (after the marriage), `save_paddocks` (buying, putting up for sale, removing an object,
and the clock of the paddocks, which spends durability, through `save_paddocks_of`), `save_gifts` (after `AG`), and
`save_eaten` (after `AEi1` and `AEi0`).

Checked by tests: one round trip per table in `store` (writes, repeats without writing, changes, removes, corrupted record
refused), and one restart-per-state test on the server (`persist::testing::reload` reads what the file stored).

## 14. Nickname, secret question, channels, shortcuts, craft options, public workshop and average price (format 12)

Format 12 adds five tables, each with its own record version (1). They are written only for the lines that changed, and
read in `Store::load`. Older files open, and the new tables start empty. The account record is version 3. It ends with
the secret question. Version 2 records read the question as empty.

| Table | Key | Value |
|---|---|---|
| `channels` | character number | the chat channels turned on, in the order they were turned on (`cC+`, `cC-`; spec 41 §4f). A character who never touched them has the starting channels and no line |
| `shortcuts` | character number | the bar's places: place, model and effects (`OrA`, `OrM`, `OrR`; spec 41 §33). An empty bar has no line |
| `job_options` | character number | by craft number, options (bits 1, 2 and 4) and public places (`JO`, spec 45 §15). A craft without an option does not enter |
| `workshops` | character number | just the key: the public workshop is open (`EW+`/`EW-`) |
| `market_sales` | object model | units sold and kamas paid, from which the average price of `EHP` comes (spec 41 §32) |

Login: `Accounts::attach(store)` links the login to the recording. `Accounts::set_nickname` (reply to `AlEr`) writes the
account's nickname right away (`Store::set_account_nickname`, a transaction that reads and rewrites the record, without
touching the hash). `Accounts::set_question` writes the question (`Store::set_account_question`). `from_store` reads both at
startup. The game has no package that changes the question, so only the API writes it.

Game: `persist::save_channels`, `save_shortcuts`, `save_job_options`, `save_workshops` and `save_sales` write after the
action (`cC±`, `Or*`, `JO`, `EW±`, and the market purchase). At startup, `persist::load` delivers the rows, and `main`
applies them: `Chat::with_rows`, `Shortcuts::with_rows`, `Merchants::with_public`, `Markets::with_sale_rows` and, after
`restore_jobs`, `JobBook::restore_options`. The option returns to the craft by its number, not by its place. A craft the
character no longer knows is ignored.

Custom sets: the server does not store them. The Retro 1.39 client has no package for them, and they stay in the client
(`CustomSet*`).

Checked by tests: one round trip per table in `store` (writes, repeats without writing, changes, removes, corrupted record
refused); nickname and question in `store`; and a restart-per-state test: login (nickname via `AlEr`, and the question,
reread by a new login), channels (`cC-*`), shortcuts (`OrA`, `OrM`, `OrR`), craft options (`JO`), public workshop (`EW+`/`EW-`),
and average price (`EHB`).

## 15. Prisms and sides of the conquest (format 13)

Format 13 adds two tables, each with its own record version (1). They are written only for the lines that changed.

| Table | Key | Value |
|---|---|---|
| `prisms` | absolute value of the prism number (the numbers are negative: `-105`, `-108`, ...) | side, level, map, cell, honor of whoever placed it, sub-area, area taken (-1 if the area already had a side), and the second of the clock when it was placed |
| `conquest_sides` | sub-area number, or of the area with 1 in the high half | the side that holds it (0 nobody). There is one line per sub-area in the table and per area already touched, so the dump's starting side does not come back after a prism falls |

Game: `persist::save_conquest` writes both after placing a prism and after removing it. At startup, `main` reads
`subareas.txt` (spec 46 §32), creates the `Conquest`, and applies the lines on top (`Conquest::with_rows`: first the sides,
then the prisms). A prism of a sub-area that the table does not know is left out. The prism's state (new for one hour,
normal afterwards) comes from the stored second. "In fight" is not stored, because a fight does not survive a restart.

Checked by tests: round trip per table in `store` (writes, repeats without writing, changes, removes, corrupted record
refused), and a restart test on the server (`session/prism.rs`: the object places the prism, the recording is reread, and
the `Conquest` comes back the same).

## 16. Secret answer and account points (format 14)

Format 14 changes the account record to version 4. It ends with the answer to the secret question (text) and the account
points (number). Version 3 is read with an empty answer and zero points. Older files open.

- The answer is asked when deleting a character of level 20 or more (`AD<id>|<resposta>`, spec 41 §3). An account with an
  empty answer refuses. The answer is written by `Store::set_account_answer`. The reference keeps it on the account; here
  no package changes it, so it comes from the database, or from `Accounts::set_answer` when the login gets the command.
- The points are the shops' currency `-2` (`lojas.txt`, spec 41 §4t). `Characters::spend_points` reads and writes in the
  same turn (`Store::account_secrets`, `Store::set_account_points`), and it deducts only when there is enough. No command
  adds points yet.

Checked by tests: round trip in `store` (answer and points written, read on their own, and an account that does not
exist). In the game: deleting with the right, the wrong, and no stored answer; and buying with points (it charges, refuses,
and takes nothing when the points are missing).

## 17. Last appearance of the bandit gang (format 15)

Format 15 keeps the time (milliseconds since 1970) of the bandit gang's last appearance in the `meta` table, under the key
`bandit_last` (an `i64`; absent: it never appeared here). `Store::put_bandit_last` writes only if the value changed.
`State::bandit_last` reads it. The server writes when the gang appears (`respawn_tick`). At startup, `Bandits::restore`
keeps the later of the file's time and the catalog table's time, so the 6 to 18 hour wait is not drawn again on each
restart.

Checked by tests: `store` (write once, and read), and `bandits.rs` (restore).
