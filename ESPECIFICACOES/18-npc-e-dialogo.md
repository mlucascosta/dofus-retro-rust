# 18 — NPC, dialogue and shop

How the player talks to an NPC. The behaviour follows the reference server, and the screens follow the original
program. Messages are in `retro-protocol` (`client`, `server`), the state is in `retro_game::state` (`dialog`), and the
balloon and the texts are in `retro_game::dialog`.

## 1. Who the NPC is

The NPC arrives in the map's actor list (`GM`, type −4, see `11-mensagens-de-mapa.md`) with its actor number (negative),
the cell, the figure and, in place of the name, the **NPC number**. The name is in the `npc` language (`N.d.<número>.n`),
together with the actions it offers (`N.d.<número>.a`, with the action names in `N.a`).

## 2. Conversation

| Message | Direction | What it says |
|---|---|---|
| `DC<ator>` | client | start talking to the NPC with this actor number |
| `DCK<ator>` | server | the dialogue started |
| `DCE` | server | the dialogue did not start |
| `DQ<pergunta>[;<valor>,...]\|<resposta>;...` | server | the NPC's speech and the answers offered |
| `DR<pergunta>\|<resposta>` | client | the chosen answer |
| `DV` | client | leave the dialogue |
| `DV` | server | the dialogue ended |

- The speech and the answers come only as numbers. The texts are in the `dialog` language (`D.q` for the speeches, `D.a`
  for the answers).
