# 41 — Game server: first and second part (S2), entering the map (start of S3) and walking (S4, first part)

Crate `crates/game-server`: library with the per-connection state machine and a binary that listens only on
`127.0.0.1` (default port 5555). Written from the protocol that our client already speaks (`retro-protocol` and
`headless-client`).

This part goes from choosing the character (`AS`, reply `ASK`) up to the character standing on its cell on the map: the
client stays on the game screen. Character creation and deletion (§3b) are done in this part. Walking enters this part
(§4c). The other systems stay for the next S2 iterations.

## 1. What it does

- Receives the ticket that the login handed over (`AT`) and accepts it only if it exists, belongs to this server and has not
  been used yet. Refuses with `ATE` and closes the connection.
- Replies with the regional version (`AV`) and the account's character list (`ALK`).
- Chooses a character from the account (`AS<id>`): replies `ASK` with the character's data. Choosing a character from
  another account replies `ASE`.
- Creates (`AA`) and deletes (`AD`) an account character (§3b): replies with the new list, or `AAE` / `ADE` with the reason.
- Enters the game with the chosen character (`GC1`, `GI`): sends the map with date and key and puts the character on it
  (§4b).
- Walks: checks the path on the map and stores the final cell when the client finishes (§4c).

Before the ticket is accepted, no line receives a reply.

## 2. Shared ticket (crate `server-common`)

- The ticket is a `TicketStore` in memory (`server-common::tickets`), the same type the login has used since S1.
- When login and game run in the same process, both receive the same `SharedTickets` (`Arc<Mutex<TicketStore>>`,
  `server_common::new_shared_tickets()`): the login puts the ticket in, the game takes it out. There is no file, network or database between them.
- `take` removes the ticket from the map, so it is valid only once, even if the connection is refused afterwards.
- Chosen because it is the simplest thing that works: the two servers are in the same process at this stage. If they become
  separate processes, the ticket becomes a record with a validity period and the exchange moves to a channel (later phase).

To run both together: `crates/server` (binary `server`), with `--store ARQUIVO` (required, spec 49), `--server`,
`--login-port` (450) and `--game-port` (5555). To bring the old texts into the database, once: `--import-text DIR`
(spec 49, §7). `game-server` alone accepts the port and `--store`, but without any login the ticket list stays empty and
every ticket is refused.

## 3. Characters

The characters are kept in the embedded database (`--store`, table `character`, spec 49). Only `--import-text` reads the old
text (`characters.txt`), one line per character:

`conta:nome:classe:sexo:nivel:cor1:cor2:cor3`, or with the place at the end: `conta:nome:classe:sexo:nivel:cor1:cor2:cor3:mapa:casa`
(without the place, `--start MAPA:CASA` applies; default `10295:300`). A line with nine or eleven fields is refused.

- Class is the class number (`BreedId`). Sex `0` or `1`. Level starts at 1. Colors in decimal, `-1` means no color.
- Names do not repeat across any account. Empty lines and lines starting with `#` are ignored in the old text.
- The character id is its number in the database (spec 49, §3), which follows its position in the list. On import, it is the
  line number (starting at 1).
- The appearance (figure) comes from the class and the sex: class times ten, plus one for the woman (rule of the client itself,
  on the creation screen). See §3c.
- Equipment and inventory come from the database (table `item`, spec 49), not from the old text (`inventarios.txt`).

### 3c. Appearance and sheet (iteration 88)

- Figure: `classe * 10 + sexo` (class 1 male = 10, class 2 female = 21). It goes in `ALK` (list), in `ASK` (choice)
  and in the map actor (`GM|+`, figure field with size `^100`). Before, the figure was the class, and the packet has no figure
  from 1 to 9: the model did not appear (iteration 87).
- Colors: the three chosen at creation, in the three places above.
- Sheet: after the actor, `As` with life, AP, MP and the characteristics at zero, so the client shows the bar and the points.
  Our values, to be checked against the real server: life 50, AP 6, MP 3, the same for the twelve classes for now (not yet
  confirmed; level 1 and the per-class sheet are left for the next iteration).
- ASK has no sheet field in the protocol: the sheet comes only with `As` when entering the map.
- Visual proof (iteration 88): graphic client with `--script saida:25:434:675` created the character Prova (class 1, male)
  and the screen shows the figure with the name and the life bar 50 on map 25. The walk to the exit did not happen in that
  run (the client did not send `GA`); see the iteration 88 record.

### 3b. Create and delete (S2, second part)

Create (`AA<nome>|<classe>|<sexo>|<cor1>|<cor2>|<cor3>`, colors in decimal, `-1` no color):

- Refusals, in order: name already used in any account, case-insensitive (`AAEa`); invalid name or class, or account
  without a name (`AAEF`); account with `MAX_PER_ACCOUNT` (5) characters (`AAEf`). Sex outside 0 and 1, and a color that is
  not a number, do not parse: also `AAEF`, so the client does not wait forever.
- Name: 3 to 20 letters without accents and hyphens, at most six hyphens, no three identical letters in a row and none of the
  forbidden words in the code's list. Class from 1 to 12.
- Accepted: the new character enters the database (level 1, no place; starts at `--start`), in a transaction that writes only
  the new row (spec 49, §6), and the server replies `AAK` followed by the list (`ALK`).
- Refused while a character is chosen on this connection (`AAEF`): creation belongs to the list screen,
  before the choice.

Delete (`AD<id>|<resposta>`):

- Only a character of the account itself. From level 20 onwards the secret answer must be equal to the one the account keeps in
  the database (format 14, spec 49 §16; spaces arrive as `%20`); an account with no stored answer refuses (`ADE`) level 20 or
  more. Unknown id, id from another account, or a character chosen on this connection: `ADE`.
- Accepted: the character leaves the database and the ids after it go down by one (spec 49, §3). The same transaction renumbers
  `character`, `jobs` and `zaaps`, and the places and zaaps kept in memory go down too. Replies with the list (`ALK`); there
  is no separate confirmation message.
- Missing: knowing whether the character is connected on another connection (the server does not yet have a connection
  registry); today deleting a character connected on another connection is accepted.

## 4. Sequence

