# 21 — Bank (C20, fifth part)

The account vault: items and kamas stored outside the character, shared by all the characters of the account. Written from
the behaviour of the real server. Messages in `retro-protocol`, state in `retro_game::state` (`bank`),
panel in `retro_game::character` (`bank_rows`).

## 1. Messages

The bank is an exchange of type 5 and uses the same client messages as the exchange between players.

| Message | Direction | What it says |
|---|---|---|
| `ECK5` | server | the bank opened |
| `EL O<item>;O<item>;...G<kamas>` | server | what the bank stores (no spaces; each item as in the inventory, preceded by `O`; the `G` part disappears when there are no kamas) |
| `EMO+<item>\|<quantidade>` | client | stores this quantity of an item from the bag |
| `EMO-<item>\|<quantidade>` | client | withdraws this quantity of an item from the bank |
| `EMG<kamas>` | client | positive stores kamas, negative withdraws |
| `EsKO+<item>\|<total>\|<modelo>\|<efeitos>` | server | the bank item now has this total |
| `EsKO-<item>` | server | the item left the bank |
| `EsKG<kamas>` | server | the kamas the bank now stores |
| `EV` | client and server | leave / the bank closed |

- The server is the one that opens it: through the answer of a dialog with the banker, or through an object on the map. Opening may cost
  kamas (the server deducts them and warns with an information message).
- Storing and withdrawing also change the bag: the server sends `OR`, `OQ` or `OAKO`, and the new sheet (`As`) when the
  kamas change. Equal items stack in the bank and in the bag; so the item number in the bank may not be the one in the bag.
- The server never moves more than there is: kamas and quantities are cut to what exists.
- The `EL` list of an empty bank comes with nothing after `EL`.

## 2. On screen

The panel opens on `ECK5` and closes on `EV`. For now it is the reserve panel: the bank's kamas ("+10" stores, "−10"
withdraws), each item in the bag ("guardar"), a separator line, and each item in the bank ("retirar"), one unit per
click. The "x" leaves the bank.

## 2b. The bank through the package's template

With the real package the bank is drawn by the template `UI_Storage` (the reserve panel stays for a package without the template):

- On the left what the bank stores, on the right the bag, each side in an item grid of four columns with the
  quantity in the corner of the slot, and the kamas below each grid.
- The first click on a slot chooses the item (the slot gets the chosen frame); the second click on the same item
  moves one unit to the other side (`EMO-` withdraws from the bank, `EMO+` stores). Only one item stays chosen. A click on an
  empty slot cancels the choice.
- In the middle, the display of the chosen item (name, level, type, figure, description); without a chosen item it does not appear.
- Clicking the bag's kamas stores 10; the bank's kamas, withdraws 10.
- The close button notifies the server (`EV`). The mounts' load does not appear.

## 3. To check and to do

- In the template: drag between the grids, filters by type (drawn, no effect), a field to type kamas and
  quantity.
- Free quantity; house and guild chests (same family of messages, other exchange types).
- Proven against the fake server (a banker whose dialog opens the vault); against the real server, not.

## 4. Server (port S12)

Game rules that the server follows. The bank belongs to the account: the kamas stay in the `bank` table and the items in the `item` table, under
a special owner `@<conta>` (no character has this name; the object numbers stay unique in the world).
Since 27/11 all of this lives in the embedded database (spec 49, `--store`); before, it was text (`banco.txt` and the
inventories file). Each bank action is a write transaction (spec 49, §2), and an account without a row has an empty bank.

### 4.1 Opening

- Only the banker opens it: the NPC models 100, 520, 522, 691 and 692. Answer 259 to the banker's question opens the
  vault. The banker's first question takes the price as its only parameter (when the dialog table does not bring one).
- The price is the number of different items (rows) the bank stores, one kama per row; an empty bank opens for free.
- Order: `DV` (the dialog closes), then the deduction, then `ECK5` and `EL` with the contents. The deduction: if the character has
  the price, it leaves the bag (`As`, `Im020;<preço>`); otherwise, if the bank has the kamas, it leaves the bank (no message); otherwise, if
  bag plus bank cover it, the bag goes to zero, the bank keeps the rest (`As`, `Im020;<kamas que a bolsa tinha>`); otherwise
  `M110|<preço>` and the bank does not open.
- It does not open during a fight, in a shop, in an exchange or in a workshop; an already open bank also refuses (no answer).

### 4.2 Storing and withdrawing

- `EMG<n>`: positive stores, negative withdraws; zero does nothing; the value is cut to what there is in the bag (or in the bank).
  Answer: `As` and `EsKG<kamas do banco>`.
- `EMO+<item>|<n>`: only an item from the bag that is not worn; zero quantity or a foreign item does nothing; `n` greater
  than the stack stores the whole stack. If the bank already has an item of the same model and same effects, the quantity adds to it;
  otherwise the item enters with the same number (whole stack) or as a new object (part of the stack). Answer: `EsKO+` with the
  total of the item in the bank, then `OR` (the whole stack left the bag) or `OQ` (part was left), then the weight (`Ow`).
- `EMO-<item>|<n>`: the item must be in the bank; `n` greater than the stack withdraws everything. If the bag has an item of the same model
  and effects, it adds to it (`OQ` with the new total); otherwise it enters with the same number (everything, `OAKO`) or as a new object (part,
  `OAKO`). Then `EsKO-` (everything left) or `EsKO+` with what remained, and the weight.
- `EV`: leaves the bank, answer `EV`.

### 4.3 Pending

- Someone with dishonour does not open the bank (`Im183` in the game): the character here does not yet have dishonour.
- The owner recorded on character objects (an item "bound" to the owner) is not checked when withdrawing.
- The price as a parameter of the question depends on the dialog table bringing the banker's question; answer 259
  does not need an `R` row in the table.
- There is still no opening through a map object or a chat command; the game also opens the bank through them.
