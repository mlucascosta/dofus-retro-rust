# 11 — Map messages and movement

Implementation: `retro_protocol::map` and `retro_protocol::server` (types), `headless_client` (steps),
`headless_client::fake_server` (synthetic world). Source: the behavior of the real server, observed; nothing copied.

## Tolerant reading rule

Each item keeps the fields as they came; the typed fields are read from them by methods. Thus `escrever(ler(x)) == x`
even with fields that this client does not understand, and an unreadable field becomes "none" without bringing down the message. A list
item that cannot be read stays raw (`ActorChange::Raw`); a message that cannot be read becomes `Unknown`
(`read_or_raw`).

## Actors: `GM|<item>|<item>...`

Item: `+<fields>` enters, `~<fields>` changes, `-<id>` leaves. Fields separated by `;`:

| Index | Field |
|---|---|
| 0 | cell |
| 1 | direction (0 to 7) |
| 2 | bonus (group of monsters' stars; 0 on the others) |
| 3 | actor id (negative for non-playable and monsters) |
| 4 | name (character), model (non-playable) or monster numbers separated by commas (group) |
| 5 | type: class (> 0, character; may come as `classe,título`), -1 / -2 fighter, -3 group of monsters, -4 non-playable, -5 seller, other negatives (collector, prism, mount in an enclosure...) |
| 6 | figure with scale: `figura^escala` or `figura^largura x altura` (percent); several separated by commas (group of monsters; mascot that follows the character) |

After index 6, by type:

- **character**: 7 sex; 8 alignment (`alinhamento,0,grau,nível+id[,1]`); 9 to 11 colors (hexadecimal, `-1` =
  none); 12 accessories (`arma,chapéu,capa,mascote,escudo`, item numbers in hexadecimal; a live item carries
  `número~tipo~aparência`); 13 aura (0, 1 or 2); 14 emote; 15 emote time; 16 and 17 guild (name, crest) or
  empty; 18 speed/restriction; 19 mount (mount colors; empty on foot); 20 dead; 21 empty (the item ends
  with `;`).
- **non-playable**: 7 sex; 8 to 10 colors; 11 accessories; 12 extra clip; 13 own illustration.
- **seller**: 7 to 9 colors; 10 accessories; then, shop fields.
- **group of monsters**: 7 levels (commas); then, per monster, `cores` and `0,0,0,0`.

## Objects: `GDF`, `GDO`

- `GDF|<célula;estado;interativo>|...`: state (frame) of the interactive object of the cell; `interativo` is 1 or 0 and may be
  missing.
- `GDO+<célula;item;extra>` object placed on the ground; `GDO-<célula>` removed.
- `fC<n>`: number of fights on the map.

## Character: `As`, `Ow`, `SL`

- `As<grupo>|<grupo>|...`, groups with numbers separated by commas: 0 experience (current, minimum of the level, minimum of the
  next); 1 kamas; 2 capital; 3 spell points; 4 alignment (`a~a,nível,grau,honra,desonra,asas`); 5 life
  (current, maximum); 6 energy (current, maximum); 7 initiative; 8 prospecting; 9 AP and 10 MP (base, equipment, gifts,
  effects, total); 11 to 16 strength, vitality, wisdom, luck, agility, intelligence (base, equipment, gifts,
  effects); then range, summons, damage, heals, criticals, dodges and resistances, which stay as they came.
- `Ow<usados>|<máximo>`: load.
- `SL<id~nível~posição>;...`: spells; position in hexadecimal, 1 to 30 = on the bar, other number = off the bar.
  (`SLo+`/`SLo-` are another message and stay unknown.)

## Information and chat

- `Im<código>[;<parâmetros>]`: text of the language by code (the first digit is the type); parameters separated by
  `~`.
- `cMK<canal>|<id>|<nome>|<texto>[|<extra>...]`: chat; empty channel = map.
- Client: `BM<canal>|<texto>|` (channel `*` = map).

## Movement and map change (what the real server does)

1. The client sends `GA001<caminho>`: only the segments (direction + cell at the end of each straight segment), without the
   starting cell.
2. The server checks (see `12-caminho-e-visao.md`). Destination that cannot be walked: `GA;0`. Valid or cut path: it sends
   to everyone on the map `GA<ação>;1;<id>;a<célula de partida><caminho>` (the first "step" is direction 0 with the
   starting cell). Invalid path: the same notice, with a segment that does not leave the spot.
3. The client animates and, on finishing, sends `GKK<ação>` (or `GKE<ação>|<célula>` if it stopped earlier).
4. If the final cell has a map-exit (end-of-movement) action, the server removes the actor (`GM|-<id>`) and sends
   `GDM|<mapa>|<data>|<chave>`; the client loads the map and asks for `GI`; the server replies with `GM`, `GDF`, `fC`, `GDK`.

The fake server (`fake_server`) does exactly this in the synthetic world (three maps, east and west exits), with the
checking rule of `retro_game::pathfinding::check`.

## Verification

- Round trip of each message with synthetic samples (`retro-protocol/tests/map.rs`), extra fields preserved.
- Real capture: `DOFUS_RETRO_CAPTURA=<arquivo>` (one message per line, as the probe prints). **Not yet run against the real server.**
- `headless-client --walk <célula>` walks 1001 → 1002 → 1001 on the fake server (`tests/walk.rs`). Against the real
  server: `--pack <pacote> --walk <célula de saída de 6825>`, not yet run.
