# 18 — NPC, diálogo e loja (C20, primeiras partes)

Como o jogador conversa com um NPC. Escrito a partir do comportamento do servidor real e da tela do programa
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
- Vender: o servidor paga uma fração do preço do modelo (um décimo no servidor real), manda `OR` ou `OQ`,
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
  servidor real, não.

## 6. Ações das respostas (volta dlg)

Cada resposta do diálogo pode fazer uma ação do jogo além de mostrar outra pergunta. Tabela de formato em `46-formato-de-dados.md` §6.17.

| Ação | O que o jogo faz | Estado |
|---|---|---|
| `P<pergunta>` | mostra a pergunta seguinte | feita |
| `F`, `X` | fecha o diálogo (`X` é ação complexa ainda não feita) | feita |
| `J<ofício>[,<sucesso>[,<falha>]]` | aprende o ofício (§16 de `45-coleta.md`) | feita |
| `G<item>,<quantidade>` | dá (quantidade acima de zero) ou tira (abaixo de zero) itens da bolsa | feita |
| `K<quantia>` | soma kamas (negativo tira); sem kamas suficientes, recusa | feita |
| `T<mapa>,<célula>` | troca de mapa, como uma saída (§7) | feita |
| `M<missão>` | começa a missão na primeira etapa e manda `Im054;<missão>` (spec 41 §26) | feita |
| `A<missão>` | passa para a etapa seguinte quando os objetivos da atual estão feitos (spec 41 §26) | feita |

Regras comuns, em palavras nossas:

- Uma ação só roda se a resposta estiver na pergunta que está na tela (regra já existente).
- Quando a ação termina sem mostrar outra pergunta, o diálogo fecha (`DV`).
- Ação que mexe na bolsa ou nos kamas manda o que o jogo manda para isso: `Im` com o texto da mudança, `Ow` (peso e
  pods) quando a bolsa muda, a ficha (`STATS`) quando os kamas mudam.
- Quantidade zero não é uma linha válida da tabela.

### 6.1 Pendências desta volta

- **Teleporte**: feito na volta tp (§7).
- **Banco e loja abertos por resposta**: não há ação para eles na tabela; o gerador deve escrever `X` para essas respostas.
- **Tirar item sem ter a quantidade**: o jogo, pelo que se observa, tira o que houver e manda a mensagem com a quantidade
  pedida. Seguimos isso; confirmar no jogo oficial.
- **Ações de outros tipos** (sorte, montaria, combate, morfose e as outras): não lidas; a tabela recusa a linha
  com o número, como já acontece com o que não entende.

## 7. Teleporte pela resposta (volta tp)

Fecha a pendência de teleporte de §6.1. A ação `T<mapa>,<célula>` leva o personagem a outro mapa. Regras do jogo, em
palavras nossas.

### 7.1 O que acontece

1. O diálogo termina primeiro: sai `DV`, como em toda resposta que não mostra outra pergunta.
2. O personagem muda de mapa como numa saída do mapa: quem fica no mapa de origem é avisado da saída (`GM|-`), e o personagem recebe o mapa de destino
   (`GDM`, com a data e a chave do mapa). O cliente pede o conteúdo (`GI`), que o põe na célula da resposta.
3. A célula da resposta fica como lugar do personagem, na memória e no arquivo, como a célula de chegada de uma saída.

### 7.2 Quando não muda de mapa

- O personagem está em luta: o jogo não troca de mapa no meio dela.
- O mapa não existe no nosso dado de mapas.
- A célula não existe no mapa: quando o servidor tem a grade do mapa, a célula precisa estar nela; sem a grade, só
  uma célula de número zero ou mais é aceita.

Em qualquer caso o diálogo termina (`DV`) e o personagem fica onde estava.

### 7.3 Pendências desta volta

- **Pacote de ação do teleporte**: a referência manda um pacote de fim de ação (`GA2`) ao teleportar. O servidor não tem
  esse pacote, e a saída por caminhada também não o manda. Não portado. Se o cliente precisa dele, confirmar no jogo
  oficial.
- **Ordem do `DV` e do mapa**: o `DV` sai antes do `GDM`. A referência não deixa a ordem clara neste ponto; escolhemos
  a que fecha o diálogo antes de carregar o mapa. Confirmar no jogo oficial.
- **Prisão**: a referência recusa a troca a quem está preso, salvo a partir de uma célula especial. O servidor não tem
  estado de prisão; a checagem fica de fora.
- **Teleporte com a grade ausente**: sem a grade do mapa, qualquer célula de número zero ou mais é aceita. O jogo
  recusa a célula que o mapa não tem; a conferência fica para quando a grade estiver em todos os mapas.
- **Comunidade**: não consultada nesta volta para o teleporte; a regra segue a referência.
