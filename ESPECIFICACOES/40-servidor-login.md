# 40 — Login server (S1)

Crate `crates/login-server`: library with the per-connection state machine and a binary that listens only on
`127.0.0.1`. Written from the protocol our client already speaks (`01-protocolo.md` and `retro-protocol`).
There is no real server code here.

## 1. What it does

- Account with a password checked by the protocol's cipher (key drawn per connection).
- Entry queue (`Af`), servers where the account has characters (`Ax`) and server choice (`AX`).
- Transfer ticket for the game server, kept in memory for S2 to use.
- Refusals: nonexistent account or wrong password (`f`), different version (`v`), server not on the list (`r`).

## 2. What it does not do yet (S1 has the 10 handlers; gaps)

- Real waiting queue: the reference also always answers `Af0|0|0|1|-1`; the login does the same (spec 40 §8b).
- Account already connected (`AlEd`): done in T294 (spec 40 §8c). `AlEc` has no cause in the login reference.
- The chosen nickname and the secret questions are kept only in the login's memory (the record has no column for them); the ban is read from the database on startup.
- Account database: the accounts live in the embedded database (spec 49, table `account`). They come in through `--import-text` (once, from the old text) or through `Store::put_accounts`.
- Regional version (`AV`), ticket expiry and address blocking (VPN): no handler in the login reference.

## 3. Connection

- Listens on `127.0.0.1`, default port 450 (`--port`). There is no way to listen on another address.
- One thread per connection. Two minutes without data drop the connection.
- On connecting, the server sends `HC<chave>`: 32 symbols of the 64-symbol alphabet (`01-protocolo.md`, section 2), new for each
  connection.

## 4. Sequence

| # | Client sends | Server replies | Note |
|---|---|---|---|
| 1 | (connection) | `HC<chave>` | |
| 2 | version, no prefix | nothing | different from the configured one: notes a `v` refusal |
| 3 | account, no prefix | nothing | stores the name |
| 4 | password `#1...`, no prefix | nothing | decrypts with the connection key and compares with the password stored in the account (database, spec 49); wrong or nonexistent account: notes an `f` refusal |
| 5 | `Af` | with refusal: `AlE<motivo>` and closes. Without refusal: `Ad<apelido>`, `Ac0`, `AH<id;1;0;1>...`, `AlK0` | the refusal goes out here because the client waits for the reply to `Af` |
| 6 | `Ax` | `AxK0\|<id>,1...` | only after entering; without entry, nothing |
| 7 | `AX<id>` | with an id from the list: `AYK<host>:<porta>;<bilhete>`; without: `AXEr` | the ticket is recorded with the account and the server |

Lines that are not understood in the current state get no reply. A line over 1 MiB without an end drops the connection.

## 5. Password cipher

The password arrives encrypted with the connection key (`retro-protocol::cipher`). Verification decrypts it and compares it with the password stored
in the account (database, spec 49). The key has 32 symbols: a password longer than 32 characters does not fit and becomes an `f` refusal. Decrypting with a
wrong key can give garbage; what counts is the final comparison.

## 6. Configuration files

- `--store ARQUIVO` (required): the embedded database from which the login reads the accounts (spec 49). Before (until 27/11) it was
  `--accounts ARQUIVO`, a text `conta:senha:apelido` per line; that text only comes in through the server's `--import-text`.
  `Accounts::parse` (reading the text) is kept for tests and for the import.
- `--game ID@HOST:PORTA`: offered server. Repeatable; at least one.
- `--version`: accepted version (default `1.39.8`).

## 7. Ticket

32 symbols of the alphabet, drawn without repetition while in use. Valid once: `take` removes the ticket from the
map. S2 must read the ticket with `TicketStore::take` when the client enters the game. The draw uses Rust's default
generator seeded from the system: it serves local testing, it is not cryptographic.

## 8. Tests

- Unit: accounts and configuration (reading and errors), generator, single-use ticket, state machine with synthetic lines
  (entry, wrong password, nonexistent account, version, queue before password, choice without entry, server
  not on the list, unknown line).
