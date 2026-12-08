# 23 — Amigos e inimigos (mundo e social, primeira parte)

As duas listas da conta. Escrito a partir do comportamento do servidor real. Mensagens em `retro-protocol`
(`inventory::FriendEntry`), estado em `retro_game::state` (`friends`, `enemies`), painel em `retro_game::character`
(`friend_rows`).

## 1. Mensagens

As duas listas usam as mesmas mensagens, com `F` para amigos e `i` para inimigos.

| Mensagem | Sentido | O que diz |
|---|---|---|
| `FL` / `iL` | cliente | pede a lista |
| `FL\|<entrada>\|...` / `iL\|...` | servidor | a lista (vazia: só as duas letras) |
| `FA%<nome>` / `iA%<nome>` | cliente | adiciona o jogador com esse nome de personagem |
| `FA*<apelido>` | cliente | adiciona pela conta (apelido) |
| `FAK<entrada>` / `iAK<entrada>` | servidor | adicionado |
| `FAE<motivo>` / `iAE<motivo>` | servidor | não adicionado: `f` não encontrado, `a` já está na lista, `y` é você mesmo |
| `FD*<apelido>` / `iD*<apelido>` | cliente | tira da lista |
| `FDK` / `iDK` | servidor | tirado |

Uma entrada é o apelido da conta e, quando um personagem dela está conectado,
`;?;<nome>;<nível>;<alinhamento>;<classe>;<sexo>;<figura>`. O nível só vem para quem é amigo dos dois lados; senão vem
`?` e o alinhamento −1. Conta sem ninguém conectado: só o apelido.

- As listas são da conta, não do personagem.
- A resposta de tirar não diz quem saiu: o cliente guarda o apelido que pediu.
- `FO+` / `FO-` liga ou desliga o aviso de amigo que conecta.

## 2. Na tela

- A janela de amigos abre pelo botão da barra e pede as duas listas a cada abertura. Painel de reserva: "Amigos" e,
  embaixo, cada um com o personagem conectado e o nível, ou "desconectado"; depois "Inimigos", do mesmo jeito; cada
  linha tem "remover".
- Adicionar: pelo menu de outro jogador no mapa ("adicionar aos amigos", "adicionar aos inimigos"). Uma recusa vira
  aviso na tela.


## Amigos pelo molde do pacote

Com o pacote real a lista é desenhada pelo molde `UI_Friends` (o painel de reserva fica para pacote sem o molde):

- Duas abas, "Amigos" e "Inimigos"; a aba mostrada sai apertada, com o rótulo no estilo de apertada. A faixa escura
  diz qual lista é ("Sua lista de amigos"), e o idioma dá os textos de adicionar e de lista vazia.
- O campo do alto recebe o teclado depois de um clique nele (o que se digita não vai para o chat); Enter ou o botão
  "Adicionar" manda `FA%<nome>` (aba de amigos) ou `iA%<nome>` (aba de inimigos) e limpa o campo. Campo vazio não
  manda nada.
- A lista, uma linha por pessoa pelo molde `UI_FriendsConnectedItem`: o botão de tirar, o apelido (com o personagem,
  quando conectado) e o nível. Clique na linha escolhe; clique no botão da linha manda `FD*` ou `iD*` com o apelido.
- Acima da lista, quantos estão conectados.

Regra geral de botões que saiu daqui: o "selecionado" que vem no molde só vale quando o código não diz o contrário
(um botão de aba que não está mostrada sai solto), e o rótulo de um botão apertado usa o estilo de apertado do estilo
do botão.

## 3. A conferir e a fazer

- No molde: a lista dos desconectados à direita (hoje todos vão na mesma lista), a aba dos ignorados, a caixa de aviso
  quando um amigo se conecta, o painel de juntar-se a um amigo, os ícones de classe e de alinhamento da linha.
- A arte das abas (`ButtonTabUp`/`ButtonTabDown`) não tem a cor-chave magenta: o original pinta uma peça interna com a
  cor do estilo, que se perdeu ao achatar a arte; a aba solta sai laranja em vez de clara. Vale para as abas de todas
  as janelas.
- Adicionar digitando o nome no painel de reserva (lá não há campo de texto; no molde há).
- Cônjuge (`FS`), mensagem privada a partir da lista.
- Provado contra o servidor falso; contra o servidor real, não.

## 4. No servidor em Rust (volta T112)

- A lista é da conta e fica no banco embutido (tabela `friends`, chave a conta, valor a lista de contas amigas na ordem em que entraram; spec 49); `game_server::friends::Friends` guarda em memória (em `Presence`) e `persist::save_friends` grava só as linhas que mudaram.
- `FL` / `iL` respondem com a lista da conta. A entrada traz o nome da conta (o servidor ainda não guarda apelido) e, quando um personagem dela está no jogo, `;?;<nome>;<nível>;<alinhamento>;<classe>;<sexo>;<figura>`; nível e alinhamento (0, ainda sem alinhamentos) só quando a outra conta também tem esta como amiga, senão `?` e −1.
- `FA%<nome>` procura o personagem pelo nome (qualquer um da lista de personagens, conectado ou não) e `FA*<conta>` a conta pelo nome: sem personagem ou de uma conta que é a mesma da lista, `FAEf`; já na lista, `FAEa`; senão grava e responde `FAK<entrada>`. A amizade vale num sentido só. Os inimigos (`iL`, `iA%`, `iA*`, `iD*`) são uma segunda lista da conta, com as mesmas regras (tabela `enemies`, spec 49).
- `FD*<conta>` / `iD*<conta>` tira da lista e grava (`FDK`); quem não está nela recebe `FDEf` (`iDEf`).
- `FO+` / `FO-` ligam e desligam o aviso da conta (ligado até dizer o contrário; não vai para o banco) e são respondidos com `BN`. Quando um personagem é escolhido (`AS`), cada personagem no jogo cuja conta o tem como amiga e quer o aviso recebe `Im0143;<conta> (<b><a href='asfunction:onHref,ShowPlayerPopupMenu,<nome>'>nome</a></b>)`.
- O estado `friends:<n>` dos roteiros de NPC (spec 46 §27) vale quando a conta do personagem tem ao menos `n` amigos.
- Teste de socket com duas contas: `two_accounts_see_each_other_connect_and_remove_friends_and_enemies_over_sockets`.
- Falta: cônjuge (`FS`), mensagem privada a partir da lista.
