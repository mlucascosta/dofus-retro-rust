# 21 — Banco (C20, quinta parte)

O cofre da conta: itens e kamas guardados fora do personagem, comuns a todos os personagens da conta. Escrito a partir
do comportamento do servidor real. Mensagens em `retro-protocol`, estado em `retro_game::state` (`bank`),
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
- Provado contra o servidor falso (um banqueiro cujo diálogo abre o cofre); contra o servidor real, não.

## 4. Servidor (porte S12)

Regras do jogo que o servidor segue. O banco é da conta: os kamas ficam na tabela `bank` e os itens na tabela `item`, em
nome de um dono especial `@<conta>` (nenhum personagem tem esse nome; os números de objeto continuam únicos no mundo).
Desde 27/11 tudo isso vive no banco embutido (spec 49, `--store`); antes era texto (`banco.txt` e o arquivo de
inventários). Cada ação do banco é uma transação de escrita (spec 49, §2), e a conta sem linha tem banco vazio.

### 4.1 Abrir

- Só o banqueiro abre: os modelos de NPC 100, 520, 522, 691 e 692. A resposta 259 da pergunta do banqueiro abre o
  cofre. A primeira pergunta do banqueiro leva o preço como único parâmetro (quando a tabela de diálogos não traz um).
- O preço é o número de itens diferentes (linhas) que o banco guarda, um kama por linha; banco vazio abre de graça.
- Ordem: `DV` (o diálogo fecha), depois o desconto, depois `ECK5` e `EL` com o conteúdo. O desconto: se o personagem tem
  o preço, sai da bolsa (`As`, `Im020;<preço>`); senão, se o banco tem os kamas, sai do banco (sem mensagem); senão, se
  bolsa mais banco cobrem, a bolsa zera, o banco fica com o resto (`As`, `Im020;<kamas que a bolsa tinha>`); senão
  `M110|<preço>` e o banco não abre.
- Não abre em luta, em loja, em troca ou em oficina; um banco já aberto também recusa (sem resposta).

### 4.2 Guardar e retirar

- `EMG<n>`: positivo guarda, negativo retira; zero não faz nada; o valor é cortado no que há na bolsa (ou no banco).
  Resposta: `As` e `EsKG<kamas do banco>`.
- `EMO+<item>|<n>`: só um item da bolsa que não esteja vestido; quantidade zero ou item alheio não faz nada; `n` maior
  que a pilha guarda a pilha inteira. Se o banco já tem um item do mesmo modelo e mesmos efeitos, a quantidade soma nele;
  senão o item entra com o mesmo número (pilha inteira) ou como objeto novo (parte da pilha). Resposta: `EsKO+` com o
  total do item no banco, depois `OR` (a pilha inteira saiu da bolsa) ou `OQ` (sobrou parte), depois o peso (`Ow`).
- `EMO-<item>|<n>`: o item tem de estar no banco; `n` maior que a pilha retira tudo. Se a bolsa tem item do mesmo modelo
  e efeitos, soma nele (`OQ` com o novo total); senão entra com o mesmo número (tudo, `OAKO`) ou como objeto novo (parte,
  `OAKO`). Depois `EsKO-` (saiu tudo) ou `EsKO+` com o que sobrou, e o peso.
- `EV`: sai do banco, resposta `EV`.

### 4.3 Pendente

- Quem tem desonra não abre o banco (`Im183` no jogo): o personagem aqui ainda não tem desonra.
- O dono gravado em objetos de personagem (item "preso" ao dono) não é conferido ao retirar.
- O preço como parâmetro da pergunta depende de a tabela de diálogos trazer a pergunta do banqueiro; a resposta 259
  não precisa de linha `R` na tabela.
- Não há ainda abertura por objeto do mapa nem comando de chat; o jogo também abre o banco por eles.
