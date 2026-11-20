# 23 — Amigos e inimigos (mundo e social, primeira parte)

As duas listas da conta. Escrito a partir do comportamento do servidor de referência. Mensagens em `retro-protocol`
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
- `FO+` / `FO-` liga ou desliga o aviso de amigo que conecta (não feito).

## 2. Na tela

- A janela de amigos abre pelo botão da barra e pede as duas listas a cada abertura. Painel de reserva: "Amigos" e,
  embaixo, cada um com o personagem conectado e o nível, ou "desconectado"; depois "Inimigos", do mesmo jeito; cada
  linha tem "remover".
- Adicionar: pelo menu de outro jogador no mapa ("adicionar aos amigos", "adicionar aos inimigos"). Uma recusa vira
  aviso na tela.

## 3. A conferir e a fazer

- Adicionar digitando o nome (o painel de reserva não tem campo de texto) e a janela pelo molde `UI_Friends`.
- Aviso de amigo que conecta, cônjuge (`FS`), mensagem privada a partir da lista.
- Provado contra o servidor falso; contra o the reference, não.
