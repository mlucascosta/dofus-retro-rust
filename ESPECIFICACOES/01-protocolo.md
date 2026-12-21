# 01 — Network protocol (login and game)

Specification in our own words, put together by observing the traffic (the author's fake Python client,
movement probe) and by directed reading of the emulator server. No code excerpt was copied.
Implementation: `crates/retro-protocol`.

## 1. Transport

- TCP, text. Login on port 450, game on 5555 (the ones of the construction site).
- **Server → client:** each packet is a UTF-8 text terminated by the zero byte.
- **Client → server:** each packet ends with the zero byte and contains one or more lines, each one terminated
  by `\n`. Each line is a message. The original client sends account and password together, in two lines of the same packet.
- The reader must accept a packet split at any byte (including in the middle of a multi-byte character) and
  several packets in one `read`. Text that is not valid UTF-8 does not drop the connection.
- The message identifier has no fixed size (`HC`, `AlK`, `GDM`). The same pair of letters has a different meaning
  in each direction (`AL` from the client asks for the list; `ALK` from the server is the list).

## 2. Alphabet

64 symbols, in this order: `a`–`z` (0–25), `A`–`Z` (26–51), `0`–`9` (52–61), `-` (62), `_` (63).
Used in the password cipher, in the cell and direction codes and in the text of map cells.

## 3. Password cipher

The login sends `HC` + key (32 symbols in the emulator). For the password character at position *i*, with code *c*, and the key
character at the same position, with code *k*, two symbols come out: the one at index `(c div 16 + k) mod 64` and the one at index
`(c mod 16 + k) mod 64`. The result takes the prefix `#1`. The key must be at least as long as the password.

## 4. Entry sequence

Arrows: `→` the client sends, `←` the server sends. In square brackets, messages that may come in the middle and must be tolerated.

| # | Where | Message | Meaning |
|---|---|---|---|
| 1 | login | ← `HC<chave>` | password key |
| 2 | login | → `1.39.8` | version (line without prefix) |
| 3 | login | → `<conta>` and `#1<senha cifrada>` | two lines without prefix, in one packet |
| 4 | login | → `Af` | asks for the queue |
| 5 | login | ← [`Af<pos>|...`, `Ad<apelido>`, `Ac<comunidade>`, `AH<servidores>`] `AlK<0|1>` [`AQ<pergunta>`] | account accepted; 1 = moderator |
| 5' | login | ← `AlE<motivo>[detalhe]` | refusal: `f` wrong data, `v` version, `b` banned, `d` already connected, `k` ban with a deadline, `r` missing nickname |
| 6 | login | → `Ax` ; ← `AxK<assinatura>|<servidor>,<personagens>|...` | servers where the account has a character |
| 7 | login | → `AX<servidor>` ; ← `AYK<host>:<porta>;<bilhete>` | where the game is and the ticket |
| 7' | login | ← `AXE<motivo>` | `d` unavailable (right after the game starts it takes seconds to announce itself: try again), `f` full, `r` no permission |
| 8 | game | ← `HG` | greeting on connecting |
| 9 | game | → `AT<bilhete>` ; ← `ATK<x>` or `ATE` | entry by the ticket |
| 10 | game | → `AV` ; ← `AV<n>` | regional version |
| 11 | game | → `AL` ; ← `ALK<assinatura>|<n>|<personagem>|...` | list |
| 12 | game | → `AA<nome>|<classe>|<sexo>|<cor1>|<cor2>|<cor3>` ; ← `AAK` and again `ALK...`, or `AAE<motivo>` | creation; reason `a` name exists, `f` account full, `F` failure |
| 13 | game | → `AS<id>` ; ← `ASK|...` or `ASE` | choice |
| 14 | game | → `GC1` ; ← `GCK|1|<nome>` ... `GDM|<mapa>|<data>|<chave>` | creates the game and sends entry to the map |
| 15 | game | → `GI` ; ← [`GM|...`, `GDF|...`, ...] `GDK` | map content; `GDK` closes |

Between step 7 and 8 the original client waits a little: the login tells the game about the account through another channel.

## 5. Formats

- **Character list (`ALK`)**: `ALK<assinatura em ms>|<quantidade>` and, for each character,
  `|id;nome;nível;figura;cor1;cor2;cor3;equipamento;vendedor;servidor;morto[;mortes]`. Colors in **hexadecimal**
  lowercase, `-1` = none. Equipment is a list separated by commas (appearance).
- **Creation (`AA`)**: colors in **decimal**, `-1` = none. Sex 0 or 1. The Dofus server accepts class 1 to 12
  (the author's construction site extended it to 20).
- **Chosen (`ASK`)**: `ASK|id|nome|nível|classe|sexo|figura|cor1|cor2|cor3|inventário` (colors in hexadecimal;
  class -1 when transformed; inventory is a list separated by `;`).
- **Server states (`AH`)**: items `id;estado;completude;pode_entrar` separated by `|`.
- **Map (`GDM`)**: map number, timestamp (part of the map file name in the client) and the file's decryption key
  (see `03-mapa.md`).

## 6. Movement

- Cell in two symbols: `alfabeto[célula div 64]` + `alfabeto[célula mod 64]`.
- Direction in one symbol, `a` to `h` (0 to 7).
- Path: three-symbol steps (direction + cell).
- → `GA001<caminho>`: asks to walk (action 1, movement). The path may have a single step (direction and destination).
- ← `GA<n>;1;<ator>;<caminho>`: the server confirms to everyone on the map; `<n>` is the action number (0 in the first);
  the first step of the path is the starting cell (`a` + current cell).
- ← `GA;0`: request refused (invalid cell, character busy...).
- → `GKK<n>`: the client tells that the animation has ended; only then does the server actually move the character and,
  if the cell has an action (map change), sends `GDM|...` for the new map; the client replies `GI` again.
- → `GKE<n>|<célula>`: the movement was interrupted at the cell.
- Other `GA` (fight: `GAS`, `GAF`, types 2, 300, 900...) stay as raw text until specified.

## 7. Unknown messages

Every message that is not here is kept whole, as text, and does not interrupt the conversation. A message with a known prefix
and content outside the format is a read error, which whoever reads it may turn into raw text.

## 8. What remains to be specified (suggested order)

Content of `GM` (actors on the map), `GDF` (object states), `As` (attributes), `Ow`, `SL` (spells), `BN`/`Im`
(information), chat (`cM`/`BM`), entire fight (`GJ`, `GP`, `Gt`, `GTS`/`GTF`, `GA` of spell), trades (`E...`),
dialog (`D...`). See `PORTE.md`.