| # | Client sends | Server replies | Note |
|---|---|---|---|
| 1 | (connection) | `HG` | |
| 2 | `AT<bilhete>` | `ATK0` or `ATE` (and closes) | invalid ticket, used, from another server, or a second ticket on the same connection |
| 3 | `AV` | `AV0` | fixed regional version |
| 4 | `AL` | `ALK0\|<n>\|<personagem>...` | only the characters of the ticket's account |
| 5 | `AS<id>` | `ASK...` or `ASE` | `ASE` if the id is not from the account |
| 6 | `AA<nome>\|...` | `AAK` and `ALK` (new list), or `AAE` with the reason | §3b |
| 6b | `AD<id>\|<resposta>` | `ALK` (new list), or `ADE` | §3b |
| 7 | `GC1` | `GCK|1|<nome>` and `GDM|<mapa>|<data>|<chave>` | only after `ASK`; map outside the packet: nothing |
| 8 | `GI` | `GM|+<personagem>` (with the map's actors, §4d) and `GDK` | the character itself on its cell, then those already on the map |
| 9 | `GA001<caminho>` | `GA<ação>;1;<id>;<caminho>` or `GA;0` | only after entering; §4c |
| 10 | `GKK<ação>` | nothing | closes the pending walk with the same action; the final cell becomes the character's |
| 11 | any other line after entering | nothing | read and ignored; the connection stays open |

### 4b. Entering the map (S3, start)

- The client sends `GC1` right after `ASK` (this is what the game screen does). `GCK` comes with state `1` and the name.
- `GDM` carries the map number, the date and the key. The client finds the map in the packet by number and date (in the packet
  it reads, already decrypted, the key is not used).
- Where the server gets the date and the key from:
  - **Date**: from the file name `mapas/<mapa>_<data>.txt` in the packet (`--pack DIR`). Only that: the packet has no key.
  - **Key**: `--map-keys ARQUIVO`, one line `mapa:chave` (hexadecimal), outside the repository. Without it the key is sent empty.
    The real keys belong to the source server and do not go into the repository.
  - Without `--pack`, no map is sent: `GC1` does not receive `GDM`. With `--pack`, the starting map (`--start`) must be in the
    packet, otherwise the server does not start.
- `GI` puts the character as an actor (`GM|+...`), on the cell of its place, and then `GDK`. The other players on the map join
  the same list (§4d). No map exit, no object, no monster: not yet.

Unknown or out-of-order lines get no reply. Two minutes without data drop the connection. There is still no limit on line
size: it is left for when there is a connection from outside the test.

### 4c. Walking (S4, first part)

- The client sends `GA001<caminho>`: the cells of the path with the direction of each segment, encoded by `retro-protocol`
  (`MovePath`). There is no new encoding code.
- The check is `retro_game::pathfinding::check` (the same criterion as spec 12, on the server side),
  on the map grid: each segment is straight and walks over walkable cells, up to 64 cells. No exits and no other actors in this
  part, so the list of stopping cells stays empty.
- Whole path accepted: `GA<ação>;1;<id>;<caminho>`. The path in the reply starts at the exit cell, with direction 0 (as the game writes it). A path that stops in the middle (cell not walkable in the segment) replies only with the segment walked.
- Refused with `GA;0`: final cell not walkable, a segment that does not reach the cell in a straight line, nothing walkable at
  the start, or another walk still pending.
- `GKK<ação>` only closes the pending walk with the same number; another number moves nothing. The final cell becomes the
  session's cell and the character's saved cell.
- Saved cell: `Places` (in `Shared`, per character). A new connection, with the same character, enters at the last cell
  (`GC1`/`GI`). Each `GKK` that changes the cell writes the cell to the database (spec 49, §2: the action's transaction, on the
  `character` row), done under the same lock as the cell. Without `--store` (characters only in memory, as in the tests) nothing
  is written. A write error goes to stderr and does not drop the connection.
  Test: `saved_places_go_to_the_store_and_the_other_characters_stay` (`characters.rs`).
- Grid: read from the map's packet file at `GC1`, on each connection. A map without a readable file: nothing walks (`GA;0`).
- Missing: cell actions (S4 second part; map change through exits is in §4e); the step probe compared with the real server. The other players on the map already see the walk (§4d).

### 4d. Other players on the map (iteration 84)

- Connection registry (`Presence`, `crates/game-server/src/presence.rs`, in `Shared`, with a lock like the one of
  characters): one entry per open connection, with the mailbox through which the other connections send it messages and, if
  it is in the game, the character and its actor (with the cell and direction of the last walk). Opens when connecting, closes
  when the connection drops.
- Enter (`GI`): the reply carries, in a single `GM|` list, the own actor and the actors already on the map (by id); the
  others on the map receive `GM|+<ator do novo>`.
- Walk (`GA001` accepted): the same `GA<ação>;1;<id>;<caminho>` that goes to whoever walked goes to the others on the map, with the same
  action number. On `GKK`, the cell saved in the record is changed, for whoever enters later.
- Leave (connection closed): the others on the map receive `GM|-<id>`. Map change does not exist yet (there are no exits); when
  it exists (§4e), the connection leaves the old map (same message) and enters the new one as in `GI`.
- Delete (`AD`): a character that is in the game on some open connection is refused with `ADE`, including from another connection
  of the same account. "In the game" means after `GI`; only having chosen (`AS`) does not count.
- A connection without a mailbox (test session, `Session::new`) does not listen to or speak with anyone. The TCP connection writes what
  it receives from the mailbox between two reads (50 ms wait), and keeps dropping after 120 s with nothing from the client.
- Tests: unit in `presence.rs` (entering sees and is seen; another map does not hear; closing notifies the map; walking reaches only
  those on the map; whoever enters later sees the last cell; changing map leaves the old one and enters the new one); integration in
  `crates/server/tests/presence.rs` (§5c).

### 4e. Map exits (iteration 85)

- **How the client asks for the change** (read in the Rust client, `crates/headless-client`, and in the protocol): it walks with `GA001`,
  receives `GA` with the path, announces `GKK` when the step ends and waits for `GDM`. With `GDM` of the new map, it asks for the content
  (`GI`) and waits for `GDK`. There is no message of its own for "exit": the change is the `GDM` after the `GKK`.
- **Where the exits are**: the packet does not carry exits. The map file (`mapas/<mapa>_<data>.txt`) only has the
  variables `id`, `width`, `height`, `ambianceId`, `bOutdoor`, `backgroundNum`, `capabilities`, `musicId` and `mapData`
  (the encrypted grid); no neighbor, no map coordinate and no trigger cell. For that reason the exits come from
  `--exits FILE`, outside the repository, with the format below. The same goes for the neighbors (up, down, left,
  right): the file states the side, because the packet has no coordinates to calculate it.
- **Exit file format** (`maps::parse_exits`): one exit per line,
  `mapa:casa>mapa:casa-de-chegada [top|bottom|left|right]`. The first pair is the exit cell on the origin map; the
  second, the destination map and the cell where the character arrives. The side is optional and says on which side of the
  origin map the exit is. Empty lines and `#` are ignored. Two exits on the same cell, a negative cell or an unknown side
  are refused with the line number. With `--pack`, every exit has its origin and destination in the packet (`MapIndex::with_exits`):
  a map outside the packet is refused at load, as the S3 criterion requires. Without `--pack`, `--exits` is refused.
- **How the game does it**: the exit is a cell of the map with an end-of-movement action,
  defined in each map's script; on arriving there, the script sends the character to another map and cell
  (`teleport`), and the client receives the `GDM` of the new map. Our server does not run scripts: the table comes from outside.
- **Change** (`GKK` of a step that ends on an exit, `session/movement.rs`, `change_map`): the character leaves the old map
  (whoever is on it receives `GM|-`), its cell and map pass to the arrival (in memory and in the database,
  as in §4c) and the reply is the `GDM` of the new map, with its date and key. It does not yet enter the new map: when the
  client asks for `GI`, the connection enters the new map (`GM|+` to those there, as in §4d) and the `GDK` arrives. A path that stops
  before the exit does not change map. A new connection of the character starts at the arrival cell of the new map.
- **Limits**: the arrival cell is not checked against the grid of the destination map (only the exit cell is, by the
  step); a destination map without a readable file replies `GDM` but does not let anyone walk (`GA;0`). No transition by
  scene, no map without an exit to another map, and no trigger other than an edge cell: when they exist, they come in here.
- **Tests**: unit in `maps.rs` (exit format, refused lines, exit only to a map in the packet, neighbors) and in
  `session/` (`walk_onto_an_exit_answers_the_new_map_and_the_arrival_cell_is_kept`); integration in
  `crates/server/tests/exits.rs` (§5d). The maps are synthetic (`retro_game::synthetic`), and the exit file of the
  test is written from their exits.

### 4f. Chat: map and private (iteration 91)

- **How the client speaks** (`retro-protocol`, `ClientMessage::Speak` and `Whisper`): `BM*|<texto>|` is the map channel;
  `BM<nome>|<texto>|` is a private message to the character with that name (name of two characters or more; a name of one
  character is read as a channel, not as private). The other channels are in "Full chat" below.
- **Map**: whoever is on the map receives the line `cMK` with an empty channel, the name and id of whoever spoke, and the text. Whoever spoke
  receives their own line back (it is the reply to the message); the others on the map receive it through the connection
  registry (§4d). Whoever is on another map receives nothing.
- **Private**: the recipient must be in the game on some open connection, on any map. They receive `cMKF` with the
  name and id of the writer; the writer receives `cMKT` with the recipient's name (the echo). Without a character connected
  with that name, the writer receives `cMEf<nome>`. Name without case difference.
- **Checked** against the game's behavior: the channel `*` is the map's;
  private uses `cMKT`/`cMKF` and the refusal `cMEf`; the map sends the line to everyone on the map, including whoever spoke. It
  was not run against the real server.
- **Our rules**:
  - empty text or text of spaces only is not said and gets no reply;
  - text with more than 200 characters is cut to the first 200 (it is not refused).
- **Full chat (S5b, 18/12)**: the state and the numbers are in `crate::chat` (each character's channels, waits, silence,
  away and invisible); the handlers are in `session/chat.rs`. Order of the checks in `BM<canal>|<texto>|`: account silence
  (`Im117;<conta>~<minutos>`) and map silence (warning; team members speak), `<` and `>` are removed from the text, empty text does not speak, a line of
  dots (player commands, spec 51) does not count as speech, channel wait, the channel is on, conditions, range.
  - **The 9 channels** and their range: `*` map (in a fight, to everyone in the fight); `#` team (only in a fight, to the fighters); `$` group (§4w);
    `%` guild (members in the game); `!` alignment (same alignment, requires alignment and no dishonor, `Im183`);
    `?` recruitment and `:` trade (everyone in the game, level 6 or more, otherwise warning and `BN`); `^` Incarnam (whoever is on the maps of
    area 45, without turning it on or off); `@` administration (only whoever has the administration group, only they hear).
  - **Waits** per character and channel: map 500 ms (`M10`); Incarnam and alignment 30 s; recruitment 40 s; trade 50 s
    (team members do not wait on trade and recruitment). The warning is `Im0115;<segundos que faltam, inteiros, mais 1>`.
  - **Channels on**: on entering, the server sends `cC+<canais>^` (and `@` to the team), after the professions and before the guild;
    default `i*#$p%?!:`. `cC+<c>` turns it on (no reply if it was already on) and `cC-<c>` turns it off; the reply repeats the change.
  - **Private** (`BM<nome>|`): no character in the game, or invisible to someone who is not on the team: `cMEf`; away, enemy of the account, or
    invisible to someone who is not a friend: `Im114;<nome>`; recipient's account in silence: the message goes through and the writer receives
    `Im0168;<nome>~<minutos>`. An account in silence does not speak on any channel nor in private.
  - **States** `BYA` and `BYI` toggle away and invisible (`Im037`/`Im038`, `Im050`/`Im051`); `BD` replies `BD<ano>|<mês de 0 a
    11>|<dia>` and `BT<ms + 1 h>`; `BW<nome>` replies `BWK<apelido>|1|<nome>|<área>` (area only for oneself and for friends,
    otherwise -1; name without a character: `PIEn<nome>`); `BS<n>` shows smile `n` to the map or the fight (`cS<id>|<n>`).
  - **Console**: `MUTE <nome> <minutos>`, `UNMUTE <nome>` and `MUTEMAP` (toggles the map silence for whoever uses it).
  - **Stand-ins** (no data in the packet): area 45 is the range of maps 10250 to 10370; alignment and dishonor are 0 until S17;
    subscription plan, prison and a map without a channel do not exist; the game has a repeated-text check that never fires
    (the variable is local), so we do not copy it; the channels are not saved in the sheet.
- **Left out of this iteration** (noted, to do): banned words; item language translation; saving the channels.
- **Tests**: unit in `presence.rs` (find by name without case; private reaches only the recipient); integration
  in `crates/server/tests/chat.rs` (Arco and Brisa on synthetic map 1, Caio on map 2: speech on the map reaches Brisa and
  not Caio, the speaker receives the line; empty text is not said, text of 250 becomes 200; private reaches only Brisa with
  `cMKF`, the echo is `cMKT`; a name without a connected character receives `cMEf`). The maps and the packet are synthetic.

### 4g. NPCs on the map (iteration 92)

Table of `--npcs FILE` (in `server` and `game-server`), outside the repository. The generator outside the repository writes one line per
NPC placed on a map: `mapa:casa:direção:modelo:figura:tamanho:sexo:cor1:cor2:cor3:acessórios:extraClip`. Color in
hexadecimal (`-1` = no color); accessory in hexadecimal, separated by comma (empty = none); `extraClip` `-1` = none.
A line that does not parse (fields, number, direction outside 0 to 7, sex that is not 0 or 1, color or accessory that is not hexadecimal)
is refused with its line number. At load, the map lines outside the packet are dropped and counted.

On entering the map (`GI`), the reply is `GM` with the character itself, then the other players on the map and then the NPCs
of the map, all as entries (`ActorChange::Enter`). Each NPC is an actor of type -4 with a negative id (`-1`, `-2`, ... in the
order of the table for that map, as in Retro), figure `figura^tamanho`, sex, three colors, accessories and extra clip, in the
protocol's field order. The `isMovable` column of the dump does not come in: every NPC stays still. A map without NPCs receives only
the players; an NPC does not answer anything from the client (dialog is S14).

Tests: `crates/game-server/src/npcs.rs` (invented table: negative ids per map, map without NPC, bad lines refused,
map outside the packet dropped) and `session/` (`the_npcs_of_the_map_come_after_the_character_as_actors`). Proof with the
real packet and the client without a window (iteration 92, iteration record): on a start map with six NPCs, the client draws the six
figures; without `--npcs`, the same map comes without them. The position of each NPC on screen was not checked by the frame.

### 4h. Dialogs with NPCs (iteration 94)

Table of `--dialogs FILE` (in `server` and `game-server`), outside the repository. The generator outside the repository writes it as
`dialogos.txt` from the dump, with numbers only: the question, the answers and the parameters. The text stays in the client's
packet. Three kinds of line: `N<modelo>:<pergunta>` (initial question of the NPC model, which is the actor's name on the map);
`Q<pergunta>:<parâmetros>:<respostas>` (answers separated by `;`; empty = only the exit is possible); `R<resposta>:<ação>`, with
`P<pergunta>` (shows another question), `F` (closes) or `X` (complex action: closes, not yet done). Answer without a line
closes. A line that does not parse is refused with its line number.

Flow, through the protocol's existing messages. `DC<ator>` opens the dialog: reply `DCK<ator>` and the initial question
(`DQ`). An actor that is not on the character's map, a model with no question in the table, or a dialog already open receives `DCE`.
`DR<pergunta>|<resposta>`: if the question is the one on screen, the answer is offered by it and the action is `P`, the server
shows the next `DQ`; any other case receives `DV` and the dialog closes. `DV` from the client ends the dialog without a
reply from the server. Left out, noted: complex actions (give item, teleport, advance quest) and an NPC that walks. The conditions `cond` and
`ifFalse` of the questions are in the next paragraph. The book itself (state, `QL` and `QS`)
is in §26. Iteration qst-5 starts the quest with `M<missão>` (§26). Iteration qst-11 advances the step with `A<missão>` (§26).

**Question condition.** The `Q` line may end with `:<ifFalse>:<condição>`. Without these two fields, the question applies to
every character, as before. The two come together: having only one refuses the line with its number. `ifFalse` is the number of
another question, or empty (the field stays: `Q9500::::PG=8`). `condição` is the text of spec 48 §3 and may have `:`; empty always applies. On opening the dialog
(`DC`) and on showing the question of an answer (`P`), the server shows this question when the condition holds for the
character. When it does not hold, it shows `ifFalse`, and goes on like this. The question that stays on screen is this one, and it is the one that `DR`
answers. Without `ifFalse`, or when the chain repeats, `DC` receives `DCE` and the answer receives `DV`. A question that the
table does not have stays the same (the dungeon doorman). The session test uses invented numbers: the first asks for
`PG=1` and otherwise the one that asks for `PG=8`, and otherwise the common one. Class 8 sees the one with `PG=8`. Another class sees the common one; its answer
that asks for a `PG=8` question shows that question's next one. A `PG=8` question with no other is refused for that class.

Generator (iteration 94, from the dump): 618 models with an initial question, 964 questions, 472 answers that open another
question, 27 answers with no action (close), 363 complex actions (close), 145 models with no valid question and 10 questions
with a text parameter (parameters are left out). Type 1 of the action, with a target question, was read from the form of the
dump's lines; it was not checked against the game's behavior (pending).

Tests: `crates/game-server/src/dialogs.rs` (invented table: reading, answer without a line, model whose question
is not in the table, bad lines) and `session/dialog.rs` (`dialog_opens_on_the_first_question_and_answers_lead_to_the_next_ones`,
`answer_that_closes_is_complex_or_is_not_offered_ends_the_dialog`,
`npc_without_dialog_unknown_npc_or_a_dialog_already_open_is_refused`). Proof with the real packet (iteration 94): server on the test
ports with `--npcs` and `--dialogs`, character starting in Incarnam (10294), client without a window with the script of the
tutorial: five exits, then `DC-2` on NPC 843 (`DCK-2`, `DQ3540|3135;3124`), answer, second question
(`DQ3557|3120`) and `DV`. The frame `0031-game-mapa10295-pergunta3540.png` shows the dialog box with the text of the
question and the two answers. Not checked: position and font of the box against the official game.

### 4h2. NPC scripts (iteration T058)

In the Incarnam quests the speech of an NPC does not come from the question and answer table (§4h) but from a small script per NPC, read from `roteiros-npc.txt` (`--scripts FILE`, format in spec 46 §27). The file is optional: without it, or without rules for the NPC's model, the table of §4h applies, unchanged.

- **Rules in order, the first one that matches decides.** Each rule has a quest state, an answer and steps. It matches when the state (or all the states together) applies to the character and the clicked answer is the rule's (or the rule accepts any). Answer 0 is the conversation just opened (`DC`); the others come from `DR<pergunta>|<resposta>`.
- **States.** `avail:Q`: the server would start the quest now (`QuestBooks::available`): the catalog knows it, it has a first step, the character has it neither in progress nor completed, and the quest it requires (`requires`), if any, is completed. `open:Q`: in progress. `done:Q`: completed. `-`: any.
- **Steps.** `ask`: shows the question with the given list of answers (it may be empty, and then the dialog has no buttons) and stops; only these answers are accepted, any other ends the dialog (`DV`). `quest`: starts the quest like the action `M` (`Im054`). `bring`: tries to hand this NPC the objectives to bring an item of the quest's current step, by the same code as the delivery when opening the dialog (`Im022`, objective marked, reward and `Im056` if it is the last step); it succeeds when, after the attempt, no delivery objective of the quest at this NPC stays open, and fails when there was no open objective or an item was missing (nothing is taken). The steps after `else` run only when a `bring` or `take` failed. `end`: ends the dialog. Running out of steps without an `ask` also ends it.
- **Extra conditions (T061).** A rule may join several conditions with `+`, each with an optional `!` in front; all must hold. `todo:Q:O`: the quest is in progress and the objective `O` is in the current step and still open (`QuestBooks::objective_is`). `has:Q:O`: in progress and the objective is in the current step and already done. `step:Q:E`: in progress and the current step is `E`. `breed:C`: the character is of class `C`. On opening the conversation the rule is chosen before the objective of talking to the NPC is marked, so that `todo` still sees the objective of talking open on the first visit.
- **Extra steps (T061).** `obj:Q:O` completes the objective `O` of the current step of any kind (`QuestBooks::complete`): marks it, gives the step's reward when it closes (by the same notices `Im055`, `Im056` and payment), completes the quest on the last step and moves the quest to the next step on the others; does nothing if the objective is not open. `take:M:N` takes exactly `N` of model `M` from the bag (`Im022`); with fewer, or a model with no line in the item table, nothing leaves and the execution goes on after the `else`. `xp:N` gives `N` points of experience as the step reward does (`Im08`, levels, sheet). `tp:M:C` ends the dialog (`DV`) and moves the character to another map like the teleport answer (§4h; nothing moves in a fight, unknown map or cell outside the grid) and stops the execution. Class by table is left for later.
- **Primitives of iteration T062.** `item:M` (state): the bag has at least one item of model `M`; with `!` it works as a lock so the item is given only once. `give:M:N`: puts `N` of model `M` in the bag, with the same packets as the step reward (`OAKO`, `Ow`, `Im021`); a model with no line in the item table, or quantity zero, gives nothing. `compass:X:Y`: sends `IC<X>|<Y>` (the client's compass pointing at these world coordinates, without changing anything on the server); the position of a map does not exist on the server, so the script already brings the coordinates. `fight:M:G`: ends the dialog (`DV`) and starts a placement fight against a monster `M` of grade `G` (the sheet comes from `monstros-fichas.txt`; without a sheet, grade with no line, character already in a fight or no place: only the `DV`), with the monster's cell the farthest from the character among the placement cells of the map; the reply is the entry (`GJK`), the cells (`GP`) and the positions (`GIC`) as when meeting a group, and the execution stops. No group leaves the map and none comes back if the fight is lost (`Fight::scripted`); the victory, however, counts for objectives of defeating the monster (`QuestBooks::defeat`) and for the souls of the bichinho, and does not lead to the next dungeon room. `ask:Q:R,...:name`: the question goes out with the character's name as a parameter (`DQ<Q>;<nome>|<respostas>`); `ask:Q::name` has no answers. Tests: `a_script_gives_an_item_once_points_the_compass_and_asks_with_the_name` and `a_script_fight_step_ends_the_dialog_starts_the_fight_and_a_win_marks_the_defeat_objective`.
- **On opening.** If no rule matches answer 0, the dialog opens from the table of §4h. Marking "talk to this NPC" (conversation objective) continues as before. The automatic item delivery when opening the conversation, which belongs to the table, does not run for an NPC with a script: only the `bring` step delivers.
- **Notices.** `Im055`, `Im056` and the reward go out together with the answer, before the `DV` when the dialog ends and after the question when it is shown.
- **Test.** `an_npc_script_completes_objectives_takes_items_and_gives_experience` and `a_script_teleport_step_ends_the_dialog_and_moves_the_character` (T061); `an_npc_script_drives_quest_185_through_its_four_states`, in `crates/game-server/src/session/quests.rs` (NPC 870, quest 185: offer 3718 with 3258 and 3257; 3258 starts 185; without items 3720; with items 3719 and the quest completes; completed 3721). Reader: `scripts::Scripts::parse`, with its own tests.

### 4i. Monster groups on the map (iteration 95)

Tables of `--monsters DIR` (in `server` and `game-server`), outside the repository: `monstros.txt` and `grupos-mapas.txt`,
generated by the generator outside the repository. In `monstros.txt`, one line per monster and grade:
`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível`. In `grupos-mapas.txt`, one line per map:
`mapa:grupos:tamanhoMínimo:tamanhoFixo:tamanhoMáximo:monstro,grau|monstro,grau`. Empty fields, text in place of a number,
grade outside 1 to 12, level below 1, candidate with no line in `monstros.txt` or an empty list: the line is refused with its
number. A map outside the packet is dropped, as with the NPCs.

The second number of the map's list in the dump is the monster's level, not the grade: the generator swaps each pair for the grade of the
same level of the monster (a pair with no grade of the same level is left out and counted). Fixed size 100, because the dump has no size.

Group draw (our rule): at load, each map with candidates and a grid in
memory gets one group only. The seed is fixed per map (the map number with a constant), with no clock, so the same
table always gives the same group. With it: from 1 to 3 monsters, each drawn from the map's list; a walkable cell
drawn among the grid's cells (off the edge, no exit and no NPC); a direction drawn among the eight. The cell comes out
with the grid's movement state (1 or more).

On entering the map (`GI`), after the NPCs, the group goes as an actor of type -3, id `-1000` (negative and below the NPCs, which
start at `-1`), monster list, figures `figura^tamanho`, grades and colors, in the protocol's field order. A
map with more than 999 NPCs gets no group. There is no fight: clicking the group is ignored.

Tests: `crates/game-server/src/monsters.rs` (invented table: one group per map, from 1 to 3 monsters on a walkable cell,
same group on each load, actor fields, map without monsters, map without grid, bad lines refused with the number).
Proof with the real packet (iteration 95, iteration record): map 25, start cell 433; the group comes out on the server, but the
frame read does not show its figure on the screen (see the record).

### 4j. Fight against a group: start and placement (iteration 99)

How the game starts a fight against a group of monsters, with its own terms:
when the character's walk ends and a group of the map is within attraction range, the fight is created; the group leaves the
map (`GM|-` for everyone), the character also leaves for the others, and he receives the entry into the fight, the placement cells of
both teams, the positions of the fighters and the placement phase. Only when the character is
ready does the fight start (`GS`), with the turn order and the first turn.

Ours, on the Rust server (`crates/game-server/src/fight/`, `session/`, `presence.rs`):

- **Trigger**: the walk ends on a cell within the aggression range of a group of the map; the first group in the order of
  the ids that reaches the cell fights (range zero is only the group's cell). A walk that ends on an exit does not fight: map change,
  as before. The range and the stop in the middle of the path are in §27.
- **Group leaves**: `GM|-` of the group (`-1000`) to the others on the map and to the character itself, through the reply; the
  group does not come back to appear on that map (no reappearance yet; the fight does not end here). The character leaves the map
  for the others (his `GM|-`) and no longer receives the group when entering the map (`GI`).
- **Entry messages**: `GJK2|1|0|0|45000|4` (placement phase, cancel button, no duel, no
  spectator, 45 s, fight against monsters); `GP` with the cells of both teams and the character's team (0); `GIC` with the
  cell of each fighter (the character and the monsters).
- **Placement cells (ours)**: the packet has no fight cells. Team 0: the character's cell and the 6 free cells
  closest to it. Team 1: the 7 free cells closest to the group's cell, without repeating those of team 0. Free cell:
  active, walkable, off the edge, no exit and no NPC. No drawing: the cell is the same on every iteration.
- **Fighters (ours)**: the character with 50 life, 6 AP and 3 MP; each monster with 20 life plus 10 per level of the
  grade, 6 AP and 3 MP (the table `monstros.txt` has no life, AP or MP). Monsters with negative ids starting at `-2000`.
  The group's table brings the monster, the grade and the level (`Monsters::members`).
- **Placement**: `Gp<casa>` only in the placement phase, on a cell of the character's team and free; anything else gets no
  reply. It replies `GIC` with the new cell.
- **Ready**: `GR1` marks the character as ready and, in that same iteration, the fight starts: `GR1<id>`, `GIC`, `GS`, the turn order
  (`GTL`, the character first, then the monsters in the group's order), the state of the fighters (`GTM`,
  life, AP, MP and cell) and the start of the first turn (`GTS`, 30 s, ours). `GR0` before the start only unmarks. After the
  start, nothing replies to `GR`, `Gp` or `GA` (walking is refused with `GA;0`).
- **Out of this iteration**: turns, spells, passing the turn, death, end (`GE`), gains and the group's reappearance; the
  fight stays open on the server until then.

Tests: `fight/` (cells, monsters' life, no group or no cell, cell change, ready only once) and
`session/` (`walking_onto_the_group_starts_the_fight_and_the_others_stop_seeing_the_group`: the other player on the map
receives the character's and the group's exit; whoever enters later does not see the group; walking and monster cell refused in the fight;
`GR1` with `GTL` and `GTS`). Socket test and proof with the real packet: not done in this iteration.

- **Documents and signs (iteration T171).** In the reference, the signs of map 7460 (and the one of the Astrub zaap, map 7411, cell 230) are interactive objects of graphic 1531, 1985, 1986 or 1988, which have no skill (skill 0): when a walk ends on the object's cell, the server opens the sign's document (`map.onObjectUse` of the map's script, `openDocument(id, data)`). The client receives `dCK<documento>_<data>`; the document's link sends `GA034<missão>`, and the server starts the quest only if the open document lists it (`startFromDocHref` of each wanted quest) and if it is available (minimum level, no message below it); starting sends `Im054;<missão>`. The link closes the reading (the reference sets the exchange action to null); `dV` from the client closes the document and is answered with `dV` (the reference, through an inverted test, leaves the reading open after `dV`; here it ends). `documentos.txt` (spec 46 §29, generated from the scripts by `gerar_tabelas_servidor.py`: 14 signs, 11 quests) goes to `MapIndex::documents`; the signs count only if the cell is interactive of one of the five graphics. Packets: server `dCK<id>_<data>` and `dV` (`ServerMessage::DocumentOpen`, `DocumentClosed`), client `GA034<missão>` and `dV` (`ClientMessage::DocumentQuest`, `DocumentClose`). The frame from 606 no longer has the rule written by hand that started the quest from the answer: the quests 34, 30 and 118 of the socket test read the sign. Tests: `a_walk_ending_on_a_sign_opens_its_document_and_the_link_starts_the_quest` and companions (session), `character_reads_the_wanted_signs_of_the_real_map_7460_over_sockets` (real map) and the three of wanted. Still a stand-in: the document's text is the client's (packet `documentos/`); the signs of map 7460 with no quest (the one of document 65, and the notice, 71) only open the document; the reading is not refused for being on the way to a dialog or a trade beyond what the server already had (busy: fight, dialog, shop, workbench).
- **Map placement cells (T170).** The reference server places each team on the map's `positions` cells (two lists, one per team; the group has at most 8, the highest `mobGroupsMaxSize` of the scripts). `posicoes-luta.txt` (`mapa:casas-do-time-0:casas-do-time-1`, 9008 maps, generated from each map's script and, failing that, from the dump's `places` column) goes to `MapIndex::fight_places`; `Fight::new_on` puts the character on the team 0 cell closest to where he stopped and the group on the team 1 cells, in order. A map with no line (and the collector fight) follows our rule: the closest cells, with at most 8 for the group. Tests: `the_cells_of_the_map_place_both_teams_when_it_has_them` and `fights_use_the_placement_cells_of_the_real_map`.
- **Real maps in the Astrub tests (T180).** The Astrub quests, the defeat and victory fights, the cobbler, the exchange and the zaapis run in `real_astrub_session`/`real_server` (the real server's state: every table and every map of the packet), on the real maps; what remains as support is only what each test describes (NPC scripts, filtered groups, items in the bag). Real differences found: (1) several exits of `saidas.txt` cannot be reached on foot from the arrival cell (maps 2056, 2060 and 7365 are cut in two parts), so the long routes come from `real_route` (search over the real grids, with the exits within the same map); (2) a real map has several groups and the group next to the stop cell beat the group on the cell: `meet_group` now prefers the group on the cell where the walk ends and only then the neighbor; (3) the test of wanted 30 asks for spell 141 from the fighting player, as the other fights do.

### 4k. Fight against a group: turns, minimal AI, attack, death and end (iteration 101)

How the game runs the fight after the first turn, with its own terms: each
fighter plays on their turn; whoever moves (with the MP), casts or passes (`Gt`); the turn ends with `GTF`, the next one begins
with `GTS` and the state of all goes in `GTM` with AP and MP back at full value. The end comes in `GE`. In the game, death arrives through the fighter's state and the end through the header `GE<tempo>|<personagem>|0|` followed by the lists of the teams,
which are not sent here.

Ours, on the Rust server (`crates/game-server/src/fight/`, `session/`):

- **Walk (`GA001<caminho>`)**: only on my turn. The path is read in the fight directions (diagonals; `expand` with the fight
  mode), it may not pass nor stop on a cell with another living fighter, nor on a non-walkable cell; it costs one MP per
  cell and is refused if MP is short (`GA;0`). Reply: `GA<n>;1;<personagem>;<caminho>` (with the exit cell) and
  `GA;129;<personagem>;<personagem>,-<passos>`. The end of the client's animation (`GKK`) changes nothing.
- **Pass (`Gt`)**: only on my turn. Replies: `GTF<meu>`; then, each living fighter in the fight's order: the AP and the MP
  go back to full value (6 and 3 for the character, 6 and 3 for the monsters, ours), `GTM`, `GTS<id>|30000`. A monster plays
  on its turn right away and ends with `GTF<id>`. It returns to my turn with `GTS<meu>|30000`.
- **Monster AI (ours, deterministic)**: if a neighbor (diagonal) of the character is in range, it hits: `GA<n>;100;<monstro>;<personagem>,-5`
  (5 fixed life, no AP cost). If not, it walks the shortest path that does not pass through other fighters (search by
  `retro_game::pathfinding::find_path`), until the MP runs out or until it is a neighbor; the step is `GA<n>;1;...` with `GA;129`
  of the MP spent, and, if it became a neighbor, it hits with the same action. Action in `GAS<id>` and `GAF<n>|<id>`, then `GTM` and `GTF`. No
  target choice: there is only one character.
- **Spell (`GA300<feitiço>;<casa>`)**: only on my turn; the cell must have a living monster at a distance of 1 to 6
  cells (grid distance) and the character has 3 AP. Ours: it costs 3 AP, takes 10 life, any spell number is
  accepted (the spell table does not come in here). Reply: `GAS<meu>`, `GA<n>;300;<meu>;<feitiço>,<casa>,0,1,`, `GA<n>;100`
  (-10), `GA<n>;102` (-3 AP), `GTM`, `GAF<n>|<meu>`. Melee attack is the same spell at distance 1.
- **Death**: life zero or less. There is no death action: death arrives through `GTM` with `<id>;1` (the game also sends it through the state; action number 103 was not confirmed and is not used). The dead fighter leaves
  the order.
- **End**: when a team has no living fighter, the fight ends: `GE<tempo>|<personagem>|0|` (time = 1 s per fight
  action, ours), the character returns to the map with `GDM` (the client asks for the content with `GI` as after an exit). The
  group of monsters does not come back (reappearance is left for later). There are no gains nor XP. The character's life is **not
  saved**: on returning to the map, the sheet goes back to what it was before the fight (simpler rule; the sheet does not change in the
  fight).
- **Refusals**: walking, passing and casting outside my turn, outside the fight or without resources have no effect or reply
  `GA;0`; nothing stays pending.

Tests: `fight/` (walking spends MP and refuses without MP; a neighbor monster hits and the turn returns with full AP and MP; a
distant monster walks toward the character; a spell spends AP, kills and ends the fight; a spell refused without a monster or without AP;
the character dies and the monsters win, with no turn after the end) and `session/`
(`walking_onto_the_group_starts_the_fight_and_the_others_stop_seeing_the_group`: `Gt` with `GTF` and returns to the turn of the
character; a spell that kills the last monster gives `GE` followed by `GDM` and the fight leaves the session). No proof against the real server in this iteration.


### 4l. Spells: table, SL on entry and cost, range and damage in the fight (iteration 103)

- **Tables outside the repository** (`~/DofusDados/servidor/`, generated by a generator outside the repository): `feiticos.txt` (one line per spell and level: `feitico:nivel:PA:alcance-min:alcance-max:LDV:efeito,min,max|...`)
  and `feiticos-classe.txt` (`classe:feitico:nivel:posicao`, the starting spells). Sources: the dump's `sorts` table and the
  patches 05 to 09 (`UPDATE`); the starting spells and the positions come from the game's list of starting positions, by class
  (classes 1 to 12; the set matches the list of starting spells). None of this goes into the repository.
  The spells learned by level (18 per class, from levels 3 to 200, grade 1) go into the same file as lines of
  five fields `classe:feitico:1:126:nivel` (T125); the server teaches them on leveling up and resends the `SL`.
- **Class 1, level 1:** `feiticos-classe.txt` `1:3:1:1`, `1:6:1:2`, `1:17:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `3:1:5:1:6:1:99,2,6` (5 AP, range 1 to 6, 2 to 6 fire damage — the class's damage spell),
  `6:1:2:0:0:0:265,9,-1` (2 AP, effect 265) and `17:1:3:1:3:0:401,1503,1` (3 AP, range 1 to 3, effect 401). Sources: the two
  tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 1 character is born, walks across the fight grid
  to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 3, without rewriting the life
  (spec 31 §3, §52; test `the_breed_one_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 2, level 1:** `feiticos-classe.txt` `2:34:1:1`, `2:21:1:2`, `2:23:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `21:1:5:1:5:1:99,4,7` (5 AP, range 1 to 5, 4 to 7 fire damage — the class's damage spell),
  `34:1:5:1:1:1:181,43,1` (5 AP, range 1, effect 181) and `23:1:3:1:4:1:112,3,4|112,3,-1` (3 AP, range 1 to 4, effect 112).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 2 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 21, without
  rewriting the life (spec 31 §3, §52; test `the_breed_two_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 3, level 1:** `feiticos-classe.txt` `3:51:1:1`, `3:43:1:2`, `3:41:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `43:1:4:1:4:1:97,2,5` (4 AP, range 1 to 4, 2 to 5 earth damage — the class's damage spell),
  `51:1:2:0:8:1:96,1,2` (2 AP, range 0 to 8, 1 to 2 water damage) and `41:1:3:1:1:0:181,237,1` (3 AP, range 1, effect 181).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 3 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 43, without
  rewriting the life (spec 31 §3, §52; test `the_breed_three_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 4, level 1:** `feiticos-classe.txt` `4:61:1:1`, `4:72:1:2`, `4:65:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `61:1:4:1:3:1:97,2,4` (4 AP, range 1 to 3, 2 to 4 earth damage — the class's damage spell),
  `72:1:2:0:0:1:150,-1,-1|128,1,-1` (2 AP, effects 150 and 128) and `65:1:2:1:3:0:400,2007,1` (2 AP, range 1 to 3, effect 400).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 4 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 61, without
  rewriting the life (spec 31 §3, §52; test `the_breed_four_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 5, level 1:** `feiticos-classe.txt` `5:82:1:1`, `5:81:1:2`, `5:83:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `83:1:6:1:5:1:99,4,8|666,-1,-1|120,1,-1` (6 AP, range 1 to 5, 4 to 8 fire damage — the class's damage spell),
  `82:1:2:0:1:1:107,3,-1|666,-1,-1|120,1,-1` (2 AP, range 0 to 1, effect 107) and `81:1:1:3:4:1:101,1,-1|666,-1,-1|120,1,-1` (1 AP, range 3 to 4, effect 101).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 5 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 83, without
  rewriting the life (spec 31 §3, §52; test `the_breed_five_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 6, level 1:** `feiticos-classe.txt` `6:102:1:1`, `6:103:1:2`, `6:105:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `102:1:3:0:5:1:97,4,11|108,1,7` (3 AP, range 0 to 5, 4 to 11 earth damage plus a 108 heal — the class's damage spell),
  `103:1:2:0:1:1:79,2,1` (2 AP, range 0 to 1, effect 79) and `105:1:2:1:1:1:4,1,-1` (2 AP, range 1, effect 4).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 6 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 102, without
  rewriting the life (spec 31 §3, §52; test `the_breed_six_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 7, level 1:** `feiticos-classe.txt` `7:125:1:1`, `7:128:1:2`, `7:121:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `125:1:6:1:4:1:99,3,8` (6 AP, range 1 to 4, 3 to 8 fire damage — the class's damage spell),
  `128:1:3:1:1:1:5,1,-1` (3 AP, range 1, effect 5) and `121:1:6:0:0:0:108,5,11` (6 AP, range 0, 108 heal).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 7 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 125, without
  rewriting the life (spec 31 §3, §52; test `the_breed_seven_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 8, spell 143, level-up to level 2 (`SB143`):** `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (level 1: 4 AP, range 1,
  1 to 2 neutral damage) and `143:2:4:1:1:1:100,2,3|5,2,-1` (level 2: the same 4 AP and range, 2 to 3 neutral damage). Source: the
  table of the packet (`~/DofusDados/servidor/`). Cost and message: spec 17 §1 (leveling a spell from level *n* costs *n* points, here 1; accepted
  is `SUK143~2` and an `As` with one spell point less; without the points, or with the character's level below what the next grade asks for in `feiticos-nivel.txt`, `SUE`, with no text). The character earns the point on reaching
  level 2 (spec 42 §3). The new level applies to the `SL` list and to casting in a fight (test
  `boosting_spell_143_to_level_two_spends_one_point_and_uses_the_new_line`) and is saved in the character's record: the
  record moves to version 5 of the `store`, with the list (spell, level) at the end; a version 4 or lower record loads with
  no spell leveled up. In a real fight against the sheet of the 973, spell 143 at level 2 takes 2 to 3 life per cast (test
  `the_level_two_spell_143_is_cast_in_a_real_fight_against_the_973_sheet`).
- **Class 9, level 1:** `feiticos-classe.txt` `9:161:1:1`, `9:169:1:2`, `9:164:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `161:1:4:1:7:1:99,9,11|320,1,-1` (4 AP, range 1 to 7, 9 to 11 fire damage — the class's damage spell),
  `169:1:4:1:3:1:98,11,14|5,3,-1` (4 AP, range 1 to 3, 11 to 14 air damage and an effect 5) and `164:1:4:2:5:1:100,2,3` (4 AP, range 2 to 5, 2 to 3 neutral damage).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 9 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 161, without
  rewriting the life (spec 31 §3, §52; test `the_breed_nine_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 10, level 1:** `feiticos-classe.txt` `10:183:1:1`, `10:200:1:2`, `10:193:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `183:1:5:1:6:1:97,4,6` (5 AP, range 1 to 6, 4 to 6 earth damage — the class's damage spell),
  `200:1:3:1:2:1:131,1,1` (3 AP, range 1 to 2, effect 131) and `193:1:6:1:1:0:181,115,1` (6 AP, range 1, effect 181).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`). In a session test a breed 10 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 183, without
  rewriting the life (spec 31 §3, §52; test `the_breed_ten_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 11, level 1:** `feiticos-classe.txt` `11:432:1:1`, `11:431:1:2`, `11:434:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `432:1:4:1:1:1:97,5,9|268,5,-1` (4 AP, range 1, 5 to 9 earth damage — the class's damage spell),
  `431:1:3:0:0:0:788,118,60|776,5,-1` (3 AP, range 0, effects 788 and 776) and `434:1:3:2:9:1:6,2,-1` (3 AP, range 2 to 9, effect 6).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`); the name is the one from spec 44 (class 11, spells 432 and 434). In a session test a breed 11 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 432, without
  rewriting the life (spec 31 §3, §52; test `the_breed_eleven_newborn_walks_to_the_real_973_and_wins_172`).
- **Class 12, level 1:** `feiticos-classe.txt` `12:686:1:1`, `12:692:1:2`, `12:687:1:3` (the three starting spells, positions 1 to 3);
  `feiticos.txt` `687:1:5:1:1:1:99,7,11` (5 AP, range 1, 7 to 11 fire damage — the class's damage spell),
  `692:1:6:1:1:1:97,7,11` (6 AP, range 1, 7 to 11 earth damage) and `686:1:5:0:0:1:169,1,-1|212,5,-1|211,5,-1|213,5,-1|214,5,-1|210,5,-1|149,1,-1|950,-1,-1` (5 AP, range 0, effects 169, 212, 211, 213, 214, 210, 149 and 950).
  Sources: the two tables of the packet (`~/DofusDados/servidor/`); the name is the one from spec 44 §91 (class 12, spell 687). In a session test a breed 12 character is born, walks across the
  fight grid to the 973 of the sheet (life 15, 4 AP, 2 MP, spells 250 and 259 at level 1; §4m) and knocks it down with the 687, without
  rewriting the life (spec 31 §3, §52; test `the_breed_twelve_newborn_walks_to_the_real_973_and_wins_172`).
- **Server**: `--spells DIR` (in `game-server` and `server`) reads the two tables (`crates/game-server/src/spells.rs`);
  without the folder, the tables stay empty and the old rule applies (§4k). On entering the map (`GI`) the server sends `SL` with
  the character's class starting spells, level 1 and bar position in hexadecimal (`id~nível~posição`).
- **Fight (`GA300`)**: the spell must be in the character's list and have a level in the table; the AP cost and the range
  (minimum to maximum) come from the level; the first direct damage effect (ids 96 to 100: water, earth, air, fire and neutral) takes
  life, drawn between the minimum and the maximum with a fixed seed (`spells::draw`: same roll, same value). An effect that
  is not direct damage (life steal, percentage, AP, teleport etc.) is read and ignored; the cost and the range are applied.
  Refused without AP, out of range, unknown spell or no level in the table.
- **Not done**: line of sight (the LDV field is read and not checked on the server), critical hit and failure
  (CC and EC rates), resistances, other effects, and the damage effect applied to the caster.
- **Tests**: `spells.rs` (reading of `feiticos.txt` and `feiticos-classe.txt`, bad line refused with the number,
  draw between the limits), `fight/` (cost, damage and range of a known spell; refusals for an unknown spell,
  out of range and without AP), `session/` (the class's `SL` on entering). Synthetic tables; no real id.

### 4m. Real sheets: monsters, character and saved life (iteration 105)

- **Sheet table** (`~/DofusDados/servidor/monstros-fichas.txt`, generated by a generator outside the repository):
  one line per monster and grade, `monstro:grau:nivel:vida:PA:PM:iniciativa:r1,...,r7:feitico@nivel,...`. Sources: columns
  `pdvs`, `points`, `inits`, `grades` (level and the seven resistances, still unused) and `spells` (spell@level per grade) of the
  `monsters` table of the dump. A grade without a complete sheet is left out. Read by `monsters::Table::with_sheets`; without the
  file, `--monsters` refuses the packet.
- **Monster in the fight**: life, AP, MP and initiative from the sheet (no longer 20 + 10 per level). The grade's spells with direct damage
  (ids 96 to 100) are the attack: the monster walks with the MP to the spell's range, casts if it has the AP (same damage rule
  as §4l) and may cast one per turn. Without a damage spell, or without AP to cast, it hits in melee for 5
  life (our reserve), if it is next to the character. The monsters' order follows initiative (highest first); the character plays
  first (his initiative is not known).
- **Character**: life of the level = 50 + 5 per level above 1, AP 6 (7 from level 100), MP 3. Checked against the game's behavior: maximum life = (level - 1) * 5 + 50, AP 6 and MP 3 on the new character, +1 AP at level 100. The game has no base life per class; the 12 classes have the same rule. (There is an old rule with base 55; it was not used.) The sheet goes in the `As` on entering.
- **Saved life**: the character's life stays in the server's memory (`Character::life`) after each fight; on entering
  the map again, the sheet shows that life. Dying in the fight leaves 1 life (our rule; death was not checked on the real server). It goes to the database with the character (spec 49, life field), so it survives a restart.
- **Not done**: resistances, the monster's line of sight, the character's initiative, and winning with the level 1 of the proof (see the
  iteration 105 record).
- **Tests**: synthetic (invented tables, no real id): sheet read and bad line refused (`monsters.rs`); monster that
  walks to range and casts, and a monster with no spell that hits for 5 (`fight/`); character sheet by level and saved
  life (`session/`).

### 4n. Fight rewards: experience, level, kamas and file (iteration 106)

- Table: `monstros-recompensas.txt` (`monstro:grau:experiencia:kamas-min:kamas-max`, generated by a generator outside the repository
  from the columns `exps`, `minKamas` and `maxKamas` of the dump; the kamas range is per monster, repeated on each grade). Level table:
  `experiencia.txt` (`nível:experiência acumulada`, 200 levels). Without the file
  the monster gives zero and the level does not rise.
  Levels 1 to 20 (`~/DofusDados/servidor/experiencia.txt`, lines 2 to 21, line 1 is the comment):
  1:0, 2:110, 3:650, 4:1500, 5:2800, 6:4800, 7:7300, 8:10500, 9:14500, 10:19200, 11:25200, 12:32600, 13:41000, 14:50500, 15:61000,
  16:75000, 17:91000, 18:115000, 19:142000, 20:171000. The session tests that assert level, level-up or number of fights use these levels 1 to 20 (test helper `real_levels_1_to_20`): from the floor of 650 of level 3 to the 1500 of level 4 is 850 XP, 48 fights of 18 XP against the 973 (47 give 1496 and it is still level 3; T195: the group factor is 1/3 because the 973 is level 1 against level 3); the chain of the eleven Incarnam quests ends with 2005 XP, at level 4.
- Only the character's fight is won (team 0). Experience for a character alone, in our own terms: (1 + wisdom/100)
  x (bonus + 0.6) x group factor x sum of the experience of the monsters that fought. Wisdom = level / 2 (the character
  has no wisdom attribute yet). Group factor (T195, checked): the ratio between the largest and the smallest sums of levels
  (losers against winners); 1 if it is less than 3, otherwise its inverse. 0.6 is the share of a single winner. Bonus
  (T195, checked): counts the winning characters whose level is above a third of the highest level (at most 8) and is worth
  0.5; 0.5; 2.1; 3.2; 4.3; 5.4; 6.5; 7.8 or 9 for 0 to 8 of them. **To check**: the challenge and stars factor
  (zero here) and whether the count is rounded down (we use floor).
- Kamas: one draw per monster within the range, deterministic per fight (same fight, same value). **To check**: the
  kamas rule of Retro (it may be per grade, not per monster).
- End (`GE`): format of iteration 107 (§4o). After the `GE`: `AN<nível>` for each level gained, and the sheet (`As`) with the level
  and the new kamas. Iteration 107 puts the `GE` in the game's format.
- Old character text (`--import-text`): lines of 8 fields (old) and of 10 (with `:mapa:célula`) are still
  read. A line with fight gains has 13: `...:mapa:célula:xp:kamas:vida` (life `-1` = full). Saving to the database takes
  level, colors and place (spec 49). XP with no line: starts at the level's floor. The level never goes down.
- Left out of this iteration: item drops (later).

### 4o. End of the fight in Retro's format and on screen (iteration 107)

- Format of `GE` (checked in the game; the Rust client reads it through `retro_protocol::fight::read_fight_end`):
  header `<tempo>|<personagem>|<tipo>|` (type 0 in our fights) and one entry per character, ended by `|`:
  `2;<id>;<nome>;<nível>;<figura>;<morto 1/0>;<xp mínimo do nível>;<xp agora>;<xp máximo do nível>;<xp ganho>;<guilda>;<montaria>;<itens>;<kamas>`.
  The figure only comes in the long form (14 fields); the short one (13) is also read. Empty fields count as zero.
- Our server writes the long form, with the character's figure; the experience bar is that of the level it has after the
  gain (`xp mínimo` = the level's floor, `xp máximo` = the next level's floor). Guild, mount and items stay empty.
- Client: reads the character's entry and puts in the fight record the line `XP +<ganho>  (nível: <mínimo> / <agora> / <máximo>)`
  and `Kamas +<kamas>`, also in the message record (the fight leaves the map at once). Our text, in Portuguese.
- Real proof (iteration 107): fight against grade 4 of monster 491, victory, `GE7000|1|0|2;1;Prova107;5;20;0;2800;3013;4800;213;;;;27|`
  (gain of 213 experience, 27 kamas); line saved `...:25:33:3013:27:64`. No level-up in this proof; the level-up
  (`AN6`, then `As`, then the map) is in the session test.
- The `server` now loads `experiencia.txt` (`--monsters`), as the `game-server` already did; without it the level did not rise in the proof.

### 4p. Several groups per map, reappearance and fight with any group (iteration 108)

- Each map of the packet gets the groups the dump gives (the map's groups column; without a value, one group). Each group has
  its id: `-1000`, `-1001`, ... (up to 50 groups; below the NPC ids). The number of monsters in a group comes from the dump's
  range (minimum to maximum; fixed when the dump gives a fixed size; with nothing, from 1 to 3). When the dump has nothing, the map
  comes out with a group of 1 to 3, as before.
- Deterministic draw per (map, generation): the same generation always gives the same groups, on distinct walkable cells
  (no NPC cell, no exit, no edge). The groups are generated in order, and each one takes its cell from those left over.
- Reappearance: when the fight against a group is won, the group leaves the map and comes back after a wait between 120 and
  300 seconds, in a new generation (new composition). The wait is drawn once per group and generation, in a fixed way: the
  same generation always waits the same time (`respawn_delay` in `monsters.rs`). Whoever is on the map receives `GM|+` of the group
  that comes back. The rule is the game's: there the time
  is a constant of the code, drawn from 120 000 to 300 000 ms and checked every 30 s. It is not configuration, so the
  server also has no option for it. Here the wait counts from the victory, and the defeat returns only the group, without scheduling another.
  The clock is the server's, read once per second by a thread of its own; the tests move the time by hand.
- Fight: clicking a group (its cell or a neighboring one) starts the fight with that group, not only with the first one.
- Defeat: the group returns to the map on the same cell, with the same generation (the same group as before), and whoever is on the map receives `GM|+`.
- Synthetic tests (invented ids and values, no data from the packet): groups with no repeated cell; fight with the second group;
  a defeated group leaves and comes back after the time with a fake clock, with the new composition and `GM|+` for whoever is on the map;
  defeat returns the group (at the presence's level).
- Iteration 109: the defeat has a test in the session (`a_lost_fight_puts_the_same_group_back_on_its_map_and_the_others_there_are_told`).
  Real proof with server release 4510/4511 and headless client: map 25 receives the 3 groups of the packet (`-1000`, `-1001`,
  `-1002`; checked with a temporary trace on the server, which was not committed). The fight with group `-1000` (6 monsters)
  was lost: the character died (`GE` with the dead field at 1) and the group returned to the map on the same cell, with `GM|+` on the
  map. The victory and the reappearance did not happen in this proof; the reappearance after victory remains only in the tests.
  The client's log seemed to cut the line at 130 characters, so the group count did not come from it.

### 4q. Inventory on the server (iteration 110)

- Item models: `itens.txt` in the data folder, outside the repository, generated by a generator outside the repository from the
  dump (`item_template`, plus the `UPDATE`s of `05-`). One line per model: `modelo:tipo:nivel:peso:preco:posicoes:efeitos`.
  The positions come from the type (spec 17 §3); the name does not come in. Option `--items FILE` (both servers).
- Character objects: table `item` of the database (spec 49). One line per object, with the owner (the character's name, or
  `@<conta>` for the account's bank), the object number, model, quantity, position (empty in the bag) and effects. Each
  action writes in a single transaction, together with the rest of the state. The old text (`inventarios.txt`,
  `personagem:objeto:modelo:quantidade:posicao:efeitos`, decimal) is read only by `--import-text`.
- `ASK`: the objects field comes from the `item` table, in the format of spec 17 §3 (`id~modelo~quantidade~posição~efeitos`, in
  hexadecimal, `;` after each one).
- `OM<objeto>|<posição>` (client): wear in a position or `-1` to take off. Accepted when the model's type has the position and
  the character's level reaches the model's. Refused: the server replies `OM<objeto>|<posição atual>` (the protocol has no
  refusal message for this; the reply corrects the client). In a fight, refused. Whatever was in the position goes to the bag and the
  server announces it with its `OM`. The client's quantity is not used. Form of the ids (checked in iteration 111 against the real server): the `OM` carries the id in decimal in both directions (the game writes the id by concatenation and reads it with integer conversion); the object list of `ASK` carries the id in
  hexadecimal, as in spec 17. Both sides of the Rust code follow this: `crates/retro-protocol/tests/character.rs`
  proves id 26 (`1a` in the list, `OM26` in the move) and the server session proves `OM` in decimal end to end.
- Client scripts (iteration 111): `--script inventario` opens the inventory window by the bar's button (`_btnInventory`);
  `--script vestir:MODELO:POSICAO` sends the `OM` of the bag's object with that model; both together with `+`
  (`inventario+vestir:MODELO:6`), in that order.
- Not done in iteration 110 (done in iteration 114, §4s): effects on the sheet, `As` after wearing. Done in iteration 118 (§4u): `Ow` and `Od`. Still not done: `OU`, dropping on the ground.
- `--give PERSONAGEM:MODELO:QUANTIDADE` (repeatable, on both servers): proof only; the model must be in `--items`,
  and the object goes to the bag with the next id, saved to the database before going up.
- Real proof (iteration 110): server release 4510/4511 with `--items` and three `--give` (a hat, a sword and three potions,
  models from the real table), synthetic account `sint110`, character `Prova110`; the headless client entered map 25 (`Game`, 63
  frames in `~/quadros/volta110`). The client has no inventory window in headless mode nor a script step to open it:
  the frame does not show the objects. The `ASK` list with the objects is proven only in the session tests.
- Real proof (iteration 111): server release 4510/4511 with `--items` and the three `--give` of iteration 110 (`Prova111`, account `sint111`);
  client `--headless 90 --enter --script 'inventario+vestir:MODELO:6' --record ~/quadros/volta111`. Script: `ok Inventory`, then
  `OM1|6` sent and confirmed by the server (`ok Equip { model: MODELO, position: 6 }`). `inventarios.txt` came out with the hat
  in position 6 (`Prova111:1:MODELO:1:6:`). Frame `0005`: the bag shows hat, sword and potion, with icons. Frame `0007`:
  the hat appears in the equipment slot of the right column, at the top (position 6), and the bag lost the hat. Icons
  of the three models come from the packet (`itens/16/20`, `itens/6`, `itens/12`, by each model's type); none was missing. Not checked: the number `3` of the
  potion stack does not read in the frame (the stack label exists in the code, `character.rs`).

### 4r. Drops at the end of the fight (iterations 112 and 113)

- Table `drops.txt` (data folder, outside the repository), generated by a generator outside the repository from the
  `drops` table of the dump and the patches `05` to `09`. One line per monster and object: `monstro:objeto:acao:condicao:teto:chance-grau1,...,chance-grau5`,
  chance in percent. The monster 0 drop (global) is copied for each monster; an object with no model is left out. A grade above 5 has no chance.
- Correction in iteration 113: iteration 112 read patch 08 as truth. Patch 08 rebuilds the whole table and, in it, the normal drops
  of the dump come out with action 1 and level 0 (3 165 with action -1, 148 with action -2 and those with a condition), plus 438 new drops with the
  same mark. A real hunter has hunter level 1 or more (meats, fats, provisions: `Chair de Larve`, level 1 to 91),
  so action 1 with level 0 is not a hunter. The generator now returns the action and the condition from before patch 08 (3 366 lines);
  a new drop with that mark becomes normal (-1) (438 lines). Action 1 with level above 0 stays as it is.
- Numbers of iteration 113: 3 987 lines in the dump and the patches (the 14 globals and the 3 973 of the monster itself); file with 23 403
  lines (3 971 of the monster itself and 19 432 copies of the globals). Actions in the file: -1 (10 541), -2 (12 640), 1 (169, hunter
  with a level that does not roll here), 2 to 5 and 7 to 9 (with a condition, do not roll here). The normal drops are valid again: the -1 lines now roll.
- Server rule (not changed in iteration 113): each monster of the won fight rolls, for each drop of its grade, the chance
  in percent times `max(prospecção, 100) / 100` times the configured drop rate (`--drop-rate`, default 1, as
  `system.server.game.rate.drop` of the reference; the configuration threshold is 1).
- Game rule, in its own terms: a drop whose ceiling is above the character's prospecting does not roll. Only actions -1 and -2 roll (the others ask for a profession or a
  condition). Action -2 is worth once per fight. Lost fight gain: none.
- Character's prospecting: 100 (`PROSPECTION` in `fight/`, the base of Retro; the character does not yet have a
  prospecting attribute). Deterministic draw: seed of the fight (character and group's cell, `roll`), one roll per droppable drop,
  in thousandths of a percent (0 to 99.999).
- Items gained go to the character's bag (`Inventories::add`): a model with no effects stacks on the bag's object of the same
  model with no effects; a model with effects becomes one object per unit, with the model's base effects (`itens.txt`). Saved
  to the database at the end (spec 49).
- After the `GE` (and the `AN` and the `As` sheet), each item gained is announced to the character as in gathering (spec 45 §13.1): `OQ<objeto>|<total>` when it stacked on a stack in the bag, or `OAKO<objeto>` when it is a new object; only then comes the weight (`Ow`).
- GE: the items field (after the guild and the mount, 12th field of the character's entry) goes as `modelo~quantidade`
  separated by `,`, as the game writes it. The client reads it with `retro_protocol::fight::read_items` and writes in the
  record: `Objetos ganhos: <nome> x<quantidade>` (name from the language package, or `objeto <modelo>`).
- Synthetic tests (models 9101 to 9105 and monsters 9001 and 9002, invented): deterministic draw, ceiling, profession action
  left out, action -2 once, 0 % never drops, stacking and not stacking, GE with items, loader of `drops.txt` with a bad line.
- Real proof (iteration 112): server release 4510/4511, tables from `~/DofusDados/servidor` with the real `drops.txt`,
  `--start 25:48`; account `sint112`, character `Prova112`. Level 5 lost to group 491 (six monsters; GE with dead).
  The character's level was raised to 20 in the characters file before starting the server (line of eight fields). Victory:
  XP 228, kamas 202, GE `...;;;;;202|` with the items field empty (no real drop fell, as the chance requires).
- Path of the items in the proof: copy of the tables in the scratchpad (not in the repository nor in `~/DofusDados`) with a 100 % drop for
  every monster, model 51 (with effects) and 40 (action -2). Victory with GE `...;40~1,51~6;202|`; `inventarios.txt` with
  object 40 and six objects 51 of one unit each; final frame with the line `Objetos ganhos` in the record.
- Drops of monster 973 (Incarnam iteration, sheet from `31-tutorial.md` §3/§15): real lines of `drops.txt` (`~/DofusDados/servidor`),
  grade 1 first: `973:385:-1::0:19,20,21,22,25`, `973:884:-1::0:60,65,70,75,80`, `973:885:-1::0:70,71,72,73,74`,
  `973:2428:-1::100:0.5,...`, `973:2460:-1::200:1,...`, `973:8545:-1::0:1,...` (plus 678 and 679 at 0.001 %). Session test
  (`session::dungeon::room_tests::the_first_dungeon_room_fight_is_played_against_the_real_973_sheet`): the character walks to the
  room's fixed group, wins against the 973 with the fight's fixed seed and the bag holds only object 884 (60 %); 2460 does not roll
  (ceiling 200 above the prospecting 100) and the others miss the draw for that seed.
- Action 4 drops (iteration T162, wanted trophies and quest items; the condition column is the quest number): the reference
  adds the drop to the fight's list if the ceiling fits the prospecting and, in the draw, gives the item always when the condition `QE==<missão>` holds
  (without rolling the chance); otherwise action 4 gives nothing. By the table of §26, `QE==` holds for whoever never had the quest or has already
  completed it, and does NOT hold with the quest in progress (literal reading of the reference, odd for a quest trophy, kept).
  Each winner is checked with their own quests (`quest_books.states`). Network test `character_plays_quest_34_...` (and 30):
  empty bag, wins against the wanted before starting the quest, receives the trophy by the drop, then starts and hands in. `drops.txt` has 19
  action 4 lines (conditions 29 to 35, 115 to 119, 231 and 999, the last one for a quest that does not exist: always drops).
- Drops by profession (action 1, done on 18/12): the hunter (profession 41) with a level equal to or above the line's `condition`; `Fight::items_for_hunter`. The importer still needs to write the level (`level` column of the dump) into the `condition`; empty counts as 0.
- Server drop rate (T321): `--drop-rate` (default 1) multiplies the chance of each drop rolled; action 4 and the collector's
  part do not receive it, as the reference does not multiply them. Unit test in `fight` with rate 1 and 2.
- Not done: drops with a condition (actions 2, 3 and 5 to 9),
  prospecting by attribute, seed with the map group's id.

### 4s. Attribute effects on the sheet (iteration 114)

- Text of the object's effects (`efeitos` field of the `item` table and of `itens.txt`): entries separated by `,`; each one `id#a#b#c#d` in
  hexadecimal. Read like this: the value is the fourth field when it is not zero
  (value already fixed on the object); otherwise, the second (minimum of the jet `1d5+10`). An entry with a number that does not read, or an id that is not an
  attribute, does not add. Code: `items::Bonus::of_effects`.
- Attribute ids (`items::effect`, the game's ids): life 110, AP 111, MP 128,
  strength 118, agility 119, luck 123, wisdom 124, vitality 125, intelligence 126, initiative 174, prospecting 176,
  range 117. The second-line AP and MP ids (120, 78) are left out for now.
- Sum only of the **worn** objects (position 0 to 15, `CarriedItem::worn`). The sheet (`session::hero_of`, `session::sheet`):
  maximum life plus the object's life and the vitality (the game adds vitality to the maximum life of the fighter;
  our value the same); AP and MP of the turn plus those of the objects; base prospecting 100 plus the object's; in `As`,
  AP and MP show base, equipment and total; initiative and prospecting come out as base plus equipment; each attribute
  shows the equipment in its part. Order of the attributes in `As`: strength, vitality, wisdom, luck, agility,
  intelligence (`Stats::traits`).
- New `As` after an accepted `OM` (wearing or taking off), right after the object's `OM`. In a fight, `OM` is refused and there is no `As`.
  The sheet that enters the map, the one that leaves the fight (victory) and the fight's one carry the bonus of the worn objects.
- Object prospecting in the fight: `Fight` keeps the character's prospecting (`Hero::prospecting`); the drop rolls with it in
  the place of the fixed 100 (chance times `max(prospecção, 100)/100`; ceiling above the prospecting does not roll). `PROSPECTION` stayed
  as the base.
- Real proof (iteration 114): server release 4510/4511 with the tables of `~/DofusDados/servidor` (`--items`, `--start 25:48`),
  `--give Prova114:82:1` (amulet 82, position 0, vitality 4 from the model); account `sint114`, character `Prova114` level 5.
  Before wearing: `As` with life 70 of 70 and frame with the heart at 70 (`~/quadros/volta114-antes2/0060-game-mapa25.png`).
  Client `--script 'inventario+vestir:82:0'`: `OM1|0` confirmed, and right after `As` with `74,74`. Final frame
  (`~/quadros/volta114-depois2/0007-game-mapa25-janela-inventory-fim.png`): heart at 74 and the amulet in the equipment
  space, bag empty. Finding of the proof: `--give` went without the model's effects (the sheet did not change); fixed.
- Not done: the object's range does not go into any sheet field (`As` has no range field; the fight uses a fixed
  `SPELL_RANGE`); effects other than attributes (damage, resistance, etc.) change nothing; `Ow` load (the Rust client does not read it; not sent);
  the jets come out at the minimum, not drawn.
- `--give` (proof) puts the object with the model's base effects, like an item gained in the fight; before, it went without effects and the sheet
  did not change (finding of the iteration 114 proof).
- Synthetic tests (effects invented with the constants, no real model id): reading of the text and value of the fourth
  field, sum and accumulation, `As` after wearing and taking off (maximum life, AP, strength), prospecting higher than a drop's ceiling
  (`fight::tests::the_prospection_of_the_worn_objects_lets_a_higher_ceil_drop`), AP and MP of the fight's turn coming from the sheet
  (`fight::tests::the_ap_and_mp_of_the_worn_objects_are_the_ones_of_the_turn`), `As` with the equipment part
  (`retro-protocol/tests/map.rs`).

### 4t. NPC shop: buy and sell (iteration 115)

- Table `lojas.txt` (`--shops`, in the data folder, outside the repository; a generator outside the repository writes it
  from the dump, `ventes` column of `npc_template`, plus the conditional sale lists of the NPC scripts, of which only
  NPC 564 depends on the buyer). One line per NPC model that sells:
  `modelo_npc:modelo_item,modelo_item,...`, in the file's order; a repeated one comes out once. A model with no line does not sell.
  Two lines with the same NPC are refused. Code: `shops::Shops`.
- Price: the price of the model in `itens.txt` (`items::ItemTable`). An item with no line in the item table does not enter the shop
  (no price, no offer). The offer may have conditions per buyer (spec 48 §3), in blocks separated by `|`:
  `modelo@preço@moeda@condição|...`; the first block whose condition is met applies, and an offer whose condition fails
  stays hidden. NPC 564 has offers unlocked by the level of profession 41 (items 1934, 1936, 1938/1941/1942/1943, 1939 and
  1940, at levels 1, 10, 30, 50 and 70), all at the table's price; in the reference there is no price per player.
- `ER0|<ator>` (type 0 is the shop): opens the shop of the NPC on the character's map. Refused (`ERE`) if: no character
  chosen or map, there is a fight, dialog or another shop open, the actor is not an NPC of the map, the model sells nothing with a price.
  Opened: `ECK0|<ator>`, then the offers (`EL`) visible to the buyer (there may be none), with the price and currency of the
  applicable block.
- `EB<modelo>|<quantidade>` (buy): quantity greater than zero, model in the shop and offer visible to the buyer, price
  known; total = price times quantity; the character's kamas must cover it. Bought: kamas deducted, object in the bag (`OAKO` with the object,
  `inventories.add`, stacks when the model has no effect), sheet (`As`) and `EBK`. Without kamas or outside the shop: `EBE`, and
  nothing changes. Without an open shop: nothing is answered.
- `ES<objeto>|<quantidade>` (sell): object from the bag (not worn) and quantity greater than zero; each unit gives the price
  of the model in the table divided by ten (integer), times the quantity: follows the game's selling rule.
  Sold: `OR` (bag emptied) or `OQ` (remainder) goes out, kamas added, sheet (`As`) and `ESK`. Refused (`ESE`): object that is not
  in the bag, no price, quantity zero. Any model with a price can be sold (the shop does not refuse by type).
- `EV` closes: `EV` back, with nothing after. Without an open shop, nothing is answered.
- Saving: on each purchase or sale, inventory and characters (kamas) go to the database in a single transaction (spec 49, §2);
  a save failure goes to the terminal and the reply stays.
- Synthetic tests (invented table, model ids 9101 to 9103 and NPC 7001, no real id): opening with offers with
  a price, another NPC and a second shop refused, buying with kamas (charges and puts in the bag), without kamas or without a price (refused and nothing
  changes), selling (price/10 per unit, object disappears or loses units), worn and zero quantity refused, closing.
- Not done: real proof with the client. The headless client script (`--script`) only has item steps
  (`inventario`, `vestir`); a shop step for the proof is missing. Also not done: selling only what the shop accepts, currency
  in account points (T270, below).
- **Price and currency per offer (T270).** An entry in `lojas.txt` may be `modelo@preço` or `modelo@preço@moeda`
  (positive currency = a paid item model from the bag, never the worn one; -1 kamas; -2 account points; empty price = the table's one).
  `EL` shows the price and the item currency of the offer; `EB` charges the same way. Item as currency without enough quantity in the
  bag: `EBE` and nothing leaves. Points (T294): the points stay in the account's bank (format 14, spec 49 §16); `EB` charges them right away and refuses (`EBE`, nothing leaves) when they are short. Conditional offers per buyer (T333): the block may have a condition at the end (`item@@@JL41>29`); a false condition hides the offer (`EL` and `EB`), and the reference has no price per player, only the offers of NPC 564 by the level of profession 41 (table `lojas.txt` regenerated by `gerar_tabelas_servidor.py --saida <pasta>`).
  Quantity above 100000: no reply (as the game does). Pet (type 18) in quantity greater than 1: warning
  `texts::PET_ONE_ONLY` and nothing changes. Tests in `session/shop.rs` and `shops.rs`.

### 4v. Trade between players (iteration 119)

- Who: two characters of the same game connection or of different connections, on the same map (both on the map's list, without
  fight, dialog or shop). Code: `trades::Trades` (state: open invitations and trades, only for those on the map) and
  `session::trade_*` (rule and trade). The state lives in `Presence`, which already links the connections.
- `ER1|<personagem>`: asks for the trade. Refused (`ERE`) if the character itself is busy (fight, dialog, shop,
  invitation or open trade), if the other is not on the map, if the other is busy or if it is oneself. Accepted: `ERK<pede>|<outro>|1`
  to both.
- `EA`: accepts the invitation (only whoever received it). Opens the trade for both: `ECK1|<o outro>`, each with the other's id.
- `EMO+<objeto>|<quantidade>` and `EMO-<objeto>|<quantidade>`: puts or takes objects from the bag into the offer. The quantity is the total
  of the offer for that object. Silently refused: worn object or from another bag, zero quantity, more than the bag
  holds, taking out what is not in the offer. Accepted: `EMKO+` (or `EMKO-`) for whoever puts, `EmKO` for the other (with the model and
  effects of the object).
- `EMG<kamas>`: the kamas offer on this side (value, not added). Silently refused above the character's kamas or
  negative. Accepted: `EMKG` and `EmKG`.
- Any change to the offer (object or kamas) takes the ready state off both: `EK0<personagem>` to both sides of whoever
  was ready.
- `EK`: turns the ready state of this side on and off (`EK1<personagem>` or `EK0<personagem>` to both). With both ready, the
  trade happens at once (`swap`): each object changes bag (stacks when the model has no effect, as in
  the fight reward), the kamas swap, the sheet (`As`) and the weight (`Ow`) go out to both, `OR`/`OQ` for whoever lost and
  `OAKO` for whoever gained, and the trade ends (`EV` to both). Inventory and characters are saved.
- If the check at the moment of the trade fails (object that disappeared, kamas that are missing), nothing changes and the trade ends with `EV`.
- `EV` with an open trade or invitation: ends for both, nothing changes. Without a trade, `EV` keeps doing what it already did (closes the shop).
- Whoever leaves the map (map change, entering a fight or disconnection) has the trade or invitation closed and the other
  receives `EV`: leaving the map goes through `Presence::leave`.
- Walking with the trade open is refused (`GA` refusal).
- Synthetic tests (`session::tests::a_trade_*`, `leaving_the_trade_*`, `changing_the_offer_*`,
  `cancelling_before_*`, `refusals_*`, `a_player_who_left_*`; `trades::tests`): full trade of object and kamas in both
  directions; leaving in the middle; changing the offer after ready takes the ready state off and does not trade; refusals. Characters and objects
  invented (no real id).
- Not done: real proof with two clients; integration test in `crates/server/tests/` with two network connections;
  refusal with its own message (the protocol has none; the client stays as it is); trade of an object with mixed effects on
  the same side (one unit leaves per object, as `add`); trade with the bank and with the market.

### 4w. Party of players (iteration 122)

- **State**: `parties::Parties`, in `Presence` (field `parties`), with a group = leader (character) and members (connection
  and character, up to 8). Rule of the sessions in `session::party_*`. The group does not depend on the map: changing map does not remove
  anyone; closing the connection removes (`Presence::close`, with the same notices as leaving).
- **Invite** (`PI<nome>`): the character with the same name (no case difference) must be in the game, on any
  map. Both receive `PIK<quem convidou>|<convidado>`. Refusal by `PIE<código>`, only to whoever invited: `n` (not in the
  game, or it is oneself), `a` (the invitee is already in a group or has an open invitation), `f` (the inviter's group already has 8).
  Whoever invites without a group forms the group with both, when the invitation is accepted.
- **Accept** (`PA`, from whoever received it): new group: both receive `PCK<líder>`, `PL<líder>` and `PM+` with both members.
  Joining a group: whoever joins receives `PCK`, `PL` and `PM+` with everyone; the others receive `PM+` only with whoever joined. Whoever
  invited receives `PR` (invitation closed). If the group filled up after the invitation: whoever invited receives `PIE f` and `PR`, and
  whoever received it also receives `PR`.
- **Decline or cancel** (`PR`): from whoever received it, declines; from whoever invited, cancels. Both receive `PR`.
- **Leave** (`PV`, no number): whoever leaves receives an empty `PV`; those who stay receive `PM-<quem saiu>` and, if the leader left, `PL`
  with the new leader (the first one left). If only one is left, the group ends: that one receives an empty `PV`, without `PM-`.
- **Expel** (`PV<personagem>`, only the leader): the expelled one receives `PV<id do líder>` (the expulsion, as `PV<quem>`); the
  others, as in leaving. Whoever is not the leader, or the expelled one who is not in the group, does nothing.
- **Disconnection**: leaves the group as in leaving (same notices) and its invitations are cancelled with `PR` to the other side.
- **Group chat** (`BM$|<texto>|`): the members receive `cMK` with the channel `$`; whoever spoke receives their own line
  back, as on the map. Outside a group, nothing. Empty text and cut at 200 characters, as on the map (§4f).
- **Member sheet** (`PM`): id, name, figure, the three colors (-1 for none), items (empty), life and maximum, level, and
  then 100, 100 and 0 (initiative and prospecting, side). The maximum is the base plus 5 per level, without the equipment bonus.
- **Checked** against the game's behavior: the formats `PIK`,
  `PIE`, `PCK`, `PL`, `PM+`, `PM-`, `PV`; the leader passes to the first one left when leaving; a group that is left with only one
  ends with `PV`; accepting sends `PR` to whoever invited; a new group leaving sends `PCK`, `PL` and `PM+`.
- **Our rules**: a limit of 8 members (requested in the iteration); `n` to invite oneself.
  Not checked: the refusals `a` and `f` in the game and the member sheet (the maximum life without equipment).
- **Out of this iteration** (noted): sharing XP in a group fight and joint fighting; `PM~` (live change of the member's life or level:
  today the sheet goes out only when entering the group); following a member; invitation with a map or fight condition.
- **Tests**: unit in `parties.rs` (form a group; join up to 8 and the ninth refused; busy, open invitation and oneself;
  refusal and cancellation; only the leader expels; a leader who leaves passes the leadership; disconnection cancels and removes) and in
  `presence.rs` (closing the connection notifies the group); integration `crates/server/tests/party.rs` with three synthetic accounts
  (Arco invites Brisa, who accepts; Arco invites Caio, who declines; `PIE n` for a name not in the game; group chat
  reaches Brisa and not Caio; Brisa leaves and Arco receives `PV`).
- **Not done**: real proof with two clients (script `grupo:NOME` and `entrar-grupo`), which is left for the next iteration.

### 4x. Group fight: pure rules (iteration 123)

- **Scope of this iteration**: the group fight rules as pure functions in `fight/`, with tests. The server binding
  (the fight kept per map and not per connection, the `GA903` that joins a fight, the turn order with several characters
  and the sharing of the `GE`) **was not done**: the `Fight` is still for one character only (`me`), kept in `Session`.
- **Joining a fight already started** (`join_refusal`): order of the refusals, ours: another map, fight already started (ready),
  team full (`TEAM_MAX` = 8 in team 0). Checked against the game's behavior: the request is `GA903;<id do lutador>` (the target is the character already in the fight); the game refuses whoever
  is absent, whoever is dead and a fight with a state above 2 (after placement). The error code of `GA903`
  was not checked, so it is not encoded here.
- **Turn order** (`turn_order`): initiative from highest to lowest; tie: character before monster; among
  equals, the order of the lists (characters, then monsters). Our rule, not checked in the game.
- **XP sharing** (`share_xp`): rule of the game, in its own terms. Each winner
  receives `(1 + sabedoria/100) * (bônus + rapport) * fator do grupo * xp do grupo / n`, with wisdom = level / 2 (without
  a wisdom attribute yet), bonus by the count of characters (§4n, T195), `n` = winners (up to 8). Rapport = 0.6 alone; with
  more than one, the ratio between the losers' and the winners' levels: 1 between 0.9 and 1.1, the inverse above 1, at
  minimum 0.01. Without a loser level, nobody gains. With one winner, the calculation is the same as `Fight::gain`.
- **Not done**: drops per character with each one's prospecting; `GE` with one entry per character; return of each one
  to the map; integration test with two accounts; proof with two clients.
- **Tests**: unit in `fight/` (`group_rules_tests`): refusals and their order; turns by initiative and tie;
  sharing between one and two winners; without a loser, nothing.

### 4y. Fight kept on the server (iteration 124)

- **Structure, no new behavior**: the fight leaves the `Session` and goes to `Fights` (`fights.rs`), in the server's state
  (`Shared.fights`, a `Mutex`, like the presence). The session keeps only the fight's id (`FightId`). The `Fight` has `heroes`
  (list of characters of team 0; one for now) in the place of `me`, and each action says which character does it (`hero`).
- **Turn order**: comes from `turn_order` (from iteration 123). The heroes enter with maximum initiative, because they do not yet have
  their own initiative; this way the character plays first, as before, and the monsters' order does not change.
- **Who receives**: `Presence::join_fight` links the character to the fight's connection and `send_to_character` sends by character.
  The messages of an action go to the connection of whoever acted (as before) and to the other characters of the fight, without `GA;0`. With one
  character there are no others: the network stays the same, byte for byte.
- **Tests**: all the existing tests of `game-server` and `server` keep the same expected result (in the calls to
  `fight/` only the character argument entered). New: `a_fight_is_found_by_its_id_from_another_connection` (creates it through the
  registry, finds it by id from another connection, sends by character, leaves the registry at the end).
- **Not done (iteration 124, done in iteration 125, §4z)**: `GA903`, XP sharing in the `GE`, drops per character, `GE` with
  one entry per character, return of each one to the map.

### 4z. Group fight on the server (iteration 125)

- **Entry, `GA903;<id>`** (`Session::join_fight`, `ClientMessage::JoinFight`): the character joins the fight of the character
  `<id>` during placement. Refusals by `join_refusal` (order: another map, fight started, team of 8 full),
  and also absent or dead target (ours). Refusal: `GA;0` (`ActionRefused`), the same reply as a refused walk; the game's
  own error code of `GA903` was not checked (the choice is documented here). On entering, whoever enters
  receives `GJK`, `GP` and `GIC`; the others in the fight receive `GIC` with the new one's cell; the map receives `GM|-` of the new one. Cell
  of the new one: the first free one of team 0 (our rule).
- **Ready**: the fight starts when **all** the characters of team 0 are ready (`GR1`); `GR0` takes the ready state off before
  of the start (`Fight::set_ready`). With one character, nothing changes.
- **Turns**: the order is that of `turn_order`, with the characters in the order they entered (all with maximum initiative, as
  before; `Fight::join_hero` puts the new one after those already there). Each character plays its turn (`GA001`, `GA300`,
  `Gt`) and the others receive it through `send_to_character`. The monster aims at the **first living character** of the team (our
  rule; the nearest one was not done).
- **End** (`Session::after_fight`): each character of team 0 is a winner in a victory (the dead enter with
  `dead = 1`). The XP sharing is `share_xp` per character (`Fight::gains`, with the sum of the monsters' levels as
  the losers' level); kamas, one roll per monster with the character's seed. Drops per character with each one's
  prospecting (`Fight::items_for`; the first uses the fight's seed, the others a derived seed). `GE` with
  **one entry per character**, and each one receives the `GE` with the header of its own id. Each one receives `GDM` (`MapData`)
  and returns to the cell where it was fighting (`world.places`); the group of a won fight leaves the map, that of a defeat comes back, as
  before. Defeat: everyone returns by the same path.
- **Sessions of the others**: they stay linked to the fight until it ends. When the fight ends on another connection, each
  character's session releases the fight and takes the place of `world.places` on the next request (`Session::handle`); the client asks for `GI`
  to enter the map, as after an exit.
- **New fields of `Fight`**: `map` and `group` (the fight's map and monster group, adjusted by `meet_group`; they leave the
  `Session`), `ready` (who said ready) and `prospects` (each character's prospecting).
- **Tests**: `a_second_character_joins_the_placement_and_the_fight_starts_when_all_are_ready` (`session/`): two
  characters enter the placement, the refusal for the third after the start, ready from only one does not start, alternating turns
  (the other does not pass one's turn), `GE` with two entries (`me` of each), XP equal and positive for both,
  and both return to the map. `group_rules_tests` remain valid.
- **Network integration** (iteration 126, `crates/server/tests/group_fight.rs`): two synthetic accounts on the synthetic map with
  a group of two weak monsters (tables in the temporary directory; monsters with no MP and life 1). Arco attacks the group,
  Brisa sends `GA903;<Arco>` and joins, both become ready, turns (cast and pass) until victory; each one receives `GE`
  with two entries, returns to the map (`GDM`) and the database saves each one's XP and kamas. In another test,
  with two accounts, `GA903` after the start is refused (`GA;0`) and Brisa stays on the map.
- **Not done**: proof with two clients (step `juntar:NOME` in the client not written); the game's error code of `GA903`; monster that aims at the nearest one.

## 5. Tests

- Unit, `crates/game-server/src/session/`: greeting; nothing before the ticket; list only of the account; own choice
  accepted and someone else's refused; invalid, used, other-server and second ticket refused; creation accepted
  with the list; creation refusals with the reason (repeated name without case, class 0 and 13, invalid color, account
  full, character already chosen); delete accepted with ids and places moved; delete refused (level 20, other
  account, nonexistent id, invalid line).
- Unit, `crates/game-server/src/characters.rs`: reading of the old text (lines, ids, colors, errors with the line
  number); creation writes the new line to the database and keeps the others; refusals of name, class and full account; delete removes the
  character from the database, moves the ids and the places down.
- Unit, `crates/game-server/src/session/` (entry): `GC1` only after choosing; the map and the date come from the index;
  the character is the actor on its cell; the map of its own place beats the starting one; a map outside the packet gets no reply.
- Unit, `crates/game-server/src/session/` (walking): valid path answered, final cell only after `GKK` and
  new connection on the new cell; non-walkable cell and segment off the line refused (`GA;0`); second walk waits for the
  first; `GKK` of another action moves nobody.
- Integration, `crates/game-server/tests/flow.rs` (`walk_is_checked_by_the_server...`): with the synthetic packet, the
  `headless-client` walks to a neighboring cell; a wall cell sent without checking is refused; a new connection
  finds the character on the walk's cell.
- Unit, `crates/game-server/src/maps.rs`: file name, key file, `--start`, index from a
  packet folder (with a map twice refused).
- Integration, `crates/game-server/tests/flow.rs`: login and game in the same process, on free ports, with the
  `headless-client` (library): login to the address and ticket, then the list, the choice and the confirmation. Someone else's account
  refused at the choice. Invalid ticket and reused ticket refused. Entry: `probe` with the synthetic packet
  ends on the configured map, with the character on the configured cell.
- `server-common`: single-use ticket (in `tickets`) and generator.

### 4u. Destroying an object and weight (iteration 118)

- `Od<objeto>|<quantidade>` (client): takes the quantity from the bag; the object leaves when none is left, and a quantity above what there is takes everything (as the game does). Refused with `OdE` when the object is not the character's, is worn (position 0 to 15), the quantity is 0, the character is in a fight or the object does not exist. Accepted: `OR<objeto>` (it left) or `OQ<objeto>|<restante>`, then `As` and `Ow`. Saved in `inventarios.txt`. Code: `session::destroy_item`.
- Weight (`Ow<usado>|<máximo>`): used = sum, over the bag's objects and the worn ones, of the model's weight (`itens.txt`) times the quantity. Maximum = 1000 plus 5 per point of strength of the worn objects, never below 1000, plus 9000, as the game adds. Constants `POD_BASE` and `POD_EXTRA` in `session/`; code `session::pods_of`. Still outside the count: base strength (the server does not keep the base attribute), the PODS of the objects and of the professions.
- `Ow` goes out on entering the map (`GI`, after `As`) and after each change of the inventory: `OM` (wearing and taking off), purchase, sale, destruction and a won fight that puts items in the bag (the weight, after the `GE`).
- Client: the `Ow` was already read (`S::Pods`, `state.rs`) and the load bar was already filled. The inventory window writes `usado/máximo` in the weight label (`Label#2`, `ui_roles::text::PODS`). The fixed label "Peso" left the window: it painted over the number (real proof: the first iteration showed "Pods" and no number; without the label, `4/10000`). The word Pods no longer appears in the label.
- Synthetic tests: `session::tests::destroying_takes_the_quantity_and_refuses_worn_or_strangers_and_pods_follow_weight_and_strength` (quantity, whole object, the refusals, weight and strength of the belt of 3 strength); the tests of purchase, sale, entry and movement started to accept the new `Ow`; `ui_roles::tests::the_inventory_window_writes_the_pods_number_on_the_weight_label` proves the label; `session::combat::tests::a_won_fight_that_gives_an_item_sends_the_new_weight` proves the `Ow` of the won fight.
- Not done: `OU`, dropping on the ground, base strength and PODS in the maximum count.

## 5b. End-to-end proof (iteration 83)

Test `crates/server/tests/end_to_end.rs` (`create_enter_walk_reconnect_and_delete`): starts the login and the game on free ports
of the process itself, like the `server` binary, with a temporary database (`--store`) and a synthetic packet
(invented data, made in the test). It drives the conversation with the `headless-client` (library, for the login and
the types) and with the messages of `retro-protocol`. Script covered, in this order:

1. Login and server choice; empty list (`AL` → `ALK` with no character).
2. Creation (`AA` → `AAK`) and list with the character (`ALK`); the character enters the database.
3. Choice (`AS` → `ASK`), entry (`GC1` → `GDM`, `GI` → `GDK`) and character on the starting cell.
4. A step (`GA001` → `GA`), confirmed by the server and sent with `GKK`; the final cell stays saved in the database,
   on the same character. The check is a `GI` after the `GKK`, which only replies after the step ends.
5. New connection (new ticket): enters the saved cell.
6. Delete (`AD` → empty `ALK`) from a connection that did not choose the character; the character leaves the database; deleting again
   replies `ADE`.

Not covered: secret answer and map exits (the other players and deleting a connected character are in §5c).

## 5c. Two players on the same map (iteration 84)

Test `crates/server/tests/presence.rs` (`players_on_the_same_map_see_each_other_and_a_character_in_the_game_is_kept`):
two synthetic accounts (`alfa`, `bravo`) on the same synthetic map, and a third connection of account `alfa`. Script:

1. `alfa` enters with Arco and stays alone on the map (the reply brings only him).
2. `bravo` enters with Brisa: the reply brings Brisa and Arco; `alfa` receives `GM|+` of Brisa.
3. Brisa walks; `alfa` receives the same action (`GA`) that Brisa received.
4. Brisa leaves (connection closed); `alfa` receives `GM|-` of Brisa.
5. The third connection of `alfa` deletes Arco, who is in the game: `ADE`. After `alfa` drops, the deletion goes through; the
   retry is short because the connection close is seen a little later, and `alfa`'s list keeps only Dani.

## 5d. Map change through an exit (iteration 85)

Test `crates/server/tests/exits.rs` (`walking_onto_an_exit_changes_the_map`): two linked synthetic maps (the first
one has an exit, to the right, into the next map), exit file written from the synthetic maps' exits and
two accounts. Script:

1. `alfa` creates Arco, who enters the first map on the cell next to the exit (the test's starting cell); `bravo` creates Brisa,
   enters on the same cell and sees Arco.
2. Arco walks to the exit cell and the client finishes the step (`GKK`): the reply is the `GDM` of the destination map.
3. Brisa receives `GM|-` of Arco.
4. Arco asks for the content (`GI`): he is on the arrival cell of the destination map.
5. New connection of `alfa`: enters the destination map, on the arrival cell; the database has the map and the cell with these values.

## 6. What is missing from S2

- Deleting with a secret answer (level 20 or more): depends on storing the answer in the database (the `character` table does not have it, spec 49 §3).
  (The connection registry and the refusal to delete a connected character are done, §4d.)
- Creation with real appearance, equipment and class name (S5).
- Messages after entering: everything the client sends on the game screen (`GI` again, `BD`, information requests)
  is ignored with no reply. Cell actions (S4), other actors (NPCs already come in, §4g) and objects (S3, S5). Map exits done (§4e), but
  only with the `--exits` table; no loading of exits from the packet, because the packet does not bring them.
- Characters with real equipment and appearance (S5).
- Saving to the database: the place (§4c), creation and removal (§3b) already save (spec 49, §6). The saving is still done with the
  list locked (`Shared.characters`), one connection at a time; there is no more than one process writing (redb locks the file).

## 7. Disconnection in a fight

When a fighter's player drops in the middle of the fight, the game does not remove the fighter from the fight. What the game does (rule of the
reference code; the search in community sources did not bring a concrete rule about this, so there is no divergence
to note):

1. The fight goes on. The fighter stays in the same place, with the life and buffs it had.
2. Marking: the fighter becomes disconnected with a count of 20 turns, and the fight receives the disconnection notice (`Im1182`, with the
   character's name and `~20`). Only the first notice counts: a second marking without reconnection does not send the notice again.
3. If it was his turn, the turn passes at once, as if he had passed.
4. In the following times, when his turn starts, the count goes down by one. If a turn still remains, the fight receives the notice
   `Im0162` with the name and what remains. The turn lasts the game's turn time plus 2 seconds (30 s and 2 s by default, that
   is, 32 s), and then passes by itself, without any action from the fighter.
5. When the count reaches zero on his turn (the twentieth time his turn starts, about 10 minutes with the default time),
   the game removes the fighter from the fight: he dies, the team may lose, and the character leaves the game. Not ported (§9).
6. Five disconnections in the same fight make the fighter abandon the fight (the exit is the abandon one, with the message `1182`
   for the fight). In heroic mode this rule does not apply. Not ported (§9).
7. If the disconnection happens during placement (the fight has not started yet), the game only marks the fighter and notifies; there is no turn
   to pass. When the fight starts, the count applies as in the times above.

What the server does in this round:

- Items 1 to 4 and 7: the marking, the notice `Im1182` and the passing of the turn (`Fight::disconnect`); the notice `Im0162` and the 32 s time
  of a disconnected fighter's turn, with the passing of the turn through the fight (`Fight::away_tick`, called by the server's clock
  every second). The other fighters receive the notices through the connection each one plays through (`Presence::send_to_character`).
- The connection of the character that drops is closed. The fight is not ended and the character stops listening to the fight
  (`Presence::close` removes the connection from the fight), but stays in the fight until reconnection (§8).

## 8. Reconnection to a fight in progress

When the character enters the game again and is still in a fight, the game does not send the common map. It sends the fight, only to
him, in this order (rule of the reference code):

1. The map is ready (`GDK`, here `MapComplete`).
2. The reconnection notice for the fight (`Im1184`, with the character's name). The other fighters receive it; he does not.
3. The state of the fight: `GJK` with state 3 (fight active), or with state 2 if the fight is still in placement (then come the
   places, `GP`, and the positions, `GIC`).
4. The character's sheet (`Stats`).
5. The fighters (the fight's `GM`, here `MapActors` with the fighters' lines, with life, cell and team).
6. In the active fight: the start (`GS`, here `FightStarted`), the turn order (`GTL`, here `TurnOrder`) and the turn of whoever
   plays now (`GAMETURNSTART`, here `TurnStarted`).
7. The states of each fighter (`GA7;950` with `,1`, through the helper `Fight::resent_states`, §12 of 47). The order is by team:
   first team 1, then team 0.
8. The buffs of each fighter: first those of the characters (team 0), then those of the monsters (team 1); within each team, the
   order of the fighters and that of the buffs. For each buff, before it goes out the `GIE108` of the chatiment notice (788 with the argument
   125), when it exists, and then the `GIE` of the buff with the stored turns (999 when the buff lasts the whole fight).

Reconnection resets the fighter's disconnection count and takes him out of the disconnected state: from then on his turn is
his again. The entry of a new character into a fight already started stays refused (our rule, §12 of 47); only
reconnection returns to the fight.

What the server does in this round: `Fight::rejoin` (the fight's packets, with `resent_states` and `resent_buffs`) and
`Session::rejoin` (linked to `GI`, without sending the common map nor putting the character on the map). The common map is not sent,
because the game does not send it in that case either.

## 9. Pending items for disconnection and reconnection

1. Removal at zero (§7 item 5): the server does not remove the fighter from the fight. When the count reaches zero, the turn keeps
   passing with the 32 s time, with no end. Missing: death, loss of the team and the character leaving the game.
2. Five disconnections (§7 item 6): not ported; it asks for the abandon exit, which does not yet exist on the server without the end
   of the fight.
3. End of the fight caused by a disconnection pass or by the clock: the server does not distribute the final `GE` (gain, sheet,
   items). Today the distributed end only comes out of a player action. The fight stays closed in the record, without the `GE`.
4. Turn time for connected fighters: the server has no turn time for whoever plays (the `GT` only comes from the
   player). Only the disconnected fighter has the 32 s clock.
5. Time in the `GAMETURNSTART` of reconnection: resolved in §18 (the server sends the time left of the turn).
6. Character's team packet (`Gt<líder>|+<id>;<nome>;<nível>`, `Fight::team_packet`): ported. It goes right after the `GJK`,
   before the sheet; the leader is the first character of the fight. Format read from the reference code, not confirmed with a
   real client.
7. Placement with carry states: ported (`Fight::placement_states`). On reconnection during placement, all the
   fighters receive `GA;950;<id>;<id>,8,0` and `GA;950;<id>;<id>,3,0` (carried and carrier, switched off).
8. Buffs 149 and 150 on reconnection: ported in `Fight::resent_buffs`. Before the `GIE` of a buff 149 goes
   `GA;149;<lançador>;<alvo>,<figura>,<valor>,<turnos>` (the fighter's source figure) and before that of a buff 150 goes
   `GA;150;<lançador>;<alvo>,<turnos>`. The server does not yet put buff 149 on any spell; only the branch exists.
9. Traps and glyphs: the server has none, so reconnection sends nothing about them.
10. Disconnected state not confirmed with a real client: the notice `Im0162`, the 32 s time and the order of the reconnection packets
    come from the reference code. To be confirmed with a real client.

## 10. Tests of this round

In `crates/game-server/src/fight/`:

- the disconnection mark of whoever has the turn passes the turn, and the notice `Im1182` goes to the fight;
- the count goes down by one each time for the disconnected fighter; the notice `Im0162` goes out with what remains;
- the pass by clock only comes after 32 s of the turn, and not before;
- `resent_buffs` sends, per fighter, the characters' buffs before the monsters', with `GIE108` before `GIE`;
- `rejoin` in an active fight sends state 3, the fight's sheet, the start, the order, the turn and the states; it clears the mark.

In `crates/game-server/src/session/`, with two synthetic clients (two characters in a fight):

- the client that drops leaves the fight marked, the other receives `Im1182`, and the fight goes on;
- the character who comes back receives the fight's packets in the order of §8, and does not receive the common map.

## 11. Character leaving when the count reaches zero (iteration 126)

This section closes item 1 of §9 (removal at zero). Rule of the reference code, with no community source that confirms
or denies it (two searches in French found nothing about this):

1. The count goes down each time the fighter's turn starts (§7 item 4). When it reaches zero on that time (the twentieth), the
   game does not send the notice `Im0162` with zero: it removes the fighter from the fight.
2. The fighter dies: life goes to zero, and its summons die with it.
3. If the turn was his, the turn passes, as in the abandon of §12 (the monsters play, if it is the case).
4. If the fight ends (a team with no living fighter), the fight ends in the form of §13.
5. The character leaves the game: the account is switched off after the fight. When it comes back, it no longer enters the fight (the reconnection of §8
   does not find it), and the server no longer places it in the fight.

What the server does in this iteration: `Fight::leave` kills the fighter, passes the turn if it was his, marks him as left and removes the
count; `Fight::away_clock` returns an `AwayTick` with the `gone` mark when the count reached zero, and the clock calls
`Fight::leave_away` (which uses `leave`) in place of the pass by time. A fight that does not end goes on, and the other fighters
receive the state of the fighters (`GTM`, with the dead one), or the passing of the turn.

Pending items of this section:

- The death is sent only through the fighters' state (`GTM`), as in the other deaths: the death action packet (`GA` 103) was not
  found in the action table, and is not sent.
- The character who leaves receives, at the end, the same sheet and the same gain that a winning or losing fighter receives (§4n,
  §4r): the game was not checked on this point with a real client.
- The game's fight-loss effects (energy spent, weapon wear with the resistance statistic, pet and familiar)
  are applied by the game to every loser, including whoever dropped. Not ported: energy does not yet exist on the server.
- The end-of-fight map (an end-of-fight action of the map, for example that of certain dungeon maps) is not applied.

## 12. Abandon due to disconnections in the same fight (iteration 126)

This section closes item 2 of §9. Rule of the reference code:

1. The game counts each character's disconnections in a fight. Each mark of §7 adds one; reconnection does not remove the count.
2. When the character drops again and already has five disconnections, the game does not mark him: he abandons the fight. The exit is that of
   §11 (he dies, the turn passes if it was his, the fight ends if the case applies, and the account leaves the game). There is no notice `Im1182` nor
   `Im0162` this time.
3. So the sixth disconnection is the one that causes the abandon. The text the game sends to the fighters speaks of "mais de 5 vezes" (more than 5 times), which
   matches this.
4. The game's heroic mode removes this rule. The server has no heroic mode, so the rule always applies.

What the server does in this iteration: `Fight::disconnect` counts the marks (`disconnections`), and on the sixth calls `Fight::leave`
in a fight that has started. In placement the rule is not ported (§12 pending 1).

Pending items of this section:

1. Abandon in placement: the game removes the character from placement by another path (with the placement exit packet, which the
   server does not yet have). Not ported: in placement, the sixth disconnection only marks, as the others do.
2. The text of the notice that the game sends to the fighters on abandon (a chat message, not an `Im` code) is
   not ported: the text was not checked with a real client.
3. The searches in the community did not confirm or deny the number of five (or six) disconnections. We follow the code.

## 13. End of the fight without a player action (iteration 126)

This section closes item 3 of §9. When the fight ends by a disconnection pass, by a clock pass, by the abandon
(§12) or by the exit at zero (§11), the game ends the fight the same way as at the end of a player action. Each connected character
receives its `GE` (the header carries the name of who receives it, as in §4o), with the gain, the sheet, the items, and the
level and sheet packets, and then the map to return to. The character who is outside the game receives no packet, but its gain
and its position are saved, as in the other fights.

What the server does in this iteration: the end part of `Session::after_fight` was taken out into a function that serves both
cases (`conclude`). An end without a player action goes through `end_without_action`, which sends the `GE` to each connected character
of the fight (`Presence::send_to_character`). The clock of `net.rs` now runs with all the server's locks (the same order
as `with_world`), because the end needs characters, inventories and maps.

Pending items of this section:

1. Placement: a fight that ends in placement is not closed by this path (the game ends placement by another path).
2. The `GE` with the type of loser or winner (`getGE(1)` or `getGE(2)` of the reference code) is not separated: the server
   sends the same format to everyone, as it already did.

## 14. Tests of this round (iteration 126)

In `crates/game-server/src/fight/`:

- the exit at zero: the fighter dies, the turn passes if it was his, and the fight goes on without him (`find_by_hero` no longer finds him);
- the abandon at the sixth disconnection: the fifth still marks, the sixth removes the fighter from the fight; the count of the sixth sends
  no notice;
- the count reaches zero only on the twentieth time the turn starts (the nineteenth still sends `Im0162` with 1).

In `crates/game-server/src/session/`, with synthetic clients:

- the count of a character who drops reaches zero: he leaves the fight, the other fighter receives the passing of the turn, the fight goes on,
  and the character who comes back does not enter the fight (receives the common map);
- the clock that ends the fight sends the `GE` to the connected character;
- the sixth disconnection that ends the fight sends the `GE` to the connected character, and the fight leaves the registry.

## 14b. Count and size of the map's groups (iteration grp-2)

This section changes the rule of §4i and §4p at the two points below. It follows the format of `grupos-mapas.txt` of
`46-formato-de-dados.md` §6.16. Closes **P-G2** and **P-G3** of that section.

**Count (P-G2, closed).** The number of random groups of a map is the `grupos` field of the line. Zero or less (the
`-1` the old dump gave) means no group: the map gets no group, and does not enter the list of maps with a group.
A map with no candidate also gets no group, because the draw only takes monsters from the candidate list. Up to 50 groups,
as before. The old rule (no value or less than one, one group) goes away. The game does not create a group with a zero or lower number.

**Size (P-G3, closed).** The size of each random group is drawn between the `tamanhoMín` and the `tamanhoMáx` of the
line, with the same chance for each number of the interval (both inclusive). The field `tamanhoFixo` does not enter this
draw: a random group has no fixed size in the game, and the field comes out `-1` in the scripts' file. The server reads the field
to keep the format, and does not use it.

When the draw does not fall from 1 to 8 (the empty interval, with minimum greater than maximum, gives zero; a maximum above 8 gives
numbers from 9 up), the game does not use that number. It draws the size another way: a normal curve (mean zero,
standard deviation one) cut between -4 and 4 by a new draw, and the size is the rounding of 5 plus that value, which comes out from 1 to 9.
The server does the same. The real scripts give intervals from 1 to 8, so this curve does not appear in the current data; it
stays for when a data asks for it.

**Fixed group (server part, pending).** The file already brings the fixed groups of each map (optional field of
`46-formato-de-dados.md` §6.16), and the server reads and keeps them. It does not yet put them on the map: the placement (given or
drawn cell, one drawn grade per monster, and the reappearance time) is left for the next server iteration.

**Pending items of this iteration**
- **Alignment (pending).** The game only draws, for a random group, monsters of neutral alignment, and a group with no neutral
  candidate comes out empty. `monstros.txt` does not bring the alignment; the server still draws any candidate.
- **Fixed group at the limit (pending).** The game adds the fixed groups twice when checking the map's group limit.
  The server does not yet have a fixed group on the map, so none of this applies.
- **Extra monsters (P-G5, pending).** They stay out, as in §4i.

**Synthetic tests** (invented ids and values): count zero and -1 puts no group; the size stays in the interval, and the
fixed size field does not change the draw; empty interval falls on the curve and stays between 1 and 9; line with fixed group and no
candidate, and line with fixed group after the candidates, are read with the cell and the grades.

## 15. Character energy (iteration nrg)

This section ports energy, which §11 left out (there it appears only as a pending item). Rules of the reference code.
A community search (a French combat guide) confirmed two of them: energy drops at each lost fight, and at zero the
character becomes a ghost. Where the community speaks of another factor (the alignment level), we follow the reference code
and note the difference in the pending items.

1. Field. The character has energy from 0 to 10000. A new character starts with 10000. A line of the old text with no energy (8,
   10 or 13 fields) is worth 10000. In the sheet (`As`), energy comes out as `atual,máximo`, with maximum 10000; a
   dead character's energy (below) comes out as it is stored.
2. Loss in a lost fight. Each character of the team that lost loses `10 × nível` energy, with the level it has before
   the end. Whoever left the fight dead (§11) also loses, and the loss is the same; the server still applies this loss at the end of the fight,
   not at the moment of the exit (pending 6). In the fights the server has (against a group of monsters) there is no other calculation:
   the game has an aggression multiplier and a fixed bonus of 3000 for the percepteur fight, which do not apply here. (The reference code
   calculates the aggression multiplier with integer division, which gives 1: nothing changes.)
3. Limit. Energy does not go below zero: a loss greater than the energy left leaves zero.
4. Notice. The game sends `Im034` with the value of the loss, in full, even when it takes energy to zero. The notice goes before the
   end-of-fight packet (`GE`), only to the connected character.
5. Life. The character that lost and still has energy keeps 1 life (the life the game keeps after the fight). Whoever
   was left without energy does not change life here.
6. Zero. When the loss leaves energy at zero, the game puts the character in the dead state: the stored energy becomes `-1`,
   which is the reference code's value for that state. The server stores the `-1`, and nothing more of the state (pending 1).
7. Sheet. Each end of fight sends each character's sheet (`As`, as it already did) with the new energy.
8. Saving. With the fight's gain, energy goes to the database (table `character`, spec 49 §3). In the old text it was the
   14th field, `:xp:kamas:vida:energia`; lines of 8, 10 and 13 fields (old text) remain valid, with maximum energy. Energy only changes at the end of
   a fight, and that end always saves the `xp`, so energy never needs a line without `xp`.

What the server does in this iteration: the `energy` module has the pure rules (maximum value, loss per level, what the loss leaves,
the dead value). `Character` gets the field `energy`; `characters.rs` reads and writes the 14th field; `conclude` applies the loss to
each character of the fight when the group won (team 0 with no living fighter) or when it left dead, sends the `Im034` and sets
life to 1 when there is still energy; the sheet (`sheet`) comes out with the energy. In `retro-protocol`, `Stats::with_energy` puts the
energy in the `As` pair.

Pending items of this section:

1. Dead state (energy `-1`): the server stores the value and does not do the rest of the game's state: the death packet
   (`M112`), the dead appearance (the class with the 3 in place of the sex), the end of the fight lock and resurrection. The
   game's resurrection comes from a phoenix statue or from a priest, and the server has neither.
2. Ghost (zero energy on entering): the game sets the ghost state (appearance 8004, slowness, no aggression) when a
   character with zero energy enters the game or is loaded. The server never stores zero (it becomes `-1` at the end of the fight), so
   this path does not exist yet. When it exists, the ghost slowness (-40) needs checking with a real client.
3. Save point: the loser with energy returns to the save point (the game sends it there, with life at 1). The
   server does not yet store a save point. The character stays on the fight's cell, on the fight's map, as in §13.
4. Weapon wear: the game takes 1 of resistance from the weapon (resistance statistic, code 812 in the reference code)
   at each lost fight, and a weapon at zero disappears (notice `Im160`). The server does this on the worn weapon (types 1 to 8) when the
   fight is lost: the resistance text (spec 48 §9, `32c#0#0#0#valor` or `32c#valor#0#0#0#valor`) goes down one; at 1 or
   less the weapon leaves (`OR`) and `Im160` goes. A weapon without this text, object in the bag and a won fight change nothing. The notice goes out
   after the `GE`, with the object's other notices.
5. Pet and familiar: the game removes the pet from the losing character and sends the familiar to `looseFight`. The server does not
   have a pet or familiar.
6. Exit in the middle of the fight: the loss of whoever leaves (§11) is applied at the end of the fight, not at the moment of the exit. With the same value, but the
   energy changes later; no game action depends on this before the end.
7. Recovery: the game recovers energy in two ways. At the tavern, the character gains 1 energy per second spent on the
   tavern map (the calculation is made when leaving it, up to the maximum). With energy items (effect 139 and the energy action of
   script), energy rises by the effect's value. Not ported: the server does not have the list of tavern maps nor the object's energy
   effects.
8. Difference between sources: the community says the loss grows with the combat level and with the alignment level; the reference code
   uses only the level. We follow the code: alignment does not exist on the server yet.
9. Honor: the game takes honor in a fight against another character. The server's fights are against a group, so nothing applies.

Status on 18/12 (iteration T268): pending items 1 to 9 are closed by §22, §23 and §36 (dead and ghost, save point,
weapon wear, pet through `pet_loses_fight`, recovery at the tavern and by object, honor by §29); pending item 6 stays
as our choice (the loss at the end of the fight, with no rule that depends on the instant) and 8 as a difference between sources (we follow the code).

Tests of this section:

- `energy.rs`: the loss is `10 × nível`; energy does not go past zero; the loss that takes it to zero becomes `-1`; the maximum energy is
  10000.
- `characters.rs`: line of 8, 10 and 13 fields reads maximum energy; the line of 14 fields reads the energy; energy outside
  `-1..=10000` is refused; saving writes the energy (in the old text, the 14th field) and reads back the same.
- `retro-protocol`: `Stats::with_energy` puts the energy and the maximum in the `As` pair.
- `session/`, with synthetic clients: the lost fight sends `Im034` with the loss before the `GE`, the losing character with
  energy keeps 1 life on the sheet, the new energy goes to the sheet and to the database, and the loss that takes it to zero leaves
  energy at `-1`. The worn weapon with resistance text goes down one (`OCO`); at zero it leaves (`OR` and `Im160`); the one in the bag stays.

## 15b. Life outside the fight (iteration vida)

Game rule, taken from the reference code (numbers only): outside a fight the character recovers **1 point of life every
2000 ms standing** and **1 point every 1000 ms sitting**, without going past the maximum life. The interval notice is `ILS<ms>`
(2000 standing, 1000 sitting) and the points-gained one is `ILF<pontos>`; the game sends `ILS2000` on entry and `ILF0` in the fight. The
emote 1 (`eU1`) sits the character and, repeated, gets it up. On sitting or standing, the game first counts what the old way
yielded (if it yielded at least 1 point, it sends `ILF` with it) and then sends `ILS` with the new interval. The count restarts at each
reading: the part of the interval that was not completed is lost. In a fight there is no recovery.

The server does it this way: the end of the fight (and the return of a ghost, with life 1) starts the standing count on the server's clock
(in milliseconds); life is brought up to date before the character's sheet enters a fight (monster group or collector)
and on sitting or standing (`eU1`, outside a fight; the reply is `ILF` if there was gain, `ILS` and `eUK<id>|1` on sitting or
`eUK<id>|0` on standing). A character that never fought has full life and recovers nothing. The echo `eUK<id>|<emote>` also goes to the others on the map. Not ported: the `ILF` notice outside
sitting.

**Order of entry into the game (read from the reference code, character choice).** After the choice, the game sends in this
order: the mount's packet (if there is one), `Rx` (mount percentage), `ASK` (character sheet), the equipment set packets,
professions, alignment, channels, guild, shortcuts, emotes, restrictions, `Ow`, friends, spell list and
presence, the `Im` welcome notices and the start message; and **last** `ILS2000` (or `ILF0` if the character
comes back into a fight). The server now sends, between `ASK` and the end: the equipment sets in use (`OS`), the professions (`JS`, `JX`, `JO`), the guild
(`gS`), the ghost or dead state (`AR`), `Ow` and `SL`; and last `ILS2000`, or `ILF0` when the character comes back into a
fight in progress. These packets left the reply to the map content request (`GI`), which now brings only the actors, the sheet
(`As`) and `GDK`. Not yet sent (no data): alignment, channels, shortcuts, emotes, friends and the `Im` welcome notices.
Tests of the exact list: `login.rs`, `mount.rs`, `jobs.rs`, `movement.rs` and `combat/tests.rs` (the `ILF0`).

Tests of this section: `login.rs`, the life test that comes back with the clock (4 s standing give 2 points, 5 s sitting give 5, the rest of
interval is lost, never goes past maximum life); `quests.rs`, the minimum level of 10295 (spec 31 §15) with life recovered
between fights.

## 16. Alignment in the draw of the groups (iteration grp2, part 1)

This section follows `46-formato-de-dados.md` §6.18. It adds the alignment rule to the draw of §11, which did not
have it. It closes the alignment pending item of §11.

**Alignment (closed for the random draw).** Each candidate of `grupos-mapas.txt` has the monster's alignment,
read from `monstros.txt` (tenth field, or `-1` when the field does not exist). The draw of a random group only considers the
candidates of alignment `-1` (neutral), with the same chance for each. If the map has no neutral candidate, it
gets no random group, and the map's group count stays zero for that case. The group's size is drawn as before
(§11). The draw keeps the same seed per map and generation.

**Pending items of this part**
- **P-A1, P-A2 and P-A3** are in `46-formato-de-dados.md` §6.18.
- The fixed group does not change with this part: it is still not on the map (it stays for part 2 of this iteration).

**Synthetic tests** (invented ids and values): candidate without the alignment field counts as neutral; map with only
a non-neutral candidate has no group; map with a neutral candidate and another non-neutral draws only the neutral one; line with eight and
nine fields is still read.

## 17. Fixed groups on the map and group limit (iteration grp2, part 2)

This section follows `46-formato-de-dados.md` §6.19 and closes **P-G1** of the server (placement, limit and return).

**Placement.** A fixed group of the map (seventh field of `grupos-mapas.txt`) is put on the map at the given cell or, for
cell `-1`, a drawn free cell. Each monster comes out with a drawn grade among its grades, with the same chance. A monster with no
sheet, or a group with no monster, does not enter. The placement is done before the random groups of the same map.

**Limit.** The number of groups of the map is `F` fixed groups placed plus the random ones. The random one only enters if `2F` is
less than the line's number of groups (the game adds the fixed ones twice, §6.19); then `N` random ones enter, up to 50.
A map with only fixed groups (no neutral candidate) keeps the fixed ones.

**Return.** Once a fixed group is defeated, it comes back after its time (the one of §6.19: the dump's, or 30 s), in another composition.
The random group follows §4p, with the wait of 120 to 300 s. The wait belongs to the map and the group, and does not change through the fight.

**Server part that changes.** The fixed group is a group of the map like the others: the client sees it, the fight is the same, and the
identifier follows the order of §11 (the random ones first, then the fixed ones). The return call in the fight now asks
the map's group set for the wait, which knows which one is fixed.

**Pending items of this part**
- **P-G1b and P-G1c** (time of a drawn cell and of a cell with no line in the dump): in `46-formato-de-dados.md` §6.19.
- **P-G7** (orientation of the random ones): in §6.19.
- **Drops and type of fixed group** (the game gives the fixed group's item per cell, in another table): outside this part.

**Synthetic tests** (invented ids and values): fixed group in the given cell with a grade drawn per monster (the two grades
appear in different generations); cell `-1` falls on a free cell and the wait is the default; limit with `2F < N` and `2F >= N`;
the random ones do not use a fixed group's cell; old line with no time uses 30 s; a time that is not a number is an error.
## 18. Turn clock for every fighter (iteration tt-1)

This section closes item 4 of §9 (turn time for whoever plays) and item 5 (time in the `GAMETURNSTART` of reconnection). Rule
of the reference code; the community search (two searches and two pages of articles about Dofus 1.29) did not bring
the turn-time numbers nor what happens when it ends, so nothing here was confirmed by a community source.

1. Turn time: 30 s (the game's configuration default). The start of the turn sends this full time (30000 ms), for
   any fighter: connected character, disconnected character or monster.
2. Pass by time: a fighter's turn passes by itself when 30 s plus 2 s (32 s) have passed since its start, with no action
   from the fighter. It applies to the connected character, as it already applied to the disconnected one (§7 item 4). For the monster, the turn
   also has this limit in the game; the server already plays the monster's turn at once, so the limit does not end up being used
   (pending 3).
3. Action after the time: in the reference code, a move, a melee attack or a spell of the character done after
   30 s of turn (without the 2 s) is not executed: the turn ends in place of the action.
4. Reconnection: the `GAMETURNSTART` that goes to the character who comes back carries the time still left of the turn, and not the full time.
   The reference code sends the time already passed, calculated from a fight start hour that the game itself
   resets when the fight starts; the number that comes out of there is not a clean time. At the author's request, the server sends the time
   left (30 s minus what has already passed of the turn, never less than zero). Pending 1.
5. Placement and start of the fight: the placement clock is in §19. When the fight starts, the first turn starts at the same
   instant, and its clock counts as in the others.

What the server does in this iteration:

- `Fight` keeps when each fighter's turn started (the fighter's id and the instant in milliseconds), and the mark is now made
  by the server's connection after each action of the fight and by the clock every second (`Fight::mark_clock`).
- With the turn of any fighter over (32 s, `Fight::turn_over`), the turn passes (`Fight::pass_on_time`), with the same
  `Gt` packet (the fighter's turn ends and the others' run). The fight's clock (`session::connected_ticks`) calls
  this every second, after the pass of the disconnected fighter (`away_ticks`).
- Reconnection sends the `GAMETURNSTART` with `turn_time_left`, and not the full time (`Fight::rejoin` receives the instant).
- A character's action after 30 s of turn (item 3) passes the turn instead of acting (`Fight::turn_expired`, used by the
  connection before movement and spell; melee does not yet exist on the server).

Pending items of this section:

1. Time on reconnection (item 4): the game sends the time already passed, calculated from an hour that the game itself resets
   when the fight starts; the server sends the time left. Not confirmed with a real client. If the client counts
   backwards from the value received, the right value is the one left; if not, item 4 changes.
2. Action after 30 s (item 3): the rule comes from the reference code; the community did not confirm it. The cut is that of
   30 s without the 2 s of the pass, as in the reference code.
3. Monsters: the server plays the monster's turn at once; the game plays with a delay, and the monster's turn also has the
   32 s limit. The delay is not ported: there is no way to confirm the order of this delay's packets without a real client.
4. Abandon and leaving by whoever is disconnected (§11, §12) stay as they were; this iteration only puts the clock on the
   connected fighter.

## 19. Placement time (iteration tt-2)

Rule of the reference code (the community did not confirm the number nor the automatic start; see the note in §18):

1. Placement lasts 45 s (the time the game sends in the fight's entry packet, `GJK`). The count starts when the fight
   starts to exist (when the monster group is touched).
2. When the time ends and the fight has not started yet, the fight starts by itself, with no action from any player: the positions, the
   start, the turn order, the states and the first turn, as when everyone is ready (§4z). Whoever did not
   position themselves stays on the cell they were on.
3. If the fight has already started (everyone ready before the time), the clock does nothing.

What the server does in this iteration: `Fight::start_placement` (called when the fight is created, with the instant), and
`Fight::placement_over`. The clock (`session::connected_ticks`) calls `Fight::start_on_time` when the time ends, and
sends the start packets to the fight's characters. The common start (everyone ready) and the start by the clock use the
same part of `Fight` (`Fight::start_messages`).

Pending items of this section:

1. Reconnection in placement: the server sends the `GJK` with the full 45 s; the game may send the time left. Not
   confirmed; it stays as it is.
2. The placement time in a fight of several characters counts from the creation of the fight, as in the reference code;
   not confirmed with a real client.

## 20. Tests of this round (iteration tt-1 and tt-2)

In `crates/game-server/src/fight/`:

- the turn of a connected character passes by itself 32 s after starting, and not before; the turn of whoever has the turn passes with the
  same `Gt` packet;
- the turn that starts with the movement action after 30 s does not execute the action (`turn_expired`);
- reconnection sends the time left of the turn (`rejoin` with the instant);
- the placement starts by itself at 45 s, and not before; a fight already started does not go through the placement clock.

In `crates/game-server/src/session/`, with the fake clock:

- two characters in a fight; the one who does not act has the turn passed at 32 s, and the other receives the pass;
- a fight with the placement open starts by itself at 45 s, and the two characters receive the start packets.

## 21. Fixed groups without time, orientation and cells (iteration grp3)

This section closes **P-G1b**, **P-G1c** and **P-G7** of `46-formato-de-dados.md` §6.19 and checks, against the game, the rule of
distinct cells of §4i and §17. It replaces the 30 000 ms default of §6.19 with a game rule.

**Fixed group without time does not come back (P-G1b and P-G1c, closed).** When a fixed group is defeated, the game keeps it in a
waiting list and checks, each cycle, whether the group's cell has a line in the map's fixed-group table with the reappearance time.
If the line exists, the group comes back after that time. If it does not exist, the game does not remove the group from the
waiting list and it never comes back. The two cases without time are:
- group on a drawn cell (cell `-1`): the game looks for the time by the cell the group ended on, which is the drawn cell; that
  cell has no line, so the group does not come back;
- group on a given cell with no line in the table (the case of the map scripts that have no pair in the dump): does not come back.

The server follows the same rule. A fixed group with no time stays defeated until the server restarts (the presence state
lives in memory, and on restart the map returns to the start, as in the game). The 30 000 ms default leaves the server.

Rules for the format (`46-formato-de-dados.md` §6.19, to be corrected by the importer):
- `!tempo` is only written when the dump has a line for (map, cell). The importer does not write a default.
- A line with no `!tempo` is a group with no time: it does not come back. This also applies to an old line, with no `!`.
- Cell `-1` does not come back, even if the line brings `!tempo`: the game looks for the time by the drawn cell, and the server does not
  have the whole dump table to know whether that cell has a line (see P-G1d).

**Orientation of the random groups (P-G7, closed).** The game gives the random group only odd orientation (1, 3, 5 or 7),
each with the same chance, as the fixed group does. On map 11095 the orientation is 3 for every group, random or fixed. Before
this iteration, the server drew from 0 to 7 for the random ones.

**Distinct cells (checked).** On loading the map, the game first creates the fixed groups, each on the given cell or on a
drawn free cell. Then it draws the random ones, each on a drawn free cell, and a free cell is a cell with no
group, no NPC, no player and no object. A group on a given cell is not checked: the game puts it even if another group is
there. The server follows this in the placement of iteration 0:
- the fixed groups on a given cell enter first, and their cells leave the draw;
- the groups on a drawn cell and the random ones draw on a free cell, and each cell used leaves the next draw;
- two fixed groups given to the same cell both stay, as in the game.

Difference that was left (P-G8, closed in §25): when a defeated random group comes back, the game now draws a free cell, with no cell
group that is on the map. The server redoes the whole generation (all the groups of the map, in the new composition) and uses the cell
of that draw, without looking at the cells of the groups that are on the map at this moment. That is why the group that comes back may land on
a group that is already there. Correcting it requires keeping each returning group's cell in the presence state, which is not part of this
area; left for the owner's decision.

**Pending items of this iteration**
- **P-G1d (time of a fixed group on a real cell; closed in iteration T081).** The game looks for the time by the group's real
  cell. The lines of `mobgroups_fix` now come whole in `grupos-fixos.txt` (`46-formato-de-dados.md` §6.20): each
  group stays on the line's real cell and comes back after the line's time, with the line's composition. The current packet has no group on
  cell `-1` in the scripts, so the case of the drawn group landing on a cell with a line does not appear; if it appears, the group with no
  line on the drawn cell still does not come back. Session test: `a_won_fixed_group_from_the_pack_comes_back_on_its_own_cell_after_its_own_time`.
- **P-G8 (cell of the returning group).** Described above; closed in §25.
- **P-G9 (free cells).** The game's free-cell draw excludes players, objects and cells with an action on entry; our
  server also excludes the edge and the exits, and does not check objects. The game does not show edge and exit as exclusions in the
  rules we have seen. To be checked.
- **Importer (outside the repository).** It must stop writing the default and write `!tempo` only when there is a line. The owner
  decides when.

**Synthetic tests** (invented ids and values): fixed group on cell `-1` and fixed group with no line do not come back, even with
`!` on the line, nor with an old line with no `!`; fixed group with a line comes back after its time; orientation of every random group
is odd, and on map 11095 it is 3; two fixed groups given to the same cell both stay, and the random ones avoid that
cell.

## 22. Save point and the loser's return (iteration sv)

Each character has a save point: a map and a cell. The new character gets the server's starting point
(`--start`). Rules of the reference game, checked in the reference code (reading):

1. Field. The point is kept in the character itself (database, spec 49 §3). In the old text it came after the energy, in two fields:
   `...:vida:energia:mapa_salvo:célula_salva`. A line with 16 fields (not counting the professions list, which comes at the end)
   has the point. A line without those two fields (old format, of 8, 10, 13 or 14 fields) has no recorded point, and
   the server's starting point (`--start`) applies, the same one the new character gets. A point is only saved when
   it exists; saving a point requires the line with xp, life and energy, which the line that has a point already brings.
2. How the game changes the point. In the game, the point changes when using the zaap of a map (the ability to record a point, which puts
   the point on the map's zaap cell), when using the Incarnam class statue (which leads to the class's map and records the
   point there) and through a script action that leads to the map and records. None of these paths is ported: the server does not
   have interactive zaap objects nor the list of zaps per map (pending 1).
3. Loser's return. When the character's group loses and he still has energy after the loss (§15), he returns to the
   point: the server puts the character on the map and cell of the point, with life 1 (§15, item 5). The point does not change. The
   game does this with the map change packet, which the server sends as `GDM` (date and key of the point's map); the
   character asks for the map content (`GI`) and enters the point's cell, as in a map exit (§4e).
4. Whoever was left without energy does not return: the loss that takes him to dead (§15, item 6) leaves the character on the fight's cell.
5. Whoever left the fight and lost (§11) also returns: the point stays in the places table and the character enters it when
   connecting. Whoever left a won fight stays on the fight's cell, as before.
6. The other characters of the fight who come back hear the `GDM` through the fight's channel. When they ask for the content (`GI`), they enter
   the map and the cell that are in the places table, so the server copies the place from the table to the session before
   entering (the session of whoever neither won nor lost by their own action does not know the new map without this).
7. Map without data (the server does not have the point's map): the character stays on the fight's cell. It is our choice for the
   case of a saved point on a map that does not exist; the game has no such case.

What the server does in this iteration: `Character` gets `save_point: Option<(u32, i32)>` (None for a line without a point);
`characters.rs` reads and writes the two fields and has `set_save_point` (for the zaap and the statue, when they exist) and
`save_point` (with the starting point when the line has none). `conclude` puts the loser with energy on the point, sends the
`GDM` of the point's map and removes the character from the fight map's channel. The session of the character who won the action updates
its own place after the end; the sessions of the others update the place when asking for the content (`GI`).

Pending items of this section:

1. Zaap and class statue: the game records the point through the zaap (ability to record a point on the map's zaap cell) and through the
   Incarnam class statue. The server has no zaps per map (each map's zaap cell is data from the game's map packet
   which the server does not yet read) nor the statue. The point stays as the starting one until then. When the map packet
   brings the zaap, the record action comes in together with this table.
2. Script action that records a point: not ported (the server does not run the game's scripts).
3. Starting point by class: the game gives each class its starting map; the server gives the `--start` to all (which is what
   the characters text already did with the starting position).
4. Order of the entry packets: the game sends the map change as an end-of-fight action, after the `GE`; the server
   sends the `GDM` in the same end-of-fight packet, after the `GE`. A small time difference, not yet observed with a real
   client.
5. Difference between sources: the community speaks of returning to the zaap or to the last healing point; the reference code returns
   to the recorded point (§22, item 3). We follow the code.

Tests of this section:

- `characters.rs`: line of 14 fields has no point (`None`), line of 16 fields has one (`Some`), saving writes the two
  fields and reads back the same, `save_point` with the starting point for a line with no point.
- `session/`, with synthetic clients: the loser with energy receives the `GDM` of the point's map and, after the `GI`, enters
  it on the point's cell; the one who won stays on the fight's cell; the loser with no energy stays on the fight's cell; the
  saved point survives a new server that reopens the database.

## 23. Death by energy, ghost and return to life (iteration gh)

Rules of the reference game, checked in the reference code (reading). When energy (§15) reaches zero in a lost fight,
the character dies; afterwards he can become a ghost and return to life through a phoenix statue.

1. Death. A loss (§15) that leaves energy at zero puts the character in the dead state: the stored energy is `-1`
   (`energy::DEAD`), the appearance becomes the class's with the 3 in place of the sex (figure `classe × 10 + 3`), the game sends the
   death packet (`M112`) and the orientation lock (`AR3K`) to the character. The character stays on the fight's cell
   (does not return to the save point, §22, item 4). The others on the map see the new appearance (`GM|~`).
   Difference: the game does this one second after the end of the fight; the server does it at the very end of the fight, in the same packet as the
   end (the one-second delay has no rule effect and there is no clock for it here).
2. Ghost. The dead character asks to become a ghost with the client's `F` packet. With energy above zero the request
   is ignored; with zero or `-1` it becomes a ghost: energy `0`, appearance `8004`, orientation lock (`AR6bk`) and the
   new appearance to the others on the map. Ghost slowness (-40) and its trip to the area's cemetery do not come in yet (pending 2).
3. Entering the game. On entering the map (`GI`), the character with energy `-1` receives the dead state (`AR3K` and `M112`) and
   the one with energy `0` receives the ghost's (`AR6bk` and appearance `8004`). The stored energy is the one that decides; the database
   already accepts both values (§15).
4. Return to life. The ghost uses the phoenix statue: in the reference game, it is the object on cell `252` of map `8534`, and the
   use without ability (`GA500` with ability `0`) is what triggers it. If the character is a ghost, the energy goes to `1000`
   (the game's maximum on return), life to `1`, the appearance returns to normal (`GM|~` to the others) and the sheet goes out with the
   new energy (`As`), with `AR6bk`. If it is not a ghost, the statue does nothing (no reply).
5. Energy does not come back by itself with time outside the tavern (§15, item 7): the statue is the only return to life here.

What the server does in this iteration: `figure` (the character's appearance on the map and in the lists) comes from the energy: ghost
`8004`, dead `classe × 10 + 3`, alive the usual figure. The lost fight that zeroes the energy sends `AR3K` and `M112` to the
character and the new appearance to the others on the map (`GM|~`). The `F` packet asks for the ghost (`ClientMessage::Release`). On
entering the map, the character receives the state its energy asks for. The phoenix statue (map `8534`, cell `252`)
returns life: `GA500252;0` with a ghost. `characters.rs` gets `set_life` (the character's life after the return).
`retro-protocol` gets `ServerMessage::Dead` (`M112`) and `ClientMessage::Release` (`F`).

Pending items of this section:

1. Energy message on return to life: the game shows a phrase with the energy gained. The text belongs to the game and is not
   copied into the repository; the message does not come out. The energy and the appearance come out as described.
2. Ghost slowness (-40) and cemetery: the game puts the ghost in the area's cemetery (one place per area, in a table of
   more than a hundred areas) and the slowness on the sheet. The server does not know the maps' areas (the area data is not in the
   maps packet the server reads) and the sheet does not carry the slowness. The ghost stays where it died until then.
3. Phoenix list (`IH`): the game sends ghosts and whoever returns to life the list of phoenix statues (the list is
   game data). Not ported.
4. Ghost and fight: the game does not let the ghost start or enter a fight. Not checked in the reference code for
   entering a fight against a group; left for the next iteration, with the check.
5. Ghost and movement: the game removes the absent appearance when walking, except for the ghost. The server does not have the absent state
   in the protocol it sends (pending).
6. Statue on another map: only the statue of map `8534` is ported, the reference code's. Other maps with
   statues do not come in.
7. Difference between sources: the community says the ghost recovers energy with time and through the cemetery; the reference code
   gives energy `1000` at the statue and nothing with time (§15, item 7 for the tavern). We follow the code.

This section resolves pending items 1 and 2 of §15 (dead state and ghost on entering); pending item 3 of §15 (save point)
is in §22.

Tests of this section:

- `session/`, with synthetic clients: the fight that zeroes the energy sends `AR3K` and `M112` to the character, leaves the energy
  at `-1` and sets the appearance `classe × 10 + 3`; the `F` packet with zero energy sets the energy to `0`, the appearance `8004` and
  sends `AR6bk`; `F` with energy above zero does nothing; entering the map with energy `-1` or `0` sends the right state.
- `session/`: the statue with a ghost sets the energy to `1000` and life to `1`, sends `AR6bk` and the new sheet; the statue
  with a living character, or another cell, does not reply.
- `characters.rs`: `set_life` keeps the life and reads it back.

## 24. Zaap: list, travel and save point (iteration zp)

Rules of the reference game, checked in the reference code (reading). The zaap is an interactive object of the map, with
two abilities: recording the zaap (44) and using the zaap (114). The zaap graphics are 7000, 7026, 7029 and 4287. Each map
with a zaap has a zaap cell (in the map's script) and the map's coordinates and super-area, which come from the zaap table
(spec 46, §11).

1. Knowing a zaap. Using the zaap on a map puts the map in the character's list of known zaaps, if it was not there yet,
   with the learning message (`Im024`). Known zaaps start empty. The game also counts a map with a zaap as known when entering
   it, according to the community; the reference code only counts it when using the zaap. We follow the
   code (item 5, pending 4).
2. Save the zaap (ability 44). The save point becomes the current map, on the current map's zaap cell, and the game
   sends `Im06`. On a map with no zaap cell, nothing changes (pending 5). The character gets nothing else.
3. Open the list (ability 114). With the character out of a fight, the current map enters the known zaaps (item 1) and the
   game sends the list `WC`. The list starts with the save point's map (or the current map, if the character has no
   saved point). Then come the known zaaps of the same super-area as the current map, in `|mapa;custo`. The current map
   enters with cost `0`. The others cost `10 × (|dx| + |dy| - 1)`, by the maps' coordinates (the game does this calculation,
   and not the straight-line distance that the community describes; we follow the code, pending 4).
   A known zaap that is not in the table, or a zaap of another super-area, does not enter the list.
4. Close the list. The client sends `WV`; the server replies `WV` and leaves zaap mode.
5. Travel (`WU<mapa>`). The check order is the game's:
   a. Without zaap mode open, nothing.
   b. In a fight, or with the current map or the destination map out of the known zaaps list: the server replies `WV` and leaves
      zaap mode.
   c. Cost calculated as in item 3. Kamas less than the cost: nothing (the list stays open, without a reply).
   d. Destination map with no line in the zaap table, or destination zaap cell that cannot be walked: `WUE`, and the list
      stays open (the game does not close it).
   e. Paid: the kamas go down by the cost, the character goes to the destination map on its zaap cell (as a map exit,
      spec 41 §4e: `GDM`, then `GI`), the server sends the sheet with the new kamas (`As`) and `WV`, and leaves
      zaap mode.
   The save point does not change when travelling. It changes only through item 2.
6. Opening the list in a fight does nothing. Saving the point (item 2) has no such check in the reference code, and the server
   does not put one either. A trip with the list closed does nothing.
7. On entering the destination map, the character stays on the map's zaap cell (same rule as item 5e).

What the server does in this iteration: the `zaaps.txt` table is read (`game-server/src/zaaps.rs`, spec 46 §11.4) and enters the
server's state. The known zaaps are kept in a table of the process, per character, in the order they were learned
(the list follows that order). Using the object and the list (items 1 to 6) come out with `session/zaap.rs`; the saving of the point uses
`set_save_point` (§22) and saves to the database like the map trip. The new packets are `WC`, `WV` (on both sides),
`WU` and `WUE`, in `retro-protocol`.

Zaapi (iteration T148). Transport within Bonta and Brâkmar, through the packets `Wc` (list), `Wu<mapa>` (use) and `Wv` (close,
in both directions), lowercase siblings of `WC`, `WU` and `WV`:

1. Table. `zaapi.txt`, `mapa:alinhamento` per line, saved by the importer from the `zaapi` table of the reference
   database (74 maps: 38 of Bonta, alignment `1`, and 36 of Brâkmar, alignment `2`). It is in the folder of `zaaps.txt` and
   is read together with it. The table only says which city each map is in; the trip's destination is the cell of the zaapi object of
   the destination map (graphic 7030 or 7031) plus 18, the cell below the object, which the server requires to be walked.
2. Open (ability 157, on the graphic 7030 or 7031 object). In a fight, or on a map that is not in the table, nothing happens.
   The server sends `Wc<mapa atual>|<mapa>;<preço>|...` with all the zaapi maps of the current map's city (including its own),
   all at the same price, and enters zaapi mode.
3. Fixed price: 20 kamas, 10 for the character aligned with the city (angel in Bonta, demon in Brâkmar). The server does not
   have alignment: every character is neutral and pays 20.
4. Wrong alignment. The game's list is by alignment: neutral and angel see Bonta, neutral and demon see Brâkmar. A destination of the
   other city is not on the list; `Wu` to it is refused with `WUE`, without charging and without moving (the reference code
   charges and does not move; we do not repeat that fault).
5. Use (`Wu<mapa>`). Without zaapi mode, nothing. In a fight, or with the current map outside the table: `Wv`. Destination map of another
   city, or no walkable cell below the object: `WUE`, and the list stays open. Kamas less than the price: nothing, the
   list stays open (the reference code does not check and leaves the kamas negative; we do not repeat that either).
   Paid: the kamas go down, the character goes to the map on the arrival cell (`GDM`, `GI`), the server sends the sheet (`As`)
   and `Wv`, and leaves zaapi mode. The save point does not change.
6. Closing (`Wv` from the client) only leaves zaapi mode. The mode counts as occupation, like the zaap one, for the other windows.
7. Pending: the refusal for dishonor (two or more, message `183`) does not exist, the server has no honor. The master's group
   does not travel together either.

Pending items of this section:

1. Known zaaps are saved in the database (table `zaaps`, spec 49, §3 and §6): they enter the list when learned and
   survive the server restart. In this iteration they stayed only in memory; saving came later, without a new field in the text.
2. Zaapi (small object of the two cities, graphics 7030 and 7031, ability 157, table `zaapi`): ported (iteration T148),
   rules in the "Zaapi" subsection below.
3. Subscriber account: the game charges 10 kamas at any distance for the subscriber account. The server has no
   subscriber account; the cost is only the distance's.
4. Difference between sources. The community speaks of a cost of `10` per unit of straight-line distance, and of knowing a
   zaap when entering the map. The reference code charges by the map distance (`|dx| + |dy| - 1`, times 10) and
   knows the zaap when using it. We follow the code.
   By the code's arithmetic, two maps with zaaps at the same coordinates give cost `-10`: the game lets the character
   gain kamas. The trip to the map itself also gives `-10` (the list shows `0`, but the trip does not use the list's zero).
   The server does the same, as the code does, and it stays as data to be checked with the owner.
5. Saving the zaap on a map with no zaap cell: the game passes the empty cell to the saving, and the server does not have that
   call with no value. Our choice: nothing changes.
6. Honor and maps with a condition (the game refuses the zaap with honor three or more, with message `183`, and has two maps with
   a quest condition). There is no honor on the sheet nor conditions on the server: left for the iteration in which they come in.
7. Alignment block: two destinations cannot be used by one of the alignments (the game does not let the trip happen).
   The sheet has no alignment; left for later. The community speaks of allied villages of an opposing side; the reference code
   only has these two destinations.
8. Current map with no line in the table: the game calculates the cost from the current map's coordinates. Without the line, the server does not
   have these coordinates and the list does not open (nothing is replied). Our choice, so as not to invent coordinates.
9. Group travel: the game takes along the group's followers who have no open trade. Not ported (the group does not yet have
   this path).
10. Use animation: the object has a use duration in the game's registry (1500 ms for the zaaps). The use sequence
    (`GA`, `GKK`) is not ported; the list opens at once.

Tests of this section:

- `zaaps.rs`: a valid line reads the cell, the coordinates and the super-area; a line with a field missing, a bad number or a repeated map
  refuses the file; with no file, the table stays empty.
- `session/zaap.rs`, with synthetic clients and synthetic tables: saving puts the point on the zaap cell and replies
  `Im06`; the object that is not a zaap, or the ability that is not its own, does not reply with the list; the first opening
  learns the map (`Im024`) and the second does not; the list brings the point, the current map with `0`, and the others with the count of
  item 3, without those of another super-area; travelling with kamas charges and changes map with the new sheet and `WV`; insufficient kamas
  do not reply; undiscovered destination closes with `WV`; destination with no line, or zaap cell that cannot be walked, sends
  `WUE` and the list stays open; the client's `WV` closes; a fight does not open the list; the count of the cost (including `-10`).

## 25. Cell of the random group that comes back (iteration fix, closes P-G8)

This section closes **P-G8** of §21. When a defeated random group comes back, the game does the following, and the server now
does the same:
- creates a new group, with a new composition drawn on the spot (the server already did this, by generation);
- draws the cell **at that moment**, among the free cells of the map, with the same chance for each; a free cell is
  a walkable cell, with no group that is on the map now, no NPC, no player and no cell with an action on entry;
- the defeated group from elsewhere and those in a fight are not on the map, so their cells do not leave the draw.

For the server this means:
- the cell draw uses the seed of the map, of the group and of the generation (a seeded source, which the owner accepts); the result
  is kept in the presence state together with the group, and holds until the group is defeated again;
- the excluded cells are those of the NPCs and those of the groups that are on the map now, each on the cell where it is today (the stored
  cell, when the group has already come back once); the fixed and random groups enter this set, and the group
  that comes back does not count itself;
- only the random group and the fixed group on cell `-1` (cell left to the draw) draw a cell; the fixed group on a given cell comes back
  on its cell, as before;
- the cell of each character that is on the map also leaves the draw: the group never comes back on top of a character (game rule
  for a free cell, §25 above: "no player"; before, the server did not look at the characters);
- the composition, size, orientation and wait time stay as they were (the generation decides); only the cell changes
  rule;
- the group that loses the fight comes back to the same place it was in, with the stored cell.

**Pending items of this iteration**
- **P-G10 (full map).** If there is no free cell, the game returns `-1` and the group stays on a cell that makes no sense. The server
  uses the cell the generation gives, without checking whether it is occupied. To be checked.
- **P-G11 (map limit).** The game does not create the group if the map already has the maximum number of groups; the server does not count
  this in this iteration. To be checked.
- **P-G9** stays as in §21 only for the cell with an action on entry; the players' cell already leaves the draw in this iteration.

**Synthetic tests** (invented ids and values): on a map with three random groups and few cells, a group that comes back
never lands on the cell of a group present, over many generations; the group that is in a fight or defeated does not occupy the cell; the
drawn cell is the same when asked again; a group that comes back never lands on the cell of a character on the map (session, 20 iterations
in each of the two free cells); the 10295 from level 4 to 8 wins (session); two requests with the same occupied cells give the same cell; the fixed group comes back
on its cell; the presence keeps the cell, and the announced actor carries that cell.

## 26. Quests

The quest book on the game server. The messages are those of spec 19 §1, already read by the protocol. Iteration qst-1 fixed
the character's state and the table's form, with no code. Iteration qst-2 puts the types and the table in memory
(`crates/game-server/src/quests.rs`). Iteration qst-3 keeps that progress and replies `QL` and `QS`. Iteration qst-4 saves the
progress in the character's record. Iteration qst-5 starts the quest through a dialog answer. Iteration qst-6 fulfills the
objective of talking to an NPC. Iteration qst-7 delivers the item the objective asks for. Iteration qst-8 fulfills the objective of
defeating a monster alone. Iteration qst-9 fulfills the objective of discovering a map. Iteration T074 also fulfills the one of discovering by world coordinates (`DiscoverAt`, spec 46 §28): the map change calls `QuestBooks::arrive(personagem, mapa, origem)`. Iteration qst-10 delivers the reward
of the step and makes the quest that requires another one wait. Iteration qst-11 advances the step through a dialog answer.

**State per character.** Each quest the character has keeps the step it is on, which objectives of that step are already done
and whether the quest is completed. `concluída` and `feito` are 0 or 1. A new character has no quest. `QL` lists
only the ones he has; the empty list is `QL+`. `QS` only replies for a quest he has (spec 19 §1); a quest he does not have
gets no reply. The progress stays with the character even when the table marks the quest as belonging to the account.

**Quest state condition.** Three codes, written with a two-character operator and the quest number: `QE==179`,
`QT!=179` (neither `=` nor `!` alone: those do not read). The operators are not each other's negation; the table below is
exact (V = the condition holds, F = it does not hold):

| Code | Operator | Never had | In progress | Completed |
|---|---|---|---|---|
| `QE` | `==` | V | F | V |
| `QE` | `!=` | V | F | F |
| `QT` | `==` | F | V | F |
| `QT` | `!=` | V | V | F |
| `Qa` | `==` | F | V | F |
| `Qa` | `!=` | V | V | V |

In words: `QE==` holds for whoever never had the quest and for whoever completed it; `QE!=` holds only for whoever NEVER had it (neither
in progress nor completed; reading of iteration T217, below); `QT` without the quest
holds only with `!=`, and with it holds when NOT completed; `Qa` without the quest holds only with `!=`, and with it holds if
not completed or if the operator is `!=`. For "show question A before completing 179 and B after", the condition of A is
`QT!=179`. They are valid in the condition of a dialog question (`Q<pergunta>:<parâmetros>:<respostas>:<seFalso>:<condição>`)
and in item conditions, and combine with `&` and `|`.

**Check against the reference (iteration T216) and porting decision (iteration T217).** The reference server's condition evaluator
returns, for `QE` without the quest, "the operator contains `==`" (so `QE!=n` does not hold for whoever never had it); with the quest,
it holds only if completed. But the reference's NPCs, in this version, speak through NPC scripts that show the requested question without evaluating
the table's condition, and in the scripts of the NPCs of quests 3, 5, 9, 10, 11, 13, 14, 24, 128, 131 and 151 no answer starts the
quest (the one of 14 ends at question 2133). The answer `M<n>` only exists in the pack's dialog table, which comes from the
original client's data, and the reference ignores it. NPC 196 (quest 18, answer 685) is the only reference script that
starts a quest, but no map in the pack places it (the line `7388:196:1:564` of `npcs.txt` is NPC 564, on cell 196): in
practice the reference starts no Astrub quest by script.

**Decision (T217).** When the reference script does not start the quest, the engine follows the original client's dialog table
(answers `M<n>` and the conditions of the questions), and reads `QE!=n` as "quest n is neither in progress nor completed". Reason: only
this reading makes the original game's table coherent. The question that offers the start carries `QE!=n` and, as alternative question
(`seFalso`), the "quest already done" one (14: 1856 offers 1612/1613, 2133 is the speech of whoever already has it); with the reference's reading
(`QE!=n` false for whoever never had the quest) the offer would never appear for a new character and the "already done" one would appear to
everyone, and the answer that starts would be unreachable. For whoever already has it, the condition fails in progress and completed (the offer
does not repeat), which is why `QE!=` completed went from V to F; `QE==` did not change (the action 4 trophy still holds for whoever never
had the quest or already completed it). The same goes for the question of 878 (194: `QE!=190`), which the original game shows to whoever
already has 190. By the pack, the 11 blocked quests (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151) now have a start in the table
(test `the_dialog_table_of_the_pack_starts_the_eleven_astrub_quests_for_a_character_who_never_had_them`); 151 already started,
because the script of 810 only asks 3353 and answer 2987 falls to the table. Tests: `quest_state` and
`a_start_answer_gated_on_not_having_the_quest_is_shown_to_a_character_who_never_had_it` (conditions.rs), the one in `dialogs.rs`, and the
socket one `saved_level_30_party_plays_quest_14_started_by_the_dialog_table_over_sockets` (spec 50, T217). The socket test
`newborn_breed_8_plays_quest_194_to_the_end_over_sockets` fixed the reading of the reference only (3788 appeared to whoever never had
190); it now starts 190 through the real chain 3786, 3323, 3787, 3325 before 3788. The other quest tests remain the same;
their `avail:<n>` rules remain substitutes for the start that the table now dispenses with (they were not swapped in this iteration).

**Messages**, in the format of spec 19 §1:

- `QL` → `QL+<missão>;<concluída>;<ordem>;<conta>;<repetível>|...`
- `QS<missão>` → `QS<missão>;<conta>;<repetível>|<etapa>|<objetivo>,<feito>;...|<anterior>|<próxima>[|<fala>]`

`ordem` may come empty. `conta` and `repetível` come from the table (0 or 1), not from the progress.
`anterior` and `próxima` always come out, empty when the step has no neighbour. `fala` (the step's dialog question) only comes out when the step has one.

**In-memory table.** Quest, step, objective and reward, with invented numbers in the tests. A quest has an id, whether it belongs
to the account, whether it is repeatable and its order in the list (empty when the table does not put one). A step has
an id, its objectives (the language does not say this; spec 19 §2), the previous step, the next one, the dialog question,
if any, and the reward. An objective has an id. The step's reward is experience, kamas and items (model and quantity); empty
gives nothing and does not come out in `QL` nor in `QS`. The table carries no text: name and sentence stay in the client's
language. A repeated id, or a neighbouring step that is not another step of the same quest, refuses the whole quest.

Synthetic example. Quest 1, not the account's, not repeatable, empty order. Step 10 with objectives 100 and 101, no
previous, next 11, no question. Step 11 with objective 102, previous 10, no next, question 500. Character on
step 10 with 100 done: `QL+1;0;;0;0` and `QS1;0;0|10|100,1;101,0||11`. Completed on step 11, objective done:
`QL+1;1;;0;0` and `QS1;0;0|11|102,1|10||500`.

The table test uses the example above and an invented reward on step 11 (40 experience, 10 kamas, an item 700).

**On the server (iteration qst-3).** The progress stays in memory, per character, separate from the table. With no character chosen
there is no reply. `QL` lists the quests he has and that the table knows, in id order; a quest with no line in the
table stays out. `QS` does not reply when he does not have the quest or the step is not in the table. The other character of the
same account does not see the quest. The session test uses the example above.

**Saving (iteration qst-4).** The progress goes in the character's record (spec 49), version 4, after the mount's percentage:
a list, in quest id order, of quest, step, objectives done and completed. `concluída` is 0 or 1.
The objectives done are the ids, in ascending order. A character with no quest saves the empty list. A record of version 3,
or earlier, reads as an empty list. The quest table is not saved: it is server data. The session test saves the example
of step 10 and, when reading again, `QL` and `QS` reply as before.

**Starting (iteration qst-5).** A dialog answer `M<missão>` (spec 46 §6.17) starts the quest on the first step, the one
with no previous. The objectives of that step start by being done and the quest is not completed. The server sends
`Im054;<missão>` (the notice of spec 31 §9) and the dialog closes (`DV`). A quest the table does not have, a step with no first one,
or a quest the character already has: the progress does not change and no `Im054` comes out; the dialog closes the same way.
The progress is the same that iteration qst-4 saves. The session test uses the example above: the answer starts quest 1 on step 10,
`QL` replies `QL+1;0;;0;0` and `QS` replies `QS1;0;0|10|100,0;101,0||11`.

**Talking (iteration qst-6).** An objective can be of type 1 (spec 19 §2): talking to an NPC, by the model number. The
other objectives keep only the id; talking does not fulfil them. Opening the dialog with that model (`DC` accepted: `DCK` and the
question) marks the objective of the current step as done and sends `Im055;<missão>` after the speech, once per quest that
gained an objective. The step does not advance, the quest does not become completed and the reward does not come out. Refused dialog, another
model, objective already done, objective of another step or quest already completed: the progress does not change and no `Im055` comes out.
The session test starts from the step 10 example, with objective 100 asking for model 7001: after the `DC` of that NPC,
`QS` replies `QS1;0;0|10|100,1;101,0||11` and `QL` stays `QL+1;0;;0;0`.

**Delivering (iteration qst-7).** An objective can ask for a quantity of an item model from an NPC (the NPC's model number). The
other objectives keep only the id; opening the dialog does not fulfil them and does not take an item. Opening the dialog with
that NPC (`DC` accepted: `DCK` and the question), when the bag has at least that quantity, takes that quantity (the bag
changes, `Ow`, `Im022;<quantidade>~<modelo>`) and marks the objective of the current step as done. `Im055;<missão>` comes out after
these notices, once per quest that gained an objective. The step does not advance, the quest does not become completed and the reward
does not come out. Refused dialog, another NPC, quantity short (the bag does not change), model with no line in the item table,
objective already done, objective of another step or quest already completed: the progress does not change and neither `Im022` nor `Im055` comes out.
The session test starts from the step 10 example, with objective 100 asking for 3 of model 9101 from NPC 7001: with 2 in the bag
the `DC` does not mark; with 3, `QS` replies `QS1;0;0|10|100,1;101,0||11` and `QL` stays `QL+1;0;;0;0`.

**Defeating (iteration qst-8).** An objective can ask to defeat, alone, a quantity of a monster model. The other
objectives keep only the id; defeating does not fulfil them. A won fight against a group, in which the character is the only
one in the fight and did not abandon it, and in which the group's monsters bring at least that quantity of that model, marks the
objective of the current step as done. `Im055;<missão>` comes out after the `GE` and before the map, once per quest that gained
an objective. The step does not advance, the quest does not become completed and the reward does not come out. A quantity larger than the fight
brought does not mark and does not keep what was missing for the next fight. Lost fight, fight without a group, fight with another
character, character who left the fight, zero quantity, another model, objective already done, objective of another step or
quest already completed: the progress does not change and no `Im055` comes out. The session test starts from the step 10 example, with
objective 100 asking for 1 of model 9001: after the fight won alone against the group that has that model, `QS` replies
`QS1;0;0|10|100,1;101,0||11` and `QL` stays `QL+1;0;;0;0`.

**Discovering (iteration qst-9).** An objective can ask to discover a map, by the map number. The other objectives
keep only the id; reaching a map does not fulfil them. A map change to that number (the `GDM` answer of the change)
marks the objective of the current step as done. `Im055;<missão>` comes out after the `GDM`, once per quest that gained an
objective. The step does not advance, the quest does not become completed and the reward does not come out. Creating the game already on that
map (`GC1`) does not mark and does not send `Im055`. Another map, objective already done, objective of another step or quest already completed: the progress
does not change and no `Im055` comes out. The session test starts from the step 10 example, with objective 100 asking for the map where the
character enters: the `GC1` does not mark; walking to an exit that leads to another map does not either; on returning to the requested
map, `QS` replies `QS1;0;0|10|100,1;101,0||11` and `QL` stays `QL+1;0;;0;0`. Arriving again does not send `Im055`.

**Reward (iteration qst-10).** While an objective is missing on the step, what iterations qst-6 to qst-9 say continues: the step
does not advance, the quest does not become completed and the reward does not come out. When the mark leaves all the objectives of the current step
done, that step's reward comes out once. Experience above zero adds to the character's (`Im08;<experiência>`),
the level rises by what the experience table reaches, never going down (`AN<nível>`, once per level gained) and the
sheet (`As`) comes out. Kamas above zero add (`Im045;<kamas>`), in the same sheet. Each item with a quantity above zero
and a line in the item table enters the bag (`OAKO`), with the weight (`Ow`) and `Im021;<quantidade>~<modelo>`. Zero quantity,
or a model with no line, gives nothing and does not warn. An empty reward does not send these notices. The step does not advance. With no next
step, the quest becomes completed and `Im056;<missão>` comes out after `Im055` and before the reward. With a next step,
the quest does not become completed and no `Im056` comes out. Objective already done or quest already completed: the reward does not come out again.
The session test uses a single step, objective 100 of talking to NPC 7001, reward of 40 experience, 10 kamas and
an item 9101 (plus an item of zero quantity and a model with no line): the `DC` marks and `Im055`, `Im056`, `Im08;40`,
`AN`, `Im045;10` and `Im021;1~9101` come out. `QL` replies `QL+1;1;;0;0` and `QS` replies `QS1;0;0|10|100,1||`. Life does not change.

**Requires another (iteration qst-10).** A quest can name another that must be completed in that character's book.
Without it, the `M` answer does not start, no `Im054` comes out and the dialog closes. The other character of the account does not count. The session
test tries quest 2, which requires 1, before 1 is completed: `QL` stays `QL+`. After 1 is completed, the same
answer starts 2 (`Im054;2`) and `QL` replies `QL+1;1;;0;0|2;0;;0;0`.

**Advancing (iteration qst-11).** A dialog answer `A<missão>` (spec 46 §6.17) moves the character from the current step to the
next one, only when all the objectives of the current step are already done and the step has a neighbour. The objectives of the next one
start by being done. The quest does not become completed, the reward does not come out again and no `Im` comes out. The dialog closes (`DV`).
A quest the table does not have, a quest the character does not have, an objective still to be done, a step with no next one or a quest
already completed: the progress does not change; the dialog closes the same way. The other character of the account does not advance. The session
test uses the example, with objective 100 asking to talk to NPC 7001 and without 101. The `A` answer is on NPC 7002.
Before the quest, it leaves the book empty (`QL+`). The `M` answer starts on step 10. With 100 still to be done, `A`
leaves `QS` at `QS1;0;0|10|100,0||11`. Opening the dialog with 7001 marks 100 (`Im055`) and the step stays at 10
(`QS1;0;0|10|100,1||11`). The same `A` answer moves to step 11, with no `Im`: `QS` replies
`QS1;0;0|11|102,0|10||500` and `QL` stays `QL+1;0;;0;0`. Objective 102 also asks for 7001: opening the dialog marks it,
completes (`Im055`, `Im056`) and `QL` replies `QL+1;1;;0;0`. The `A` answer after completion changes nothing.

**Incarnam catalogue (iterations qst-12 to qst-17).** The table is not saved (it is server data); the server seeds the Incarnam
chain of spec 31 §3 at the start. `quests::incarnam()` gives the quests, one or two per iteration. Iteration qst-12 puts 172
(one step: defeat the class alone and talk to 843; 105 experience) and 173 (two steps: deliver 3 of item 384 to
846 for 120 experience and 150 kamas, then discover map 10307 for 25 experience). Iteration qst-13 adds
174 (one step: defeat 976, 974, 971 and 980 alone; 370 experience and item 8536) and 179 (one step: talk to
860, 861, 862 and return to 855; 230 experience). Iteration qst-14 adds 180 (one step: talk to 858, 859, 848 and
return to 855; 150 experience and item 8535; requires 179) and 181 (one step: talk to 857 and deliver 1 of item 8528 to
858; 50 experience and 75 kamas). Iteration qst-15 adds 182 (one step: deliver 1 of item 8529 to 859; 150 experience;
requires 181) and 183 (one step: talk to 868; 20 experience). Iteration qst-16 adds 184 (one
step: deliver 6 of item 289 and 6 of item 421 to 869; 250 experience, 2 of item 6897 and 1 of item 8537) and 185 (one
step: deliver 4 of item 311 to 870; 75 experience and 25 kamas). Iteration qst-17 adds 188 (one step: defeat
alone 1 of model 999 and talk to 876; 25 experience), which completes the chain of spec 31 §3. The objective id
that the spec does not record is a substitute (the client only repeats it in `QS`). The test `the_incarnam_catalog_holds_the_first_eleven_quests`
checked the table; the session test `the_seeded_incarnam_catalog_starts_172_and_marks_the_talk_objective` starts 172
with an answer and marks the objective of talking to 843.

**Step speech (iterations qst-18 to qst-21).** The table in §3 of spec 31 records the dialog question with which each quest opens; the step
keeps that number and `QS` repeats it in the `fala` field (spec 19 §1). Iteration qst-18 seeds the speech of the first two
quests: 172 opens on question 3540 and 173, on its first step, on 3567 (the second step, of discovering the map, has no
speech). Iteration qst-19 seeds the speech of the next two: 174 opens on question 3573 and 179 on 3636. Iteration qst-20
seeds the speech of 180 (question 3637) and of 181 (question 3646). Iteration qst-21 seeds the speech of the last four: 183 opens
on question 3706, 184 on 3710, 185 on 3718 and 188 on 3771. The test
`the_incarnam_catalog_holds_the_first_eleven_quests` checks the speeches; the session test
`the_seeded_incarnam_catalog_starts_172_and_marks_the_talk_objective` opens the dialog with 843 on question 3540, starts 172
and marks the talk objective, with `QS` repeating `...|||3540`; the test `the_seeded_incarnam_catalog_starts_174_with_its_dialogue_question`
opens the dialog with 847 on question 3573, starts 174 and `QS` repeats `...|||3573`; the test
`the_seeded_incarnam_catalog_starts_181_with_its_dialogue_question` opens the dialog with 856 on question 3646, starts 181 and
`QS` repeats `...|||3646`; the tests `the_seeded_incarnam_catalog_starts_183_with_its_dialogue_question` and
`the_seeded_incarnam_catalog_starts_184_with_its_dialogue_question` open the dialogs with 868 (question 3706) and 869
(question 3710), start 183 and 184, and `QS` repeats `...|||3706` and `...|||3710`.

**Playing from start to end (iteration qst-22).** A session test plays the whole seeded 172: starts the quest on the first step, defeats 973 alone in a won fight (the objective of defeating becomes done and `Im055` comes out), talks to 843 (the objective of talking becomes done, `Im055` comes out, the step has no next and the quest becomes completed with `Im056`) and receives the reward of 105 experience (`Im08`), which enters the character's. `QL` replies `QL+172;1;;0;0` and `QS` repeats the step with both objectives done. The test is `the_seeded_incarnam_catalog_plays_172_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-23).** A session test plays the whole seeded 173: starts the quest at 846 (accepted answer, `Im054`), talks again to 846 who takes the 3 of item 384 from the bag (`Im022`) and completes the step with the reward of 120 experience (`Im08`) and 150 kamas (`Im045`); the answer `A173` moves the step to the next one (discover 10307) without completing the quest, and arriving at map 10307 by a map change marks the discovery (`Im055`), completes the quest (`Im056`) and gives the 25 experience (`Im08`) of the last step. `QL` replies `QL+173;1;;0;0` and `QS` repeats the last step with the objective done. The test is `the_seeded_incarnam_catalog_plays_173_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-24).** A session test plays the whole seeded 174: starts the quest on the first step and alone wins a fight against a group with the four monsters (976, 974, 971 and 980), which leaves the four objectives of defeating done (`Im055`); with no next step it completes the quest (`Im056`) and pays the reward of 370 experience (`Im08`) and item 8536, which enters the bag (`Im021`). `QL` replies `QL+174;1;;0;0` and `QS` repeats the step with the four objectives done. The test is `the_seeded_incarnam_catalog_plays_174_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-25).** A session test plays the whole seeded 179: starts the quest at 855 (accepted answer, `Im054`) and talks, one by one, with the three guards 860, 861 and 862 (each conversation marks the talk objective and `Im055` comes out), and back at 855 the last talk objective becomes done; with no next step it completes the quest (`Im056`) and pays the reward of 230 experience (`Im08`). `QL` replies `QL+179;1;;0;0` and `QS` repeats the step with the four objectives done. The test is `the_seeded_incarnam_catalog_plays_179_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-26).** A session test plays the whole seeded 180: the quest requires 179 completed, and the accepted answer at 855 only starts 180 after that (before, `DR` only closes the dialog and `QL` stays empty). With 179 completed, starts the quest at 855 (`Im054`) and talks, one by one, with 858, 859 and 848 (each conversation marks the talk objective and `Im055` comes out), and back at 855 the last talk objective becomes done; with no next step it completes the quest (`Im056`) and pays the reward of 150 experience (`Im08`) and item 8535, which enters the bag (`Im021`). `QL` replies `QL+179;1;;0;0|180;1;;0;0` and `QS` repeats the step with the four objectives done. The test is `the_seeded_incarnam_catalog_plays_180_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-27).** A session test plays the whole seeded 181: the accepted answer at 856 starts the quest (`Im054`), talking to 857 marks the talk objective (`Im055`), and talking to 858 with item 8528 in the bag takes the item (`Im022`), leaves the two objectives of the step done, with no next step it completes the quest (`Im056`) and pays the reward of 50 experience (`Im08`) and 75 kamas (`Im045`). `QL` replies `QL+181;1;;0;0` and `QS` repeats the step with the two objectives done. The test is `the_seeded_incarnam_catalog_plays_181_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-28).** A session test plays the whole seeded 182: the quest requires 181 completed, and does not start while 181 is open (`QL` stays empty and `QS182` does not reply). With 181 completed, 182 starts on the first step (`QL+181;1;;0;0|182;0;;0;0`) and talking to 859 with item 8529 in the bag takes the item (`Im022`), leaves the only objective of the step done, with no next step it completes the quest (`Im056`) and pays the reward of 150 experience (`Im08`). `QL` replies `QL+181;1;;0;0|182;1;;0;0` and `QS` repeats the step with the objective done. The test is `the_seeded_incarnam_catalog_plays_182_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-29).** A session test plays the whole seeded 183: the accepted answer at 868 starts the quest on the first step (`Im054`) and talking again to 868 marks the only talk objective (`Im055`); with no next step it completes the quest (`Im056`) and pays the reward of 20 experience (`Im08`). `QL` replies `QL+183;1;;0;0` and `QS` repeats the step with the objective done. The test is `the_seeded_incarnam_catalog_plays_183_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-30).** A session test plays the whole seeded 184: the accepted answer at 869 starts the quest on the first step (`Im054`) and talking to 869 with the two items in the bag (6 of 289 and 6 of 421) takes both (`Im022`), leaves the two objectives of the step done, with no next step it completes the quest (`Im056`) and pays the reward of 250 experience (`Im08`) plus 2 of 6897 and 1 of 8537 in the bag (`Im021`). `QL` replies `QL+184;1;;0;0` and `QS` repeats the step with the two objectives done. The test is `the_seeded_incarnam_catalog_plays_184_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-31).** A session test plays the whole seeded 185: the accepted answer at 870 (question 3718) starts the quest on the first step (`Im054`) and talking to 870 with the four items 311 in the bag takes the four (`Im022`), leaves the only objective of the step done, with no next step it completes the quest (`Im056`) and pays the reward of 75 experience (`Im08`) plus 25 kamas (`Im045`). `QL` replies `QL+185;1;;0;0` and `QS` repeats the step with the objective done. The test is `the_seeded_incarnam_catalog_plays_185_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Playing from start to end (iteration qst-32).** A session test plays the whole seeded 188: starts the quest on the first step, alone wins a fight against a group with monster 999 (the only objective of the step, 778, becomes done and `Im055` comes out; the step has no next and the quest becomes completed with `Im056`, without talking to 876, as in the pack and in the reference) and receives the reward of 25 experience (`Im08`), which enters the character's. `QL` replies `QL+188;1;;0;0` and `QS` repeats the step with the objective done. With this one, the eleven quests of the chain of spec 31 §3 are played from start to end on this server. The test is `the_seeded_incarnam_catalog_plays_188_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Gathering for 184 (iteration qst-33).** A session test plays the whole seeded 184 from start to end, obtaining the two items of the step by gathering, and not through the console: the character learns the trade, gathers item 289 from an object on the map and 421 from another (`GA500`, the wait, the end), the bag reaches at least six of each, and talking to 869 takes six of each (`Im022`), completes the quest (`Im056`) and pays 250 experience (`Im08`) plus 2 of 6897 and 1 of 8537 (`Im021`). `QL` replies `QL+184;1;;0;0`. This is what the table in §3 of spec 31 calls gathering: the items come from the map, not from a ready delivery. The test is `the_seeded_incarnam_catalog_plays_184_to_the_end_by_gathering`, in `crates/game-server/src/session/quests.rs`.

**Winning the fight with a real spell (iteration qst-34).** A session test plays the fight of the seeded 172 to the end without lowering the monster's life from outside: a single 973 with the table's real life, the character casts the low-level spell (`GA3007`) at the adjacent monster, the fight ends (`GE`) and the objective of defeating becomes done (`Im055`), as in a real combat; talking to 843 completes the quest and pays the 105 experience (`Im08`). It is the first step towards the playable fights of the path, truly, without the shortcut of zeroing the life. The test is `the_seeded_incarnam_catalog_wins_the_172_fight_with_a_real_spell`, in `crates/game-server/src/session/quests.rs`.

**Winning the fight with a real spell (iteration qst-35).** The same session test, now for the seeded 188: a single 999 with the table's real life, the character casts the low-level spell (`GA3007`) at the adjacent monster, the fight ends (`GE`) without lowering the life from outside and the objective of defeating becomes done (`Im055`), which completes the quest (`Im056`) and pays the 25 experience (`Im08`). The test is `the_seeded_incarnam_catalog_wins_the_188_fight_with_a_real_spell`, in `crates/game-server/src/session/quests.rs`.

**Winning the fight with a real spell (iteration qst-36).** The same session test, now for the seeded 174 and its group of four monsters (976, 974, 971 and 980), each with the table's real (low) life: the character casts the low-level spell (`GA3007`) on two of them, passes the turn (`Gt`), the monsters play, and with two more real spells knocks down the last two; the fight ends (`GE`) without lowering the life from outside, the four objectives of defeating become done (`Im055`), with no next step the quest becomes completed (`Im056`) and the reward comes out (370 experience `Im08` and item 8536 in the bag, `Im021`). It is the first group fight of the playable path won only with spells. The test is `the_seeded_incarnam_catalog_wins_the_174_fight_with_a_real_spell`, in `crates/game-server/src/session/quests.rs`.

**Winning the fight with the table's class spell (iteration qst-37).** Iterations qst-34 to qst-36 cast the low-level spell with the spell table empty, in which the server uses its own values (`SPELL_DAMAGE` from 10 to 3 AP). This iteration, a session test plays the seeded 188 with a real spell table: the character's class starting spell (breed 2, the 7) is in the table with the spec's values (3 AP, range 1 to 6, 4 neutral damage), and not the 10 of the shortcut. A single 999 with the table's real life (6) survives the first cast with 2 life (proof that the spell took 4, and not 10), the turn passes (`Gt`), the blank-AI monster does nothing, and the second real cast knocks the monster down; the fight ends (`GE`) without lowering the life from outside and the objective of defeating becomes done (`Im055`), which completes the quest (`Im056`) and pays the 25 experience (`Im08`). It is the first fight of the path won by the class spell read from the table, and not by the empty-table shortcut. The test is `the_seeded_incarnam_catalog_wins_the_188_fight_with_a_class_spell`, in `crates/game-server/src/session/quests.rs`.

**Winning the fight with the table's class spell (iteration qst-38).** The same session test of iteration qst-37, now for the seeded 172 and its class monster 973: with the real spell table (the breed 2 starting spell, the 7, with 3 AP, range 1 to 6 and 4 neutral damage), a single 973 with the table's real life (6) survives the first cast with 2 life (proof that the spell took 4, not the 10 of the empty-table shortcut), the turn passes (`Gt`), the blank-AI monster does nothing, and the second real cast knocks the monster down; the fight ends (`GE`) without lowering the life from outside and the objective of defeating becomes done (`Im055`); talking to 843 completes the quest (`Im056`) and pays the 105 experience (`Im08`). It is the first quest of the path (172) won by the class spell read from the table. The test is `the_seeded_incarnam_catalog_wins_the_172_fight_with_a_class_spell`, in `crates/game-server/src/session/quests.rs`.

**Winning the group fight with the table's class spell (iteration qst-39).** The same session test of iteration qst-36, now for the seeded 174 and its group of four monsters (976, 974, 971 and 980), each with the table's real life (6) and blank AI: with the real spell table (the breed 2 starting spell, the 7, with 3 AP, range 1 to 6 and 4 neutral damage), the first cast takes 4 of the 976's 6 life, which survives with 2 (proof that the spell took 4, and not the 10 of the empty-table shortcut); in four turns of two casts each (`Gt` between them, 6 AP / 3 AP per spell) the four monsters fall, the fight ends (`GE`) without lowering the life from outside, the four objectives of defeating become done (`Im055`), with no next step the quest becomes completed (`Im056`) and the reward comes out (370 experience `Im08` and item 8536 in the bag, `Im021`). It is the first group fight of the path won by the class spell read from the table. The test is `the_seeded_incarnam_catalog_wins_the_174_fight_with_a_class_spell`, in `crates/game-server/src/session/quests.rs`.

**From the first step of the path to the first dungeon (iteration qst-44).** A session test plays the first stretch of the path in a single session, from the newborn to the dungeon: a new character (AA) is born in Incarnam, starts 172 through the class dialog, alone defeats 973 with the real class spell (two casts, without rewriting the life), completes 172 (`Im056`) and levels up, and, in the same session, closes the class dialog (`DV`), talks to the dungeon guardian (model 7004), who offers the key answer, spends the key and sends him to the first room (`GDM` of the room's map; spec 50 §2). It proves the link between the first quest and the entry into the first dungeon, which no test covered together. The test is `a_newborn_character_finishes_the_first_quest_and_enters_the_first_dungeon`, in `crates/game-server/src/session/quests.rs`.

**Winning the fight of a dungeon room against a monster that really fights (iteration qst-45).** A session test plays the fight of a room of the first dungeon (spec 50 §3) without lowering the monster's life from outside: a single monster with the table's real life (6) and real AI (ia 1) takes its turn instead of the blank AI (0); the low-level character casts the class spell (4 damage), the monster survives with 2, plays, the turn returns to the character still alive, and the second cast knocks the monster down; the fight ends (`GE`) and the victory takes the character to the next room (`GDM`). It is the first dungeon room fight truly won, without the shortcut of rewriting the monster's life or house. The test is `the_first_dungeon_room_fight_is_won_against_a_monster_that_fights_back`, in `crates/game-server/src/session/dungeon.rs`.

**From the dungeon entrance to the treasure against a monster that really fights (iteration qst-46).** A session test plays the whole first dungeon (spec 50 §2, §3) from the guardian to the treasure without lowering the monster's life from outside: the character spends the key on the guardian's answer (model 7004) and enters the room (`GDM`), walks to the room's fixed group, positions and is ready; a single monster with the table's real life (6) and real AI (ia 1) takes its turn instead of the blank AI (0); the character casts the class spell (4 damage), the monster survives with 2, plays, the turn returns to the character still alive, and the second cast knocks the monster down; the fight ends (`GE`) and the victory takes him to the treasure room (`GDM`). It is the first dungeon played from start to end against a monster that fights for real, without the shortcut of rewriting the monster's life or house. The test is `the_first_dungeon_is_played_to_the_treasure_against_a_monster_that_fights_back`, in `crates/game-server/src/session/dungeon.rs`.

**Chaining the first seven quests to the end (iterations qst-47 to qst-51).** A session test plays a new character from start to end through the first seven quests of Incarnam (172, 173, 174, 179, 180, 181, 182) in a single session: he is born in Incarnam, starts 172 through the class dialog, alone defeats 973 with the real class spell (without rewriting the life) and completes 172 (`Im056`, 105 experience); starts 173 at 846, delivers the 3 of item 384 (`Im022`), receives 120 experience and 150 kamas, moves the step with `A173` and discovers 10307 on foot in a map change (`Im056`, plus 25 experience); with 173 completed, starts 174 at 847 and defeats the group of four monsters (976, 974, 971 and 980) with the low-level class spell (two casts per turn, without rewriting the life), which leaves the four objectives of defeating done (`Im055`), completes the quest (`Im056`) and pays 370 experience and item 8536 in the bag (`Im021`); with 174 completed, starts 179 at 855 (question 3636, answer 3208), talks to the three guards 860, 861 and 862 (each with a speech with no answers, `Im055`), returns to 855, completes the quest (`Im056`) and pays 230 experience; with 179 completed, starts 180 at 855 (question 3637, answer 3240, which requires 179), talks to 858, 859 and 848 (each with a speech with no answers, `Im055`), returns to 855, completes the quest (`Im056`) and pays 150 experience and item 8535 in the bag (`Im021`); with 180 completed, starts 181 at 856 (question 3646, answer 9101), talks to 857 (a speech with no answers, `Im055`), delivers 1 of item 8528 to 858 (`Im022`), completes the quest (`Im056`) and pays 50 experience (`Im08`) and 75 kamas (`Im045`); with 181 completed, 182 (which requires 181) starts by itself on the first step, the newborn delivers 1 of item 8529 to 859 (`Im022`), completes the quest (`Im056`) and pays 150 experience (`Im08`). `QL` replies `QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0` and the character goes up to level 3. It is the playable path proven from the newborn to the seventh completed quest, only with real spells. The test is `a_newborn_character_chains_the_first_seven_incarnam_quests`, in `crates/game-server/src/session/quests.rs`.

**Refusing the one that requires another until the required one is played (iteration qst-55).** A session test proves, with the seeded catalog, that the accepted answer of 180 (which requires 179) at 855 only closes the dialog and leaves `QL` empty while 179 is open; after 179 is played to the end with the same NPC (talks to the three guards, returns to 855, `Im056` and 230 experience), the same answer at 855 starts 180 (`Im054`) and `QL` replies `QL+179;1;;0;0|180;0;;0;0`. The requirement is met by play, without `set`. The test is `a_quest_that_requires_another_is_refused_until_the_other_is_played_to_the_end`, in `crates/game-server/src/session/quests.rs`.

**Astrub quests (iteration T141).** The catalogue `quests::astrub()` brings the first three quests of Astrub with no requirement and only with talking and carrying an item, with the real quest, step and objective numbers of `missoes.txt`: 9 (steps 23 and 27, NPC 448, map 7394), 12 (steps 38, 39 and 40, items for 449 on map 7396 and speeches with 487 on 7397) and 147 (step 263, NPC 807, map 7412). The tests `character_plays_quest_9_to_the_end_over_sockets`, `..._12_...` and `..._147_...` start from a character on 7411 and walk through the real exits of `saidas.txt`. 9 starts through the pack's dialog (question 1840, answer 1746, action `M9+P2069`); the condition `QE!=9` of 1840 does not hold for whoever never had the quest, so the rule of 448 asks 1840 while the quest is available and leaves the answer to the dialog table. The reference script of Astrub's NPCs does not collect items nor confirm steps: the rules written in the tests collect the items (`bring`) and confirm the talk objective (`obj`), which moves the quest to the next step. Substitutes: 12 and 147 have no giver nor dialog action in the pack; a rule of 449 and another of 807 start them at the first speech. In 12 the speech with 487 comes before each delivery.

**Discovering without coordinates (iteration T150).** The pack has 46 `discover` objectives with no field, which the server read as `Later`; the objective's text in the client's language (`quests_pt`, objective `t=4`) only names the place. When reading `missoes.txt`, `parse_table` replaces the objective with the substitute table below (`discover_stand_in`, before becoming `Later`); the objective that is not in it stays `Later`. `Discover(mapa)` completes on arrival at the map; `DiscoverAny(mapas)` on arrival at any of them.

| Objective | Quest (Astrub) | Place the text names | Maps |
|---|---|---|---|
| 178, 286, 287 | 3 (step 4) | the Astrub fields | sub-area 98: the 27 maps of `maps` (7402 to 7406, 7418 to 7422, 7434 to 7438, 7450 to 7455, 7468, 7469, 7471, 7485, 7613, 11996) |
| 264 | 45 (step 135) | (real source) | 7571: the script of quest 45 in the reference fixes the map (`DiscoverMapObjective(264, 7571)`) |
| 192 | 11 (step 31) | the bandit camp | 7386 (only map of sub-area 174) |
| 198 | 11 (step 103) | Kry's baby's house | 7424 (map of NPC 451) |
| 454 | 128 (step 218) | the class 5 statue | the class 5 temple, sub-area 17: 50, 516, 741, 1469, 1517, 1533, 1535 (those with a real exit) |
| 159 | 27 (step 83) | the bottom of the mine | the Astrub mines, sub-area 96: 7470, 7486, 7487, 7556, 7599, 7600, 7603, 7604, 7605, 8538, 8572 |
| 460, 462 | 131 (step 222) | the castle tower, the militia house | the Amakna castle, sub-area 180 (82 maps with a real exit, from 220 to 10353) |
| 463 | 131 | the prison | the castle basement, sub-area 181 (25 maps, from 9620 to 9665) |
| 465 | 131 | the prison of sub-area 34 | sub-area 34: 999 to 1003 and 1048 |
| 466 | 131 | the fountain in the harbour of sub-area 1 | the harbour of sub-area 1 (64 maps, from 164 to 9663) |

Objectives 459 (4,-7) and 464 (9,-1) of 131 already bring coordinates and complete by `DiscoverAt`. The last four lines are broad approximations: the text names a place inside the sub-area that has no map of its own in the pack, so any map of the sub-area completes it.

Rechecked in T189 (the 13 map-discovery objectives with no field of Incarnam and Astrub: 178, 286, 287, 264, 192, 198, 454, 159, 460, 462, 463, 465, 466; test `the_thirteen_discover_objectives_of_the_early_quests_all_have_a_stand_in`). Really closed: only 264 (script of quest 45) and 750 of 173 (coordinate 5,1 from the pack itself). The other 12 remain substitutes, and there is no data to look for: the reference server only loads quests with script, and only the scripts of quests 45 and 173 declare `DiscoverMapObjective`; the objective lines of its database table (type 4) bring only the place's name (and, in some, `x`,`y`, which the pack already uses) and a `quest_data` field that no code reads; the language's `maps_pt` only names areas and sub-areas, never a map. No converter of the dirty room therefore generates one more map, and the dirty room did not change. The answer 9102 of the test of 173 is only from the test: the pack's real script for 846 (`bring:173;ask:3571`) already moves the step when delivering the wool, with no dialog answer.

Looked up in T169: the reference completes map discovery only by quest scripts (`DiscoverMapObjective`), and only two exist (264, above, and 750 of quest 173, which the pack already brings by coordinate); the other Astrub quests have no script, so there is no real source for the lines above (all remain substitutes) nor for those below. Still `Later`: 2, 36 to 38, 40, 67, 127 to 129, 253, 256, 2980 and the others outside Astrub, because the text does not lead to a single map without other data. Socket tests of iterations T152, all with the real exits of `saidas.txt` and the positions of `maps_pt.json`: `character_tours_the_castle_of_quest_131_over_sockets` (NPC 747 on 7363 starts with the real answer 2688; the tour of 60 map changes through the castle, the basement, the harbour and the prison of sub-area 34 marks the seven discover objectives; the final speech with 747 pays 7000 experience and 50 kamas and ends 131), `character_plays_quest_128_to_the_end_over_sockets` (NPC 732 on 8534 starts with the real answers 2662 and 2663; class 5 temple, a speech with 732, which confirms 454, opens step 234 and pays 484, and the speech with 733 on 8601, which pays 1500, 50 kamas and item 7934) and `character_plays_quest_27_to_the_end_over_sockets` (53 map changes; 27 has no NPC in the pack that starts it and NPC 459 has no map, so the rule of 486 starts it at the first speech and 459 stays on 7363 with an empty question; the rules take the items and confirm the objectives). Iteration T153 checked the rule: the reference server moves to the next step as soon as the last objective is done, with reward or without, so the speech that marks the last objective of an NPC script also moves the step (step 82 of 27 moves at the first speech with 479, 234 of 128 at the first speech with 732), with no second speech.

Socket tests of iteration T153, all with the real exits and the quest started by the real dialog answers: `character_plays_quest_5_to_the_end_over_sockets` (NPC 462 on 7544: 1918 -> 1657, 1921 -> 1658 and `M5`; three item deliveries pay steps 10 to 12 and the fight against a monster 47 pays 13 and ends the quest; the sheet of that 47 is the pack's, whole, and the level is 80), `character_plays_quest_14_to_the_end_over_sockets` (NPC 467 on 7548: 1856 -> 1613, 1858 -> 1649 and `M14`; three deliveries, the second asks for item 6800 that the first paid) and `character_plays_quest_53_to_the_end_over_sockets` (NPC 477 on 7551: 1852 -> 1610 and `M53`; the fixed group of eight monsters 480 from 7552 falls with the character alone, level 50, and the final speech pays step 148). The monster group of a fight went from seven to eight places, so that the fixed group of eight fights in full. No NPC of the three quests has a script in the pack: the rules written in the tests ask while the quest is available, take the items and confirm the objective that moves the step.

Socket tests of iteration T154, with the real exits and the quest started by the real dialog answers: `character_plays_quest_151_to_the_end_over_sockets` (NPC 810 on 7366: 3353 -> 2987 and `M151`; monster 31 falls in the real group of 7489, 13 map changes away, and marks objective 566; 61 is in no random group of Astrub, which only draws neutral monsters, and 104 appears once only in a real group, never two, so the pairs 61 and 104 are two forced fights of the NPC, by the answers 9151 and 9152 written in the test, with two grade-1 enemies each, because the objective counts the monsters of a single fight; the first speech marks the talk objective 569 and the victory of the last pair pays 7500 experience, 200 kamas and item 1568 and ends the quest) and `character_plays_quest_152_first_step_over_sockets` (NPC 811 on 7429: 3364 -> 3008, 3365 -> 3009, 3366 -> 3010 and `M152`; none of the monsters 47, 344 and 343 is in a real group of Astrub, so they are three forced fights, by the answers 9161 (one 343), 9162 (two 47) and 9163 (two 344); the sheet of the 47 loses all its spells and that of the 343 loses 632, which the test player's only spell does not beat; the victory of the last fight pays 5000 experience and the victory itself moves the quest to step 281). Step 281 of 152 asks for a talk with NPC 813, which is not in `npcs.txt`: it is recorded and is not played.

Socket tests of iteration T155, a batch of talk-and-deliver quests between NPCs 474 to 497, all with the real exits and the start by a rule written in the test (no dialog action of the pack starts the four, and the pack has no script for these NPCs): `character_plays_quest_15_to_the_end_over_sockets` (the first speech to 489 on 7441 starts 15 and marks the speech of step 45, 600 experience; 474 on 7412 and 493 on 7415 mark the two objectives of step 49, 1200; 481 on 7442 pays 51, 1200 and item 6786, and ends), `character_plays_quest_16_to_the_end_over_sockets` (492 on 7396 starts and pays step 44, 600 and item 6798; 486 on 7516 receives 6798, 1200; 479 on 7361 and 492 receive 6803, which the pack gives to no one and stays in the bag from the start, and step 47 pays 1200 and item 6781), `character_plays_quest_38_to_the_end_over_sockets` (479 starts and pays step 93, 1200 and item 6849; 485 on 7443 receives the item; 497 on 7545 pays 94, 1800 and item 6785) and `character_plays_quest_39_to_the_end_over_sockets` (484 on 7377 starts; 485 marks the second speech and pays step 102, 1200 and item 6853; 496 on 7395 and the delivery of the item to 492 pay 104, 1800 and item 6782). None of the four asks for a monster. Iteration T156 checked that the reference server moves the step as soon as the last objective is done whichever the NPC (the complete-objective function of the quest model pays and changes the step in the same call), so the simple speech (no script), the delivery to an NPC with no script and the victory that completes the last objective also move the step at once, and the tests need no rule that asks the first question.

Socket tests of iteration T156, the four quests left over of talk, deliver and defeat between NPCs 473 to 495, with the real exits and the start by a rule written in the test (the pack has no answer nor script that starts them): `character_plays_quest_7_to_the_end_over_sockets` (NPC 475 is in no map of `npcs.txt`, so it stays on 7411, house 200, with the first question 2012 of 473 written in the test; the first speech starts 7 and pays step 20, 600; 478 on 7442 pays 22, 1200; the item 6779, which the pack gives to no one and stays in the bag, goes to 475 and 24 pays 1200 and item 6784), `character_plays_quest_20_to_the_end_over_sockets` (482 on 7511 starts; the speech with 484 on 7377 and another with 482 pay step 68, 1200; 494 on 7427 pays 69, 900 and item 6780; the real group of 7607 has two monsters 52 and, once defeated, marks the defeat objective; the final speech with 494 pays 76, 900, and ends), `character_plays_quest_21_to_the_end_over_sockets` (six deliveries between 482, 486 and 495; the steps pay 600, 1200 and 1200 and the items stay in the bag) and `character_plays_quest_37_to_the_end_over_sockets` (486 starts; 487, 484 and 473 complete the four speeches of step 90, 600; monster 31 of the real group of 7489 pays 91, 1200; the speech with 473 pays 92, 1200, and ends). No monster sheet was edited. Iteration T156 also made the server move the step at once when the last objective falls through a speech with no script, a delivery or a victory (before, only the NPC with a script moved it).

Socket tests of iteration T157, the batch of deliveries to NPC 808 on 7314 (7 real exits from Astrub's zaap map), each quest of one step and started by a rule written in the test (808's question 3336 has no answer, action nor script in the pack): `character_plays_quest_148_to_the_end_over_sockets` (7904 and 7903 twice and 10786 twice; 30000 experience and items 989 and 281), `character_plays_quest_150_to_the_end_over_sockets` (10789 twice, 10790 and 10791; 350000, 11000 kamas and five items), `character_plays_quest_493_to_the_end_over_sockets` (10787 three times, no reward) and `character_plays_quest_149_to_the_end_over_sockets` (2598 and 2599 five times, 2179 ten times and 10788 three; the objective 3517 by position 4,-22, map 7408, 8 real exits from 7314 and with the real positions of `maps_pt.json`, pays 120000, 6000 kamas and three items and ends). Substitute: the items go into the bag from the start, because the pack only drops them from monsters whose groups are far from Astrub (or from no group, or at 5 %), and no shop sells them.

**Generic objective and discovering an area (iteration T158).** The pack has 347 `later:0` objectives (type 0, only a free text) and one `later:5` (type 5, discover area, with no area number). When reading `missoes.txt`, `parse_table` replaces the objective with the per-objective rule below (`generic_stand_in`, `area_stand_in`); what is not in them stays `Later`. `OnOpen(npc)` completes on opening the dialog with the NPC (together with the speech, `Im055`); `OnAnswer(resposta)` completes on choosing the answer, by the table's dialog or by script, with `Im055` before `DV`. `DiscoverArea(área)` completes on arriving by a map change at any map of the area, which is the sub-area of the map in `maps` (the reference compares the area of the arrival map with that of the objective); the server reads the areas from `--map-positions` (`load_areas`, `set_areas`). An answer, or a delivery within a script, that closes the last pending item of the step moves the quest to the next step at once, like the speech (arriving at a map still does not move the step).

| Objective | Quest | Text in the pack | Substitute rule |
|---|---|---|---|
| 48 | 8 (step 21) | learn about the master's life | answer 1973 of 472 |
| 204 | 8 (step 25) | accept the quest | answer 1953 of 486 |
| 155 | 25 (step 73) | accept to keep the girl | answer 176 of 483 |
| 263 | 44 (step 134) | bring back eleven strands of hair | open the dialog with 470 with the step open |
| 284 (type 5) | 3 (step 5) | discover area 3 | `DiscoverArea(3)`: the prison of sub-area 34 (maps 999 to 1003 and 1048) |

The others `later:0` (for example 32, 148 and 315 of quest 3) stay `Later`. Socket tests, with the real exits: `character_plays_quest_44_to_the_end_over_sockets` (470 on 7606 starts with the real answer 1898; 482 on 7511 receives 3 of item 312, 2000 experience; 470 receives 6859, 1750; a new speech to 470 completes 263, 3000 and 150 kamas, and ends), `character_plays_quest_8_to_the_end_over_sockets` (a rule written in the test starts 8 with 472 on 7581, since no pack action starts it; answer 1973 pays 600; with 486 on 7516 a written answer fights the monster 458, which is in no group and drops 6816 at 100 %; deliveries of 6816 and 6815, the latter in the bag because nothing drops it, and the real answer 1953 pay 1200; 481 and the last speech to 472 pay 1200 and end), `character_plays_quest_25_to_the_end_over_sockets` (a rule written in the test starts 25 with 480 on 7381 and fights with 472; the real answer 176 of 483 pays 600 and 50 kamas; step 75 goes through 483, 484, 471, 503 and 480, with 88 in the bag, 384 coming from the fight on 7607 and 6853 paid by step 102 of quest 39, pays 1200 and item 6783; 486 receives 6783 and the final speech to 483 pays 1200) and `character_discovers_the_area_of_quest_3_over_sockets` (rules written in the test complete steps 2 to 4 of 3; 24 map changes up to the prison mark 284 only on arriving at 1048; quest 3 is not played beyond step 5).

Socket test: a level 5 character walks through the real exits from 7411 to 7424; NPC 451 starts quest 11 with the real answer 1856 (`M11`, question 1910), delivers item 6852 (objective 71) and walks through the real exits to 7386: `GDM`, `Im055` and `Im08` of 2000 experience of step 31.

Outside these iterations: NPC that walks. The condition of the dialog question (`cond`, `ifFalse`) is in §4h.

**Advancing on arriving at a map (iteration T161).** The reference moves the step as soon as the last objective is done, and map discovery, by coordinate (`DiscoverAt`), by one of several maps (`DiscoverAny`) or by area (`DiscoverArea`) is no exception, as it already was for speech, delivery and victory (T156). The map change that completes the last objective sends the notices and the step's reward and, in the same call, opens the next step (`QS` already shows the next step with the objectives reset). The socket tests of quests 11 (step 31 moves to 33 on arriving at the camp of 7386) and 128 (step 218 moves to 234 on arriving at the temple, and the speech with 732 pays 234 and opens 219) were adjusted to this; the others (131, 27, 149, 3) already ended on arrival and stay the same. The limit of §26 "the step does not advance" holds only for the marks that leave an objective open.

**Wanted board of guard 606 (iteration T159).** `quests::wanted()` brings the eleven quests of the board of NPC 606 (map 7601), each of one step and one objective, with the reference's numbers: quest, step, objective, trophy and kamas (none gives experience): 34 (step 111, objective 207, trophy 6875, 200 kamas), 30 (119, 213, 6871, 2000), 115 (201, 421, 7351, 6000), 33 (113, 209, 6874, 33600), 32 (115, 310, 6873, 19200), 119 (206, 431, 7350, 16000), 35 (109, 313, 6876, 32000), 117 (203, 425, 7353, 25000), 116 (202, 423, 7352, 64000), 29 (121, 215, 6870, 72500) and 118 (204, 428, 7354, 112500). In the reference the objective is generic and the dialog answer (2113, 2109, 2550, 2112, 2111, 2554, 2114, 2552, 2551, 2108 and 2553, in the order above) takes the trophy from the bag and completes it; here it is a delivery of the trophy to 606 (`Bring`), the only server rule that takes the item. The start of the quest is no longer a substitute (iteration T171, paragraph "Documents and signs" below): it comes from the link of the map 7460's sign. Substitutes: the objective 425 that the reference gives 32 is that of 117, so 32 uses the 310 of the pack; the minimum level of the reference is imposed by iteration T163 (next paragraph); the trophy drops from the wanted by a quest condition (action 4 of `drops.txt`) that the server never draws and no group of the pack has the wanted, so the trophy is already in the bag and the fight is forced (`fight:<monstro>:1`, without touching the sheet). Tests: `the_wanted_board_of_606_starts_takes_the_trophy_and_pays_each_of_the_eleven_quests` (session, the eleven) and, by socket with the real exits from 7411 to 7601 (5 map changes), `character_plays_quest_34_to_the_end_over_sockets` (forced fight with 463) and `character_plays_quest_30_to_the_end_over_sockets` (against 460), level 80.

**Real starts and scripts of Astrub (iteration T164).** Searched in the code and in the reference dump, everything that the converter of `roteiros-npc.txt` still left out for the Astrub quests already played (5, 7, 8, 12, 14, 15, 16, 20, 21, 25, 27, 37, 38, 39, 44, 53, 147 to 152, 493 and the board of 606). Findings:

- **Wanted board of 606: became a real rule.** `data/Wanted.lua` replaces the guard's `onTalk`: question 2450 shows only the answers of the trophies the character has, and each answer takes the trophy (without it, the dialog ends), completes the quest's objective if the quest is open and shows the final question 2906. The converter now writes these twelve lines (`astrub:505,524,606`): `606|-|0|ask:2450:<resposta>=<troféu>,...:held` and, per answer, `606|-|<resposta>|take:<troféu>:1;obj:<missão>:<objetivo>;ask:2906;else;end`. The new step `ask:<pergunta>:<resposta>=<modelo>,...:held` (spec 46 §27, `Step::AskHeld`) shows only the answers whose item the bag has. The objective of 32 becomes 310 (the reference brings 425, marked FIXME there). Removed as substitute: the rule `open:<missão>` of 606 that delivered the trophy (`bring`). Still a substitute: the trophy is in the bag, and the reference reads it from the equipment's roleplay space (`gearAt`); and the start of the quest (below).
- **Start of the board's quests:** the reference starts them when reading the sign (`startFromDocHref`, documents 70, 63, 93, 68, 67, 100, 69, 96, 94, 61 and 98, opened by the map 7460's objects: `onObjectUseOpenDocument`, and the click on the sign's address arrives as action 34 of the game). This server has no document opened by object nor that click, so the start stays by a rule written in the test (`606|avail:<missão>|<resposta>|quest:<missão>;end`).
- **The other Astrub quest NPCs (448, 449, 462, 467, 470, 472 to 474, 477 to 487, 489, 492 to 497, 807, 808, 810, 811) did not gain a rule in the pack.** Their scripts only ask and repeat the dialog table's tree (the converter reads them without skipping); a rule on answer 0 would turn off the automatic delivery of items that the table makes on opening the dialog (the reference never delivers an item by script for these NPCs), and the answer actions (`M5`, `M14`, `M44`, `M151`, `M152`..., trades `J`) exist only in the table. The rules written by hand in the tests that repeat the script's first question (448, 462, 467, 810, 811) stay as they are.
- **No real source at all** (neither dump nor scripts): the NPC that starts quests 7, 8, 12, 15, 16, 20, 21, 25, 27, 37, 38, 39, 147, 148, 149, 150 and 493 (`quest.npc` and `condition` come empty, no dialog answer carries `M` for them), the delivery of the items and the confirmation of the delivery objectives, and the answers of the forced fights of 151 and 152. The dump's steps and objectives bring no condition, validation nor action (`quest_step.action` empty).

**Real groups instead of forced fights (iteration T165).** The fixed groups of the map and dungeon scripts (`staticGroups`, 338 groups) go into `grupos-fixos.txt` and 71 maps that only the scripts give candidates for go into `grupos-mapas.txt`. The candidate list of the other maps stays the dump's: the scripts' `allowedMobGrades` brings every grade of each monster, and changing the list would change the draw of 4322 maps and the real groups of 7489 and 7607 of the tests. The forced fights of the tests became real groups, walking through the real exits (`pack_route` finds the shortest path in `saidas.txt`; the draw of each map is fixed, so the generation-zero group is always the same and the test takes the smallest group that meets the objective): quest 5 defeats 47 in the group of 4239 (12 map changes); 151 defeats 31 in 174, the two 61 in 188 and the two 104 in 488 (24 map changes; the speech of 569 comes from the speech following 810); 152 defeats the two 47 in 2180, the 343 alone in 3660 and the two 344 in 3701 (38 map changes; the sheets of the 47 and the 343 are the pack's, whole). Still forced: the 458 of 8, the 472 of 25 and the wanted 463 and 460 (no map, dungeon or script group brings them), the 469 of 43 (forced fight of the NPC 524's own script) and the 480 of 53, which only exists in the fixed group of 7552 in the `mobgroups_fix` table, which the reference server does not read (the script of map 7552 has no monster).

**Quest items of real source (iteration T167).** For each item that the socket tests put in the bag, the real source was searched in the pack (monster drop in a real group, shop, recipe, gathering, step reward, dialog action; the dialog converter only gives `M`, `P`, `F`, `J`, `X`, none gives an item). Test helper `farm_item`: goes by `pack_route` to the group's map, fights the smallest real group with the monster that drops the item (up to a limit of members), rests between fights (`rest`) and, with no group at hand, advances the server's clock so that the defeated group returns; the cap of fights applies as in the test of 173. Result per item:
- **384** (quests 14 and 25): comes from monster 101 (60 % at grade 1) in the real groups of 7607, 4 map changes from Astrub. 25 takes 1 from a group of four; 14 takes 5 (groups of up to eight). Done.
- **6853** (quest 25): is the reward of step 102 of quest 39, which the speech with 485 on 7443 pays. 25 now starts 39 at the speech with 484 (rule written in the test, as in the test of 39) and receives the item from 485. Done.
- **6849** (38) and **6853** (39) already came as step rewards in the tests themselves.
- **6803, 6815, 6859, 6779, 6833, 6835, 6836, 6837, 6838** (quests 16, 8, 44, 7, 21): no source at all in the pack (no drop, shop, recipe, reward nor dialog action). They stay in the bag.
- **88** (quest 25): only a recipe (trade 13, skill 15: 4 of 303 and 1 of 420, workbench of graphic 7013); requires learning the trade and gathering the ingredients. Not done, stays in the bag. T214: the 420 drops only at 0.1 to 0.2 % from six monsters far from Astrub (no gathering, shop or reward), out of reach of a test; and the start of 25, the fight with 472 and objective 155 have no behaviour in the reference (spec 50, T214).
- **312** (quest 44): drop of 118 at 1 to 5 % in 1051 (11 map changes). Done in iteration T177 with the character set up as a player (below): level 200, the three generation-zero groups are of 1, 3 and 5 monsters 118 and those that return have 5 to 8; levels 60, 100 and 150 lose to those of 5 or more (118 has 120 to 180 life and three of them take about 130 per turn), level 200 with all the strength in the element of the three best spells wins and the drop comes in few fights.
- **Test character set up (iteration T177).** The `LEVEL` console now pays each level's points (5 of capital and 1 of spell, as in the reference, which goes up one level at a time); before it only changed the level. The helper `leveled_session` seeds the character at level 1 and in the administration group, and `grow_character` raises the level through the console, spends the capital by `AB` packets on the attribute of the element of the class's three best damage spells (costs from `custos-capital.txt`; what is left goes to vitality) and raises those spells by `SB` packets as far as the points and `feiticos-nivel.txt` allow; the test's fighting player now casts those spells at the grades it gained and respects the limits of the spell's level (per turn, per target, wait) and the server's refusals (notices 1170 to 1176; limit with no reply), instead of repeating a refused cast. Life and sheet are never written.
- **Diagnosis of iteration T178 (no engine defect).** Checked with numbers from a fight: level 100 of the class 8 template (class 8) has 545 life (50 + 5 per level, as the reference's `levelUp`), 7 AP (the extra point of level 100), 500 capital spent (5 per level) and 265 strength (costs 1/2/3 per point every 100 of `custos-capital.txt`); the blow of 160 (13d3) yields 87 to 95 against 118 (13 to 39 times 3.65), that of 158 51 and that of 159 up to 280 at level 200 (strength 398); against 666 (60 % earth resistance) the same 160 falls to about 52, as the formula says. The 118 of grade 2 takes about 39 per cast of 70 (11 to 25 plus the 242 bonus), twice per turn. Level 100 beats 118 alone and in a group of three and that of five narrowly (40 life at the end); levels 60 and 80 lose to the group of three and of five because the chosen element is fire (without the earth spells, which only come at levels 80 to 100) and the character has no equipment. What the test character lacks is not engine: `grow_character` puts all the capital into the element (the 60 % rule in the comment does not exist in the code: the step always fits) and no vitality, and the fighting player does not chase the monster that flees (200 keeps its distance) and spends turns. Groups of 1279 (4 or 5 monsters, with 666 grade 3 of 1700 life) kill the level 200 by attrition. The deliveries to 808 stay in the bag. T189: the pack reread; the only 100 % source of 7903 and 7904 is monster 670 (7000 to 8200 life, 10 AP), in a fixed group of seven on map 8965 with six 671, far from Astrub; the other sources are 2 to 15 % (10786, 10789 to 10791 only at 5 %, from monsters 748, 785, 755 and 746), and 2465 and 2379 (100 % of 10787 and 10788) are in no group. The four quests of 808 also have no script, answer nor script in the reference. Substitutes (items in the bag) remain for this reason, with no change.
- **Deliveries to 808 (quests 148, 149, 150, 493)**: 7904, 7903, 10786 (748, 25 map changes away, 5 %, the first two with a prospecting cap of 100), 10789 (785), 10790 (755), 10791 (746), 2598 and 10787 (200), 2599 and 10788 (171), 2179 (171 and 200), from 25 to 44 map changes from Astrub. The generation-zero groups with a single one of these monsters (171 grade 3, 200 grade 1) already kill the test character, so the fight does not fit in the test and the items stay in the bag.
- **Trophies of the 606 board**: the drop is of action 4 (quest condition) that the server never draws and no group brings the wanted; they stay in the bag.

**Stat sheets of monsters without cut (iteration T166).** The tests of quests 5 and 152 removed spells from the 47s (214, 241, 585) and from the 343 (632) so that the character would win. The cause was in the test session, not in the engine: it loaded `feiticos.txt` only with `feiticos-tipos.txt`, without `feiticos-alvos.txt`, and the monster cast the summon 214 twice per turn (the limit is one per turn and a wait of 5 turns), the 585 four times (one per turn, wait of 4) and the heal 241 every turn (wait of 15), so the summons piled up and the heal gave back all the life. The session now reads all the spell files with `spells::load`, as the server does. With that the per-turn limit, the per-target limit and the engine's wait (`monster_may_launch`) hold in the tests, the 47 falls with whole sheets and the engine did not need to change. The 343 of grade 1 is a boss (strength 120, damage 30, 30 %): one cast of 632 takes up to 105 and the test character (strength 40, spell 141 grade 5) beats it only with full life; the test of 152 sits the character until the clock returns the life between fights (two ten-minute rests, 600 points at 2 s each). The character seeded at level 120 brings no capital nor spell points (the `As` sheet opens at zero), so strength is not bought nor is 141 raised.

**Minimum level of the quests (iteration T163).** In the reference the level sits in the quest's availability condition (`availableTo`), not in the dialog nor in the script: the board of 606 gives 1, 7, 20, 30, 32, 32, 41, 50, 61, 81 and 91 to quests 34, 30, 115, 33, 32, 119, 35, 117, 116, 29 and 118, and the only other quest with a level is 191 (7); no `PL>` condition appears in the pack's dialogs. Below the level the quest does not start and the reference says nothing (no message, the dialog just ends). Here `quests::min_levels()` lists the levels, `QuestBooks::set_min_levels` receives them in both binaries and in the socket tests, and `level_ok` applies at two points: the script's `avail:<missão>` rule stops applying, and `dialog_begin_quest` (action `M` and step `quest:`) does not start the quest, with no message at all. A quest not in the list has no level. Tests: `a_quest_below_its_minimum_level_does_not_start_and_says_nothing` (session: level 90 refuses 118, level 91 starts it and gives `Im054`) and, by socket, `character_below_the_minimum_level_is_refused_a_wanted_quest_over_sockets` (level 80 facing 118, which needs 91: answer 2553 starts nothing, the dialog ends and 118 does not enter the book).

## 27. Monster aggression (iteration T190)

**Data.** Each monster has an aggression distance (column `aggroDistance` of the monster table of the dump; the `UPDATE`s of patches
05 to 09 can change it). The dirty room's converter writes it to `monstros-agressao.txt`, `monstro:distancia`, only for
those above zero (172 monsters: 53 with 1, 92 with 2, 21 with 3, 2 with 4, 2 with 5, 2 with 10). Reading it is optional
(`Table::with_aggression`, spec 46 §6.10); without the file no group reaches beyond its own cell.

**Reference rule (checked in the code).**
1. The reach of a group is the largest reach of its monsters (random or fixed group).
2. The distance is the grid's, |dx| + |dy| (`Grid::distance`).
3. During the walk, each middle cell of a straight stretch (not the final cell of the stretch, where the direction changes, nor the destination)
   at which a group of reach greater than zero is within reach for the walk to stop in it; the character reaches that cell. The check comes
   after the exits' check and before the walkable-cell check; a map with no placement cells (fewer than two) does not aggress.
4. On reaching a cell (end of the walk, stopped or not), the first group of the map, in id order, whose distance to the cell is less than
   or equal to its reach starts the fight, with no click on the group. Reach zero is only the group's own cell; a neighbouring group with
   no reach leaves the character in peace.

**Ours.** `Monsters::aggression(group)` gives the reach; `aggression_cells` (session) gathers the cells a group reaches and the walk
passes them to `check` as stopping cells; `picked_group` chooses the group on arrival (`meet_group`). This replaces the provisional
trigger of "neighbouring cell". Tests: unit (`picked_group`) and two socket tests on the real server (`incarnam_birth.rs`):
the fixed group of 7520 on cell 268 (reach 1) for the walk stopping at the first cell next to it, with the walk's
notice ending there, and the fight starts; a walk stopping two cells away is left in peace; the fixed group of 7524 on cell
343 (reach 0) leaves in peace a walk that ends next to it and fights only when the walk ends on the group's cell.

**Pending items.** (a) The reference does not aggress whoever has the end-of-fight flag (`afterFight`, until the map reloads) nor
the ghost; our client reloads the map after the fight, so the flag does not appear, and the ghost is not yet barred from the walk.
(b) The group's alignment against the character's (the random draw already brings only neutrals) and the group's condition are
not read. (c) Monster 118 (miner) loses its reach outside sub-areas 29, 31 and 96 in the reference (`changeAgro`); this is not
done. (d) Arriving at a map by the entry (`GI`) does not fight, as in the reference; only the walk fights. (e) On a stop
in the middle of the path the part of the walk left over is discarded.

## 28. Alignment, honor, ranks, wings and conquest (iteration T253)

**Reference rule (checked in the code).**
1. **Side.** 0 neutral, 1 and 2 the two cities, 3 mercenary. Entering a side zeroes honor and dishonor, puts on the wings (`wings`)
   and sends `ZC<lado>` plus the sheet (`As`); the map sees the character again (`GM|~`). Leaving (side 0) zeroes everything and replies
   `BN`. The reference's paths: dialog answer action (11 and 171, with or without switching), the `ALIGN` command, and the exit
   from the alignment guild (outside the port).
2. **Honor and rank.** Honor goes from 0 to 18000 and does not pass that (the notice says the requested value). The rank is the number
   of thresholds reached among 0, 500, 1500, 3000, 5000, 7500, 10000, 12500, 15000 and 17500 (from 1 to 10; neutral has 0).
   Gaining sends `Im080;<honra>`, losing sends `Im081;<honra>`; changing rank sends `Im082;<patente>` (went up) or `Im083;<patente>`
   (went down). Neutral neither gains nor loses honor.
3. **Wings (`GP`).** `GP*` asks the cost of closing the wings: `GIP<honra>`, 5 % of the honor. `GP+` opens, `GP-` closes and pays
   the cost; both send the map and the sheet again. Neutral, or a type the game does not know, receives `BN`.
4. **How others see it.** In the character's `GM`, the alignment field is `lado,0,patente,nível+número[,1]`: the rank only appears
   with the wings open (otherwise 0), and the final `,1` is the dishonor mark, only with wings and dishonor above zero. On the sheet (`As`),
   group 4 is `lado~lado,nível,patente,honra,desonra,asas` (the level is 1 for whoever has a side). In the fight, the fighter's
   line carries side, rank, wings and dishonor.
5. **Conquest.** `Cb` replies `Cb<mundo>;<área>`: the world's slice (ten for every four sub-areas of the side, rounded to the
   even number) and that of the map's area (sub-areas of the side over those of the area). `CB` replies the bonus: the world's slice,
   that of the rank (`patente/2,5 + 1`, rounded) and the world's again, each repeated for experience, drops and gathering. `CWJ`
   and `CWV` reply `CW<texto>` once for each city: `áreas do lado|subáreas|subáreas menos as das duas cidades|lista de subáreas (número,lado,0,mapa
   do prisma,1; neutro vira -1)|áreas do lado|áreas|lista de áreas (número,lado,1,prisma)`. `CIJ` replies the state of
   the prism of the map's sub-area (`-3` no prism, `-1` standing, `-2` in a fight); `CFJ` enters the prism's fight, and without a fight
   the reference replies nothing.
6. **Zaapi.** The price falls from twenty to ten kamas for the character on the zaapi's city side.

**Ours.** Module `alignment` (pure rules: rank, honor, wings, dishonor, sheet line) and `conquest` (who holds each sub-area and
the counts above); `session/alignment.rs` carries the packets and the changes of side and honor. The character keeps a `Standing`
(side, honor, dishonor, wings), saved in record version 8 (spec 49 §4); the chat's alignment channel reads from it (`crate::chat::ALIGNMENT`).
`ZS<lado>` goes at entry only for whoever has a side (the client starts neutral). New in the console: `ALIGN
<lado> [nome]`, `ADDHONOR <pontos> [nome]` (mercenary only, as in the reference) and `HONOR <pontos> [nome]` (any side; negative
removes). New dialog action `Y<lado>[,<trocar>]` (spec 46 §6.17). Deviations: neutral has slice 0 (the reference counts the neutral
sub-areas); `GP-` with the wings already closed does not charge again; leaving a side also shows the character again to the map.
**Stand-in (T253; partly superseded in T284, §35b):** the server's pack had no table of sub-areas nor of prisms, so conquest started empty
(all zero) and the map's sub-area was the map's area (`chat::area_of`); `Conquest::hold` puts a side in a sub-area. Today the table comes
from `subareas.txt` and the map's sub-area from `mapas-posicao.txt`; the map's area only serves when the data has no sub-area.

**Tests.** Unit: rank and honor, wings, dishonor, sheet line, the conquest counts, the text of `CW`, saving (the line and
record version 7 that reads neutral), `ZS`, action `Y` read and played by session socket, console. Packets `GP`, `Cb`, `CB`,
`CW`, `CIJ`, `CFJ`, `ZC`, `GIP` in the protocol; socket session in `crates/server/tests/alignment.rs` (entering the side, the
other character sees the `GM`, honor with rank notice, cost and swap of the wings, bonus and conquest map).

**Pending items.** (a) Done in §29 (fight honor and dishonor for attacking a neutral). (b) Prism: placing, removing, state and the sub-area table done in §35b; attacking, defending, `CFJ`, `CIJ` with fight and the `Cp` and `CP` lists
done in §35c. (c) Effects of dishonor: zaap with dishonor 3, zaapi with 2 and channel done (§35c); the bank, the enclosure and aggression by duel request are missing. (d) Leaving the
side when leaving the alignment guild. (e) Design of the `UI_Conquest` template in `Ui` (today only the model in `retro_game::conquest`).

## 29. Challenge (duel) and aggression (iteration T254)

**Reference.** Two fights between characters: the challenge (type 0) and the aggression (type 1).

- `GA900<alvo>` asks for a duel. The map hears `GA;900;quem pede;alvo`. Whoever asks, if busy (in a fight, dialog, shop, bank, trade, stable, gathering, exchange, or already with a pending duel), hears `GA;903;<eu>;o`. The target who is not on the map, is dead, in a fight, in an exchange or already with a pending duel makes whoever asks hear `GA;903;<eu>;z`.
- `GA901<quem pediu>` accepts: the map hears `GA;901;quem pediu;quem aceitou` and the fight is born at once, with no initiative draw. `GA902` refuses (the request I received) or cancels (the one I made): the map hears `GA;902;<outro>;<eu>`. The request also falls when one of the two leaves the map or the connection.
- `GA906<alvo>` aggresses: the sides must differ (two neutrals and two of the same side do not fight; neutral against a side counts both ways), the target on the same map, alive and out of a fight. If the target is neutral, whoever aggresses gains one point of dishonor and hears `Im084;1`. The wings of whoever aggresses, if they have a side and are closed, open. The map hears `GA;906;agressor;alvo` and the fight starts.
- `GJK` of the challenge: cancel button yes, duel yes, time 0 (no placement count); of the aggression: cancel button no, duel yes, time 45 000 ms. The `GE` carries the type in the fight-type position (0 or 1).
- End of the challenge: nothing is lost; the character's life stays as it was before. The winner's entry is in the format of the fight against monsters, with no gains; the loser's is `0;id;nome;nível;;morto;mín;xp;máx;;;;|` (13 fields, empty figure).
- End of the aggression: the defeated side loses energy as in the fight against monsters (ten per level), dies at zero, returns to the save point with 1 life and spends one weapon durability; honor entry of 19 fields: `2|0;id;nome;nível;figura;morto;honraMín;honra;honraMáx;honraGanha;patente;desonra;desonraGanha;;0;0;0;0;0|`.
- Honor (only when the two sides that opened the fight have alignment): the factor is the honor rate (1) times the conquest factor of the side and of the rank (`Conquest::factor`). Winner: zero if the average level of the winners exceeds 20 over that of the losers; zero if the sum of the winners' levels exceeds that of the losers by more than 20 per winner; level difference `−20` if the average of the winners is 20 below that of the losers; result `round(100·fator − difNíveis + 3·(−difPatentes) + 15·perdedores)`. Loser: level and rank differences (his against the average of the winners) with floor 1; result `round((−100·fator − difNíveis − 3·difPatentes − 5·vencedores) · m)`, where `m` is 1.5 / 2 / 2.5 / 3 / 4 / 6 / 8 / 12 for ranks 3 to 10 and 1 for the rest; rounds half up, as Java does. The winner with dishonor loses one point of it (`−1` in the column). Honor stays between 0 and 18 000.

**Ours.** `crate::pvp` (pure rules: who can aggress whom, `honor_change`, `Duels` with `ask`, `accept` and `cancel`, the `GA` packets 900, 901, 902, 903 and 906); `fight::pvp` (`Fight::between_players`, teams 0 and 1, `hero_lost`, `places_of`, `pvp_end_for`, `PvpEnding`, `HonorEnd`); `session/pvp.rs` (the four commands, the fight from the connection of whoever aggresses or accepts, `settle_honor`) and the change in `session/combat.rs::conclude` (per hero: whoever is on the defeated side loses; the challenge takes no energy nor life). `Fight.pvp` keeps the type and `kind()` returns 0 or 1 from it. In the protocol: `ClientMessage::{AskDuel, AcceptDuel, CancelDuel, Aggress}` and the reading of the `GE` with honor entry (`PvpEnd`) and challenge loser. The other connection (that of whoever was attacked or accepted) receives its packets through presence and takes up the fight on the next line (`Session::take_up_fight`).

**Deviations.** No IP check; no double honor for the subscriber; no aggression or challenge-forbidden map marks (the pack has no such data); no conversion of `GA900` into aggression in super-area 3; no area 42 rule; third-party entry and the `GQ` to cancel during placement were left for §30; no fight flag on the map (`Gc+`); the first to play is whoever opened the fight. The reference doubles the loss when the loser's honor reaches zero; here the loss stops at zero. **Stand-in:** a map with no placement cells uses the distance, where the reference refuses. **Known limit:** damage, resistances and buffs (`effects.rs`, `life.rs`, `buffs.rs`) treat team 0 as a character, so the character of team 1 is read there as a monster; this waits for the effects iteration.

**Tests.** Unit: pure rules and `honor_change` in `pvp`; engine in `fight::pvp` (teams, placement per team, `GJK` by type, start with both ready, no end by time in the challenge, who lost, the two formats of the `GE`); session in `session/pvp.rs` (ask, busy, off the map, refuse and cancel, leave the map, accept, take up the fight, end of the challenge, differing sides, neutral's dishonor, honor of the winner and of the loser, zero floor, dishonor returned, aggressor's defeat); protocol (`GA900` to `GA906`, `GE` of honor and of loser); socket session in `crates/server/tests/pvp.rs` (duel with request, cancellation, acceptance, placement and start; aggression of one side against a neutral).

## 30. Fight options, fight list and leaving placement (iteration T255)

**Reference.** The game's `f` packets and `GQ`:

- `fL` returns `fL` + the map's fights separated by `|`, each `id;início;tipo,alinhamento,tamanho;tipo,alinhamento,tamanho` (start `-1` in placement; type 0 team of characters, 1 of monsters; the alignment only counts in aggression). `fD<id>` returns `fD<id>|nome~nível;...|nome~nível;...` (monster by model number).
- `fN` (block entry), `fP` (group only) and `fH` (ask for help) are valid for the chief's team; `fS` (spectators) is the fight's. Only a team's chief (its first character) turns them on or off: whoever is not receives `BN`. The whole map hears `Go<+|-><A|P|H|S><chefe>` and the team hears `Im095`/`096` (block), `Im093`/`094` (group only), `Im0103`/`0104` (help); the spectators, `Im040;<nome>`/`Im039;<nome>` for all the fighters.
- `GA903;<alvo>` enters the target's team while the fight has not started. Refuses with `GA;903;<alvo>;f` when the team has blocked entry, when only the group is accepted and whoever enters is not in the chief's group (a chief with no group does not restrict), or, in aggression, when whoever enters is neutral or of a side different from the chief's. The challenge accepts anyone. A full team (8) and a started fight stay refused as before.
- `GQ` in placement: the chief with a number expels the colleague from the same team (not the chief); whoever is not chief and gives no number leaves; the chief with no number cancels the fight for everyone. Whoever leaves or is expelled hears `GV` and returns to the map; the others hear `GM|-<id>`; the cancellation returns the monster group to the map. After the fight starts `GQ` does nothing here.

**Ours.** `fight::options` (`FightOptions`, `TeamOptions`, `FightOption`, `Departure`; `Fight::chief`, `team_heroes`, `toggle_option`, `listing`, `details`, `remove_hero`, `leave_placement`), `Fight::join_hero_in` (team 0 or 1), `session/fight_options.rs` (`fL`, `fD`, the four options, `GQ`) and the change in `session/combat.rs::join_fight` (target's team, blocks, side). The session of whoever left clears the fight at once; that of the other connections on the next line (`Session::handle` checks whether the character is still in the fight). In the protocol: `ClientMessage::{FightDetails, FightList, FightBlockJoiners, FightPartyOnly, FightAskHelp, FightBlockSpectators, LeaveFight}`, `ServerMessage::{FightList, FightDetails, FightOption, FightLeft}` and `FightListing`, `TeamListing`, `FightDetails`. In the client: `retro_game::fight_options` (19 templates, buttons per state, lines of the fights window, requests) and the state `GameState::fights`; `GV` returns to the map with `GC`.

**Deviations.** The start in the `fL` list is that of the placement (the fight keeps no other); the cancelled aggression does not go through honor; no wings on for whoever enters the aggression, no IP check. (Spectator, the energy of whoever cancels, `Gc+` and `fC` were done in T293: §38.) The templates are a model (state, templates per button, requests): the drawing in `Ui` is left for later.

**Tests.** Unit: `fight::options` (chief and options, list and details of a fight against monsters, leaving placement), `session/fight_options.rs` (list, sides in aggression, details, the four options with `Go` and notice, whoever is not chief, entry into a challenge and aggression team, block and group only, `GQ` leaving, expulsion, cancellation and started fight), protocol (`fL`, `fD`, `Go`, `GV`, the seven client requests) and client (`tests/fight_options.rs`: list, details, options per chief, requests, `GV`, the 19 templates in the real pack). Socket session in `crates/server/tests/fight_options.rs`: duel, list and details seen by a third party, block with `Go` to the map and refusal `f`, the chief's `GQ` with `GV` for both.

## 31. Fight challenges (iteration T257)

**Reference.** In the fight against monsters (and only there) the server draws, at the start, a challenge from the database table (46 rows: number, XP, drop, bonus per monster, condition bits). The bits: 1 requires several enemies, 2 several allies, 4 both sexes among the allies, 8 an even number of enemies, 16 enemies in a number greater than or equal to the allies' (rules 44 to 47 also require more than one character). Special cases: 48 only with a level difference between allies (the reference's count gives "difference" also for two of the same level below 190, which we kept), 5 outside a chief, 36 only with some enemy 5 cells or more away, 19 only with a class of indirect damage, and lists of challenges forbidden per chief. The challenges that tie to a class spell (7, 12, 14, 15) leave the draw without the spell. The draw picks a row at random, without repeats, and at most one of each group that does not match (movement, target, spell, who kills, healing). The challenge's XP and drop add the group's bonus per monster.

**Packets.** `Gd<número>;<tem alvo>;<alvo>;<xp>;0;<drop>;0;` at the start (before the first `GTS`), `Gf<lutador>|<célula>` when the challenge points to a target (and at each new target), `GdOK<número>` when it is fulfilled, `GdKO<número>` when it is lost, followed by `Im0188;<nome de quem perdeu>`. At the end of the fight whatever still lives is fulfilled, except 44 and 46 with some character with no death attributed.

**Gains.** XP: factor `1 + soma do XP dos cumpridos / 100` multiplied in the share (`share_xp_bonus`). Drop: the chance of each item is multiplied by `1 + soma do drop dos cumpridos / 100`. Deviation: the reference adds 1 to the percentage even with no challenge fulfilled (chance ×1.01); we do not copy this, the fight with no challenge fulfilled stays as it was.

**Ours.** `fight/challenges.rs`: `TABLE`, `Conditions`/`eligible`/`pick`, `Challenge` (state per rule), `Event` (start and end of turn, step, cast, life lost, blow by damage effect, healing, loss of PM/PA/reach, death) and `Fight::challenge_event`. The `Fight` gained no hooks in the effect files: `cast_watched`, `strike_watched` and `walk_watched` (used by the session) compare each fighter's life, PA, PM and buffs before and after the action and deliver the events; `pass` and `next_turn` announce the end and start of turn; the end of the fight closes the challenges (`challenges_settle`, once). `Fight::with_challenges(bool)` turns the draw on; the session turns it on in the fights against a group (`World::fight_challenges`, on in the server, off in the session tests that count on the simple reward). Rules ported (42): 1 to 6, 8 to 11, 17 to 25, 28 to 50.

**Deviations.** The damage and healing events come from the change in life, not from the effect: the element (20) and the set of targets use the effects of the spell cast and of whoever lost life. 21 to 23 read the loss of PM, PA or reach (or a new buff) on an enemy together with the spell's effect. 19 considers death by a character's cast on its own turn (without the trap and glyph exception). 30 and 48 compare the level of the killer with the group's lowest level, as the reference does. No known boss (`BOSS_BANS` uses the reference's monster numbers). 7, 12, 14 and 15 stay out of the draw (the `Fight` does not keep the characters' spells). No challenge on reconnection (`Gd` on return) and no 2 challenges in the arena. The result screen (`GameResult*`) does not use the challenges: the reference's `GE` does not carry them; the client state (`GameState::challenges`) already keeps them.

**Tests.** `fight/challenges/tests.rs`: table, conditions, draw, initial message, XP and drop, one rule per test (1 to 6, 8 to 11, 17 to 25, 28 to 50), one cast through the watch (effect, life and loss) and the passing of the turn.

## 32. Market: sell, search and buy (iteration T258)

**Reference.** The market is a map with one row in the database table (`hdvs`): object types it lists, rate in percentage, maximum level, listings per account and sale hours. Two windows: the sell window (`ER10`) and the buy window (`ER11`). Whoever has 5 or more dishonor receives `Im183`. A listing is an object with a price and a lot of 1, 10 or 100 units; the listings of the same model and of the same effects form a row, which shows the lowest price of each lot size.

**Table.** `mercados.txt` in the data folder (outside the repository, generated from the dump): `mapa:tipos:taxa:nível:anúncios por conta:horas`, 58 rows. Without the file there is no market.

**Packets.** Open: `ECK11|<info>` (buy) and `ECK10|<info>` followed by `EL<lista da conta>` (sell); `info` = `1,10,100;<tipos>;<taxa com uma casa>;<nível>;<anúncios>;-1;<horas>`. Buy: `EHT<tipo>` replies `EHL<tipo>|<modelo>;...` (models of the type with a listing); `EHl<modelo>` replies `EHl<modelo>|<linha>;<efeitos>;<p1>;<p10>;<p100>;<modelo>|...` (empty price: no lot of that size); `EHP<modelo>` replies `EHP<modelo>|<preço médio>`; `EHS<tipo>|<modelo>` replies `EHS` (nothing) or `EHSK`, the type's list, the average price and the rows; `EHB<linha>|<lote 1 a 3>|<preço>` buys the cheapest listing of the lot in the row, provided the price is the one the client saw; it replies `EHm-<linha>`, `EHm+<linha>|<modelo>|<efeitos>|<p1>|<p10>|<p100>` if the row still has a listing, the sheet, the weight and `Im068`. Refusal (price changed, lot that does not exist, kamas that are not enough): `Im172`. The listing's owner, if in the game, receives `Im065;<preço>~<modelo>~<modelo>~1`. Sell: `EMO+<objeto>|<lote 1 a 3>|<preço>` charges the fee (`preço × taxa ÷ 100`, rounded down, in 32-bit floating point as the reference), takes the lot from the bag and replies `EmK+<anúncio>|<quantidade>|<modelo>|<efeitos>|<preço>|<horas>` and `EL...`; `Im058` with the account's listing limit on the market and `Im176` when the kamas do not pay the fee. Withdraw: `EMO-<anúncio>|<n>` returns the lot to the bag and replies `EmK-<anúncio>`.

**Payment.** The price of a purchase goes to the kamas of the seller's account bank (`BankKamas`), as in the reference; the buyer pays with the character's kamas.

**Return of what did not sell.** The reference leaves expiry as a pending item; here, on opening any market window, the listings older than the market's hours leave and their objects go to the seller's account bank (objects in the name of `@<conta>`).

**Ours.** `markets.rs` (table, listings, rows, prices, average, expiry; pure state, in `Presence::markets`), `session/market.rs` (the two windows), objects on sale in the inventory under the name `$market<mapa>` (unique numbers in the world, saved with the items), listings in the table `market_listings` of the store (`store::markets`, `Store::put_markets`), packets in `retro_protocol::market` (and the `Market*` variants of the messages), state and the client's questions in `retro_game::market`.

**Deviations.** The row gets its number in the order it appears (the reference numbers it the same way, per market). The withdrawn objects return to the bag, joining with the equal one. The new listing uses the listing's number (the reference sends the object's number in `EmK+` and the listing's in `EL`). The lot's quantity is checked before charging the fee (the reference checks afterwards). The average price stays only in memory.

**Missing.** Saved average price, maximum level on sale, monster souls (types 85, 124 and 125 list by the soul's monsters), stuck objects, drawing of the `BigStore*` templates.

**Tests.** Unit: `markets.rs` (table, rate, lots, rows and lowest price, tie-break, types, count per account, average, expiry, saved rows), `session/market.rs` (open the two windows, dishonor, busy, sale with fee, listing and kamas limit, withdrawal, search, purchase, refusals, notice to the seller, expiry, leave), `store::markets`, `retro-protocol` (`market_packets_round_trip`) and `retro_game::market` and `tests/market.rs`.

## 33. Stall, merchant mode, shortcuts, obvijevan and public workshop (iteration T260)

**Reference.** The stall is the list of the character's objects for sale, each with the price of one. Two windows open: the character's own (`ER6`) and a map merchant's (`ER4|<número>`). In the own one, `EMO+<objeto>|<quantidade>|<preço>` takes the object out of the bag and puts it on the stall (the same model and the same effects join, and an object already on the stall only changes price) and `EMO-` returns it. `Eq` asks the fee for leaving the character as a merchant and `EQ` pays it: the character leaves the map as a player, stays in it as a merchant turned towards one of three directions, the connection closes. Whoever enters the map sees the merchant with the actor of type -5. At someone else's stall, `EB<objeto>|<quantidade>` buys (the kamas go to the merchant; buying the last object removes the merchant from the map and closes the window). When the character returns to play, he stops being a merchant and the stall stays as it was.

**Packets.** `ECK6` and `ECK4|<comerciante>` followed by `EL<objeto>;<quantidade>;<modelo>;<efeitos>;<preço>|...` (the list is sent again at each change). `Eq1|1|<taxa>`; refusals by `Im123` (empty stall), `Im125;<n>` (the map already has the maximum: 6, or 25 on maps 33, 38, 4601, 4259, 8036 and 10301) and `Im176` (kamas do not cover the fee). Public workshop: `EW+` replies `Ej+<ofício>` for each trade, `EW+` and `EW+<número>|<perícias dos ofícios>` (the skills only exist for the rune and magic-forging trades; the others show empty); `EW-` undoes it. `EJF<ofício>` replies one line `EJ+<ofício>;<número>;<nome>;<nível>;<mapa>;<no ateliê>;<classe>;<sexo>;<cores>;<acessórios>;<opções>,<lugares>` per connected artisan with the workshop open, or a notice when there is none. Shortcuts: `OrA<lugar>;<objeto>` (the same object leaves the old place with `OrR`), `OrM<lugar>;<outro>` and `OrR<lugar>`; the server replies `OrA<lugar>;<modelo>;<efeitos>` and `OrR<lugar>`, and sends the shortcuts on entering; an error is `BN`. Obvijevan: effects 970 to 974 in the object's text (values in hexadecimal); `Ox` removes the four effects 971 to 974 for a new obvijevan of the model of the equipment's type (amulet 9255, ring 9256, hat 9234, cape 9233) and the object comes back without the five (`OCO`); `Of` consumes one unit of another object and adds a third of its level to the experience (974), which stops growing above 500; `Os` chooses the appearance from 1 to 20 (972). The `O` packets are ignored with a window open.

**Ours.** `merchants.rs` (stalls, prices, merchants per map, fee, actor; pure state in `Presence::merchants`), `shortcuts.rs`, `obvijevans.rs` (over the effects text), `session/merchant.rs`, `session/object.rs`, `session/artisan.rs`. The stall's objects stay in the inventory under the name `$stand<nome>` (saved with the items); the prices and the merchant's place in the table `merchant_stands` of the save. Client: `GameState::stand` (window and rows), `merchant_tax`, `shortcuts`, `book`. Texts for the player in `session::merchant::texts` (pt-BR).

**Deviations.** The merchant appears in `GM|~` as in the reference. A price of zero does not enter the stall (the reference accepts it and expels the character at the fee). The object that goes to the stall gets a new number when it joins with another equal one. The merchant occupies the cell it left from, without making the cell impassable. The direction comes from the server's clock (1 to 3). `Eq` and `EQ` do not apply with the stall window open (the reference refuses with any open trade).

**Missing.** `OD` (drop on the ground and pick up when walking) and `Ef` (stable and enclosure), the table of maps that forbid merchants (arena and maps with no vendor, `Im113`), saving the shortcuts and the public workshop between restarts, trade options (`JO`) in the book, accessories on the merchant's actor and in the book, obvijevan appearance on the actors.

**Tests.** Unit: `merchants.rs` (limits per map, prices, fee, merchant per map and saved rows, actor, public workshop), `shortcuts.rs`, `obvijevans.rs` (types, removing, feeding, appearance), `session/merchant.rs` (open the windows, put and take, fee and refusals, pay and close the connection, buy, refusals, last object, return to play), `session/object.rs` (shortcuts, obvijevan, open window), `session/artisan.rs`, `store` (table `merchant_stands`), `retro-protocol` (round trip of the packets) and `retro-game` (`tests/stand.rs`).

## 34. Account: queue, gifts, random name, revive, mimibiote and switch character (iteration T263)

**Reference.** The game's 16 `A`/`H` packets: `AA`, `AB`, `AD`, `AL`, `AS`, `AT`, `AV` already existed; `Af`, `Ag`, `AG`, `Ai`, `Ak`, `AR`, `AP`, `AE` and `HS` come in.

**Packets.**
- `Af`: `Af1|1|1|1|<servidor>` (the game has no queue; it is always first place).
- `Ag<idioma>`: `Ag1|<primeiro modelo>|<título>|<texto>|DOFUS|<presentes>`, each gift `1~<modelo hex>~<quantidade hex>~~<efeitos do modelo>` separated by `;`; with no gifts there is no reply. The title and the text are ours (in Portuguese, in `session/account.rs`).
- `AG<modelo>|<personagem>`: one gift object goes to the character's backpack (which must belong to the account; `perfeito` rolls the maximum), what is left is sent again in `Ag` and `AG` closes. A model that is not a gift, a character of another account or a non-existent one: no reply and nothing changes.
- `Ai` and `Ak`: read, with no reply.
- `AR<id>`: `BN` and the list. It only revives an account's character dead by energy and off the game, and only before choosing a character: it returns to level 1, with no experience, kamas, points, raised spells, honor nor place, with full energy; the backpack stays. Any other case replies only `BN`.
- `AP`: `APK<nome>`, drawn from three of our syllable lists (`names.rs`) from the clock; it skips names that already exist.
- `AEi1|<ficado>|<comido>` and `AEi0|<objeto>`: the mimibiote puts the appearance of one object on another (`mimibiotes.rs`, effect 969 `<número>;<modelo>` in hexadecimal). Rules: out of a fight, both in the backpack and not worn, neither with an appearance, the same type, hat type, cape, backpack, shield or weapon, the level of the one that stays not lower than that of the eaten one, and the mimibiote (model 4) in the backpack. The eaten one and the mimibiote leave (`Im022;1~<modelo>` for each); `AEi0` returns the eaten one (as it was, if the server still keeps it; otherwise a new one of the model) and a new mimibiote (`Im021`).
- `HS`: `HS<ficha>`, a single-use ticket in the shared ticket repository (`Grant` of the account and of the server). The login accepts it in place of the password (spec 40 §8b).

**Ours.** `gifts.rs` (gifts per account, `Presence::gifts`), `names.rs`, `mimibiotes.rs` (effects text and eaten objects, `Presence::eaten`), `session/account.rs` (the handlers). Protocol: `ClientMessage::{FriendServers, Gifts, GiftAttribute, Identity, KeyIndex, Revive, RandomName, MimibioteAssociate, MimibioteDissociate, SwitchCharacter}` and `ServerMessage::{FriendServers, Gifts, GiftsDone, RandomName, SwitchToken}`. Client: `retro_game::account` (`ChooseNickName`, `Register`, `Gifts`, only state and packets; texts in `retro_game::texts`).

**Deviations.** (The gifts and the eaten objects have been saved since T281.) The reference revives any character of the account in heroic mode; here only the one dead by energy. A mimibiote on a worn object does not send the appearance change to the map: the server does not yet send the characters' worn accessories to the map (`GM`/`Oa`), nor when wearing; the change comes together with that. The name draw does not use the reference's syllable list.

**Missing.** Saving gifts and eaten objects; giving gifts by command or by quest; appearance change on the map for a worn object; drawing of the `Register`, `ChooseNickName` and `Gifts` templates; (the secret answer on deletion came into force in T294).

**Tests.** Unit, one per packet or rule: `session/account.rs` (`Af`, `Ai`/`Ak`, `Ag` with and without gifts, `AG` one at a time, `AG` refused, perfect gift, `AP`, `AR` and refusals, `HS`, mimibiote: associate, refusals, no mimibiote, dissociate), `gifts.rs`, `names.rs`, `mimibiotes.rs`, `retro-protocol/tests/messages.rs` (round trip of the packets), `retro_game::account`.

## 35. Remaining game actions: prism, marriage, fight marks and cell actions (iteration T265)

**Reference.** The `G` packets that were missing: `GA512` (prism menu), `GA618`/`GA619` (marriage answer), `GA912` (attack on the prism), `Gd` (target of a challenge), `Gf` (cell mark) and `GF` (become a ghost).

**Packets.**
- `GA512`: neutral, in a fight, dead, busy: nothing. With dishonor 3 or more, `Im183`. Otherwise `Wp<mapa>|<mapa do prisma>;<custo>...`, one item per prism of the character's side; the cost is that of the trip by the zaaps' coordinates (zero on the map where it is, never negative).
- `GA618<resposta>` and `GA619`: the character says "yes" or "no" on the map (chat). The groom is whoever is on cell 282 (man) and the bride on 297 (woman). With both on "yes": the priest declares the marriage and the two become married, answers zeroed. With only one "yes": if one of them is already married, the map receives the notice; otherwise the priest asks for the answer and the other receives `GA;617;<ele>;<ele>,<outro>,-1`. A "no" clears the answers and the map hears `Im048;<noivo>~<noiva>`. Without someone on one of the cells, only the speech counts.
- `GA912<prisma>`: alive, free, aligned, the prism on the map where it is and of another side: it passes. The fight does not start (not ported).
- `Gdi<desafio>`: the answer is `Gf<lutador>|<célula>` of the challenge's target; nothing outside a fight, for a challenge that the fight does not have or that points to nobody.
- `Gf<célula>`: the team of whoever asked (and he himself) receives `Gf<personagem>|<célula>`; whoever is not in the fight does not mark.
- `GF`: the `F` that already existed (become a ghost) is now also read as `GF`, the game's form.

**Cell actions.** `cell_actions.rs`: rules per (map, cell) with trigger `step` (the step ended on the cell, after the sliding doors) or `use:<perícia>` (lever: the object on the cell used with the skill, before the other `GA500` treatments) and effects in order: `tp:<mapa>:<célula>` (ends the series), `kamas:<valor>` (`Im045`/`Im046`), `info:<código>`. Text format `mapa|célula|gatilho|efeitos` with `CellActions::parse`; the server does not yet read a file (the pack has no table; reading comes with the importer's tables).

**Ours.** `session/prism.rs`, `session/wedding.rs`, `session/fight_marks.rs`, `session/cell_action.rs`, `marriages.rs`, `cell_actions.rs`, `Conquest::prisms_of`, `Fight::challenge_pointer`, texts in `retro_game::texts` (`wedding_*`). Protocol: `ClientMessage::{PrismMenu, WeddingAnswer, PrismAttack, ChallengeTarget, FlagCell}`, `ServerMessage::PrismMenu`.

**Deviations.** The prism is named by its sub-area (the pack has no prism numbers) and the attack only goes through the checks; no 10-minute wait after the server starts, no `Im1154`/`Im1157` (no new prism state nor sub-area neighbourhood). Marriage: the priest's dialog opens the ceremony (action `W`, iteration T285), the two bridegroom and bride are held (`GA001` refused) until the yes of both, a no or the notice of already married, and `D` is the divorce (50 000 kamas, `Im047`, removal saved); the reference game has no ring. The answers in progress stay only in memory. The name that speaks for the priest and the texts are ours.

**Tests.** Unit, one per packet and rule: protocol (`tests/messages.rs`: the five requests, `Wp`, `GF`), `session/prism.rs` (list with cost, neutral and dishonor, attack passes and refusals), `session/wedding.rs` (yes, both yes, no, already married, no one on the cell, the priest opens and holds the two, held does not walk and the ceremony releases, priest refuses married, divorce with kamas and saved), `session/fight_marks.rs` (challenge target, outside a fight, team mark), `session/cell_action.rs` (step with kamas and notice, teleport, cell with no rule, lever by skill, busy), `cell_actions.rs`, `marriages.rs`, `conquest.rs`.

## 35b. Prisms: table, number, place, remove and state (iteration T284)

**Reference (checked in the code).** 1. **Table.** Each sub-area has area, neighbours, side and the conquerable mark; only the conquerable
ones enter the counts of `Cb` and `CW`. The prism has a negative number (the first `-105`, each new one three below the smallest), side,
level (1), map, cell, honor of whoever placed it and the area it took. 2. **Place (object with action 22).** In order: level below 10, neutral
or mercenary `Im1155`; no wings `Im1148`; no neighbouring sub-area of the side `Im1147`; area 42, sub-area 9 or 95, map that forbids prisms,
with fewer than two fight cells or with a fixed monster `Im1146`; sub-area that already has a side or is not conquerable `Im1149`; those of
the side in the sub-area more numerous than the others `Im1153` (the Brakmar count starts at 1, so a single character of that side always falls
here). Passing: the prism stays on the character's cell, the sub-area takes the side, the area too if it still had no side (the prism
keeps the area it took), everyone receives `am<subárea>|<lado>|<n>` (n = 1 for neutral) and, if the area was taken, `aM<área>|<lado>`, the map
receives the prism's `GM` (`célula;1;0;número;nome;-10;sprite^100;nível;patente;lado`, name 1111 and sprite 8101 for side 1, 1112 and 8100 for the
other), the object disappears and `Im022;1~<modelo>` comes. Refused: nothing is spent. 3. **State.** New for one hour (cannot be attacked), then
normal; in a fight while the fight lasts (the `GM` disappears). `CIJ` replies `-3` with no prism, `-2` in a fight and `-1` standing. `Wp` puts `*`
in place of the prism's cost in a fight. 4. **Attack (`GA912<número>`).** With the prism on the map, of another side and outside a fight; a new
prism sends `Im1154` (and the reference continues), and with no neighbouring sub-area of the side `Im1157` (it stops).

**Ours.** `conquest.rs` (`Prism`, `PrismState`, `Conquest::{load, place, remove, set_fighting, state_text, owns_near, rows, with_rows}`),
`session/prism.rs` (`prism_place`, `prism_remove`, `prism_attack`, `prism_menu`), `session/alignment.rs` (`subarea_of`:
sub-area by the positions map and area by the table), hook in `use_item` (action 22 of the object actions table), `ServerMessage::AreaSide`
(`aM`), `ClientMessage::PrismAttack(i32)`, saving (spec 49 §15) and `subareas.txt` (spec 46 §32). The prism appears
to whoever enters the map (`movement.rs`).

**Deviations.** Not ported for lack of data in the pack: the map that forbids prisms, the minimum of two fight cells and the fixed monster
(the refusal `Im1146` only applies to area 42, to sub-areas 9 and 95 and to a sub-area outside the table). The object that recalls the prism (action 23) and the fight
entered in iteration T287 (§35c). The server's ten-minute wait before attacking does not exist. Without `subareas.txt` the prism cannot be placed (the sub-area stays out of the table: `Im1146`).

**Tests.** Unit, one per rule in `session/prism.rs` (menu with cost and with `*`, attack that passes and the refusals, `Im1154` and `Im1157`,
the object that places the prism with `am`, `aM` and `GM`, each refusal with its notice, the rule of the most numerous, numbers and removal, new state and
normal, `CIJ` by the real state, the `GM` line, the prism seen on entering, sub-area by the positions and area by the table, reading the
file, restart), `store/prisms.rs` and `importer/catalogs.rs` (table joined).

## 35c. The fight against the prism (iteration T287)

**Reference (checked in the code).** 1. **Attack.** `GA912<número>` passes the checks of §35b and starts a fight of type 2 (the conquest): the character is team 0 and the prism the only fighter of team 1; the map sees it leave, the prism's side receives `CA<mapa>|<x>|<y>` and the
lists `Cp+<prisma>|<id>;<nome>;<nível>;0;...` (attackers) and `CP+<prisma>|<id>;<nome>;<figura>;<nível>;<cores>;<lotado>;...`
(defenders), the numbers in base 36 with the sign. 2. **The fighter.** Name 1111 or 1112 and sprite 8101 or 8100 by the side; life of 10 000 per
level, 6 AP, no MP, no spell (the turn passes), resistance of 9 per level in the five elements and in the two dodges; the fighter's line is
`célula;1;0;id;nome;-2;sprite^100;nível;-1;-1;-1;0,0,0,0;vida;PA;PM;cinco resistências;duas esquivas;time`. 3. **Defend.**
`CFJ`: whoever is on the prism's side enters team 1 on any map (the game takes them to the map), only in placement; failure is `BN` (other side,
busy, dead, fight already started). Without a prism fight it replies nothing. By `GA903` the team is chosen by the side: the prism's enters
the prism's team and every other (neutral too) the attackers'. 4. **End.** Prism alive: it becomes a map actor again, the side hears
`CS<mapa>|<x>|<y>`, and the attackers lose energy as in any lost fight. Prism dead: the side hears `CD...`, the prism leaves the conquest
(the area it took goes to no one, `aM`) and everyone receives `am` of the sub-area. The sub-area stays with no side and not conquerable for five
minutes (T288, as the reference; T287 gave it to the attackers' side): `Conquest::remove(id, agora)` marks `neutral_until = agora + 300` (`NEUTRAL_SECONDS`),
`Conquest::place` refuses with `Held` (`Im1149`) before that, `is_waiting` says whether the wait is running, and after the five minutes it can be taken again
by any side. Everyone receives `am` of the sub-area with side 0. The wait is not saved (the deadline is the match's clock, as in the reference game).
5. **Honor.** Only the alliance fight counts: the prism enters the count as a
fighter of its team (level and rank); a prism alone on the losing team gives honor to no one; no dishonor point back, which
aggression gives. `GE` with type 2 and the honor columns. 6. **Dishonor.** The zaap list is refused with `Im183` from 3, the trip
to the zapi from 2 (the game does the same in the prism menu and `Wp`: 3 and 2); the alignment channel from 1 was already there. The game does not give dishonor
for attacking a prism. 7. **Action 23 of the object (recall the prism).** Outside a fight, it leads to the prism of the side nearest to the map (the square
of the distance of the coordinates, the first among equals) and spends an object; without a side or without a prism it does nothing.

**Ours.** `fight/prism.rs` (`PrismFoe`, `prism_sheet`, `Fight::against_prism`, `Fight::prism_joinable_by`, `KIND_PRISM`), `Fight.prism`,
`session/prism.rs` (`prism_attack`, `prism_join`, `prism_fight_over`, `prism_recall`, the lists), `Presence::everyone` (whoever is in the
game or in a fight), `ServerMessage::PrismNotice` (`CA`, `CS`, `CD`, `Cp`, `CP`), `Conquest::give`, `session/pvp.rs::settle_honor` (prism
fight), `session/zaap.rs` (dishonor limits). The defenders enter through the same function as the collector's defenders.

**Deviations.** The placement deadline is ours (45 s, the reference 60 s), with no second deadline. The ten-minute wait after starting
the server does not exist. The trip by `Wp` (`Wv`, dishonor 2), the dishonor limit of the bank (1) and of the enclosure (5) and aggression against whoever has dishonor
by duel request were not done. The colours of the `CP` lines go as `-1`.

**Tests.** Unit, one per rule: `fight/prism.rs` (team 1 with life per level, the fighter's line, who enters which team),
`session/prism.rs` (the type 2 fight and the notes next to the prism, the refusal `Im1157` without a fight, `CFJ` with a defender and refusals, without a fight
or with a fight already started, the team choice by `GA903`, a prism that dies is taken, a prism that wins stands again, honor with defenders,
action 23), `session/zaap.rs` (dishonor), protocol (`tests/messages.rs`, `CA` and `CP`).

## 36. Base values by class and energy: tavern, object, script and statues (iteration T268)

Rules of the reference game, checked in the reference code (reading). It closes what §15 left open.

1. Base by class. The base prospecting is 120 for class 3 and 100 for the others (`breeds::base_prospecting`, used in
   `hero_of`). One point of capital in vitality gives 2 vitality for class 11 and 1 for the others
   (`breeds::vitality_gain`); the capital cost is 1 in both, and the maximum life rises by the same amount. The initiative out of a
   fight is `(vida máxima - 55) / 4 + objetos + força + inteligência + sorte + agilidade`, with divisor 8 for class 11, times the
   part of the life that remains, never below zero (`breeds::initiative`). The rest of the base (6 AP, 7 from level 100, 3 MP,
   1000 pods, birth and starting spells by class) was already in §3 and §4l.
2. Tavern. Whoever has energy above zero and below the maximum, on entering a tavern map (19 maps, `energy::is_tavern`),
   starts the stay; on the next map the character enters, the stay ends and the energy rises 1 per second elapsed, up to the
   maximum. The server sends `Im092;<ganho>` and the sheet. A ghost, a dead one and a character with full energy do not start a stay. The
   stay does not go to the file.
3. Energy object. Effect 139 of an object in the bag raises the energy by the effect's value (fixed, or drawn between the minimum and the
   maximum), up to the maximum; spends an object; replies with the object's change, the sheet, the pods and `Im07;<valor>`. With full energy
   nothing happens and nothing is spent.
4. Script. The step `energy:<min>[:<max>]` (action 21 of the game's script) adds energy in the same way and sends the sheet.
5. Statues. The ghost receives `IH<lista>` with the phoenix statues (the game's `x;y` coordinates, `energy::PHOENIX_LIST`); whoever
   returns to life receives an empty `IH`. `retro-protocol` gains `ServerMessage::PhoenixList`.

Pending items of this section:

1. Ghost slowness (-40): the server has no walking speed; it only comes with it.
2. Cemetery: the game sends the ghost to the area's cemetery; the server has no area data. The ghost stays where it died.
3. Incarnam statue list: the game sends only the Incarnam statue (`1;5`) to whoever is in super-area 3; the server sends
   the whole list to everyone (no map area in `World`).
4. Initiative: the function exists, but the character always plays first in fights against monsters (§18), so it does not enter the
   order. The `As` sheet does not carry the initiative either.
5. Base life: the game loads life with 55 and recalculates it with 50 when going up a level; we follow 50 (§3).

Tests of this section:

- `energy.rs`: known tavern map; gain of 1 per second with a cap; energy sum with a cap; the list has 15 statues.
- `breeds.rs`: prospecting 120 and 100; vitality 2 and 1; initiative by the life that remains and with divisor 8; floor at zero and the case with no
  life part.
- `scripts.rs`: the `energy` step reads a fixed value and a range and refuses text.
- `session/`, with synthetic clients: the tavern stay adds 1 per second on leaving for another map (`Im092`); a ghost and a full
  character do not start a stay; the object with effect 139 raises the energy up to the maximum and is spent, and when full it is not spent; the
  ghost receives `IH` with the list and returning to life receives an empty `IH`; class 3 fights with prospecting 120 and 1 with 100; one
  point of vitality of class 11 gives 2 life per 1 of capital; the script step `energy` raises the energy and sends the sheet.
- `retro-protocol`: `IH<lista>` and an empty `IH` go and come back.

## 37. Objects on the ground (iteration T289)

Module `crate::ground` (`GroundItems`, in `Presence::ground`), `session/object.rs`.

- **`OD<objeto>|<quantidade>`** (drop): ignored in a fight and with a window open. The object falls on the first free cell of the four
  below the character, in the game's order: `célula - largura`, `célula - largura + 1`, `célula + largura - 1`, `célula +
  largura`. Free means: it exists, it is walkable, it has no object on the ground, no character and no interactive object. Without
  any free one: `Im1145` and nothing changes. A worn object leaves the position first (`OM`). The quantity goes beyond what there is: drops everything
  there is. Reply: `OR` or `OQ`, `GDO+<célula>;<modelo>;0` to the whole map and the sheet with the weight. The object's effects stay
  with it.
- **Pick up**: when the character finishes the walk (`GKK`) on a cell with an object, the object goes to the bag (it joins
  the same model and effects), the cell is cleared (`GDO-<célula>` to the map) and the weight is sent. In a fight nothing is picked up. Picking up comes before
  the cell rule and the group encounter.
- **Map state**: whoever enters receives a `GDO+` per ground object and, on the map of an enclosure, a `GDO+<célula>;<modelo>;1;<dur>;<máx>`
  per placed creation object.
- **Persistence**: none, as in the game (the ground stays in memory; restarting the server clears it). The enclosure's state is already saved
  (spec 49 §13).

Tests: `ground.rs` (one cell, one object; the first to arrive takes it), `object.rs` (drop on the four cells, everything at once,
object not from the bag; pick up when walking and join the stack; whoever enters receives the objects).

## 38. Spectator, fight flag, energy of whoever leaves and spell challenges (iteration T293)

**Reference.** `GA903<luta>` (one field only) makes the character watch the fight of number `<luta>` on his map; with two fields (`<luta>;<alvo>`) it enters the target's team, as before. Whoever watches needs a fight already started, cannot be in another fight and, if `fS` is on, is refused with `Im157`. On entering: leaves the map (`GM|-` for the others), receives `GJK` with the active fight state and the spectator mark, `GS`, the fighters, the turn order and the open turn; the fight hears `Im036;<nome>`. From then on he hears everything the fight sends; `GQ` returns him to the map (`GV`); `fS` on returns all who watch (`GV`); at the end he receives the `GE` and the map. The fight, on being born, puts a flag on the map (`Gc+<chefe>;<tipo>|<chefe>;<célula>;<aparência>|<outro>;<célula>;<aparência>`, type 0 between characters, 4 against monsters, 5 against a collector) and removes it (`Gc-<chefe>`) when the fight starts or is cancelled; the map hears `fC<n>` with how many fights it has when one ends or is cancelled. Whoever leaves the placement of his own will, or cancels the fight being the chief, loses energy in a fight against monsters, aggression, collector and prism (10 per level, plus 3000 against a collector; the duel does not charge, and neither does the one expelled by the chief): `Im034;<perda>`, life 1 if energy remains, death by energy if it reaches zero. The challenges 7, 12, 14 and 15 are those of the spells 367, 373, 101 and 370: they only come up in the draw if an ally knows the spell; 7, 12 and 15 lose at the end of the turn of whoever knows it and has it ready (no wait); 14 loses if the spell was ready at the start of the turn and was not cast.

**Ours.** `Fight::{spectators, audience, spectate_messages, known_spells, flag}`; `session/fight_watch.rs` (`spectate_fight`, `stop_spectating`, `kick_spectators`, `announce_flag`, `sweep_flags`, `tell_fight_count`, `refresh_known_spells`, `leave_penalty`); `energy::leave_loss`; protocol `ClientMessage::SpectateFight`, `ServerMessage::{FightFlag, FightFlagGone}` (`FlagSide`); `fight/challenges.rs` (`Conditions::spells`, `Fight::can_launch`). The flag goes out with the first message a character sends after the start (which also covers the start by the clock, through the next message from anyone).

**Deviations.** Whoever cancels is not taken to the save point (only energy, life 1 and, with no energy, death); the administrator does not get past `fS`; the real start notice in the `fL` list remains that of the placement; the characters' spells are read when the fight starts.

**Tests.** Unit: protocol (`GA903<luta>`, `Gc+`, `Gc-`), `fight/options.rs` (started fight watchable until `fS`), `fight/challenges/tests.rs` (draw by known spell, 7, 12, 15 with and without wait, 14 cast or not), `energy.rs`, `session/fight_options.rs` (flag, spectator enters and hears, refusal in placement, `fS` returns, `GQ` of the spectator, chief who cancels loses energy and the duel does not, whoever leaves loses and the one expelled does not).

## 39. Escort in the session (iteration T293)

**Reference.** The escort quest (type 10) takes an NPC that walks behind the character to the objective's coordinates (spec 31 §24). **Ours.** `session/escort.rs`: while `QuestBooks::escorting` says there is an open escort objective, entering the map (`GI`) places the NPC (`WalkingNpc`, actor `-3000000 - personagem`, stand-in appearance: the pack does not name the escorted one) on a free cell next to the character, the others on the map receive `GM|+`, and whoever enters later receives it among the actors (`Presence::escort_actors`, only with the owner on the map); at each end of walk the NPC walks to a neighbouring cell with a movement `GA` to the map (`Escorts::follow`); on a map change it leaves the old map with the character (`Presence::leave`) and appears on the new one at `GI`; on reaching the coordinates (`QuestBooks::arrive`) the next entry ends it. **Deviations.** The patrol by route (`patrol`) does not yet have a tick in the session; the escorted one does not survive a server restart (it returns on the first entry to the map if the objective is still open). **Test.** `an_escort_quest_shows_the_walking_npc_follows_the_walk_changes_map_and_ends_on_arrival` (`session/quests.rs`) and `the_escorts_of_a_map_are_listed_with_their_characters` (`escort.rs`).

## 40. Turn order, real start, save point and accessories on the map (iteration T297)

**Reference.** The turn order is born at the start of the fight: each team lists its fighters by initiative, from the largest to the smallest; the team with the largest initiative opens, the teams alternate and what is left of the larger team closes (tie between the two best: team 1 opens; tie between two of the same team: whoever is further ahead in the team's list plays first, because the reference picks the largest with "greater or equal" and the last equal wins; its table's iteration order is not copied, the fight's list applies, T305). The `fL` list shows the time the fight really began, not that of the placement, plus the raw offset of the machine's time zone (`Fight::listed_begin`, with `SERVER_UTC_OFFSET_HOURS`, today 0). Whoever cancels the fight and still has energy goes to the save point (with no energy, dies). What the character wears (weapon, hat, cape, pet, shield; hat and cape can show another object through the mimibiote) goes in the map's `GM` and, when wearing, when taking off and when removing the mimibiote's appearance from a worn object, in `Oa<personagem>|<arma>,<chapéu>,<capa>,<mascote>,<escudo>` to the whole map.

**Ours.** `fight::alternating_order` and `Fight::with_initiative_order` (the order is redone in `start_messages`; if a monster opens, `Fight::play_opening` plays its turn and the following ones up to the character, called by the clock, by `GR` and by `STARTFIGHT`; the character takes the initiative from the sheet, statistic 174, and the monster the one from its sheet); the world turns this on with `World::fight_by_initiative` (on in the server, off in most tests, which play the character first, like `fight_challenges`). `Fight::started_at` (marked in `mark_clock`) enters `listing`. `session/fight_options.rs`: whoever leaves or cancels, paying energy and alive, goes to the save point and receives the `MapData`. `session::login::{worn_looks, show_worn}` and `Presence::wear`.

**Deviations.** Initiative tie within the team follows the list's order (the reference takes the last of the map's fighters). The time of `fL` is in UTC (the reference adds the machine's time zone). The delay of the monster's turn remains unported (without a real client there is no way to check the order of the packets). Hat and cape with a live look (effect 970) only come out with the model or with the mimibiote's appearance.

**Tests.** `fight/mod.rs` (teams that alternate, order redone only when asked), `fight/clock.rs` (real start noted once), `session/fight_options.rs` (save point of whoever cancels, duel with no notice), `presence.rs` (`Oa` and the next entry), `session/account.rs` (worn model, mimibiote appearance).

## 41. Reconnection checked and the delay of the monster's turn (iteration T301)

**Reference.** On reconnecting to the fight the server sends the team packet (`Gt`), the states and, in buff order, action 149 (morph) and 150 (invisibility) before each one's `GIE`; in placement, places and the states of carried and carrier. Our code already did all this since T133 (`Fight::rejoin`, `resent_buffs`, `team_packet`, `placement_states`); the "what is missing" list was out of date. The turn clock comes back with the time that remains (`turn_time_left`).

**Delay of the monster's turn, unported.** In the reference the only delay of 2,100 ms before the next turn depends on `onAction` being true, and every call passes false: it never applies. The delay the player sees is the spacing per step of the AI: 250 ms before the first step, 100 ms of wait while an action is in progress, the time of each step (each AI computes its own) and 1,000 ms when AP and MP reach zero. The engine plays the monster's turn in a single call; putting this spacing in requires a packet scheduler on the server and a real client to check the order.

**Complete morph.** See §30 and §33 of 46 (`Character::full_morph`, `hero_of` and `sheet` read the imposed sheet).

**Tests.** `catalog_actions.rs` (spell swap and swap back, imposed sheet and return, ghost), `catalogs.rs` (spell list and twelve characteristics).
