# 19 — Missões (C20, terceira parte)

O livro de missões do personagem. Escrito a partir do comportamento do servidor de referência e do idioma `quests`.
Mensagens em `retro-protocol` (`inventory`: `QuestEntry`, `QuestStatus`), estado em `retro_game::state` (`quests`,
`quest_status`), painel em `retro_game::character`.

## 1. Mensagens

| Mensagem | Sentido | O que diz |
|---|---|---|
| `QL` | cliente | pede a lista de missões |
| `QL+<missão>;<concluída>;<ordem>;<conta>;<repetível>\|...` | servidor | as missões do personagem |
| `QS<missão>` | cliente | pede a situação de uma missão |
| `QS<missão>;<conta>;<repetível>\|<etapa>\|<objetivo>,<feito>;...\|<anterior>\|<próxima>[\|<fala>]` | servidor | a etapa em que o personagem está, os objetivos dela e quais já foram feitos |

- `concluída` e `feito` são 0 ou 1. `ordem` serve para ordenar a lista e pode vir vazia. `conta` diz que a missão é da
  conta e não do personagem; `repetível`, que pode ser refeita.
- `anterior` e `próxima` são as etapas vizinhas (vazias quando não há); `fala` é a pergunta do diálogo ligada à etapa.
- O servidor só responde `QS` para missão que o personagem tem.

## 2. Textos (idioma `quests`, `Q`)

- `q`: nome de cada missão.
- `s`: etapas, com nome (`n`), descrição (`d`) e recompensas (`r`: experiência, kamas, itens, emotes, ofícios,
  feitiços; não lidas ainda).
- `o`: objetivos, com o tipo (`t`) e os valores (`p`).
- `t`: o texto de cada tipo de objetivo, com `#1`, `#2`... no lugar dos valores (tipo 1: "Falar com #1").

Os valores de um objetivo são números de NPC, item, monstro ou mapa, conforme o tipo. Aqui, o tipo 1 troca o primeiro
valor pelo nome do NPC; os outros tipos mostram os valores como vieram. **A fazer**: cada tipo com os seus nomes.

O idioma não diz quais objetivos pertencem a qual etapa: quem diz é o servidor, na `QS`.

## 3. Na tela

A janela de missões abre pelo botão da barra e pede a lista a cada abertura. Por enquanto é o painel de reserva: uma
linha por missão (as concluídas marcadas); clicar numa missão pede a situação dela e, quando chega, aparecem embaixo
da lista o nome da etapa, a descrição quebrada em linhas e os objetivos, cada um marcado como feito ou por fazer.


## Livro de missões pelo molde do pacote

Com o pacote real o livro é desenhado pelo molde `UI_Quests` (o painel de reserva fica para pacote sem o molde):

- À direita, a lista das missões, uma linha cada pelo molde de linha `UI_QuestsQuestItem`: a marca de "em andamento"
  ou o visto de "concluída", e o nome. Embaixo, quantas missões há ("6 missões").
- Um clique numa linha escolhe a missão (a linha ganha moldura) e pede ao servidor onde o personagem está nela
  (`QS<missão>`).
- À esquerda, quando há missão escolhida e o servidor já respondeu: o nome dela no título, a etapa, a descrição e os
  objetivos, com "[x]" nos cumpridos. Sem missão escolhida o painel da esquerda não aparece.
- Os textos fixos do pacote trazem marcas do idioma (`{~ps}` para plural, `{~fa}` para feminino, `{~1...}` que
  dependem de um número). Nos rótulos fixos elas são resolvidas para uma coisa só (singular, masculino) e a primeira
  letra vai em maiúscula: "missão{~ps}" vira "Missão".
- Há missão com nome vazio no próprio idioma (a 6); a linha sai sem nome, como no dado.

## 4. A conferir e a fazer

- (feito) A janela pelo molde `UI_Quests` (lista de missões, lista de etapas, objetivos, recompensas, botão de localizar).
- Recompensas da etapa e nomes de itens, monstros e mapas nos objetivos.
- Avisos de missão nova, etapa concluída e missão concluída (mensagens de informação `Im`).
- Provado contra o servidor falso (duas missões, uma etapa com dois objetivos); contra o the reference, não.
