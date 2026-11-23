# 21 — Banco (C20, quinta parte)

O cofre da conta: itens e kamas guardados fora do personagem, comuns a todos os personagens da conta. Escrito a partir
do comportamento do servidor de referência. Mensagens em `retro-protocol`, estado em `retro_game::state` (`bank`),
painel em `retro_game::character` (`bank_rows`).

## 1. Mensagens

O banco é uma troca do tipo 5 e usa as mesmas mensagens do cliente que a troca entre jogadores.

| Mensagem | Sentido | O que diz |
|---|---|---|
| `ECK5` | servidor | o banco abriu |
| `EL O<item>;O<item>;...G<kamas>` | servidor | o que o banco guarda (sem espaço; cada item como no inventário, precedido de `O`; a parte `G` some quando não há kamas) |
| `EMO+<item>\|<quantidade>` | cliente | guarda essa quantidade de um item da bolsa |
| `EMO-<item>\|<quantidade>` | cliente | retira essa quantidade de um item do banco |
| `EMG<kamas>` | cliente | positivo guarda kamas, negativo retira |
| `EsKO+<item>\|<total>\|<modelo>\|<efeitos>` | servidor | o item do banco agora tem esse total |
| `EsKO-<item>` | servidor | o item saiu do banco |
| `EsKG<kamas>` | servidor | os kamas que o banco guarda agora |
| `EV` | cliente e servidor | sair / o banco fechou |

- Quem abre é o servidor: pela resposta de um diálogo com o banqueiro, ou por um objeto do mapa. Abrir pode custar
  kamas (o servidor desconta e avisa por mensagem de informação).
- Guardar e retirar mexem também na bolsa: o servidor manda `OR`, `OQ` ou `OAKO`, e a ficha nova (`As`) quando os
  kamas mudam. Itens iguais empilham no banco e na bolsa; por isso o número do item no banco pode não ser o da bolsa.
- O servidor nunca move mais do que há: kamas e quantidades são cortados no que existe.
- A lista `EL` de um banco vazio vem sem nada depois de `EL`.

## 2. Na tela

O painel abre no `ECK5` e fecha no `EV`. Por enquanto é o painel de reserva: os kamas do banco ("+10" guarda, "−10"
retira), cada item da bolsa ("guardar"), uma linha de separação, e cada item do banco ("retirar"), uma unidade por
clique. O "x" sai do banco.

## 2b. O banco pelo molde do pacote

Com o pacote real o banco é desenhado pelo molde `UI_Storage` (o painel de reserva fica para pacote sem o molde):

- À esquerda o que o banco guarda, à direita a bolsa, cada lado numa grade de itens de quatro colunas com a
  quantidade no canto da casa, e os kamas embaixo de cada grade.
- O primeiro clique numa casa escolhe o item (a casa ganha a moldura de escolhido); o segundo clique no mesmo item
  move uma unidade para o outro lado (`EMO-` retira do banco, `EMO+` guarda). Só um item fica escolhido. Clique numa
  casa vazia desfaz a escolha.
- No meio, o visor do item escolhido (nome, nível, tipo, figura, descrição); sem item escolhido ele não aparece.
- Clique nos kamas da bolsa guarda 10; nos kamas do banco, retira 10.
- O botão de fechar avisa o servidor (`EV`). A carga das montarias não aparece.

## 3. A conferir e a fazer

- No molde: arrastar entre as grades, filtros por tipo (desenhados, sem efeito), campo para digitar kamas e
  quantidade.
- Quantidade livre; baús de casa e de guilda (mesma família de mensagens, outros tipos de troca).
- Provado contra o servidor falso (um banqueiro cujo diálogo abre o cofre); contra o the reference, não.
