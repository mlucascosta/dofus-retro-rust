# 27 — Guild (world and social, fifth part)

The character's guild: what it is, who is in it, joining and leaving. Written from the behavior of the real server. Messages in `retro-protocol` (`inventory::GuildMember`), state in `retro_game::state` (`guild`,
`guild_invite`), panel in `retro_game::character` (`guild_rows`).

## 1. Messages

| Message | Direction | What it says |
|---|---|---|
| `gS<nome>\|<brasão>\|<direitos>` | server | the character is in this guild (on entering the game and on joining the guild); the crest is four fields (background, color, symbol, color) |
| `gIG` / `gIM` | client | asks for the guild in general / for the members |
| `gIG<válida>\|<nível>\|<piso>\|<experiência>\|<teto>` | server | the guild in general (`válida`: has enough members) |
| `gIM+<membro>\|...` | server | the members |
| `gJR<nome>` | client | invites the player with this character name |
| `gJR<nome>` | server | the invitation was sent (to the inviter) |
| `gJr<quem convida>\|<nome dele>\|<guilda>` | server | someone invites the character |
| `gJK<quem convidou>` / `gJE<quem convidou>` | client | accepts / declines |
| `gJKa<nome>` / `gJKj` | server | this player joined / the character joined |
| `gJE<motivo>` | server | the invitation failed: `u` not found, `a` already has a guild, `o` busy, `d` no right, `c` declined |
| `gK<nome>` | client | removes this member; with its own name, leaves the guild |
| `gKK<quem fez>\|<quem saiu>` | server | a member left |
| `gKE<motivo>` | server | nobody left |

A member is `id;nome;nível;figura;cargo;experiência dada;parte dada;direitos;conectado;alinhamento;horas desde a
última conexão`. Rank 1 is the leader.

- Other parts of the guild come via `gI` with other letters (collectors, enclosures, houses) and are not read.
- The rights are a number with one bit per permission (invite, expel, change ranks...); the client offers the action and
  the server refuses when the right is missing.

## 2. On screen

- The window opens from the guild button on the bar and asks for the guild in general and the members. Reserve panel: name, level and
  experience within the level; then each member with level, rank and whether it is disconnected. The player's own row has
  "sair" (leave); the others, "expulsar" (expel).
- Whoever is in a guild has "convidar para a guilda" in another player's menu.
- A received invitation opens the panel with "aceitar" and "recusar".

## 2b. The guild through the package template

With the real package, whoever is in a guild sees its book through the `UI_Guild` template; the invitation stays in the
reserve panel (the original uses its own box).

- At the top, the guild name, the level and the experience bar (from the experience of the level up to that of the next).
- The tabs Membros, Personalização, Coletores, Padoque and Casas, with the names from the language; only the members tab shows anything.
- The members in the content box, one per line: the name and, on the right, level, "líder" and "desconectado" when applicable. The
  upper box, in a key color that the original paints by code, is hidden; the lower one, in the same position,
  receives the lines.
- Clicking a line selects the member; the right end of the selected line becomes "Expulsar" (or "Sair", on my own
  row), and a click on it sends `gK<nome>`. Below, how many members there are and how many are connected.

## 3. To check and to do

- In the template: crest, member sheet with ranks and rights (the original opens `UI_GuildMemberInfos` when clicking the member;
  here the action sits at the end of the row), customization tabs, collectors, paddocks and houses.

- Create guild (with the crest), change a member's rank, rights and share of experience, the rank names.
- Drawn crest, collectors, enclosures and guild houses, guild chat.
- (done, members tab only) The window through the `UI_Guild` template.
- Proven against the fake server (a guild of two, a neighbor who accepts on the spot); against the real server, not.
