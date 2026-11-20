# 25 — Emotes e direção (mundo e social, terceira parte)

Os gestos do personagem e para onde ele olha. Escrito a partir do comportamento do servidor de referência, do idioma
`emotes` e das animações das figuras. Mensagens em `retro-protocol`, estado em `retro_game::state` e
`retro_game::actors`, painel em `retro_game::character`.

## 1. Mensagens

| Mensagem | Sentido | O que diz |
|---|---|---|
| `eL<máscara>\|<resto>` | servidor | os emotes que o personagem conhece: o emote *n* é o bit *n − 1* da máscara |
| `eU<emote>` | cliente | faz o emote |
| `eUK<ator>\|<emote>` | servidor | esse ator faz o emote (todos no mapa recebem); 0 = desfaz a pose que mantinha |
| `eD<direção>` | cliente | vira o personagem (0 a 7) |
| `eD<ator>\|<direção>` | servidor | esse ator virou |

- Fora de luta apenas; o servidor ignora o pedido em luta e emote que o personagem não conhece.
- Sentar e deitar são poses mantidas: pedir de novo levanta (o servidor manda `eUK` com 0).
- O servidor não responde a um pedido recusado.

## 2. Animações

Na folha da figura, o emote *n* é a animação `emote<n>` (toca uma vez). Alguns têm também `emoteStatic<n>`, a pose
mantida (sentado, deitado): quando `emote<n>` termina, o ator fica em `emoteStatic<n>` se a figura a tem; senão volta
a ficar parado. Andar encerra qualquer emote. Figura sem a animação de um emote é desenhada parada.

## 3. Na tela

Fora de luta, clicar no próprio personagem abre o painel de emotes (painel de reserva): a primeira linha vira o
personagem um passo para a esquerda ou para a direita; depois vem uma linha por emote conhecido, com o nome do idioma
e "fazer". Antes de o servidor dizer quais o personagem conhece, o painel lista todos os do idioma.

## 4. A conferir e a fazer

- O original abre uma roda de emotes e de direções em volta do personagem, e tem atalhos de teclado; aqui é o painel.
- O tempo de cada emote, os emotes sobre montaria, o som dos emotes.
- Provado contra o servidor falso (que ecoa o pedido); contra o the reference, não.
