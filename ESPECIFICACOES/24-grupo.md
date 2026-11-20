# 24 — Grupo (mundo e social, segunda parte)

Jogadores que andam e lutam juntos. Escrito a partir do comportamento do servidor de referência. Mensagens em
`retro-protocol` (`inventory::PartyMember`), estado em `retro_game::state` (`party`, `party_invite`), painel em
`retro_game::character` (`party_rows`).

## 1. Mensagens

| Mensagem | Sentido | O que diz |
|---|---|---|
| `PI<nome>` | cliente | convida o jogador com esse nome de personagem |
| `PIK<quem convidou>\|<quem foi convidado>` | servidor | há um convite aberto (os dois recebem) |
| `PIE<motivo>` | servidor | o convite não foi feito: `n` não encontrado, `a` já está em grupo, `f` grupo cheio |
| `PA` | cliente | aceita o convite |
| `PR` | cliente | recusa o convite (quem convidou cancela com a mesma mensagem) |
| `PR` | servidor | o convite fechou sem grupo |
| `PCK<nome do líder>` | servidor | o personagem está num grupo |
| `PL<membro>` | servidor | quem lidera |
| `PM+<membro>\|...` | servidor | entraram (na criação vêm todos) |
| `PM~<membro>\|...` | servidor | os números de um membro mudaram (vida, nível) |
| `PM-<membro>` | servidor | saiu |
| `PV` | cliente | sai do grupo |
| `PV<membro>` | cliente | tira esse membro (só o líder) |
| `PV[<quem>]` | servidor | o personagem está fora do grupo (com número: foi tirado por esse membro) |

Um membro é `id;nome;figura;cor;cor;cor;itens;vida,máximo;nível;iniciativa;prospecção;lado`.

- O grupo tem um líder; se ele sai, o servidor escolhe outro e manda `PL`.
- Um grupo de um só é desfeito pelo servidor (`PV` para quem sobrou).
- Seguir um membro (`PF`, `PG`) e localizar o grupo (`PW`) não estão feitos.

## 2. Na tela

- Convidar: pelo menu de outro jogador no mapa ("convidar para o grupo"). Recusa do servidor vira aviso.
- O painel abre com o convite: quem foi convidado vê "aceitar" e "recusar"; quem convidou espera e pode cancelar.
- Com o grupo feito, o painel lista cada membro (nível, vida, e a marca de líder); o líder tem "expulsar" nos outros;
  a última linha sai do grupo. O painel fecha ao sair ou quando o convite é recusado.

## 3. A conferir e a fazer

- O original mostra o grupo como retratos na lateral da tela, não numa janela; aqui é o painel de reserva, que só
  reabre com um novo convite.
- Seguir e localizar membros; conversa do grupo; a luta em grupo.
- Provado contra o servidor falso (um vizinho que aceita na hora); com dois clientes contra o the reference, não.
