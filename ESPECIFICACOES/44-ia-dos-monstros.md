# 44. IA dos monstros

Estado em 25/11/2026. Fonte: leitura da referência (the reference, ramo `original`), só leitura. Nada de código dela
entra aqui; o que segue é a regra com nossas palavras. **Lida do the reference, não provada contra o `the server`.**

## 1. De onde vem o número da IA de um monstro

- O servidor de referência escolhe a IA olhando o **grau** do monstro na luta (`IAHandler.select`): o grau traz o
  modelo (`getTemplate()`), e o modelo traz um número inteiro `getIa()`. Esse número decide a classe da IA.
- Se o grau não tem modelo, a referência para a IA na hora. Se o lutador é de clone, usa a invocação `Blocker`;
  se é coletor, `IAPerco`. Sem grau, o monstro fica com `Blank` (não joga).
- Números de IA que a referência liga a classes (só os que importam agora):
  - `1` → `IA1`, `2` → `IA2`, `3` → `IA3`;
  - `10`, `11`, `17`, `18`, `20`, `22`, `23` → chefes (`type/boss`);
  - `100` → `Chafer`, `102` → `Lapino`, `107` → `Tonneau` (invocações);
  - `110` a `121` → classes de invocação do tipo "dopeul" (uma por classe de personagem, sem ligação com este passo);
  - qualquer outro número → `Blank`.
- O terceiro argumento de cada IA (3, 4, 5, 6, 7...) é o número de passos de decisão que ela dá por turno
  (`count`); não é alcance.

**Nosso caminho.** Hoje a tabela `monstros.txt` tem 8 campos por linha (`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível`)
e não diz a IA. O gerador da ferramentas externas precisa exportar a IA como **nono campo opcional** (`...:nível:ia`). O nosso
leitor aceita 8 ou 9 campos: sem o nono, a IA é `0`, que quer dizer "não portada, usa o comportamento atual"
(nosso *fallback*). Assim as tabelas antigas continuam valendo.

## 2. O que a IA 1 faz por turno (ordem de decisão)

A IA 1 não é um único passo: ela tem três **fases** e um laço. Cada passo (chamado de `run`) escolhe uma ação,
espera um tempo e passa à fase seguinte. A contagem de passos (`count`) é reposta quando uma fase age e cai a
zero quando nada mais cabe no turno.

1. **Fase 1, buff.** Procura, entre os aliados vivos e não escondidos (inclusive ele mesmo), um feitiço de
   **buff de aliado** (tipo 1 do feitiço) que ele possa lançar agora, sem andar.
   - Prioridade alta: feitiços de alcance 0 lançados sobre si mesmo; depois os lançados sobre um aliado já ao alcance.
   - Se não há nada de alta prioridade, busca em prioridade baixa: andar até o alcance e lançar.
   - Se achou ação, lança e repete a fase (reposta a contagem); se não achou, passa à fase 2.
2. **Fase 2, ataque.** Só ataca quem está **adjacente** (distância 1) e que ele pode atingir sem andar.
   - Escolhe, entre os feitiços de ataque (tipo 0) que o alcance permite, o alvo de menor caminho primeiro.
   - Se o alvo escolhido é um aliado (ou não há alvo), liga-se um sinal `friend`: daí em diante, a fase 2 só mira
     inimigos. O sinal é permanente na luta.
   - Repete a fase enquanto houver ataque adjacente; se não, passa à fase 3.
3. **Fase 3, andar.** Anda na direção do inimigo mais próximo (o que puder ser visto) até o alcance de um ataque
   (`moveToAttack`). Gasta PM e recalcula o tempo do passo. Depois a contagem acaba e o monstro para.

**Lançamento em duas etapas.** Quando a fase 1 ou a 2 escolhe um feitiço de ataque, o lançamento de fato acontece no
passo seguinte (a "ação guardada"): se o feitiço falha ao ser lançado, a ação é esquecida. Para nós, o efeito é o
mesmo que lançar no mesmo passo; a diferença é só de tempo de tela.

**Nosso (as escolhas que o the reference não fixa):**
- o tempo de espera depois de andar é o da referência (o dobro de 200 ms por PM gasto quando são até 3 PM, de 100 ms
  por PM acima disso); no nosso servidor a ordem de jogo vem das mensagens de ação, não do relógio;
- o sorteio de alvos empatados é determinístico (semente da luta e do monstro), nunca relógio;
- o limite de passos por turno (3 a 4) fica como está na referência.

## 3. Dúvidas em aberto

- A referência usa `getFriends()` com `team + 1` e `getEnemies()` com `(team + 1 == 1 ? 2 : 1)`: parece uma
  numeração de equipes (0/1 contra 1/2) mas não está claro se é uma escolha ou um desencontro. Vamos seguir a
  regra "aliado é da mesma equipe do monstro, inimigo é o outro lado", que é o que a luta pede.
- O valor exato de `count` para cada IA (3 ou 4) só foi lido nos construtores; não sabemos se isso muda com o grau.
- Não lemos ainda `Function.moveToAttack` nem `AStarPathFinding`: a fase 3 depende deles (volta 3).

## 4. Plano das voltas

- Volta 1 (esta): esta especificação e o nono campo opcional `ia` em `monstros.txt`, lido e testado; sem IA nova.
- Volta 2: fase 1 e fase 2 da IA 1 em Rust, com o laço de passos e o *fallback* para os modelos sem IA portada.
- Volta 3: fase 3 (andar), com `moveToAttack` e o caminho.
- Depois: IA 2 e IA 3, e as invocações (`Blocker`, `Tonneau`, `Lapino`, `Chafer`).

## 5. O que está em Rust (volta 2)

- `Sheet.ia` e `Fighter.ia`: o número da IA vem do campo `ia` de `monstros.txt`, pela tabela de graus; o herói e
  os invocados comuns ficam com `0`.
- Fase 1 da IA 1, só a parte de **buff em si mesmo** (`Fight::monster_buff`): antes da decisão de feitiço de dano,
  o monstro com IA 1 lança o primeiro feitiço do grau que (a) não tem dano, cura nem invocação, (b) tem efeito com
  duração, (c) tem alcance 0, (d) ele pode pagar e (e) ainda não tem como buff. Nosso: a tabela `feiticos.txt` não
  traz o tipo do feitiço (a referência tem), então o tipo é deduzido dos efeitos.
- Volta 3: a fase 1 aceita buff em **aliado** do mesmo time vivo, dentro do alcance do feitiço, ordenado pela
  distância (ele mesmo primeiro, pela distância zero). Nosso: sem linha de visão nesta volta, porque a referência
  pede `canCastSpell1` e nós ainda não temos a verificação de linha para buff.
- Falta: cura de aliado (tipo 3), ataque só adjacente da fase 2 com o sinal `friend`, a fase 3 com `moveToAttack`,
  e o laço de passos (`count`). O monstro sem IA portada segue como antes.

## Para a próxima rodada

- Ponto de parada atualizado (volta 3): fase 1 com buff em aliado feita. Próximo passo: cura de aliado (tipo 3),
  depois o ataque adjacente com o sinal `friend` (fase 2).
  Antes, decidir como deduzir o tipo do feitiço (ou pedir o campo ao gerador da ferramentas externas).
