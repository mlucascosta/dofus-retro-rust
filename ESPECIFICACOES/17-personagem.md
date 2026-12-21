# 17 — Character: attributes, spells and items (C18)

What the character has, how the server counts it and how the player changes it. Written from the behavior of the real server and from the screens of the original program; the messages are in `retro-protocol` (`inventory`, `client`, `server`),
the state in `retro_game::state` and the windows in `retro_game::character` and `windows`.

## 1. Attributes

The sheet arrives in `As` (groups separated by `|`, see `11-mensagens-de-mapa.md`): experience (current, level floor,
next floor), kamas, capital points, spell points, life, energy, initiative, prospection, action points and
movement points and, from group 11 on, the six base attributes in the order of their numbers: strength (10), vitality (11),
wisdom (12), luck (13), agility (14), intelligence (15). Each attribute comes in parts: base, equipment, gifts,
effects.

- **Spending a point**: the client sends `AB<número do atributo>`. The server decides the cost (it depends on the class and on how much
  the attribute already has) and, if the capital covers it, answers with a new `As`. There is no refusal reply: without capital,
  nothing comes back.
- The client only offers the "+" when there is capital; what changed is always what the next `As` says.

## 2. Spells

The list arrives in `SL` (`id~nível~posição;...`). The position is the place on the spell bar, in hexadecimal; empty or high
when the spell is not on the bar.

- **Levelling up**: `SB<feitiço>`. Accepted: `SUK<feitiço>~<nível novo>` and a new `As` (the spell points dropped). Refused: `SUE`.
  A spell has six levels; going up from level *n* costs *n* points.
- **Changing place on the bar**: `SM<feitiço>|<posição>` (−1 removes it from the bar). The server answers with the same `SM`;
  the place now belongs to that spell and whoever was in it leaves the bar.

## 3. Items

An item is `id~modelo~quantidade~posição~efeitos`, the four numbers in hexadecimal; the position is empty when the item
is in the bag. The effects stay as they came. The whole list comes with the chosen character (`ASK`, items separated by
`;`).

Equipment positions: 0 amulet, 1 weapon, 2 left ring, 3 belt, 4 right ring, 5 boots, 6 hat, 7 cape,
8 familiar, 9 to 14 trophies, 15 shield. Above that are states the server gives (mount, blessings, curses), not
pieces the player wears.

| Message | Direction | What it says |
|---|---|---|
| `OAKO<item>;...` | server | items received |
| `OCO<item>;...` | server | items whose effects changed |
| `OR<id>` | server | the item left the character |
| `OQ<id>\|<quantidade>` | server | how many remain |
| `OM<id>\|<posição>` | server | the item is now in this position (in decimal; empty = back in the bag) |
| `OdE` | server | the item was not destroyed |
| `Ow<usado>\|<máximo>` | server | load |
| `OM<id>\|<posição>[\|<quantidade>]` | client | wear at the position, or −1 to remove |
| `Od<id>\|<quantidade>` | client | destroy that quantity |
| `OU<id>` | client | use the item on itself |

Server rules that the client respects: a worn item is not destroyed (take it off first); in a fight none of this applies;
wearing into an occupied position returns whoever was there to the bag (the server warns each one with its `OM`). After wearing,
removing, using or destroying, the server sends new `As` and `Ow`.

**Where each item type is worn** (the type is that of the `items` language): 1 amulet; 2 to 8 and 19 to 22 weapon;
9 ring (the left one if free, otherwise the right); 10 belt; 11 boots; 16 hat; 17 and 81 cape; 18 familiar;
23 trophy (the first free place); 82 shield. What is not equipment is "use".

## 4. Windows

The windows open from the buttons on the game bar. Each one is drawn by its package template when its roles are in
`ui_roles::WINDOWS`; otherwise the reserve panel applies (one line per entry and two action columns on the right).

- **Attributes** (`UI_StatsJob`, done by the template): name, level, energy and experience as a bar, life, action and
  movement points, initiative, prospection, the six attributes (the base and, in parentheses, what equipment and effects add),
  the capital and a "+" per attribute, which only appears with capital. The crafts panel on the left starts hidden.
- **Spells** (`UI_Spells`, done by the template): the spell points and one line per spell, drawn by the list's line template
  (`SpellsItem`): icon, name, level, action-point cost, range, how many points are missing to level up
  and a "+", which only appears when the points cover the cost and the spell is not at level 6. Clicking a line chooses the spell;
  with a spell chosen, clicking a place on the spell bar asks to put it there (`SM`). The side views
  (spell details, levelling up in steps) and the filter by type start hidden and are not done.
- **Inventory** (`UI_Inventory`, done by the template): each worn item in the space of its position (`_ctr0` to `_ctr15`),
  the bag in a grid of four columns with the icon (`itens/<tipo>/<gráfico>`) and the quantity, kamas and the load bar.
  Clicking a bag item selects it (highlight frame and name below); clicking again wears it, or uses it when it is not equipment.
  Clicking an equipment space returns the item to the bag. The reserve panel (no template) has the same
  actions in columns, plus "Destruir" with two clicks. The character preview, the live item panel,
  the item details and the mount space start hidden; the type filters are drawn and do not filter yet.

## 5. To check and to do

- The cost of each attribute point (table per class) is not shown.
- Inventory: the number of grid columns (4) and the colors of the item space are read from the template, to be checked; the grid
  does not scroll; destroying and dropping via the template are missing, as are the item details and effects, the filters and the character preview.
- The spell list does not scroll (the first lines fit) and removing a spell from the bar has no gesture.
- Dropping an item on the ground, feeding, sets, item effects in full.
- Everything was proven against the fake server; against the real server, not.
