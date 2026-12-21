# 14 — Minimal interface (C17 and the start of C18)

Own specification of the behaviour of the port's entry screens and game panel. It does not reproduce the art of the
original screens: positions come from the package layout (`leiaute-1`, see `10`) when it exists.

## 1. Screens and flow

Screen of 742 × 556; in the game, the map takes 742 × 432 at the top and the panel the rest.

| Screen | Components (roles) | Action | Message | Expected answer |
|---|---|---|---|---|
| Login | account, password, enter | Confirm or click enter | connects to the login, version, account + password encrypted with the received key | list of servers, or a notice ("Conta ou senha erradas.", banned account, version) |
| Servers | list, enter | choose a row + enter (or the choice alone if there is only one and it was requested) | request for the server's address | address + ticket → connects to the game, sends the ticket, asks for the list |
| Characters | list, enter, create | choose + enter / create | choice of the character | enters the game (map) |
| Creation | classes, name, create | choose a class, type a name, create | creation (class, gender, neutral colours) | updated list (back to Characters) or a notice |
| Game | map, chat, attributes, spell bar | click on the map (walk), click on the chat and type | path, speech | movement, map change, chat lines |

Keys: text goes to the focused field; Tab moves to the next field; Delete removes the last character; Confirm acts
like the screen's button. The password appears as asterisks.

## 2. Layout

For each screen, it looks for the template in the package (`UI_<molde>.json`). Names of the templates used — **to be checked** against the 295
real templates: entry `Login`, servers `ServerList`, characters `ChooseCharacter`, creation `CreateCharacter`.
Component → role binding: first by the component name equal to the role; otherwise by the order of the types (
editable text fields for account/password/name, buttons for enter/create, lists for list/classes). A role that is not found
uses the port's own layout. Without a template, everything uses the port's own layout (fixed boxes, centred).

## 3. Game panel (minimum of C18)

- Chat: the last 6 lines (`nome: texto`); a typing field that gets focus on click; Confirm sends to the
  general channel.
- Attributes: current/maximum life, AP and MP, kamas and load (used/maximum), from the attribute and load messages.
- Spell bar: the learned spells with their position on the bar, by the name from the typed language.
- Map label: "Área (Subárea)" and coordinates, from the `maps` language.

## 4. What the shell does

The interface returns requests: connect to the login, switch to the game server, send a message, and the requests from the
game state (load map, play sound). The shell executes; the interface does not open connections.

## 5. Texts

Every text shown to the player (labels, buttons, notices, entry errors, help and the terminal messages of the
`client` and `headless-client` binaries) is in Brazilian Portuguese in a single place: `retro_game::texts`. The logic never
writes player text in the middle of the code; it uses the constants and functions there. The converter's texts (the author's tool)
stay in `converter::texts`. The game data (names of maps, classes, items, spells) comes from the `pt` language of the
package, not from this table.
