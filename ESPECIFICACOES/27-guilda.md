# 27 — Guilda (mundo e social, quinta parte)

A guilda do personagem: o que ela é, quem está nela, entrar e sair. Escrito a partir do comportamento do servidor de
referência. Mensagens em `retro-protocol` (`inventory::GuildMember`), estado em `retro_game::state` (`guild`,
`guild_invite`), painel em `retro_game::character` (`guild_rows`).

## 1. Mensagens

| Mensagem | Sentido | O que diz |
|---|---|---|
| `gS<nome>\|<brasão>\|<direitos>` | servidor | o personagem está nessa guilda (ao entrar no jogo e ao entrar na guilda); o brasão são quatro campos (fundo, cor, símbolo, cor) |
| `gIG` / `gIM` | cliente | pede a guilda em geral / os membros |
| `gIG<válida>\|<nível>\|<piso>\|<experiência>\|<teto>` | servidor | a guilda em geral (`válida`: tem membros bastantes) |
| `gIM+<membro>\|...` | servidor | os membros |
| `gJR<nome>` | cliente | convida o jogador com esse nome de personagem |
| `gJR<nome>` | servidor | o convite foi enviado (para quem convidou) |
| `gJr<quem convida>\|<nome dele>\|<guilda>` | servidor | alguém convida o personagem |
| `gJK<quem convidou>` / `gJE<quem convidou>` | cliente | aceita / recusa |
| `gJKa<nome>` / `gJKj` | servidor | esse jogador entrou / o personagem entrou |
| `gJE<motivo>` | servidor | o convite falhou: `u` não encontrado, `a` já tem guilda, `o` ocupado, `d` sem direito, `c` recusado |
| `gK<nome>` | cliente | tira esse membro; com o próprio nome, sai da guilda |
| `gKK<quem fez>\|<quem saiu>` | servidor | um membro saiu |
| `gKE<motivo>` | servidor | ninguém saiu |

Um membro é `id;nome;nível;figura;cargo;experiência dada;parte dada;direitos;conectado;alinhamento;horas desde a
última conexão`. O cargo 1 é o líder.

- Outras partes da guilda vêm por `gI` com outras letras (coletores, cercados, casas) e não estão lidas.
- Os direitos são um número com um bit por permissão (convidar, expulsar, mudar cargos...); o cliente oferece a ação e
  o servidor recusa quando falta o direito.

## 2. Na tela

- A janela abre pelo botão da guilda na barra e pede a guilda em geral e os membros. Painel de reserva: nome, nível e
  experiência dentro do nível; depois cada membro com nível, cargo e se está desconectado. A própria linha tem
  "sair"; as outras, "expulsar".
- Quem está numa guilda tem "convidar para a guilda" no menu de outro jogador.
- Um convite recebido abre o painel com "aceitar" e "recusar".

## 3. A conferir e a fazer

- Criar guilda (com o brasão), mudar cargo, direitos e parte da experiência de um membro, os nomes dos cargos.
- Brasão desenhado, coletores, cercados e casas da guilda, conversa da guilda.
- A janela pelo molde `UI_Guild`.
- Provado contra o servidor falso (uma guilda de dois, um vizinho que aceita na hora); contra o the reference, não.
