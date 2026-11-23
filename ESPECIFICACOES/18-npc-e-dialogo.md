# 18 — NPC, diálogo e loja (C20, primeiras partes)

Como o jogador conversa com um NPC. Escrito a partir do comportamento do servidor de referência e da tela do programa
original. Mensagens em `retro-protocol` (`client`, `server`), estado em `retro_game::state` (`dialog`), balão e textos
em `retro_game::dialog`.

## 1. Quem é o NPC

O NPC chega na lista de atores do mapa (`GM`, tipo −4, `11-mensagens-de-mapa.md`) com o seu número de ator (negativo),
a célula, a figura e, no lugar do nome, o **número do NPC**. O nome está no idioma `npc` (`N.d.<número>.n`), junto com
as ações que ele oferece (`N.d.<número>.a`, nomes em `N.a`).

## 2. Conversa

| Mensagem | Sentido | O que diz |
|---|---|---|
| `DC<ator>` | cliente | começar a falar com o NPC desse número de ator |
| `DCK<ator>` | servidor | o diálogo começou |
| `DCE` | servidor | o diálogo não começou |
| `DQ<pergunta>[;<valor>,...]\|<resposta>;...` | servidor | a fala do NPC e as respostas oferecidas |
| `DR<pergunta>\|<resposta>` | cliente | a resposta escolhida |
| `DV` | cliente | sair do diálogo |
| `DV` | servidor | o diálogo acabou |

- A fala e as respostas vêm só como números; os textos estão no idioma `dialog` (`D.q` as falas, `D.a` as respostas).
- Os valores depois de `;` entram na fala: `#1` é o primeiro, `#2` o segundo (o nome do personagem, quantidades).
- Uma `DQ` sem respostas é uma fala final: o jogador só pode sair.
- O servidor só aceita a resposta de uma das respostas que ofereceu para a pergunta que está na tela; qualquer outra
  coisa encerra o diálogo.
- Trocar de mapa encerra o diálogo.

## 3. Na tela

- Fora de luta, clicar na célula de um NPC que só fala pede a conversa (o personagem não anda). Se o NPC oferece mais
  ações (idioma `npc`: 1 comprar/vender, 2 trocar, 3 falar, 5 vender, 6 comprar...), abre um menu ao lado dele com uma
  linha por ação; clicar numa ação feita pede ao servidor, clicar em qualquer outro lugar fecha o menu.
- O balão fica à esquerda, no lugar do molde de diálogo do programa (`UI_NpcDialog`), e cresce para baixo com o
  texto: nome do NPC, a fala, e uma linha por resposta. Clicar numa resposta manda `DR`; o "x" manda `DV`. Com o balão
  aberto, nenhum clique vai para o mapa nem para a barra.
- As caixas de clique são as do último quadro desenhado: o jogador clica no que vê.

## 4. Loja de NPC

| Mensagem | Sentido | O que diz |
|---|---|---|
| `ER0\|<ator>` | cliente | abrir a loja do NPC desse número de ator (tipo de troca 0) |
| `ECK0\|<ator>` | servidor | a loja abriu |
| `ERE<motivo>` | servidor | não abriu |
| `EL<oferta>\|...` | servidor | o que o NPC vende |
| `EB<modelo>\|<quantidade>` | cliente | comprar |
| `EBK` / `EBE` | servidor | comprou / não comprou |
| `ES<item>\|<quantidade>` | cliente | vender um item da bolsa |
| `ESK` / `ESE` | servidor | vendeu / não vendeu |
| `EV` | cliente e servidor | sair da loja / a loja fechou |

- Uma oferta é `modelo;efeitos;moeda;preço;;`: o modelo do item, os efeitos com que ele vem, o item que serve de moeda
  (vazio = kamas) e o preço de um.
- Comprar: o servidor confere o dinheiro e a carga; aceito, manda o item (`OAKO` ou `OQ`), a ficha nova (`As`) e `EBK`.
- Vender: o servidor paga uma fração do preço do modelo (um décimo no servidor de referência), manda `OR` ou `OQ`,
  `As`, `Ow` e `ESK`. O preço de venda não vem na mensagem.
- `EL` também é usada por outras trocas (banco, baú, montaria) com listas de outro formato; só uma lista feita de
  ofertas é lida como loja.
- Na tela: a loja abre quando o servidor manda `ECK0` e fecha no `EV`. Por enquanto é o painel de reserva: primeiro as
  ofertas ("nome: preço", coluna "Comprar"), depois a bolsa (coluna "Vender"), uma unidade por clique; o "x" manda `EV`.

## 4b. A loja pelo molde do pacote

Com o pacote real a loja é desenhada pelo molde `UI_NpcShop` (o painel de reserva fica para pacote sem o molde):

- À esquerda o que o NPC vende, à direita a bolsa. Cada lado é um visor de lista de itens; a lista em si o original
  cria na hora, dentro da caixa do visor, então aqui as linhas são desenhadas nessa caixa: ícone, nome e, à direita,
  o preço (loja) ou a quantidade (bolsa). Linha de 20 pontos.
- Um clique numa linha escolhe o item (a linha fica destacada). Só um item fica escolhido, de um lado ou do outro.
- No meio, o visor do item escolhido: nome, nível, tipo, figura, descrição e, para item da loja, o preço. Sem item
  escolhido o visor não aparece.
- Item da loja escolhido: aparece "Comprar" com a seta para a bolsa. Item da bolsa escolhido: aparece "Vender" com a
  seta para a loja. Cada clique no botão compra ou vende uma unidade.
- Embaixo da bolsa, os kamas do personagem. O botão de fechar avisa o servidor (`EV`).

A conferir e a fazer nesta janela: quantidade a comprar ou vender de uma vez, filtros por tipo (desenhados, sem
efeito), efeitos e condições do item no visor, retrato do NPC, barra de carga, preço de venda.

## 5. A conferir e a fazer

- O balão é desenhado por código próprio com as cores do estilo do molde; o original monta a fala e as respostas num
  componente à parte e redimensiona a janela. A quebra de linha aqui é por número de caracteres, lá por largura.
- A ilustração grande do NPC ao lado do balão (das ilustrações, ainda não convertidas).
- Ações do menu ainda não feitas (trocar, mascotes, montaria) aparecem apagadas.
- Missões, trocas entre jogadores, banco e ofícios: próximas partes do C20.
- Provado contra o servidor falso (diálogo de duas falas; loja com duas ofertas, compra, recusa, venda); contra o
  the reference, não.
