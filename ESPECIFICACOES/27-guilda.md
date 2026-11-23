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

## 2b. A guilda pelo molde do pacote

Com o pacote real, quem está numa guilda vê o livro dela pelo molde `UI_Guild`; o convite continua no painel de
reserva (o original usa uma caixa própria).

- No alto, o nome da guilda, o nível e a barra de experiência (da experiência do nível até a do próximo).
- As abas Membros, Personalização, Coletores, Padoque e Casas, com os nomes do idioma; só a de membros mostra algo.
- Os membros na caixa do conteúdo, um por linha: o nome e, à direita, nível, "líder" e "desconectado" quando for o
  caso. A caixa de cima, em cor-chave que o original pinta por código, fica escondida; a de baixo, na mesma posição,
  recebe as linhas.
- Clique numa linha escolhe o membro; a ponta direita da linha escolhida vira "Expulsar" (ou "Sair", na minha
  linha), e um clique nela manda `gK<nome>`. Embaixo, quantos membros há e quantos estão conectados.

## 3. A conferir e a fazer

- No molde: brasão, ficha do membro com cargos e direitos (o original abre `UI_GuildMemberInfos` ao clicar no membro;
  aqui a ação fica na ponta da linha), abas de personalização, coletores, padoques e casas.

- Criar guilda (com o brasão), mudar cargo, direitos e parte da experiência de um membro, os nomes dos cargos.
- Brasão desenhado, coletores, cercados e casas da guilda, conversa da guilda.
- (feito, só a aba de membros) A janela pelo molde `UI_Guild`.
- Provado contra o servidor falso (uma guilda de dois, um vizinho que aceita na hora); contra o the reference, não.
