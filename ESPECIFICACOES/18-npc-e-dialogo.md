# 18 — NPC e diálogo (C20, primeira parte)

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

- Fora de luta, clicar na célula de um NPC pede a conversa (o personagem não anda). O programa original abre antes um
  menu com as ações do NPC (falar, comprar, vender); aqui o clique fala direto. **A fazer**: o menu de ações.
- O balão fica à esquerda, no lugar do molde de diálogo do programa (`UI_NpcDialog`), e cresce para baixo com o
  texto: nome do NPC, a fala, e uma linha por resposta. Clicar numa resposta manda `DR`; o "x" manda `DV`. Com o balão
  aberto, nenhum clique vai para o mapa nem para a barra.
- As caixas de clique são as do último quadro desenhado: o jogador clica no que vê.

## 4. A conferir e a fazer

- O balão é desenhado por código próprio com as cores do estilo do molde; o original monta a fala e as respostas num
  componente à parte e redimensiona a janela. A quebra de linha aqui é por número de caracteres, lá por largura.
- A ilustração grande do NPC ao lado do balão (das ilustrações, ainda não convertidas).
- Menu de ações do NPC, loja (comprar e vender), missões, trocas, banco e ofícios: próximas partes do C20.
- Provado contra o servidor falso (uma pergunta com duas respostas, uma fala final); contra o the reference, não.
