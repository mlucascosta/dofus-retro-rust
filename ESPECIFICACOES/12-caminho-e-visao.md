# 12 — Grade, caminho, linha de visão e zonas (C11, C12)

Implementação: `retro_game::grid`, `retro_game::pathfinding`, `retro_game::sight`. Escrito a partir do comportamento do
servidor de referência, medido com um rig da ferramentas externas (`the data tools/ferramentas/arnes-servidor`) que
roda as regras do `the server` isoladas; nada de código copiado.

## Grade

Números de célula como em `03-mapa.md` (linhas alternadas de `w` e `w − 1`). Todas as contas usam inteiros com sinal
e divisão que corta para zero (vale também para números negativos, que aparecem nas regras de visão e zona).

- Coordenadas: `y = c ÷ (2w − 1) − ((c mod (2w − 1)) mod w)`; `x = (c − (w − 1)·y) ÷ w`.
- Distância: `|Δx| + |Δy|`.
- Vizinho na direção `d`: 0 `+1`, 1 `+w`, 2 `+(2w − 1)`, 3 `+(w − 1)`, 4 `−1`, 5 `−w`, 6 `−(2w − 1)`, 7 `−(w − 1)`.
  Em luta, as direções pares (retas da tela) não valem. Se o vizinho cai na **borda**, não há vizinho (−1).
- Borda: com `y' = (c mod t) mod w − c ÷ t` (`t = 2w − 1`) e `x' = (c + y'·(w − 1)) ÷ w`, a célula é borda quando
  `x' − y' = 0`, `x' + y' = 2(w − 1)`, `x' − y' = 2(h − 1)` ou `x' + y' = 0`.
- Anda: ativa e movimento > 0 fora de luta; movimento ≥ 2 em luta. (O servidor também consulta objetos interativos
  da célula, que dependem de tabelas do servidor; o cliente não as tem, e o rig roda sem elas.)

## Busca de caminho (cliente)

A* nas 8 direções (4 em luta), só por células que andam e não ocupadas; custo do passo = comprimento dele na tela
(53 nas horizontais, 27 nas verticais, ~29,7 nas diagonais); estimativa = distância na tela até o destino. Empates: o
que entrou antes na fila. O original pode escolher outro caminho do mesmo comprimento; o servidor aceita qualquer
caminho válido. **A conferir com o cliente aberto**: custo de cada direção (hoje, a distância na tela).

Compressão para o protocolo: um passo por trecho reto, com a direção e a célula do fim do trecho; trecho com mais de
64 células é partido.

## Conferência de um caminho (servidor, fora de luta)

Destino que não anda → recusa. Para cada trecho (direção `d`, célula `T`), a partir da célula atual, até 64 vezes:
o próximo vizinho em `d`; se é `T`, o trecho vale se `T` anda (senão para na anterior, sem contar o último passo); se
não é `T`: número fora do mapa → segue; célula com ação de fim de movimento → para nela; célula que não anda → para
na anterior (contando o passo). Sem chegar a `T` em 64 passos → caminho inválido (o servidor responde com um
movimento sem sair do lugar). Parar com 0 passos = recusa.

## Linha de visão (regra do servidor)

Lista as células "do meio": enquanto a distância entre as duas pontas for maior que 2 (até 300 voltas), anda as duas
pontas uma para a outra, na direção de luta do eixo com maior diferença (`x`: direções 1/5; `y`: 3/7); empate de
eixos na primeira volta = diagonal perfeita (anda reta da primeira até a segunda, sem regra de luta, até 100
passos); empate depois = troca de eixo. Cada ponta nova entra na lista. Se a distância final é 2, entra a célula do
meio. Há visão se nenhuma célula da lista (dentro do mapa) tem o bit de visão desligado.

## Zonas

`<letra><tamanho>` (tamanho no alfabeto de 64): `C` círculo (expande `tamanho` vezes pelas 4 direções de luta), `X`
cruz (`tamanho` passos em cada direção de luta), `L` linha (`tamanho` passos depois do alvo, na direção de luta em
que o alvo está em reta a partir de quem lança; sem reta, só o alvo); `P` e as não implementadas no servidor (`T`,
`O`, `D`, `R`) = só o alvo. Só entram células dentro do mapa, sem repetir.

## Conferido (19/11/2026, nuvem)

rig contra o `the server` do the reference v1.0.6, em 150 mapas reais (um a cada ~60 scripts de mapa do servidor),
sorteio fixo: **2.480 caminhos da busca aceitos com o mesmo número de passos e o mesmo caminho devolvido; 1.483
caminhos sorteados (retos, muitos errados) com a mesma conferência; 2.550 linhas de visão; 1.200 zonas; 2.550
distâncias — 0 diferenças.** Teste: `retro-game/tests/real_server.rs` (atrás de `DOFUS_RETRO_SERVER_DATA` e
`DOFUS_RETRO_RIG`); os casos do repositório são sintéticos (`tests/caminho_sintetico.rs`).

Fora do medido: ações de fim de movimento (dependem dos scripts do servidor; o cliente não as conhece e o servidor
corta o caminho nelas), monstros agressivos, objetos interativos e as regras de luta (tacle, armadilhas, células
ocupadas), que são da fase de luta.
