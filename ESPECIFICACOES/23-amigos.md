# 23 — Friends and enemies (world and social, first part)

The two lists of the account. Written from the behaviour of the real server. Messages in `retro-protocol`
(`inventory::FriendEntry`), state in `retro_game::state` (`friends`, `enemies`), panel in `retro_game::character`
(`friend_rows`).

## 1. Messages

The two lists use the same messages, with `F` for friends and `i` for enemies.

| Message | Direction | What it says |
|---|---|---|
| `FL` / `iL` | client | asks for the list |
| `FL\|<entrada>\|...` / `iL\|...` | server | the list (empty: just the two letters) |
| `FA%<nome>` / `iA%<nome>` | client | adds the player with this character name |
| `FA*<apelido>` | client | adds by account (nickname) |
| `FAK<entrada>` / `iAK<entrada>` | server | added |
| `FAE<motivo>` / `iAE<motivo>` | server | not added: `f` not found, `a` already on the list, `y` is yourself |
| `FD*<apelido>` / `iD*<apelido>` | client | removes from the list |
| `FDK` / `iDK` | server | removed |

An entry is the account's nickname and, when one of its characters is connected,
`;?;<nome>;<nível>;<alinhamento>;<classe>;<sexo>;<figura>`. The level only comes for someone who is a friend on both sides; otherwise it comes
`?` and the alignment −1. An account with nobody connected: just the nickname.

- The lists belong to the account, not to the character.
- The removal answer does not say who left: the client keeps the nickname it asked for.
- `FO+` / `FO-` turns the friend-connects notice on or off.

## 2. On screen

- The friends window opens from the bar button and asks for both lists on each opening. Reserve panel: "Amigos" and,
  below, each one with the connected character and the level, or "desconectado"; then "Inimigos", the same way; each
  line has "remover".
- Adding: from the menu of another player on the map ("adicionar aos amigos", "adicionar aos inimigos"). A refusal becomes
  a notice on the screen.


## Friends through the package's template

With the real package the list is drawn by the template `UI_Friends` (the reserve panel stays for a package without the template):

- Two tabs, "Amigos" and "Inimigos"; the tab being shown comes out pressed, with the label in the pressed style. The dark band
  says which list it is ("Sua lista de amigos"), and the language gives the texts for adding and for an empty list.
- The field at the top receives the keyboard after a click on it (what is typed does not go to the chat); Enter or the button
  "Adicionar" sends `FA%<nome>` (friends tab) or `iA%<nome>` (enemies tab) and clears the field. An empty field
  sends nothing.
- The list, one line per person through the template `UI_FriendsConnectedItem`: the remove button, the nickname (with the character,
  when connected) and the level. Clicking the line selects it; clicking the line's button sends `FD*` or `iD*` with the nickname.
- Above the list, how many are connected.

General rule for buttons that came out of here: the "selected" state that comes in the template only applies when the code does not say
otherwise (a tab button that is not being shown comes out loose), and the label of a pressed button uses the pressed style of the
button's style.

## 3. To check and to do

- In the template: the list of the disconnected ones on the right (today everyone goes in the same list), the tab for the ignored ones, the warning box
  when a friend connects, the panel for joining a friend, the class and alignment icons of the line.
- The art of the tabs (`ButtonTabUp`/`ButtonTabDown`) does not have the magenta key colour: the original paints an inner piece with the
  style's colour, which was lost when the art was flattened; the loose tab comes out orange instead of light. It applies to the tabs of all
  the windows.
- Adding by typing the name in the reserve panel (there is no text field there; in the template there is one).
- Spouse (`FS`), private message from the list.
- Proven against the fake server; against the real server, not.

## 4. On the Rust server (iteration T112)

- The list belongs to the account and lives in the embedded database (table `friends`, key the account, value the list of friend accounts in the order they were added; spec 49); `game_server::friends::Friends` keeps it in memory (in `Presence`) and `persist::save_friends` writes only the rows that changed.
- `FL` / `iL` answer with the account's list. The entry carries the account name (the server does not store a nickname yet) and, when one of its characters is in the game, `;?;<nome>;<nível>;<alinhamento>;<classe>;<sexo>;<figura>`; level and alignment (0, still without alignments) only when the other account also has this one as a friend, otherwise `?` and −1.
- `FA%<nome>` looks up the character by name (any one in the character list, connected or not) and `FA*<conta>` the account by name: without a character or from an account that is the same as the list's, `FAEf`; already on the list, `FAEa`; otherwise it records it and answers `FAK<entrada>`. The friendship counts in one direction only. The enemies (`iL`, `iA%`, `iA*`, `iD*`) are a second list of the account, with the same rules (table `enemies`, spec 49).
- `FD*<conta>` / `iD*<conta>` removes from the list and records it (`FDK`); whoever is not on it gets `FDEf` (`iDEf`).
- `FO+` / `FO-` turn the account's notice on and off (on until told otherwise; it does not go to the database) and are answered with `BN`. When a character is chosen (`AS`), each character in the game whose account has it as a friend and wants the notice receives `Im0143;<conta> (<b><a href='asfunction:onHref,ShowPlayerPopupMenu,<nome>'>nome</a></b>)`.
- The `friends:<n>` state of the NPC scripts (spec 46 §27) holds when the character's account has at least `n` friends.
- Socket test with two accounts: `two_accounts_see_each_other_connect_and_remove_friends_and_enemies_over_sockets`.
- Missing: spouse (`FS`), private message from the list.
