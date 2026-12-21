# 24 — Group (world and social, second part)

Players who walk and fight together. Written from the behavior of the real server. Messages in
`retro-protocol` (`inventory::PartyMember`), state in `retro_game::state` (`party`, `party_invite`), panel in
`retro_game::character` (`party_rows`).

## 1. Messages

| Message | Direction | What it says |
|---|---|---|
| `PI<nome>` | client | invites the player with that character name |
| `PIK<quem convidou>\|<quem foi convidado>` | server | there is an open invitation (both receive it) |
| `PIE<motivo>` | server | the invitation was not made: `n` not found, `a` already in a group, `f` group full |
| `PA` | client | accepts the invitation |
| `PR` | client | declines the invitation (whoever invited cancels with the same message) |
| `PR` | server | the invitation closed without a group |
| `PCK<nome do líder>` | server | the character is in a group |
| `PL<membro>` | server | who leads |
| `PM+<membro>\|...` | server | joined (on creation all of them come) |
| `PM~<membro>\|...` | server | a member's numbers changed (life, level) |
| `PM-<membro>` | server | left |
| `PV` | client | leaves the group |
| `PV<membro>` | client | removes that member (leader only) |
| `PV[<quem>]` | server | the character is outside the group (with a number: removed by that member) |

A member is `id;nome;figura;cor;cor;cor;itens;vida,máximo;nível;iniciativa;prospecção;lado`.

- The group has a leader; if they leave, the server picks another and sends `PL`.
- A group of one is dissolved by the server (`PV` for whoever is left).
- Following a member (`PF`, `PG`) and locating the group (`PW`) are not done.

## 2. On screen

- Invite: from another player's menu on the map ("convidar para o grupo"). A refusal from the server becomes a notice.
- The panel opens with the invitation: whoever was invited sees "aceitar" and "recusar"; whoever invited waits and can cancel.
- With the group formed, the panel lists each member (level, life, and the leader mark); the leader has "expulsar" on the others;
  the last line leaves the group. The panel closes when leaving or when the invitation is declined.

## 3. To check and to do

- The original shows the group as portraits on the side of the screen, not in a window; here it is the reserve panel, which only
  reopens with a new invitation.
- Following and locating members; group chat; group fighting.
- Proven against the fake server (a neighbor who accepts right away); with two clients against the real server, not.
