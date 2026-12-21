# 20 — Trade between players (C20, fourth part)

Two players on the same map trade items and kamas. Written from the behaviour of the real server.
Messages in `retro-protocol` (`inventory::TradeItem`, `client`, `server`), state in `retro_game::state` (`trade`),
panel in `retro_game::character` (`trade_rows`).

## 1. Messages

| Message | Direction | What it says |
|---|---|---|
| `ER1\|<jogador>` | client | asks for a trade (type 1) with this player |
| `ERK<quem pediu>\|<a quem>\|1` | server | the request was made; both receive it |
| `ERE<motivo>` | server | the request could not be made (busy, far, absent) |
| `EA` | client | accepts the request |
| `EV` | client | declines the request or leaves the trade |
| `ECK1` | server | the trade opened (for both) |
| `EMO+<item>\|<quantidade>` / `EMO-<item>\|<quantidade>` | client | puts in or takes out this quantity of an item |
| `EMG<kamas>` | client | sets the kamas offered |
| `EMKO+<item>\|<total>` / `EMKO-<item>` | server | my side: the item now has this total in the trade / it left |
| `EmKO+<item>\|<total>\|<modelo>\|<efeitos>` / `EmKO-<item>` | server | the other side (the model comes, to know what it is) |
| `EMKG<kamas>` / `EmKG<kamas>` | server | kamas on my side / on the other's |
| `EK` | client | confirms the trade as it is (or undoes the confirmation) |
| `EK<0\|1><jogador>` | server | this player confirmed (1) or not (0) |
| `EVa` | server | the trade was made |
| `EV` | server | the trade ended without being made |

- The quantity in the server's messages is the **total** of the item in the trade, not what has just entered.
- Any change (item or kamas, from either side) undoes the confirmation of both: the server sends `EK0` for each one.
- With both confirmed, the server makes the trade: it takes and gives the items (`OR`, `OQ`, `OAKO`), sends the new sheet (`As`),
  the load (`Ow`) and `EVa`.
- The server does not let you offer more than you have, nor a worn item.

## 2. On screen

- Outside a fight, clicking the cell of another player opens a menu next to them; "Trocar" asks for the trade.
- The panel opens with the request: whoever received it sees "aceitar" and "recusar"; whoever asked waits (and can cancel).
- Once the trade is open (reserve panel): my kamas in the trade (each click adds 10; "zerar"), each item in the bag with
  how much of it is in the trade ("pôr" and "tirar", one per click), the other's offer (kamas and items), and the line for who
  is ready ("confirmar" or "desfazer", and "sair").
- The panel closes when the server ends the trade, whether made or not.

## 2b. The trade through the package's template

With the real package, the trade once open (`ECK1`) is drawn by the template `UI_Exchange`; while it is only requested, the
reserve panel shows the question (the original uses its own box):

- At the top left, the display of the chosen item. Below it, the other side's offer, in a grid, with their kamas;
  when they confirm, their grid gets a frame.
- At the top right, my bag (what has not yet been offered) and my kamas minus the offered ones. Below, my
  offer, in a grid, with the offered kamas.
- The first click on a slot chooses the item. The second click, in the bag, puts one unit into the offer (`EMO+`); in my
  offer, it takes one out (`EMO-`). The other side's offer is only looked at.
- Clicking my kamas puts 10 more into the offer (`EMK` with the total); clicking the offered kamas takes everything out (`EMK0`).
- The "Confirmar" button sends `EK`; after confirming, it shows "Desfazer". Closing leaves the trade (`EV`).

## 3. To check and to do

- In the template: the original's wait before being able to confirm, the blinking frame, the private-conversation button, the
  filters by type, how many columns the trade grids have (today four, like the other grids).
- Free quantity (today it is one unit per click and kamas in steps of 10).
- Other actions of the player menu (group, friend, challenge, private message).
- Proven against the fake server (a neighbour who accepts, offers and confirms); against the real server with two clients, not.
