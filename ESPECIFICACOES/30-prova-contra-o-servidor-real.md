# 30 — Proof against the real server

The windowless client (`headless-client`) does over the network what the game does and reports, step by step, what passed. Against the
fake server it runs in the tests; against the real server, only on the local workbench (127.0.0.1), by hand.

## 1. What the proof does

1. Login: version, account, encrypted password, queue, server list, server choice (trying again while the game has not
   announced itself at login).
2. Game: entry with the ticket, character list, creation if the name does not exist, choice, game creation, map,
   map contents and, with the client folder, decryption of the map file with the received key.
3. Walk (`--walk`): asks for the path, waits for the notice, announces the end of the action (`GKK`) and follows the map change. A step
   whose destination is the cell itself is skipped: the real server drops the connection with an empty path.
4. Fight (`--fight`): walks up to a group of monsters on the map, or follows the fight that started on the walk (a cell with
   a script, an aggressive group); becomes ready (`GR1`) and, on each of its turns, fights: while it has AP, it casts the
   character's first spell that reaches the nearest living enemy (range, line and sight by the rules of the game's fight
   state, with the levels from the package language); when none reaches, it walks with the MP to the reachable cell nearest to it;
   when there is nothing left to do, it passes the turn (`Gt`). It confirms the movements and actions (`GKK`) until the end
   (`GE`) or the maximum time (`--fight-time`, default 240 s), and reports how many spells it cast, how many times it walked, whether it
   won (all enemies dead), how much life the enemies lost and how much it was left with.
5. At the end, the messages the client did not understand: the first letters, how many came, and the first one as it came.

## 2. What has already passed against the real server (23/11/2026)

Everything from steps 1 to 4, including two whole fights in Incarnam (map 10277): the fight starts when walking from 324 to 317,
the level 1 character spends 18 turns and loses; the server returns it to the starting point (map 10294).

Messages that arrived and that the client now reads: the emote list with the mask as a signed number
(`eL-2147483648|0`), an empty `GDO` (no object on the ground), server notice (`cs`, goes to the chat without the HTML marks),
life regeneration (`ILS` interval, `ILF` life recovered), chat channels (`cC+`/`cC-`) and the policy text the server sends on connecting
(`<?xml ...`).

Then, the ones that were missing (all checked in a whole fight, with no unread message):

| Message | What it is | Where it goes |
|---|---|---|
| `AR<letras>` | account rights | only read |
| `FO+` / `FO-` | whether the player is alerted when a friend connects | only read |
| `Rx<n>` | part of the experience that goes to the mount | only read |
| `ZS<n>` | side of the alignment (0 neutral, 1 and 2 the two cities) | only read |
| `al|<subárea>;<lado>|…` | the side that dominates each conquerable subarea | only read |
| `am<subárea>|<lado>|<n>` | a subarea changed sides (dozens of them come) | only read |
| `GIE<efeito>;<lutador>;…` | lasting effect on a fighter (values, text, remaining turns, spell) | fight state |
| `Gd<desafio>;…` | fight challenge shown | fight state |
| `GdOK<desafio>` / `GdKO<desafio>` | challenge completed or lost | fight state |
| `Gf<lutador>|<casa>` | points to a fighter's cell (challenge target, clicked fighter) | only read |

## 3. To check and to do

- Show on screen the effects on the fighters and the challenges (today only stored), and use the side of the subareas on the
  world map.
- Against the real server (23/11), with `--fight-time 900`: the fight ended on the 6th turn; the level 1 character
  cast 5 spells, walked 2 times and took 30 life from the enemies, but died (0 of 48). The spells hit. Missing: a
  character that wins (higher level, or choosing the weakest target).
- Actually fighting (casting a spell, walking) instead of only passing the turn.
- On the workbench: the monster groups do not appear on the maps (their creation in the match is turned off on the server),
  and the login and the game listen on all interfaces, not only on 127.0.0.1.