- The values after `;` go into the speech: `#1` is the first, `#2` the second (the character's name, quantities).
- A `DQ` without answers is a final speech: the player can only leave.
- The server accepts an answer only if it is one of the answers it offered for the question on screen. Anything else ends
  the dialogue.
- Changing map ends the dialogue.

## 3. Balloon on screen

- The balloon sits on the left, in the place of the program's dialogue template (`UI_NpcDialog`). It grows downward with
  the text: the NPC's name, the speech, and one line per answer. Clicking an answer sends `DR`; the "x" sends `DV`. With the
  balloon open, no click goes to the map or to the bar.
- The click boxes are those of the last drawn frame: the player clicks what they see.
- The NPC's action menu, and the shop it opens, are in §5.

## 4. Answer actions

Each answer of the dialogue can perform a game action besides showing another question. The format table is in
`46-formato-de-dados.md`, §6.17.

| Action | What the game does | Status |
|---|---|---|
| `P<pergunta>` | shows the next question | done |
| `F`, `X` | closes the dialogue (`X` is a complex action, not yet done) | done |
| `J<ofício>[,<sucesso>[,<falha>]]` | learns the profession (§16 of `45-coleta.md`) | done |
| `G<item>,<quantidade>` | gives (quantity above zero) or takes (below zero) items from the bag | done |
| `K<quantia>` | adds kamas (negative takes); without enough kamas, refuses | done |
| `T<mapa>,<célula>` | map change, like an exit (§7) | done |
| `M<missão>` | starts the quest at the first stage, and sends `Im054;<missão>` (spec 41 §26) | done |
| `A<missão>` | moves to the next stage when the current stage's objectives are done (spec 41 §26) | done |

Common rules:

- An action only runs if the answer is in the question on screen.
- When the action ends without showing another question, the dialogue closes (`DV`).
- An action that touches the bag or the kamas sends what the game sends for it: `Im` with the text of the change, `Ow`
  (weight and pods) when the bag changes, and the sheet (`STATS`) when the kamas change.
- A zero quantity is not a valid line of the table.

### 4.1 Pending items

- **Bank and shop opened by an answer**: there is no action for them in the table. The generator must write `X` for these
  answers.
- **Taking an item you do not have in the quantity**: the game, as far as observed, takes what there is, and sends the
  message with the requested quantity. The server follows this; to be confirmed in the official game.
- **Actions of other types** (luck, mount, combat, morph and the others): not read. The table refuses the line with the
  number, as it already does with any line it does not understand.

## 5. NPC action menu and shop

### 5.1 Action menu

Outside a fight, clicking the cell of an NPC that only talks asks for the conversation (the character does not move).
If the NPC offers more actions (`npc` language: 1 buy/sell, 2 trade, 3 talk, 5 sell, 6 buy...), a menu opens beside it,
with one line per action. Clicking an implemented action asks the server; clicking anywhere else closes the menu. Menu
actions not yet done (exchange, pets, mount) appear grayed out.

### 5.2 Shop messages

| Message | Direction | What it says |
|---|---|---|
| `ER0\|<ator>` | client | open the NPC's shop for this actor number (exchange type 0) |
| `ECK0\|<ator>` | server | the shop opened |
| `ERE<motivo>` | server | did not open |
| `EL<oferta>\|...` | server | what the NPC sells |
| `EB<modelo>\|<quantidade>` | client | buy |
| `EBK` / `EBE` | server | bought / did not buy |
| `ES<item>\|<quantidade>` | client | sell an item from the bag |
| `ESK` / `ESE` | server | sold / did not sell |
| `EV` | client and server | leave the shop / the shop closed |

### 5.3 Offers, buying and selling

- An offer is `modelo;efeitos;moeda;preço;;`: the item model, the effects it comes with, the item that serves as currency
  (empty = kamas), and the price of one.
- Buying: the server checks the money and the load. If accepted, it sends the item (`OAKO` or `OQ`), the new sheet (`As`),
  and `EBK`.
- Selling: the server pays a fraction of the model's price (a tenth on the reference server), and sends `OR` or `OQ`, `As`,
  `Ow`, and `ESK`. The sale price does not come in the message.
- `EL` is also used by other exchanges (bank, chest, mount), with lists in another format. Only a list made of offers is
  read as a shop.

### 5.4 Shop window

- With the real package, the shop is drawn by the `UI_NpcShop` template. Without the template, the reserve panel is drawn
  instead: first the offers ("nome: preço", column "Comprar"), then the bag (column "Vender"), one unit per click.
- Template layout: on the left what the NPC sells, on the right the bag. Each side is an item list viewer. The rows are
  drawn inside the viewer's box: icon, name and, on the right, the price (shop) or the quantity (bag). Row of 20 points.
- Clicking a row chooses the item (the row is highlighted). Only one item is chosen, on one side or the other.
- In the middle, the viewer of the chosen item: name, level, type, figure, description and, for a shop item, the price.
  With no item chosen, the viewer does not appear.
- Shop item chosen: "Comprar" appears, with the arrow to the bag. Bag item chosen: "Vender" appears, with the arrow to the
  shop. Each click on the button buys or sells one unit.
- Below the bag, the character's kamas. The close button notifies the server (`EV`).
- The shop opens when the server sends `ECK0`, and closes on `EV`. The "x" sends `EV`.

## 6. To check and to do

- The balloon is drawn by its own code, with the colors of the template's style. The reference assembles the speech and the
  answers in a separate component, and resizes the window. Line breaking here is by number of characters; there, by width.
- The NPC's large illustration beside the balloon (from the illustrations; not yet converted).
- In the shop window: quantity to buy or sell at once; filters by type (drawn, without effect); the item's effects and
  conditions in the viewer; NPC portrait; load bar; sale price.
- Quests, player-to-player trades, bank and professions: next parts of this area.
- Checked by tests against the test server: a dialogue with two speeches, and a shop with two offers (purchase, refusal,
  sale). Not checked against the real server.

## 7. Teleport by answer

The action `T<mapa>,<célula>` takes the character to another map (§4).

### 7.1 What happens

1. The dialogue ends first: `DV` goes out, as in every answer that does not show another question.
2. The character changes map as on a map exit. Whoever stays on the origin map is notified of the exit (`GM|-`), and the
   character receives the destination map (`GDM`, with the map's date and key). The client asks for the content (`GI`),
   which places it at the answer's cell.
3. The answer's cell becomes the character's place, in memory and in the file, as the arrival cell of an exit.

### 7.2 When it does not change map

- The character is in a fight: the game does not change map in the middle of it.
- The map does not exist in the map data.
- The cell does not exist on the map. When the server has the map's grid, the cell must be on it. Without the grid, only a
  cell of number zero or more is accepted.

In any case, the dialogue ends (`DV`), and the character stays where it was.

### 7.3 Pending items

- **Teleport action packet**: the reference sends an end-of-action packet (`GA2`) when teleporting. The server does not
  have this packet, and the walking exit does not send it either. Not ported. If the client needs it, confirm in the
  official game.
- **Order of `DV` and the map**: the `DV` goes out before the `GDM`. The reference does not make the order clear at this
  point. The server closes the dialogue before loading the map. Confirm in the official game.
- **Prison**: the reference refuses the change to whoever is imprisoned, except from a special cell. The server has no
  prison state, so the check is left out.
- **Teleport with the grid absent**: without the map's grid, any cell of number zero or more is accepted. The game refuses
  a cell that the map does not have. The check waits until the grid is on all maps.
- **Community**: the community was not consulted for the teleport. The rule follows the reference.