- Integration (`crates/login-server/tests/login_flow.rs`): the `headless-client` library's login connects to a
  `login-server` login on a free port and receives the address and the ticket; wrong password, wrong version and server not on the
  list arrive as refusals.
- None of this opens the game server: S2 is the one that will use the ticket.

## 8c. Account already connected, count, server state and authorized addresses (loop T294)

- **Account already connected (`AlEd`).** The shared ticket repository (`server_common::TicketStore`, the same one the game reads) keeps
  the accounts that are on a game server: the game records the account when it accepts the ticket (`enter`) and removes it when the connection closes
  (`leave`). `Af` (and `AX`) for an account that is in the game answer `AlEd` and close, and ask the game to close the old connection
  (`ask_kick`; the game checks the request on each turn of the connection loop). Whoever entered by an exchange ticket (`#S`) is not refused in `AX`: the
  old game connection is still open on purpose. The ban is judged first, as in the reference.
- **Character count.** `AxK` and `AF` show how many characters the account has on each server: the server that starts with the
  game counts them all on startup (`set_characters`, `mark_counted`) and the game updates the account on each `AT`, `AA` and `AD`. Without a count
  from the game (login alone) the value stays 1.
- **Server state.** `SERVERSTATE <servidor> <estado>` (moderator, in `BA`) changes the state that `AH` shows and that `AX` checks:
  a server that is not in state 1 answers `AXEd` and `can_enter` is 0. Unknown server: the warning and the list of those that exist;
  wrong syntax: the usage. The state holds only while the login runs (the reference does not store it either).
- **Authorized addresses.** An address on the list (`AUTHORIZED`) enters without the right password, as long as the account exists; the login passes the
  client's address to the session (`Session::from_address`).
- **Tests.** Unit in `session.rs` (`AlEd` in `Af` and in `AX` with the exit request, count in `Ax` and `AF`, `SERVERSTATE` with list,
  `AXEd` refusal and return, authorized address, from another address and from an account that does not exist) and in `server-common` (`TicketStore`).

## 8b. Nickname, ban, friends, administration and exchange (loop T263)

The login's ten handlers: version, account, password, nickname, `AF`, `Af`, `AX`, `Ax`, `BA` and `Ai`/`Ap` (read, no reply).

- **Nickname.** Account without a nickname: `Af` answers `AlEr` and the next line is the nickname. The same as the account name (case-insensitive): `AlEr` again. A symbol outside letters, numbers and `.@-`, empty, or already used (as an account or as a nickname): `AlEs`. Good: keeps it in memory (`Accounts::set_nickname`) and continues with the `Af` reply.
- **Reply to `Af`.** `Af0|0|0|1|-1`, `Ad<apelido>`, `Ac0`, `AH...`, `AlK<moderador>` and `AQ<pergunta secreta>` (empty when the account has none).
- **Ban.** Banned account: `AlEb` (forever) or `AlEk<dias>|<horas>|<minutos>` (minutes count one more, as the reference does; hours are those of the day, not the total) and the connection closes. A ban that has ended lets it in. Comes from the `bans` table on startup.
- **`AF<conta>`.** `AF<servidor>,<quantidade>;...` for an account that exists; empty `AF` for an invalid or unknown name.
- **`BA<comando>`.** Moderator accounts only: `AUTHORIZED <endereço>`, `UNAUTHORIZED`, `LISTAUTHORIZED` and `EMPTYAUTHORIZED` change the address list and answer in `BAT` (texts in `login-server/src/texts.rs`). The last two commands of the reference are in §8c (`SERVERSTATE`); the list skips the password (§8c).
- **Character exchange.** `#S` in place of the account: the next line is the ticket the game gave in `HS` (spec 41 §34); valid once, enters without a password and continues with `Af`. Unknown ticket: `AlEf` and closes.
- **Tests.** Unit in `session.rs`: nickname requested and stored, nickname refused (account, symbol, used, empty), `AF`, eternal and timed ban, expired ban, question and moderator, exchange ticket, `BA`, `Ai`/`Ap`.

