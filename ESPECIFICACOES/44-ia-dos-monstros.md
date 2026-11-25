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

> Leitura anterior (volta 2). Onde ela diverge da referência, vale a §27, lida na rodada de 25/11.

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
- Volta 4: fase 2 em Rust: dano em inimigo **adjacente**, sem andar, antes de qualquer caminhada (`Fight::adjacent_cast`).
  Nosso: só inimigos (aliados nunca), por número de identidade; o modo `friend` da referência não está portado.
- Correção: a IA 1 da referência **não cura** (a fase 1 lê só os buffs de aliado; a lista de curas não entra na IA 1).
  Cura de aliado fica para as IAs que a usam, quando as lermos.
- Volta 5: o monstro com IA 1 escolhe como alvo o inimigo vivo **mais próximo** (distância de grade, depois o menor
  número), anda até ele e o acerta (`Fight::nearest_foe`). Nosso: o `moveToAttack` da referência não está portado; o
  andar segue o caminho que já existia.
- Falta: o modo `friend` da fase 2 (aliados como alvo), o `moveToAttack` exato da fase 3, e o laço de passos
  (`count`). O monstro sem IA portada segue como antes.

## 6. A IA 2 (leitura de 25/11, volta 6)

Ordem de decisão da referência, por fases (laço com contagem de 7 passos):

1. **Invocação** (`InvocationFighterMind`): invoca quando pode (ainda não portado; as invocações são outra volta).
2. **Buff** (`BuffFighterMind`): igual à fase 1 da IA 1 (buff em si e em aliado).
3. **Ataque de alta prioridade** (`AttackFighterMind`): ataque sem andar (a leitura desta classe fica para a próxima volta).
4. **Cura** (`HealFighterMind`): entre os aliados vivos com vida abaixo do máximo (o próprio monstro conta, primeiro),
   lança feitiço de **cura** (efeito 108 no nosso caso) que o alcance permita, sem andar; se não pode, anda até lançar
   (prioridade baixa).
5. **Ataque** de novo (`AttackFighterMind`): alta prioridade, senão andar e atacar.
6. **Fim**: vai até o inimigo mais próximo (`getNearestEnnemy`); antes tenta buff de inimigo (efeito 132, com as contas
   de buffs do alvo) e armadilha (não portados); se sobra PM, anda até ele (`moveToAttack`), espera 1250 ms e volta à
   fase 5 enquanto houver PM.

**Nosso (volta 6):** a IA 2 usa a mesma sequência que a IA 1 (buff, ataque adjacente, andar até o mais próximo) com a
**cura de aliado** colocada depois do ataque adjacente e antes do andar. A cura: aliado vivo com vida abaixo do máximo,
mais próximo primeiro (o próprio monstro conta na ordem de distância); o feitiço é o que tem o efeito 108 e cabe no
alcance e no PA. Não portamos: invocação, a fase 5 de novo e o buff de inimigo (132) e armadilhas.

**Dúvidas:** a referência põe o ataque de alta prioridade da fase 3 numa classe que ainda não lemos
(`AttackFighterMind`); supomos que é o ataque adjacente, como o da IA 1. Confirmar na próxima leitura.

- Volta 6: a IA 2 no código: buff, ataque adjacente, **cura** de aliado ferido (`Fight::monster_heal`, o próprio conta,
  o mais próximo primeiro), depois andar até o mais próximo. A IA 1 não cura (teste à parte).

## 7. O andar até o alcance (`moveToAttack`, volta 7)

Regra da referência (`Function.moveToAttack`, leitura de 25/11): o monstro só anda se não pode lançar o feitiço de onde
está e não está colado ao alvo. Antes de andar, se o alcance mínimo do feitiço é maior que 1 e ele está perto demais,
procura uma casa vizinha livre mais longe do alvo, uma de cada vez, até o alcance mínimo (no máximo 30 tentativas).
Se não está perto demais, anda pelo caminho mais curto e para na primeira casa de onde o feitiço alcança o alvo, sem
passar do PM.

**O que é nosso nesta volta:**
- o recuo: `Fight::retreat` anda uma casa por vez para a primeira vizinha livre mais longe do alvo (ordem das direções,
  o primeiro achado, como a referência), até chegar ao alcance mínimo ou gastar o PM;
- o andar normal (`walk_monster`) já parava na primeira casa dentro do alcance, então não mudou;
- não portamos a linha de visão nem a escolha de casa para feitiço de linha (`isLineLaunch`): nosso alcance é só de
  distância, como já era em `monster_turn`.

**Dúvidas:** a referência testa `canCastSpell1`, que inclui linha de visão quando o feitiço a exige; nós não temos esse
dado no `Chosen`, então o alcance é só por distância. A referência também desiste quando o caminho para o alvo não
passa por uma casa de alcance; aqui o recuo simplesmente para quando não há vizinha mais longe.

**Testes:** `a_monster_too_close_for_its_spell_steps_back_and_then_casts_it` (fight-level: o monstro colado ao herói
recua a distância 2 e lança; o herói perde só os 4 do feitiço, sem golpe corpo a corpo).

## 8. A fase 3 da IA 2 é o ataque sem andar de qualquer alcance (`AttackFighterMind`, volta 8)

Leitura de 25/11 de `util/newia/. A dúvida da seção 6 fica resolvida: a fase 3 **não** é só o
ataque adjacente.

- Alvos: os inimigos vivos, ordenados pelo tamanho do caminho até eles (menor primeiro).
- Prioridade alta, para cada alvo e feitiço de dano: se o feitiço alcança o alvo **de onde o monstro está** (alcance do
  feitiço, e a linha quando é o caso), ele entra como ação de alta prioridade. Não anda.
- Prioridade baixa (só se não houve alta): andar até um lugar de onde o feitiço alcance e atacar. É a fase 5 da IA 2.
- Os feitiços de teletransporte (efeito 4) e de linha (efeito 6) têm regras próprias; não os portamos.

**O que muda para nós (volta 8):** na IA 2, o ataque sem andar passa a valer para qualquer inimigo ao alcance, não só
para o adjacente, e vem **antes** da cura (fase 3 antes da fase 4), como na referência. A IA 1 continua só com
adjacentes, porque a leitura dela (seção 2) é esta.

**Nosso:** o alvo é o inimigo ao alcance mais próximo (distância de grade, depois o menor número), no lugar do caminho
mais curto; o feitiço é o primeiro da lista do grau que cabe no alcance e no PA, como já era. A linha de visão continua
de fora (nosso `Chosen` não tem o dado).

**Nota:** a jogada sem andar a alcance já existia no caminho geral de `monster_turn` (depois da cura). A mudança é só de
ordem para a IA 2 e de alcance para o ataque antes da cura.

## 9. O passo de invocação (volta 9)

- **IA 1 não invoca.** Lida de `type/ (25/11): as fases são buff (`BuffFighterMind`), ataque aleatório
  (`RandomAttackFighterMind`) e andar até o mais próximo. Não há passo de invocação; por isso a IA 1 não ganha nada.
- **IA 2 invoca primeiro** (`InvocationFighterMind`, antes do buff): só se o número de invocações vivas é menor que o
  total da característica 182. Alvos: inimigos, pelo caminho mais curto. Feitiço de invocação que alcança uma casa
  livre: se o alcance máximo é 1 ou menos, a casa é vizinha do próprio monstro; senão, vizinha do alvo.

**O que é nosso:**
- `Fight::summon_step` (IA 2): usa o primeiro feitiço do grau com efeito 181 que cabe no PA e tem casa livre; a casa é
  vizinha do monstro (alcance até 1) ou vizinha do inimigo mais perto. O efeito 181 é o `summon_effect` que já existia;
  o gasto de PA e a mensagem do lançamento só saem se a invocação saiu de fato.
- Uma invocação por turno; depois a IA 2 segue com buff, ataque e cura no mesmo turno. A referência repete a fase 1
  enquanto couber (o laço de passos não está portado).
- O limite de invocações é o nosso `summon_limit` (um, mais o que os buffs de 182 somarem). **Dúvida:** a referência
  compara com o total da característica 182 do monstro; não sabemos se o valor base de um monstro é zero (então nunca
  invocaria sem buff) ou se o nosso um é o certo para o grau. Ficou o nosso, a confirmar.

**Testes:** `ia_2_summons_next_to_the_nearest_foe_once_while_it_has_room_and_ia_1_does_not` (fight-level: a
invocação aparece vizinha do herói, não surge segunda enquanto a primeira vive, e a IA 1 não invoca).

**Ficou de fora:** os chefes e os feitiços de invocação de classe (`invoctantaIfPossible`, estados 35 a 38 com os
monstros 424, 1091 e 1092): dependem de estado de luta que ainda não existe.

## 10. A IA 3 (leitura de 25/11, volta 10)

Lida de `type/: seis fases em laço, com a mesma ordem da IA 2 nas cinco primeiras:
1. invocação (`InvocationFighterMind`); 2. buff; 3. ataque de alta prioridade, sem andar; 4. cura; 5. ataque (alta
prioridade, senão andar e atacar). Até aqui, a IA 3 é a IA 2.
6. **Sexta fase, não portada:** sem alvo ao alcance, a IA 3 tenta buff de inimigo e armadilha (não portados) e depois
   afasta-se do inimigo mais próximo com `Function.moveFarIfPossible` (não localizado na leitura desta volta; o
    tem 2035 linhas e as janelas lidas não o mostraram).

**Nosso (volta 10):** a IA 3 usa a cadeia da IA 2 (invocação, buff, ataque sem andar, cura, andar até o alcance) e
não tem a fase 6: quando não há o que atacar, ela se comporta como antes (anda até o alcance, como a IA 2). Isso é a
diferença que fica de fora. Teste: `ia_2_and_ia_3_attack_a_foe_in_reach_before_they_heal_an_ally` e o teste de invocação
cobrem a IA 3 nas mesmas decisões.

## 11. As IAs de invocação (item 5, volta 11): bloqueado, lido em parte

- **`Blocker` (clone):** lido. Ordem: achar o inimigo mais próximo; andar ao lado dele (`moveNearIfPossible`) ou andar
  em volta (`moveautourIfPossible`); depois lançar o melhor feitiço de dano (`getBestSpellForTargetDopeul`) e repetir.
  **Bloqueado:** (a) nossas lutas não têm clones (nenhum lutador de clone no modelo), então não há quem use a IA;
  (b) `moveNearIfPossible` e `moveautourIfPossible` não foram localizados em .
- **`Lapino` (IA 102):** lido. Ordem: achar o aliado mais próximo que não é invocação (`getNearestFriendNoInvok`);
  sem aliado, anda para longe (`moveFarIfPossible`); com aliado, buff, depois cura (`HealIfPossible`, com o limite 95);
  a classe base é `AbstractNeedSpell`. **Bloqueado:** `getNearestFriendNoInvok`, `HealIfPossible`, `moveFarIfPossible`
  e `AbstractNeedSpell` não foram localizados.
- **`Chafer` (IA 100) e `Tonneau` (IA 107):** não lidos nesta volta.
- Os números 100, 102 e 107 vêm da tabela `monstros.txt`, que não está neste repositório (carregada de fora), então não
  dá para contar aqui quais monstros as usam.
- **Localização:** `moveFarIfPossible` (também usado na fase 6 da IA 3, seção 10) é o que destrava mais coisas. Não está
  nas janelas 0-160, 160-240 (não lida), 1380-1420, 1500-1880, 1880-2035. Próximo passo: ler  nas
  janelas 240-1380 e 1420-1500, de 80 em 80 linhas, procurando `moveFarIfPossible`, `moveNearIfPossible`,
  `moveautourIfPossible`, `HealIfPossible` e `getNearestFriendNoInvok`.

## 12. Índice de  (volta 12, só documentação)

Mapa de `servidor-java/game/org/the reference/locos/fight/ia/util/ (2035 linhas, lido inteiro em janelas de
120 linhas). Linhas contadas à mão e conferidas: o fim de cada janela bate com o conteúdo, e a última chave da classe cai
na linha 2035. Nada aqui foi portado. Cada volta seguinte lê só as janelas indicadas.

| Linhas | Método | O que faz (nosso resumo) |
|---|---|---|
| 24-29 | classe `Function`, `getInstance` | Singleton de acesso. |
| 31-58 | `IfPossibleRasboulvulner` | Lança o feitiço 1039 no alvo se houver 14 PA; sem alvo devolve 666. |
| 60-127 | `invoctantaIfPossible` | Invocação antiga: estados 35 a 38 escolhem o feitiço de invocação 1107 a 1110; acha célula perto do inimigo mais próximo. |
| 129-137 | `hasMobInFight` | Diz se há monstro vivo de um template dado na luta. |
| 139-159 | `tpIfPossibleRasboul` | Lança o feitiço 1041 no alvo. |
| 161-169 | `findSpell` | Acha o feitiço do lutador pelo id. |
| 171-265 | `moveNearIfPossible` | Anda pelo caminho até ficar ao lado do alvo, limitado aos PM. |
| 267-294 | `getMaxCellForTP` | Escolhe a última célula livre do caminho até o alvo, dentro de uma distância. |
| 296-351 | `attackBondIfPossible` | Lança feitiço com efeito 4 ou 6 e devolve a duração. |
| 353-551 | `moveFarIfPossible` | Anda para a célula que mais afasta os inimigos (soma das distâncias, 10 rodadas), dentro dos PM; devolve passos x 500 ou 0. |
| 553-597 | `testCotes` | Testa se a passagem entre duas células cruza a borda do mapa. |
| 599-632 | `invocIfPossible` | Invoca com limite dado pelo efeito 182 e feitiço com efeito 181. |
| 634-658 | `invocIfPossibleloin` | Igual à anterior, com lista de feitiços dada e aproximação ao inimigo. |
| 660-688 | `getInvocSpell` | Feitiço do lutador com efeito 181 que pode ser lançado na célula. |
| 690-718 | `getInvocSpellDopeul` | Igual à anterior, numa lista dada. |
| 720-797 | `HealIfPossible` (4 args, devolve int) | Cura a si (se autoSoin) ou o aliado mais ferido abaixo do limite e abaixo de 95%; devolve duração ou 10. |
| 799-874 | `HealIfPossible` (3 args, devolve boolean) | Versão booleana da cura, com limite de 100. |
| 876-892 | `buffIfPossible` (3 args) | Lança o melhor buff no alvo. |
| 894-922 | `getBuffSpell` | Escolhe o buff (tipo 1) de maior influência para o alvo. |
| 924-940 | `buffIfPossible` (4 args) | Buff com lista de feitiços dada. |
| 942-959 | `getBuffSpellDopeul` | Melhor buff numa lista dada. |
| 961-991 | `getHealSpell` | Melhor cura por influência (efeito 108). |
| 993-1090 | `moveautourIfPossible` | Anda em volta do alvo, até uma célula perto dele, dentro dos PM. |
| 1092-1194 | `moveenfaceIfPossible` | Anda até ficar em linha com o alvo, numa distância dada. |
| 1196-1215 | `getNearestFriendNoInvok` | Aliado vivo mais próximo que não é invocação. |
| 1217-1236 | `getNearestFriend` | Aliado vivo mais próximo, sem oculto; invocação só se o próprio for invocação. |
| 1238-1257 | `getNearestEnnemy` | Inimigo vivo mais próximo; invocação entra só com a flag. |
| 1259-1295 | `getLowHpEnnemyList` | Inimigos vivos em ordem de PDV crescente. |
| 1297-1348 | `attackIfPossible` | Ataque: feitiço de dano para o inimigo de menos vida, ou melhor zona; lança. |
| 1350-1386 | `getInfluence` | Pontua um feitiço de dano pela soma dos efeitos (tabela de pesos). Portada como `get_influence` (§48, sem chamador ainda). |
| 1388-1444 | `getBestSpellForTargetDopeul` | Combina até três feitiços de dano dentro dos PA e escolhe o de maior influência. |
| 1446-1503 | `getBestTargetZone` | Procura célula de lançamento com mais alvos na zona; devolve célula + 1000 x alvos. |
| 1505-1517 | `calculInfluenceHeal` | Influência de cura (só efeito 108). |
| 1519-1650 | `calculInfluence` | Pontua os efeitos de um feitiço (tabela grande); soma para o próprio lado, subtrai do outro. |
| 1652-1654 | `moveToAttack` (4 args, alvo) | Atalho: chama o de 5 args com a célula do alvo. |
| 1656-1777 | `moveToAttack` (5 args) | Anda até poder lançar o feitiço, ou até a linha do alvo; pode parar antes. |
| 1779-1827 | `moveToCell` (privado) | Monta o caminho até a célula, valida com `isValidPath` e executa. |
| 1829-1864 | `getCellToBeInTheSameLine` | Escolhe célula em linha com o alvo, dentro do PO máximo. |
| 1866-1885 | `getBestBuffSpell` | Melhor buff por influência, sem lista. |
| 1887-1905 | `getBestHealSpell` | Melhor cura por influência, sem lista. |
| 1907-1919 | `getSpellByPo` | Feitiço de maior alcance que não passa de um PO dado. |
| 1921-1949 | `getEnnemyWithDistance` | Inimigo dentro de uma faixa de distância; o mais perto. |
| 1951-1953 | `tryCastSpell` (Fighter, id) | Lança o feitiço do id contra a célula do alvo. |
| 1955-1962 | `tryCastSpell` (GameCase, id) | Lança o feitiço do id numa célula. |
| 1964-1966 | `tryCastSpell` (IA, alvo, feitiço) | Lança e devolve se teve sucesso. |
| 1968-1984 | `getCellsAround` | Células livres nas quatro diagonais. |
| 1986-2024 | `getCellsAvailableAround` (4 args) | Células livres ao redor, com opção de dois anéis. |
| 2026-2028 | `getCellsAvailableAround` (lutador) | Atalho a partir do lutador. |
| 2030-2034 | `cellAvailable` (privado) | Célula sem lutador, andável e sem armadilha. |

**Achados:**
- `getNearestFriendNoInvok`, `HealIfPossible`, `moveFarIfPossible`, `moveNearIfPossible`, `moveautourIfPossible` e
  `moveenfaceIfPossible` estão todos neste arquivo: a seção 11 estava certa em procurar aqui, e o bloqueio acaba.
- `AbstractNeedSpell` não aparece em ; é preciso outro arquivo (a classe base do Lapino).
- Dúvida: em `moveNearIfPossible` (171-265), o laço de fallback (`cellID2`) não atualiza `cellID`. Quem portar deve
  decidir se copia o efeito real (nenhum) ou o que o código pretendia. Nosso: copiar o efeito real.
- `calculInfluence` (1519-1650) tem um `case 265` sem `break`, caindo no `case 765`. Copiar exatamente, com nota.

## 13. Helper `getNearestFriendNoInvok` (volta 13)

Regra da referência (linhas 1196-1215, seção 12): entre os lutadores da luta, o aliado mais próximo do próprio lutador
que esteja vivo, não seja ele mesmo e não seja invocação. A condição de invocação, lida, reduz-se a "não é invocação".
Devolve nenhum se não há aliado.

**Ordem:** percorre os lutadores; a distância é a da grade (`grid.distance`); o menor vence.

**Nosso:** "invocação" é `summoner.is_some()` (o campo que a volta 9 já usa). Empate de distância vence o id menor, como em `nearest_foe` (nosso; a referência fica com o primeiro da lista).

**Nada chama o helper ainda.** O teste de luta (`Fight::pass` isolando a decisão) vem com o Lapino (volta seguinte),
que é o primeiro a usá-lo. Nesta volta, o teste é só do helper.

**Dúvidas:** a referência compara o time pelo `team2`, que pode não ser o mesmo que o nosso `team`. Assumimos que são
iguais para monstros e personagem (um lado da luta cada). Se o gerador da ferramentas externas mostrar o contrário, revisar.

## 14. Helper `moveFarIfPossible` (volta 14, usado pela fase 6 da IA 3 e pelo Lapino sem aliado)

Regra da referência (linhas 353-551, seção 12): o monstro anda para longe dos inimigos, um passo de cada vez, nunca
mais que os PM. A cada passo, escolhe entre as quatro células vizinhas em diagonal (desvios +15, +14, -15, -14) a que
deixa mais inimigos mais longe do que estão agora. Ao fim, anda pelo caminho até a célula escolhida, no máximo até
os PM. Devolve o número de passos (x 500, valor que o chamador não usa como distância).

**Ordem da referência:**
1. Lista dos dez inimigos vivos mais próximos, por distância a partir do monstro, sem repetir célula (`cell[]`,
   `dist[]`).
2. Até PM + 1 passos: a partir da célula atual, testa as quatro vizinhas; conta quantos inimigos da lista ficam mais
   longe da vizinha do que do monstro; escolhe a vizinha com mais inimigos afastados (estritamente mais que zero).
   A célula escolhida entra em `caseUse`, e não se volta a ela.
3. Destino inválido (fora de 15 a 463, igual à própria célula ou não andável) ou sem PM: nada.
4. Caminho A* até o destino, cortado nos PM.

**Nosso:**
- Vizinhas: `grid.neighbor` com as direções ímpares (1, 3, 5, 7), que são as quatro diagonais do modo de luta (as
  mesmas somas +15, +14, -15, -14). A checagem de borda, que a referência faz com `testCotes`, já está dentro de
  `neighbor`, que devolve -1 na borda.
- Checagem de borda a partir da célula em que o passo começa. A referência, depois de escolher uma vizinha, testa as
  seguintes a partir da escolhida (não da de partida). Isso é um detalhe do código, não uma regra de jogo: não copiamos.
- Ocupação: célula com lutador vivo (fora o próprio monstro) não serve; igual ao `retreat`.
- Caminho: `find_path` com os obstáculos da luta; o monstro anda no máximo pelos PM.
- A referência repete o destino duas vezes em `caseUse` quando não há melhora; nós não guardamos a repetição.
- Sem inimigo, nada anda (a conta dá zero em todo passo).

**Ainda sem chamada na luta.** O teste de luta (`Fight::pass`) vem com a fase 6 da IA 3 ou com o Lapino. Esta volta
testa só o helper `Fight::far_from_foes`, que devolve as células a andar, e a luta não muda.

**Dúvidas:** o número de passos da referência é PM + 1 (`i <= PM`); nós usamos PM (o corte do caminho cobre o resto).
Se a fase 6 mostrar diferença, revisar.

## 15. Helper `HealIfPossible` (volta 15, usado pelo Lapino)

Nota de processo: nesta volta o código saiu antes da escrita desta seção (erro meu, corrigido aqui). A regra abaixo é
a lida na seção 12 (linhas 720-797, forma com inteiro; a forma com booleano, 799-874, não é usada pelo Lapino).

**Regra da referência:** com `autoSoin`, o lutador cura a si mesmo se a sua fração de vida (`pdv * 100 / pdvMax`) está
abaixo do limite e abaixo de 95. Sem `autoSoin`, cura o aliado vivo de menor fração abaixo do limite e de 95, desde que
um feitiço de cura alcance a célula dele; o limite passa a ser a fração desse aliado a cada escolha. Feitiço de cura é
o que só tem efeito 108 (`calculInfluenceHeal`), com influência 100 por valor médio. Devolve 0 quando curou; diferente
de 0 quando não (o Lapino testa `== 0`).

**Nosso:**
- `heal_if_possible` devolve `true` quando curou (o 0 da referência). Aliados em ordem de id, para o empate ficar
  estável; a referência segue a ordem da lista.
- Influência: média de `min` e `max` no lugar do valor médio do dado (`getMiddleJet`), que não temos ainda.
- Alcance e PA: `best_heal` exige o PA e o alcance do feitiço, como `canCastSpell1`.
- O corpo do lançamento saiu de `monster_heal` para `cast_heal`, sem mudar o comportamento (testes da IA 2 seguem verdes).

**Ainda sem chamada na luta:** o Lapino é o primeiro chamador. Testes: `the_heal_goes_to_the_hurt_ally_with_the_lowest_share_first`,
`a_monster_heals_itself_only_under_the_limit_and_not_above_95_percent`, `an_ally_above_the_limit_or_a_monster_without_a_heal_spell_is_not_healed`.

**Dúvidas:** a referência pode curar com um feitiço que não alcança a célula escolhida se a checagem de alcance usar a
célula errada; não verificado. Nosso: alcance da célula do aliado, como na leitura.

**Decisão (volta 15):** `moveNearIfPossible` e `moveautourIfPossible` não serão portados enquanto só o `Blocker` os
usa, e o `Blocker` continua bloqueado (sem clones na luta).

## 16. A classe base `AbstractNeedSpell` e o que o Lapino usa dela (volta 16)

Lida nesta volta:  inteira (89 linhas),  inteira (71 linhas) e `getBestBuffSpell`
(1866-1892).

**Regra da referência:** a classe base monta cinco listas a partir dos feitiços do monstro:
- `BUFF`: feitiços de tipo 1;
- `GLYPH`: tipo 4;
- `INVOCATION`: feitiços com efeito 181;
- `CAC`: tipo 0, sem efeito 4 nem 6, com alcance máximo menor que 3;
- `HIGHEST`: tipo 0, sem efeito 4 nem 6 (ou o 805), com alcance máximo maior que 1.

O Lapino não usa as listas `GLYPH`, `INVOCATION`, `CAC` nem `HIGHEST`. Ele só depende de dois pontos da base: o
construtor (que monta as listas, mas não é chamado pelo Lapino para decidir nada além de `buffs`) e o uso indireto
de `getBestBuffSpell`, que filtra o tipo 1 e escolhe pela influência (`calculInfluence`, ainda não portado).
`getBestBuffSpell` percorre os feitiços do monstro e guarda o de maior influência entre os de tipo 1.

**Ordem do Lapino (volta 17, não nesta):** sem aliado não-invocação, anda para longe; com aliado, na fase 0, escolhe o
melhor buff para o aliado e lança (ou anda até poder lançar); nas fases 1 e 2 tenta cura; na fase 3 anda para longe.

**Nosso nesta volta:**
- A tabela `feiticos.txt` não traz o tipo (já dito na seção 2). O tipo 1 é deduzido dos efeitos, como em
  `Fight::monster_buff`: sem dano, sem cura, sem invocação e com algum efeito de duração.
- Esse critério sai de `monster_buff` e vira uma função pura (`is_buff_level`), usada pelos dois. O comportamento não
  muda; os testes da IA 1 continuam os mesmos.
- A escolha do melhor buff (`calculInfluence`) continua não portada. Enquanto isso, o nosso fica com a primeira
  regra de `monster_buff` (ordem de id e de feitiço), e não com a maior influência.
- As listas `GLYPH`, `INVOCATION`, `CAC` e `HIGHEST` ficam fora: nenhuma IA portada as usa ainda. Quando `Chafer` ou
  `Tonneau` as pedirem (volta 19 ou 20), porta-se a que faltar.

**Dúvidas:**
- A dedução "buff = sem dano, sem cura, sem invocação e com duração" pode pegar feitiços que a referência não tem como
  tipo 1, e deixar de fora outros. Não verificado com os tipos reais: nosso, até a tabela trazer o tipo.
- A referência ordena os buffs pela influência; sem ela, o Lapino pode lançar um buff diferente do que a referência
  escolheria.

## 17. O andar até poder lançar para um aliado (`moveToAttack`, 5 argumentos, volta 17)

Lido nesta volta:  1651-1775 (o atalho de 4 argumentos, 1651-1653, e o de 5, 1656-1775). Só o caminho
com `doneMove = true` (é o único que o Lapino chama) entra nesta volta.

**Regra da referência:** o monstro anda até poder lançar o feitiço no alvo, se:
1. tem PM;
2. não pode lançar daqui (`canCastSpell1` falso), o feitiço pode ser lançado (`canLaunchSpell`), e o alvo não está
   encostado nele;
3. há caminho (A*) até a célula do alvo.

Então anda pelo caminho, no máximo o PM do monstro e até a primeira célula de onde pode lançar (inclusive). Se nenhuma
célula do caminho serve, anda o PM inteiro na direção do alvo. Devolve verdadeiro se andou. Se o PM acaba antes da
célula de lançamento, a parada é a última célula alcançada.

**Fora desta volta (nosso ou adiado):**
- Passo de afastamento quando o alvo está perto demais (`dist < minPO`, com `minPO > 1`): não portado. Nenhum dos
  feitiços de cura dos monstros portados tem alcance mínimo acima de 1; se tiver, a referência anda para longe antes.
- Linha de lançamento (`isLineLaunch`, `getCellToBeInTheSameLine`): não portada. Ajustar a célula do alvo para ficar
  na mesma linha.
- `doneMove = false` (só dizer se pode andar até lançar, sem andar): não portado, sem chamador.

**Nosso:**
- `canCastSpell1` vira: AP do monstro cobre o custo e a distância está no alcance do nível. Sem linha de visão, como
  `best_heal` (não temos a verificação de linha ainda).
- `canLaunchSpell` não foi localizado no repositório de referência (a busca de texto do CI não achou; a busca global
  está desligada). Nosso: o mesmo teste de AP. Dúvida aberta.
- O caminho é o `find_path` da nossa grade, com a célula do aliado livre como destino, como `approach` faz com o herói.
- A função devolve se andou; quem chama (o Lapino, volta 18) decide o que vem depois.

**Teste:** a função é privada, então o teste de luta (`Fight`) a chama direto, como os testes de `approach`. Cenários:
o monstro longe anda até o alcance e para na primeira célula de lançamento; já no alcance, não anda; sem PA, não anda;
com PM 1, anda uma célula e para.

## 18. O Lapino (IA 102, volta 18)

Lido nesta volta:  inteiro (71 linhas, já lido na volta 16 e usado aqui). Nada novo da referência além do
que está nas seções 15 a 17.

**Regra da referência, por passo (`apply`):**
- Se parado, sem vez ou sem contagem, para de vez (`stop`).
- Sem aliado não-invocação: anda para longe (`moveFarIfPossible`). A fase NÃO avança.
- Com aliado, pela fase (`flag`):
  - **fase 0 (buff):** pega o melhor buff para o aliado. Se pode lançar daí, tenta andar até poder lançar; se andou,
    `count = 4`, `flag = -1` (a fase 0 volta depois do passo). Se não andou, lança no aliado.
  - **fases 1 e 2 (cura):** pega a melhor cura para o aliado. Sem cura, não faz nada. Se a cura tem alcance 0, cura a
    si mesma (`count = 4`, `flag = 0`). Senão, anda até poder curar o aliado (`count = 3`, `flag = 0`). Senão, cura
    a aliado de menor fração abaixo de 95 (`HealIfPossible`, falso; `count = 3`, `flag = 0`). Senão, cura a si
    mesma abaixo de 95 e para de vez (`stop = true`).
  - **fase 3:** anda para longe (`moveFarIfPossible`).
- A fase soma 1 depois de cada passo com aliado (a fase 3 vai a 4 e não tem mais ação).
- A contagem desce 1 depois de cada passo.

**Nosso:**
- Contagem de 4 por turno (a referência fixa o valor no construtor; não lido, seção 3: 3 ou 4). Dúvida.
- Estado (`flag` e `stop`) fica no lutador, de um turno para o outro, como na referência. A contagem começa em 4 a cada
  turno (nosso; a referência não repõe no turno, só no passo que age). Dúvida.
- Melhor buff: o primeiro buff (regra de `is_buff_level`, §16) que o PA paga, sem buff igual já no aliado. Sem
  `calculInfluence`, então não é o de maior influência. Dúvida.
- `canLaunchSpell` = PA do feitiço (seção 17).
- Cura: `best_heal` (volta 15, influência média), e `HealIfPossible` (volta 15).
- Lançamento de buff no aliado: o corpo de `cast_heal` (que serve a qualquer feitiço de alvo, apesar do nome).
- Tempos de espera (1000 a 2000 ms) fora.
- O Lapino não ataca: é o único caminho do turno dele (não passa pelas fases 1 a 3 da IA 2).

**Dúvidas:**
- Se a contagem desce antes ou depois do próximo passo (aqui: depois do passo, como a leitura).
- Se o Lapino começa com a contagem da referência ou com a do grau.
- O buff escolhido pela influência pode ser outro.

**Feito (volta 18):** `Fight::lapino_turn` (máquina de estados com `flag` e `stop` guardados no lutador, em
`IaState`, e contagem de 4 por turno), ligada em `monster_turn` pelo número `LAPINO_IA` (102). Testes de luta:
`a_lapino_buffs_its_hurt_ally_and_then_heals_it_in_the_same_turn` e
`a_lapino_without_a_friend_walks_away_from_its_foes`. Testes: 524, todos verdes; clippy limpo.

## 19. O Chafer (IA 100, volta 19): lido, sem código ainda

Lido nesta volta:  inteiro (118 linhas, uma janela). Os auxiliares que ele usa estão no índice da seção 12
(linhas citadas abaixo); não foram lidos nesta volta.

**Correção de nota antiga:** as seções 11 e 15 dizem que `moveNearIfPossible`, `moveautourIfPossible` e
`getNearestFriendNoInvok` "não foram localizados". O índice da seção 12 já os lista (171-265, 993-1090 e 1196-1215).
O que falta é lê-los, e a seção 15 adiou o porte só porque o `Blocker` era o único que os usava.

**Regra da referência, por passo (`apply`):**
- Começa na fase -1 se o monstro é o modelo 1108; senão, na fase 0.
- Sem alvo, sorteia (1 em 3) entre o aliado mais próximo e o inimigo mais próximo. Sem alvo nenhum, anda para longe.
- **Fase -1 (buff em si):** o buff de tipo 1 de si mesmo (`getBuffSpell`, 894-922); se pode lançar e lança, 1500 ms.
- **Fase 0 (aproximar):** se há inimigo ao redor da célula, anda em volta do alvo (`moveautourIfPossible`); senão anda
  até ficar ao lado dele (`moveNearIfPossible`); se não andou e o aliado está a mais de 1, o alvo vira o inimigo,
  `count = 4` e `flag = -1`.
- **Fases 1, 2 e 3 (lançar):** o melhor feitiço para o alvo (`getBestSpellForTargetDopeul`, 1388-1444). Se lança:
  - com limite de um lançamento por alvo: escolhe outro inimigo ao redor (aleatório), ou troca amigo e inimigo;
    `count = 4`, `flag = -1`;
  - sem limite: `count = 4`, `flag = -1`, alvo nulo, 1000 ms.
  Se não lança: anda até ficar ao lado do alvo (2000 ms); se não pode, para de vez.
- Ao fim de cada passo com alvo: `flag++`. Com PA e PM zerados, para de vez.

**Nosso (a decidir na volta de código):**
- O sorteio (`Formulas.getRandomValue`) não é reproduzível: nosso é determinístico (a regra vai ser escolhida quando
  o código sair; candidato: o aliado se há um, senão o inimigo).
- `canLaunchSpell` = PA (como no Lapino, §17).
- `getBuffSpell` = a primeira buff de si que o PA paga (como `lapino_buff`, §18), sem `calculInfluence`.
- `getEnemyFighterArround` (`PathFinding`, fora do índice): não lido. Nosso: primeiro inimigo vivo ao redor, por id.
- Limite de lançamento por alvo (`getMaxLaunchByTarget`): o nosso `feiticos.txt` não traz esse campo. Dúvida: tratar
  como sem limite.

**O que bloqueia o código, em ordem:**
1. `moveNearIfPossible` (171-265): ler na volta 20. Nota: o laço de fallback não atualiza `cellID` (seção 12).
2. `moveautourIfPossible` (993-1090): ler depois.
3. `getNearestFriend` (1217-1236) e `getNearestEnnemy` (1238-1257): nosso tem `nearest_friend_no_summon` e `nearest_foe`;
   falta a regra de invocação (`getNearestFriend`: invocação só se o próprio for invocação).
4. `getBestSpellForTargetDopeul` (1388-1444): combina até três feitiços de dano dentro do PA; precisa de `calculInfluence`
   para dano, que o `Blocker` também pede. Pode ficar para depois da fase 0.
5. `PathFinding.getEnemyFighterArround`: fora do índice, ler quando for preciso.

**Dúvidas:** o sorteio (1 em 3) e o limite de lançamento por alvo são os maiores pontos sem leitura de dados.

## 20. `moveNearIfPossible` (volta 20): lido e especificado antes do código

Fonte:  171-265 (uma janela de 96 linhas, lida nesta volta). Vale para qualquer lutador com PM que queira
ficar ao lado de um alvo; o `Blocker` (clone) continua sem uso, porque não temos clones.

**Regra, na ordem do código original:**
1. Sem luta, sem F, sem T, ou com `F.getCurPm <= 0`: não anda (falso).
2. Sem célula de F ou sem célula de T: não anda.
3. Se F já está ao lado de T (`isNextTo`): não anda.
4. Calcula `cellID` (a célula ao redor de T mais perto de F, `getNearestCellAround`). Se der -1, percorre os inimigos de
   menor vida num laço procurando outra célula. **Esse laço não atualiza `cellID`**, e `cellID` não é usado depois: o
   caminho é sempre até a célula de T. Efeito real desse passo: nenhum. **Nosso:** não portar o cálculo, porque ele não
   muda nada; esta nota é o registro.
5. Caminho mais curto de F até a célula de T (`AStarPathFinding`). **Nosso:** as outras criaturas vivas são obstáculos;
   a célula de T fica livre para o próprio caminho (o mesmo critério de `move_to_cast`).
6. Anda pelos primeiros `min(PM de F, tamanho do caminho)` passos e **para na primeira célula ao lado de T**. O original
   não corta ao lado de T; ele corta só pelos PM. **Nosso:** o corte ao lado de T segue o nome e a descrição do índice
   (§12, "até ficar ao lado do alvo"). Dúvida: se o `AStarPathFinding` já para ao lado do alvo, o corte é redundante e
   o resultado é o mesmo.
7. O movimento sai como em `walk_steps`: gasta um PM por passo, manda o caminho e o gasto de PM. Se a luta recusa o
   movimento (o original devolve `onFighterMovement`), o resultado é falso e nada muda.

**Dúvidas:** (a) o original acha a direção com `getDirBetweenTwoCase` e, se der 0, devolve falso antes de mover; nossos
passos vêm de uma grade já validada, então o caso não aparece aqui; (b) `isNextTo` é a distância 1 (igual a `move_to_cast`).

**Testes previstos (luta de `started()`):** anda até o PM e fica longe do alvo quando o alvo está longe; para ao lado do
alvo quando ele está ao alcance; não anda quando já está ao lado ou sem PM; nenhuma casa do caminho é de outro lutador.

## 21. `getLowHpEnnemyList` e `moveautourIfPossible` (volta 21): lidos, parte portada

Fontes:  1259-1296 (`getLowHpEnnemyList`, na lista da seção 12) e 993-1091 (`moveautourIfPossible`, lido
nesta volta, janela de 99 linhas). O `moveautourIfPossible` ainda não foi portado, porque depende de
`getNearestCellAroundGA`, que não está no índice da seção 12 e ainda não foi lido (próxima volta).

**`getLowHpEnnemyList` (regra):** os inimigos de F são os vivos, não ocultos, de outro time, que não são F. A função
escolhe o de menor PDV a cada passo (comparação estrita, então o primeiro achado ganha o empate) e devolve tudo.
**Dúvida que muda o resultado:** o retorno é um `HashMap<Integer, Fighter>`. Quem percorre esse mapa (o laço de
fallback do `moveautourIfPossible` e o do `moveNearIfPossible`) vê a ordem do próprio mapa, que segue a chave (o id),
e não o PDV. Ou seja, a intenção "menor PDV primeiro" se perde no consumidor. **Nosso:** portar a intenção do nome
(PDV crescente; empate pelo menor id, para ser determinístico). Não reproduzimos a ordem de baldes do `HashMap` do Java.
Nossa luta não tem ocultos, então esse filtro fica sem efeito (nosso).

**`moveautourIfPossible` (o que já se sabe):**
1. As mesmas guardas de `moveNearIfPossible` (§20), mas o resultado é um número: 0 quando não anda.
2. `cellID` = `getNearestCellAroundGA` (célula ao redor de T), e aqui o `cellID` **é usado**: se der -1, o laço dos
   inimigos de menor PDV troca `cellID` pela primeira célula ao redor deles que achar. Diferente do §20.
3. Caminho mais curto de F até `cellID`; anda pelos primeiros `min(PM, tamanho)` passos, contando cada passo.
4. Se a luta recusa o movimento, o resultado é 0; senão, é `passos x 500`. Nosso: a contagem de passos vai para o
   chamador; o fator 500 é a pontuação do original e só entra quando houver chamador que a use.
5. Diferença para §20: aqui o caminho vai até a célula escolhida ao redor de T, não para ao lado de T.

**Pendente:** o significado exato de `getNearestCellAroundGA` (qual célula ao redor, e a regra de desempate), que decide
o destino. Próxima volta: ler esse método antes de portar o `moveautourIfPossible`.

## 22. Onde mora `getNearestCellAroundGA` (volta 22): só localização, sem código

 importa `org.the reference.locos.common.PathFinding`, então os métodos de célula ficam em
`servidor-java/game/org/the reference/locos/common/ (1399 linhas). A busca por texto do CI não indexa
esse ref; a localização foi por janelas. Lidas nesta volta: 1-120, 380-720 (e 490-600, dentro dessa janela).

- `isNextTo(map, a, b)`: vizinhas quando `b` é `a+14`, `a+15`, `a-14` ou `a-15` (id de casa, não distância). Confere com
  a nossa `grid.distance == 1` na grade atual; a confirmar com o mapa real (nosso).
- `getAvailableCellArround` (linha ~477, outro método, não o pedido): **sorteia a ordem das direções**
  (`Formulas.shuffleCharArray`) e devolve a primeira casa livre, andável em luta e fora de `cellsUnavailable`; senão 0.
  Isso é aleatório. Não diz como é a versão `GA`, que é a que `moveautourIfPossible` usa; o nome de `getNearestCellAround`
  (sem GA) ainda não foi visto nas janelas lidas.
- `getNearestligneGA` (linhas ~560-620): escolhe a casa que aproxima de `endCell` dentro de `distmin` de `startCell`,
  evitando glifos (spell 476 é exceção). Não é o método pedido.
- **Não localizado ainda:** `getNearestCellAroundGA`. Falta ler as linhas 120-380 e 720-1399, por janelas de 120,
  sem repetir as já lidas.

## 23. O Chafer (IA 100, volta 23): lido de novo na volta 28; código revertido

O código portado na volta 23 (commit 513b661) foi revertido na volta 28, porque tinha regras que não saíram da
referência. Lido nesta volta: `fight/ia/type/invocations/ inteiro (118 linhas, uma janela), em
`servidor-java/game/org/the reference/locos/fight/ia/type/invocations/.

**O que a referência faz (lido, por passo de `apply`):**
- Chamado a cada passo: `friend` = `getNearestFriend`, `enemy` = `getNearestEnnemy(..., true)`.
- Se não há alvo: sorteia `Formulas.getRandomValue(1, 3) == 1` → o aliado (`friend`, só se existe); senão o inimigo
  (`enemy`). **Essa é a probabilidade: 1 em 3 para o aliado, 2 em 3 para o inimigo.** O sorteio é feito só quando o
  alvo é nulo, no começo do passo.
- Sem alvo depois do sorteio: `moveFarIfPossible` (ver §14).
- Fase -1 (começa nela se o modelo do monstro é 1108): buff em si (`getBuffSpell`), 1500 ms.
- Fase 0: se `getEnemyFighterArround` acha inimigo ao redor da casa do Chafer, `moveautourIfPossible` (1500 ms); senão
  `moveNearIfPossible` (1500 ms); se não andou e a casa não mudou, e o aliado (`friend`) está a mais de 1 casa de
  distância, o alvo vira `enemy`, `count = 4`, `flag = -1`.
- Fases 1, 2 e 3: `getBestSpellForTargetDopeul`. Se lança: se `getMaxLaunchByTarget() == 1`, escolhe outro inimigo ao
  redor, aleatório; senão `count = 4`, `flag = -1`, alvo nulo, 1000 ms. Se não lança: `moveNearIfPossible` (2000 ms);
  se não andou, `stop = true`.
- Depois do `switch`: `flag++` em todo passo com alvo (inclusive andar). Não há caso 4: com a fase 4 o `switch` não
  faz nada.
- Com PA e PM zerados: `stop = true`.

**O que ficou sem código (bloqueado, com o motivo):**
1. `getBestSpellForTargetDopeul` ( 1388-1444): não lido. Sem ele, as fases 1 a 3 não têm escolha de feitiço.
2. `getNearestFriend` (1217-1236) e `getNearestEnnemy` (1238-1257): não lidos. Usamos `nearest_friend_no_summon` (regra do
   Lapino) e `nearest_foe`, mas não sabemos se a referência exclui invocações do aliado.
3. `getBuffSpell` (894-922) e o modelo 1108: sem a fase -1.
4. `moveautourIfPossible`: depende de `getNearestCellAroundGA` (§25) e de `getEnemyFighterArround` (,
   não localizado nas janelas 1-380).
5. `count` inicial: o valor vem do construtor (`byte count`), não lido. O 4 que usamos no Lapino também não é lido.
6. `getMaxLaunchByTarget`: vem do feitiço; o nosso `feiticos.txt` não traz o campo (nota de campo).

**Erros do código revertido (para não repetir):** o alvo da fase 0 virou o inimigo de menor PDV (a referência diz o
inimigo mais próximo); a condição de virar foi sobre o alvo (a referência fala do aliado); a fase voltava a 0 depois
da 3 (a referência não tem fase 4, fica parada); andar não contava como passo; o feitiço era o primeiro que cabia
(a referência escolhe por `getBestSpellForTargetDopeul`).

**Lido e certo (pode ser reaproveitado):** o sorteio de 1 em 3 e o momento dele; a regra "alvo vira inimigo" (o
condicional é no aliado); `flag++` em todo passo com alvo; a parada com PA e PM zerados.

## 24. O Tonneau (IA 107, volta 24): lido, bloqueado, sem código

Fonte: `fight/ia/type/invocations/ (63 linhas, uma janela, lida na volta 24). Caminho completo:
`servidor-java/game/org/the reference/locos/fight/ia/type/invocations/.

**Regra da referência, por passo (`apply`):**
- Só age se não está parado (`stop`), pode jogar (`canPlay`) e tem contagem (`count > 0`); senão para de vez.
- Se está segurado por alguém (`getHoldedBy`): lança o feitiço 1675 em si mesmo; se lança, 2500 ms.
- Senão: pega os lutadores em linha (`getFightersInline`) de outro time ou com o estado 1, que não estão ao lado
  (`isNextTo`), estão na mesma linha reta (`casesAreInSameLine`, distância 666) e que o lançador pode atingir com o
  1674 (`canCastSpell1`). Tira os que já estão na lista do próprio barril. Se sobra algum, lança o 1674 no primeiro e
  o guarda na lista. Depois decrementa a contagem.

**Bloqueado:** o efeito "segurar" não existe no nosso servidor (sem estado 1, sem `holdedBy`); os feitiços 1674 e 1675
não estão nos dados (`grep` em `crates/` e nos `.txt` não acha); `casesAreInSameLine` e `getDirBetweenTwoCase` não
foram lidos. Não portado.

## 25. Pendências de busca (volta 26, sem código)

- `getNearestCellAroundGA`: lidas as janelas 240-380 de `common/ (caminho
  `servidor-java/game/org/the reference/locos/common/). Não está lá. Lidas também antes (1-120, 120-240,
  380-720 na volta 22). Falta 720-1399. Sem código.
- `getEnemyFighterArround` (usado pelo Chafer, fase 0): não localizado nas janelas lidas.
- `moveautourIfPossible` (§21): não portado; depende das duas buscas acima.
- Fase 6 da IA 3 (`far_from_foes` para a IA 3): tentada na volta 25 e revertida. O teste não isolou a fase: pelo nosso
  `monster_turn`, a IA 3 já anda até o alcance ou até o lado do alvo antes, e a comparação com a IA 2 deu o mesmo
  resultado. Sem a leitura da ordem exata das fases 4 e 5 do  (`type/), a fase 6 fica pendente.

## 26. Colheita (S13): bloqueada na volta 27

Lido: `job/ (100 linhas, inteiro), `job/ (120 de 3324 linhas, só o construtor e os getters),
`ESPECIFICACOES/28-colheita.md` (cliente). Não localizado: o caminho do servidor que trata `GA500` em objeto interativo
e o que ele envia (`GA0;501`, `GKK0`, `OAKO`, `IQ`). Uma busca por texto no CI não acha no ref `original`.
Foi escrito um servidor de colheita com habilidade 6, trigo 100 e quantidade 2; **foi descartado** por ser regra
inventada. Nada no repositório.

## 27. IA 1 da referência (volta 1 da rodada de 25/11, leitura completa)

Lido nesta volta, cada arquivo uma vez: `type/ (74 linhas),  (140), 
(61), `util/newia/ (64),  (72),  (60), 
(64), `action/, `action/, `action/, e `util/ 1651-1780
(`moveToAttack`). Esta seção **substitui a §2** onde as duas divergirem (ver "Correções" abaixo).

**Passo e contagem.** A IA tem um número de fase (`flag`, começa em 0) e uma contagem (`count`, recebida no construtor;
o `IAHandler` dá 4 à IA 1). Cada passo: se a contagem está em zero, o monstro não pode jogar ou a luta acabou, o turno
termina. Senão roda a fase atual (`run`), soma 1 à fase e tira 1 da contagem; se a contagem chega a zero, o turno termina.
A fase que uma ação grava vale para o passo seguinte, e a contagem gravada também: ela é **reposta**, não só consumida.

**As fases de `run`** (a fase 0 não tem ação: é o primeiro passo, ocioso):
- **Fase 1, buff.** Só com PA > 0. Monta a lista de buff (abaixo): usa a de alta prioridade; se ela está vazia, a de
  baixa. Executa o primeiro item. Se o item lançou um feitiço, guarda o alvo e o feitiço e grava a contagem 4 com a
  fase 0 (o passo seguinte cai de novo na fase 1). Se o item foi um andar, grava o mesmo. Se a lista não tem item que
  execute, nada é gravado e a fase vai a 2.
- **Fase 2, ataque.** Só com PA > 0. Monta a lista de ataque e usa **só a de alta prioridade**, nunca a de baixa.
  Executa o primeiro item. Se lançou um ataque: se o alvo é vazio ou do mesmo time, liga o sinal `friend`; guarda
  alvo e feitiço; grava a contagem 3 com a fase 1 (o passo seguinte cai de novo na fase 2). Se não há item, a fase vai a 3.
- **Fase 3, andar.** Não grava fase nova: anda até o inimigo mais próximo (abaixo). Depois não há mais fase; os passos
  restantes não fazem nada e a contagem acaba.

**Lançamento repetido (o alvo guardado).** Antes da fase, se há um alvo guardado com célula, o monstro tenta lançar o
mesmo feitiço nesta mesma célula. Os passos não são gastos: a fase e a contagem voltam ao que estavam antes. Se o
lançamento é aceito, o alvo continua guardado e a próxima passada repete. Se é recusado, o alvo é esquecido e o turno
segue normal. Se o alvo guardado já não tem célula, é esquecido sem tentar. O lançamento é aceito quando a própria
regra de lançar aceita (PA, espera, limite por turno e por alvo, alcance, linha quando o feitiço exige).

**Lista de buff (`BuffFighterMind`).** Candidatos: os aliados vivos e não escondidos, **incluindo o próprio monstro**,
cada um com o caminho mais curto a partir do monstro e os feitiços de buff de aliado (tipo 1) que o monstro pode
lançar nele. Ordem dos candidatos: pelo tamanho do caminho, do menor (sem caminho conta 999).
- Alta prioridade: para cada candidato e cada feitiço, se a checagem completa de lançamento (`canCastSpell1`) passa
  na célula do candidato, entra um item de lançar. Um feitiço de alcance 0 sobre o próprio monstro entra **no início**
  da lista (é inserido à frente); os demais entram no fim, na ordem dos candidatos.
- Baixa prioridade (só se a alta está vazia): para cada candidato e feitiço que pode ser lançado (`canLaunchSpell`) e
  para o qual o andar sem executar (`moveToAttack` com a flag de só checar) acha caminho, entra um item de andar e
  depois um item de lançar.

**Lista de ataque (`RandomAttackFighterMind`).** Candidatos: os aliados vivos e não escondidos (incluindo o monstro)
e os inimigos vivos e não escondidos; cada um com o caminho mais curto e os feitiços de ataque (tipo 0) que o
lançador pode lançar na célula dele. Ordem: pelo tamanho do caminho (sem caminho, 999). Alta prioridade: para cada
candidato (pulado se `friend` está ligado e ele é do mesmo time do monstro), para cada feitiço, se a distância de
mapa até ele é **1** e `canCastSpell1` passa, entra um ataque na célula dele. A lista de baixa prioridade existe no
código mas a fase 2 não a usa; por isso não a portamos.

**Fase 3, andar (`moveToAttack` com feitiço nulo).** Alvo: o inimigo vivo mais próximo, com invocações contando
(`getNearestEnnemy(..., true)`, já portado em `nearest_foe`). Anda só se: tem PM; o alvo não está encostado nele; e
há caminho até a célula do alvo. Anda pelo caminho mais curto até gastar o PM. Sem feitiço não há "primeira casa de
onde lança": a parada é só o PM (e o que o caminho permitir: ver pendências). Sem caminho, não anda.

**Correções à §2 (o que a leitura da referência mudou):**
- A §2 dizia que o lançamento de ataque acontece no passo seguinte. **Errado:** a ação de ataque lança já no passo
  (`AttackAction.execute` chama o lançamento), e só a repetição sobre o mesmo alvo acontece no passo seguinte.
- A §2 dizia que o limite é de 3 a 4 passos. A contagem é reposta a cada buff (4) e a cada ataque (3); o que para o
  monstro de verdade é a falta de PA, de alcance ou de espera, não a contagem.
- A §2 dizia que o sinal `friend` é "permanente na luta". Não confirmado: ele é campo da própria IA 1. Se o `IAHandler`
  cria uma IA 1 por turno, o sinal vale só no turno. Pendência abaixo.
- A §2 dizia que o sorteio de empate é nosso e determinístico. Na referência a ordem de empate vem de coleções de
  hash (ver pendências): não há regra a copiar; nossa escolha continua determinística e fica marcada.

**Pendências desta seção (não portadas ou escolhas sem leitura):**
1. **Tipo do feitiço (resolvida na volta 1 da rodada: §28, `feiticos-tipos.txt`).** A referência separa os feitiços pelo tipo: 0 ataque, 1 buff de aliado,
   2 buff de inimigo, 3 cura, 4 teletransporte, 5 armadilha; invocação é o efeito 181. Nosso `feiticos.txt` não traz o
   tipo. Sem ele, a IA 1 não separa as listas. Deduzir o tipo pelos efeitos (como a volta 2 de 25/11 fez) está fora
   pela regra do autor. Caminho: um campo ou arquivo opcional de tipo gerado pelo dono dos dados, do jeito que o campo
   `ia` de `monstros.txt`.
2. Ordem dos feitiços do monstro: a referência lê um mapa de feitiços do mob; a ordem de iteração não foi confirmada.
3. Ordem de empate entre candidatos: a referência monta os candidatos num conjunto de hash (sem ordem definida) e o
   time num mapa. Nosso empate segue a ordem da lista de lutadores.
4. `canCastSpell1` com feitiço nulo (fase 3): não lido. Supomos falso, porque sem feitiço nada pode ser lançado e é o
   que deixa a fase 3 andar até o alvo.
5. Caminho até um alvo ocupado: a referência faz o caminho até a célula do alvo; não confirmamos se o caminho para
   ao lado do alvo ou entra nele. Nosso caminho para ao lado (como `walk_monster`).
6. `IAHandler`: confirmar se uma IA 1 nasce por turno (o `friend` vale o turno) e o `count` 4 do construtor.
7. Estado `stop` (PA e PM zerados: espera de 1000 ms e fim): não portado como estado; na nossa simulação dá no mesmo,
   porque sem PA nem PM nenhuma fase age.
8. Esperas (`time`): não portadas; a ordem vem das mensagens de ação.
9. Repetições sem contagem: não há tope na referência; param por PA, espera e limite por turno. Portamos sem tope; um
   feitiço de custo 0 que repetisse sem parar seria um laço, e isso não foi visto (nada de custo 0 foi conferido).

## 28. Tipo do feitiço no nosso dado (volta 1 da rodada de 25/11, tarde)

Fonte: `feiticos-tipos.txt`, que o gerador da ferramentas externas escreve ao lado de `feiticos.txt`. Uma linha por feitiço:
`feitico:tipo`. O tipo é a coluna `type` da referência (0 ataque, 1 buff de aliado, 2 buff de inimigo, 3 cura,
4 teletransporte, 5 armadilha). O tipo é do feitiço, não do nível: a referência guarda um valor por feitiço.

Leitura (opcional; sem o arquivo, nenhum feitiço tem tipo e nenhuma lista da IA 1 entra):
- linhas vazias e as que começam com `#` são ignoradas;
- uma linha com dois campos; feitiço e tipo são números; o tipo cabe em 8 bits;
- um feitiço que não aparece em `feiticos.txt` em nível nenhum é recusado com o número da linha (como o alvo, na volta
  2 de 25/11);
- o mesmo feitiço em duas linhas é recusado com o número da segunda;
- um tipo fora de 0 a 5 é guardado como vem, mas nenhuma lista da IA usa esse valor.

Não entra nesta volta: a montagem das listas da IA (volta 2), a ordem dos feitiços do monstro (pendência 2 da §27) e
a escolha da IA. Nenhuma regra de jogo nova: o arquivo só leva para o programa um dado que o gerador já lê da tabela
`sorts` da referência.

## 29. A IA 1 nova, pelas listas por tipo (volta 2 da rodada de 25/11, tarde)

Base: §27 (passos, fases, repetição, listas) e §28 (tipos). Nada além do que a §27 lê; onde a §27 pede, o que segue é
a nossa escolha, marcada.

**Listas por tipo.** Buff = feitiços do monstro de tipo 1; ataque = tipo 0. Um feitiço sem linha em `feiticos-tipos.txt`
não entra em lista nenhuma. A ordem dos feitiços é a do monstro (`f.spells`, a nossa; pendência 2 da §27).

**Candidatos.** Buff: os lutadores vivos do time do monstro (ele incluso). Ataque: todos os vivos, na ordem da lista de
lutadores, aliados e inimigos juntos (pendência 3: o empate segue essa lista). Em ambos: ordem estável pelo caminho
mais curto a partir do monstro (o próprio monstro é 0; sem caminho, 999). O caminho é o da luta (`find_path`, com os
outros lutadores como obstáculos e a célula do candidato livre).

**Lista de buff.** Alta: para cada candidato e cada feitiço de tipo 1, se o alcance (`reach_ok`) e a regra de lançar
(`monster_may_launch`, que inclui PA, espera e limites) passam na célula do candidato, entra um item de lançar. Alcance
0 sobre o próprio monstro entra no início da lista. Baixa (só se a alta está vazia): para cada candidato e feitiço que a
regra de lançar aceita e para o qual há caminho até o candidato com PA e PM, entra um item de andar. A lista de buff
não põe um buff em quem já o tem (escolha nossa, choice e abaixo): a `BuffFighterMind` da referência não filtra, e a
regra que o faria (`canCastSpell1`) não foi lida. Se ela não recusar, o filtro sai.

**Lista de ataque (só alta).** Para cada candidato (pulado se é do time do monstro e o sinal `friend` está ligado),
para cada feitiço de tipo 0 com a distância de mapa até ele igual a 1 e com alcance e regra de lançar: entra um item.

**Passos.** Fase e contagem começam em 0 e 4 (o `IAHandler` dá 4 à IA 1). Cada passo: se ainda há alvo guardado, tenta
repetir o mesmo lançamento na mesma célula; aceito, o passo não gasta fase nem contagem e a repetição continua; recusado,
o alvo é esquecido e o passo segue normal. Depois roda a fase:
- fase 0: ociosa;
- fase 1 (buff, só com PA): o primeiro item da lista. Lançou, guarda alvo e feitiço, contagem 4, fase 0. Andou, o mesmo
  sem guardar alvo. Sem item, a fase vai a 2;
- fase 2 (ataque, só com PA): o primeiro item da lista de alta. Lançou: sinal `friend` ligado se a célula estava vazia
  ou era do time; guarda alvo e feitiço; contagem 3, fase 1. Sem item, a fase vai a 3;
- fase 3 (andar): anda até o inimigo vivo mais próximo (`nearest_foe`), até ficar ao lado dele ou gastar o PM. Não
  grava fase nova. Depois, os passos restantes não fazem nada.
Cada passo soma 1 à fase e tira 1 da contagem; a contagem chega a zero: o turno termina.

**Nossas escolhas e tope.** (a) O `friend` vale só o turno, o alvo guardado também (pendência 6 da §27: a referência
pode manter o estado de um turno para o outro; sem a leitura, não guardamos). (b) Repetição de feitiço de custo 0 não
é feita (sem isso o laço seria infinito). (c) Como os buffs não filtram e feitiços de custo 0 não gastam PA, um turno
tem um tope de 64 passos; é guarda técnica nossa, não regra de jogo, e fica na pendência. (d) O lançamento de um
item usa a mesma função dos outros caminhos (`launch_at`, extraída de `cast_without_moving`): PA, falha, crítico, o
efeito pela regra de alvos (`apply_spell`), a espera.
(e) Um buff não é posto de novo em quem já o carrega, nem na lista nem na repetição (`carries_at`). Pendência: conferir
`canCastSpell1` na referência; se ela não recusa, o filtro sai e os testes `ia_1_buffs_itself...` mudam.

**Fora da IA 1 nova:** o lançamento de dano a distância (`monster_spell`, o andar até o alcance do feitiço de dano do
grau) não é da IA 1 pela §27: a IA 1 só ataque adjacente e andar até o inimigo. As IAs 2 e 3 e o Lapino ficam como
estão (`is_buff_level` continua neles). Testes de luta que afirmavam essas escolhas nossas de IA 1 são adaptados e
dizem isso no commit.

## 30. Limpeza das escolhas nossas da IA 1 (rodada de 25/11, volta 1 da rodada 2)

Regra do autor: só regra do Dofus de referência; o que a referência não faz sai. Esta volta revisa as escolhas (a) a
(e) da §29 e lê de novo  (uma vez).

- **(e) Buff em quem já o carrega: sai.** `BuffFighterMind` não filtra: a lista de alta põe o feitiço em todo candidato
  que passa em `canCastSpell1`, sem checar buff já presente. Não lemos `canCastSpell1`, então não sabemos se ela recusa;
  pelo que lemos, a referência não recusa. Saiu o filtro na lista e na repetição (`carries_at` removida). Efeito: um buff
  de alcance 0 se repete enquanto o PA paga (6 PA com buff de 2 PA: 3 buffs no próprio monstro). Testes adaptados:
  `ia_1_buffs_itself_before_it_acts_and_repeats_the_buff_while_the_ap_pays`, `ia_1_buffs_an_ally_in_range...` (3 buffs
  no aliado), `ia_1_buffs_itself_first_and_repeats_the_buff_while_the_ap_pays` (sem ataque: o PA acaba nos buffs).
- **Repetição de feitiço de custo 0: o guarda de PA saiu.** Pedido do autor: depender do orçamento de passos. Lendo a
  §27, a repetição **não gasta contagem** na referência: a contagem só cai nas fases. Logo, para um feitiço de custo 0
  sem outro limite, os 4 passos não terminam o turno; a referência repetiria sem fim. Só o tope de 64 para. Esta é a
  divergência que o autor precisa ver: a volta ficou com o tope como único freio, e o teste
  `ia_1_repeats_a_zero_ap_buff_until_the_loop_guard_stops_it` afirma 63 lançamentos (o primeiro passo é a fase 0,
  ociosa). Pendência: ler na referência o limite de lançamentos por turno (`canCastSpell1`/`canLaunchSpell`) para ver
  se algum limite real para esse caso.
- **Tope de 64 passos: fica, como guarda de laço.** Conta todas as iterações, repetições incluídas. Não é regra do jogo.
  Os 4 passos **não** batem o tope nos casos de repetição (ver acima), então o tope só é uma guarda, não o orçamento.
- **Sinal `friend` e alvo guardado só no turno: a conferir.** Procuramos `IAHandler.select` sem achar a janela em
  `fight/ (busca no CI não alcança o ref `original`). Mantido o comportamento atual; marcado "a conferir",
  não "nosso como regra".

Testes: 589 passam (588 + 1 novo). Nada de Ankama ou the reference no repositório.

## 31. A IA 2 da referência (volta 2 da rodada 2, só leitura: código na próxima rodada)

Lido nesta volta, cada arquivo uma vez: `type/ (184 linhas), `util/newia/ (107),
 (64),  (86),  (60, já lido na volta 1) e
 (140). Código não foi escrito: faltam leituras (lista no fim desta seção).

**Passo (`AbstractEasyIA.apply`).** Roda `run()`, depois soma 1 à fase, depois agenda a queda da contagem com a espera
`time`. Igual à IA 1 (§27). Repetir uma ação (`setNextParams(flag-1, count+1)`) desfaz o passo: fase e contagem ficam
como estavam. A parada por PA e PM zerados (`stop`, 1000 ms) segue sem porte (pendência 7 da §27).

**Listas por tipo (`getListSpellOf`).** Não são por efeito: ataque = tipo 0; buff de aliado (`FRIEND-BUFF`) = tipo 1;
buff de inimigo (`ENEMY-BUFF`) = tipo 2; cura = tipo 3; teletransporte (`TP`) = tipo 4; armadilha (`TRAP`) = tipo 5;
invocação = o feitiço que tem o efeito 181. A lista de tipo vem do `feiticos-tipos.txt` (§28); a invocação ainda pede
o efeito 181 do próprio feitiço, que o nosso dado já traz.

**Fases de `IA2.run` (a fase 0 é ociosa: é o primeiro passo; a contagem inicial é 7).** Fase 1 é o primeiro passo com
ação; a de número 7 não tem `case`, então o passo não faz nada.

| Fase | Ação | Só com | Lista | Depois (fase, contagem) |
|---|---|---|---|---|
| 1 | invocação (`InvocationFighterMind`) | PA > 0 | alta; se vazia, baixa | (0, 7) se agiu |
| 2 | buff (`BuffFighterMind`) | PA > 0 | alta; se vazia, baixa | (1, 6); guarda o alvo se foi ataque |
| 3 | ataque (`AttackFighterMind`) | PA > 0 | **só alta** | (2, 5); guarda o alvo |
| 4 | cura (`HealFighterMind`) | PA > 0 | alta; se vazia, baixa | (3, 4); guarda o alvo se foi ataque |
| 5 | ataque (`AttackFighterMind`) | PA > 0 **ou** PM > 0 | alta; se vazia, baixa | (4, 3); guarda o alvo |
| 6 | inimigo (abaixo) | nada | — | (5, 2) só se ainda há PM depois de andar |

Diferenças para a IA 1 (§27): a IA 2 tem fases de invocação, cura e a fase 6 (inimigo); a fase de ataque 3 não usa lista
baixa; a fase 5 usa lista baixa quando PA é zero e PM não; e a contagem é reposta com um valor por fase (7, 6, 5, 4, 3, 2),
não com 4 e 3. Quem não tem PA nem PM na fase 1 a 5 não faz nada, e a contagem anda igual.

**Repetição (`last`).** Guardada por ataque, buff, cura e ataque (fases 2 a 5), nunca pela invocação nem pela fase 6.
No passo seguinte, se há alvo guardado com célula, a referência tenta `tryCastSpell` de novo na mesma célula. Aceito:
o alvo continua guardado, fase e contagem não mudam. Recusado: o alvo é esquecido e este passo não faz mais nada (fase e
contagem também não mudam; a fase certa roda no passo seguinte). Ou seja, como na IA 1, a repetição não gasta contagem;
um feitiço de custo 0 sem outro limite repetiria sem fim na referência. O guarda de §30 (tope de passos) é nosso.

**Fase 6 (inimigo).** Alvo: o inimigo vivo mais próximo (`getNearestEnnemy(..., true)`). Nesta ordem, parando na
primeira que age:
1. `tryEnemyBuff`: para cada inimigo de `fight.getFighters(3)` (ver pendências) e cada feitiço de buff de inimigo (tipo
   2): se o feitiço tem o efeito 132, pula o inimigo quando ele tem mais de 2 buffs de aliados do monstro ou no máximo 1
   buff de inimigo (conta `getFightBuff()` pelo time de quem lançou). Senão, anda até o alcance do feitiço (`moveToAttack`
   com o feitiço): se andou, grava (2, 3). Senão, tenta lançar nele (`tryCastSpell`): se lançou, grava (0, 5).
2. `tryTrap`: sem armadilhas (tipo 5), não faz nada. Escolhe uma célula livre ao redor do alvo, fora das células ao redor
   do lançador e fora da célula do alvo. A referência escolhe a célula por sorteio (`Formulas.getRandomValue`); nós
   escolheríamos de forma determinística, marcado como nosso. Lança a armadilha nela: se lançou, grava (2, 2).
3. Anda até o alvo (`moveToAttack` sem feitiço) com PM > 0; andou e ainda há PM: grava (5, 2).

**Mapa para o nosso código (para a próxima rodada).** A cadeia atual de `monster_turn` (`summon_step`, `monster_buff`,
`cast_without_moving`, `monster_heal`, `monster_spell` e o passo de andar até o alcance) é nossa, não da referência:
sai inteira quando a IA 2 nova entrar. A IA 3 (§10) usa a mesma cadeia e a fase 6 da IA 3 vem depois (§14, §20). O
`ia1_turn` (volta 3 da rodada anterior) serve de modelo: fase, contagem, alvo guardado e repetição são os mesmos.

**Pendências (não lidas ou sem regra definida; nada disso foi inventado).**
1. `fight.getFighters(3)`: que lutadores entram (vivos? invocações? ordem?). Não lido.
2. Efeito 132 (o que é e por que o feitiço o carrega). Não lido: a regra da fase 6 depende dele.
3. `getFightBuff()` e o time de quem lançou o buff (nosso `Buff` tem `caster`? conferir).
4. `PathFinding.getAvailableCellArround` e `Function.getMaxCellForTP` ( 720-1399, pendência 3 de §27):
   a invocação (fase 1) e o teletransporte do ataque (`AttackFighterMind`, efeito 4) dependem deles.
5. `PathFinding.casesAreInSameLine` (linha de visão do ataque com efeito 6, fase 3 e 5): conferir se é o nosso `sight_between`.
6. `AttackFighterMind`: o ataque de feitiço de alcance 0 só se a distância é 1 e `canCastSpell1` passa (nosso
   `ia1_attack_items` já faz isso); o caso especial de invocações contra invocações (modelo 676) ainda não confere
   com nada nosso.
7. `tryCastSpell` (retorno 0 é sucesso?) e `canCastSpell1` com célula vazia (fase 2 e 5): conferir com a nossa regra de lançar.
8. `Formulas.getRandomValue` da armadilha: escolha nossa quando o código entrar.
9. Esperas (`time` 1250 e outras): não portadas; a ordem vem das mensagens de ação.

Nenhuma regra de jogo inventada nesta volta: só leitura e mapa. Testes: 589, sem mudança de código.

## 32. A IA 2 nova, pelas seis fases da referência (rodada 3, volta 1)

Base: §31 (fases, contagens, repetição, fase 6), §8 (ataque sem andar), §9 (invocação) e §29 (listas de buff e a
repetição da IA 1). Nenhuma leitura nova da referência nesta volta: o que a §31 deixou em aberto fica de fora, como
pendência. A IA 2 não usa mais a cadeia antiga (`summon_step`, `monster_buff`, `cast_without_moving`, `monster_heal`);
a IA 3 continua nela até a sua volta (§33).

**Passo.** Começa com fase 0 (ociosa) e contagem 7. Cada passo: se há alvo guardado com célula, tenta repetir o mesmo
lançamento nessa célula (só nas fases 2 a 5). Aceito, o passo não gasta fase nem contagem. Recusado, o alvo é esquecido
e o passo termina sem rodar fase (fase e contagem ficam como estavam). Senão roda a fase de número k:
- se agiu, grava fase k-1 e contagem 8-k: depois da soma de 1 à fase e da queda de 1 na contagem, a fase k roda de novo
  no passo seguinte (é o que a tabela da §31 diz);
- se não agiu, a fase só avança.
Depois do passo, a contagem cai 1; zero, o turno termina. A contagem não tem tope nas repetições: o tope de passos
(`IA1_STEP_CAP`, 64) fica como guarda de laço, como na IA 1 (§30).

**Fases (`ia2_turn`).**
1. **Invocação.** Só com PA > 0. Uma invocação pelo passo de invocação (`summon_step`, agora devolve se agiu). Alvos:
   inimigos vivos pelo caminho mais curto (§9; antes era distância de grade, corrigido nesta volta). Se agiu, grava (0, 7).
2. **Buff.** Só com PA > 0. Lista de buff igual à da IA 1 (§29): alta, senão baixa. Se agiu, grava o alvo e o feitiço,
   (1, 6).
3. **Ataque sem andar (só alta).** Só com PA > 0. Alvos: inimigos vivos pelo caminho mais curto (§8). Para cada um, os
   feitiços de tipo 0 que alcançam a célula de onde o monstro está e cabem no PA e na regra de lançar (`may_cast_at`).
   Se agiu, grava o alvo e o feitiço, (2, 5).
4. **Cura: fora.** Pendência (abaixo). Esta fase não age, e a fase avança.
5. **Ataque (alta, senão baixa).** Com PA > 0 ou PM > 0. Alta: a mesma da fase 3. Sem alta, baixa: para cada inimigo e
   feitiço de tipo 0, se a regra de lançar passa e há caminho até uma casa de onde o feitiço alcança, anda e lança
   (`Walk` depois `Cast`, §8). Se agiu, grava o alvo e o feitiço, (4, 3).
6. **Andar até o inimigo mais próximo.** Só com PM > 0. Alvo: o inimigo vivo mais próximo (`nearest_foe`, com
   invocações). Anda até ficar ao lado dele ou gastar o PM (`move_near`). Se andou e ainda sobra PM, grava (5, 2): a
   fase 6 roda de novo. Buff de inimigo e armadilha, que vêm antes do andar na referência, ficam de fora (pendência).

**Nossas escolhas (marcadas).**
- Casa da invocação: a referência escolhe uma casa livre ao acaso (§22 e §23 lidos: a ordem das direções é sorteada).
  Nós escolhemos a primeira casa válida nessa ordem fixa. É escolha nossa, não regra do jogo.
- Empate de alvos: a ordem da lista de lutadores (como na §29, pendência 3).
- O sinal `friend` não entra na IA 2: a leitura de `AttackFighterMind` (§8) não o citou. Fica como pendência.
- O teletransporte (efeito 4) e o ataque em linha (efeito 6) do ataque sem andar não são portados (§8).

**Fora da IA 2 nesta volta (pendências, não inventadas).**
1. Cura (fase 4): a §31 diz "lista alta, senão baixa, feitiço de tipo 3", mas os candidatos e a ordem do `HealFighterMind`
   não ficaram anotados na leitura da volta 2. Sem eles, a fase 4 não age. Próxima leitura:  (uma vez).
2. Buff de inimigo (efeito 132, fase 6, `tryEnemyBuff`): depende de `fight.getFighters(3)` e do efeito 132 (§31, pendências
   1 e 2), não lidos.
3. Armadilha (tipo 5, fase 6): sem armadilhas no nosso dado e a escolha da casa é sorteada na referência.
4. Esperas (`time`) e o estado `stop`: não portados (§31, pendências 7 e 9).

**Mudança de comportamento.** A IA 2 deixa de curar e de lançar o feitiço de dano sem andar pela cadeia antiga; passa a
seguir as fases acima. O feitiço de cura antigo (efeito 108) não é mais escolhido pela IA 2: era escolha nossa (§6).

**Testes.** Fight-level por fase: invocação (1 por vez, pelo caminho), buff, ataque sem andar antes da cura de quem
quer que seja, ataque com andar, andar até o mais próximo com repetição da fase 6 enquanto sobra PM. Testes antigos de
IA 2 que afirmavam a cura e a cadeia antiga são adaptados e dizem isso no commit.

## 33. A IA 3 nova, pelas seis fases da referência (rodada 3, volta 2)

Leitura desta volta: `type/ (171 linhas), uma vez. Ela confirma a §10 (fases 1 a 5 iguais às da IA 2) e fecha
a pendência 4 da §25 (fases 4 e 5) e a fase 6, que a §10 deixava de fora.

**Passo e repetição.** Igual à §32, com uma leitura a mais: a repetição (`last`) grava primeiro fase-1 e contagem+1
(desfaz o passo) e só então tenta o lançamento. Aceito, o passo fica desfeito e o alvo continua guardado. Recusado,
o alvo é esquecido e o passo termina sem rodar fase. A contagem começa em 7.

**Fases 1 a 5.** Iguais às da IA 2 (§32): invocação (0, 7), buff (1, 6), ataque sem andar só com a alta (2, 5), cura
(3, 4), ataque alta-ou-baixa com PA ou PM (4, 3). A gravação do alvo vale para todo lançamento: na referência a
checagem é `instanceof AttackAction`, a classe da ação de lançar; andar (`MoveAction`) não grava. A cura segue fora,
pela mesma pendência da §32 (candidatos e ordem do `HealFighterMind`).

**Fase 6 (diferente da IA 2).** Alvo: o inimigo vivo mais próximo, com invocações (`getNearestEnnemy(..., true)`).
- Com alvo: primeiro o buff de inimigo e a armadilha (`tryEnemyBuff`, `tryTrap`), que ficam fora (pendências 1 a 3 da §31
  e a escolha da casa da armadilha, sorteada na referência). Se nenhum deles age e há PM, **anda para longe**
  (`moveFarIfPossible`, §14: `far_from_foes`, um passo de cada vez, no máximo PM). Se andou e sobra PM, grava (5, 2).
- Sem alvo: anda para longe, o que não faz nada, pois sem inimigo a conta da §14 dá zero.
A espera de 1250 ms (e 1000 ms sem alvo) não é portada, como em toda a §31.

**Diferença que importa:** a IA 2 da §32 vai até o inimigo mais próximo na fase 6; a IA 3 se afasta dele. Por isso a
IA 3 reusa o mesmo laço da IA 2, com a fase 6 de recuo.

**Nossas escolhas e fora (marcados).**
- Fase 4 (cura) fora, como na IA 2. Pendência: ler  uma vez (uma rodada só para isso).
- Buff de inimigo e armadilha fora (§31, pendências 1 a 3 e 8).
- Esperas (1250, 1000 ms) não portadas.

**Limpeza que a volta faz.** Com a IA 3 no laço novo, a cadeia antiga de `monster_turn` (`monster_buff`,
`cast_without_moving`, `monster_heal`, `monster_spell`, o recuo e o andar da cadeia) não tem mais quem a chame, e sai.
`summon_step` continua, pois é a fase 1 do laço novo. Os testes que afirmavam a cadeia antiga são adaptados e dizem isso
no commit.

**Testes.** Fight-level: a IA 3 ataca sem andar antes de qualquer outro passo; a fase 6 da IA 3 se afasta do inimigo
(distância cresce) e a da IA 2 se aproxima. O teste de cura do commit anterior passa a afirmar que a IA 3 também não cura
(a fase 4 está fora para as duas): é adaptação, dita no commit.

## 34. O Lapino pelas listas por tipo (rodada 3, volta 3)

Base: §18 (regra do Lapino, sem leitura nova), §15 (`HealIfPossible`, `calculInfluenceHeal`) e §28 (tipos).

**O que muda.** A escolha dos feitiços do Lapino deixa de adivinhar pelo efeito e passa a seguir o tipo do dado:
- **Buff do aliado** (fase 0): só feitiços de tipo 1 (buff de aliado), na ordem do monstro, o primeiro que o PA
  paga e que o aliado ainda não carrega. Antes: `is_buff_level`, um palpite pelos efeitos (duração e nenhum dano,
  cura ou invocação).
- **Cura** (fases 1 e 2, `best_heal` e `HealIfPossible`): só feitiços de tipo 3 (cura). A ordem entre eles segue a
  influência de §15 (`heal_influence`), e um feitiço cuja influência é zero (efeito que não é cura pura, pela regra da
  referência de §15) continua fora. Antes: "todos os efeitos são cura (108)".

**O que não muda.** Contagem de 4 por turno, `flag` e `stop` no lutador, a fuga da fase 3 (§18). Escolha de qual
buff entre os de tipo 1 (o primeiro) continua nossa e marcada como dúvida de §18: a referência escolhe pelo melhor
buff, que não lemos. A casa e o alcance são os de `monster_may_launch` e `reach_ok`.

**Feitiço sem tipo.** Sem linha em `feiticos-tipos.txt`, o feitiço não entra em nenhuma lista do Lapino: o Lapino não o
lança nem o cura com ele. Isso segue a regra da §28.

**Limpeza.** `is_buff_level` perde o último uso de produção (o Lapino). Se não houver mais chamada, sai junto com o
teste de classificação por efeito (`a_buff_level_is_a_timed_effect...`), que afirmava o palpite; o teste de tipo do
Lapino cobre o lugar dele.

**Testes.** Lapino com tipos: buffa o aliado com feitiço de tipo 1 e não com um de efeito parecido de outro tipo; cura
com feitiço de tipo 3 e não com um de efeito 108 sem tipo. Testes de cura do `HealIfPossible` ganham o tipo 3 na tabela
(o palpite antigo saiu). Testes da luta do Lapino recebem os tipos na tabela.

## 35. A fase 4 (cura) da IA 2 e da IA 3 pelo `HealFighterMind` (rodada 4, volta 1)

Leitura desta volta, uma vez cada: `util/newia/ (64 linhas) e `util/newia/ (64 linhas,
para `getFriends`). Fecha a pendência 1 da §32 e a fase 4 que a §33 deixou fora.

**Quem é candidato.** `getFriends()`: os lutadores do time do monstro, vivos e não ocultos, e o próprio monstro entra
(ele está no time). Só entra quem está abaixo do máximo de vida (`pdv * 100 / pdvMax < 100`, com divisão inteira).

**Ordem dos candidatos.** A referência ordena por tamanho do caminho mais curto (A*) do monstro até o candidato; o
próprio monstro tem caminho de tamanho zero e vem primeiro. Empate: a ordem do conjunto da referência, que não é
determinística; nós usamos a ordem da nossa lista de lutadores (por id), marcado como escolha nossa.

**Feitiços.** Os de tipo 3 (cura, §28 e §34), na ordem do monstro.

**Lista alta (com PA > 0).** Para cada candidato, na ordem, cada feitiço de cura que o monstro pode lançar nele agora
(`canCastSpell1` = alcance, PA e a regra de lançar de §17). Feitiço de alcance 0 lançado no próprio monstro vai para o
início da lista (`addFirst` da referência); os demais vão para o fim.

**Lista baixa (só se a alta estiver vazia).** Para cada candidato, na ordem, cada feitiço de cura que a regra de lançar
aceita na casa do candidato e que um andar leva ao alcance: o andar e depois o lançamento (`moveToAttack` sem a conta de
§17). É a mesma montagem da fase 5 (§32), com o tipo 3 no lugar do tipo 0.

**Efeito na fase.** A fase 4 age com PA > 0. Se age, grava (3, 4) (fase 3, contagem 4). Não grava alvo: a referência
guarda o alvo só para ataque e buff (§31, repetição). Se não age, a fase avança, como nas outras.

**Nossas escolhas (marcadas).** Desempate de candidatos (ordem por id). A regra de "oculto" não existe no nosso lutador:
todo lutador vivo conta como visível até termos o campo (pendência). O buff da cura depois do andar fica como na fase 5.

**Repetição (achado ao testar).** Como a fase 1 (invocação), a cura repete enquanto o aliado estiver ferido e a PA pagar:
o passo que cura grava (3, 4), e a fase 4 roda de novo no passo seguinte. Com 6 PA e feitiço de 2 PA, são três curas.
Isso segue a estrutura da referência (a lista é refeita a cada passo); não é uma escolha nossa.

**Testes (fight-level).** (a) IA 2 e IA 3 curam o aliado ferido ao alcance até a PA acabar (20 para 50); (b) o monstro
ferido se cura e a vida nunca passa do máximo (55 para 60); (c) aliado cheio não é candidato e o ferido recebe a cura,
o monstro cheio não muda; (d) aliado ferido a 5 casas com 6 PM: anda e cura no mesmo turno. (e) Os testes da §33 que
afirmavam "sem cura" foram adaptados (dito no commit).

## 36. O sinal `friend` no `AttackFighterMind` da IA 2 e da IA 3 (rodada 4, volta 2: só leitura)

Leitura desta volta, uma vez: `util/newia/ (107 linhas). Fecha o item 2 da lista da rodada 4.

**Resultado: o `AttackFighterMind` não tem sinal `friend`.** O construtor monta os alvos com `getEnemies(true)` (inimigos
vivos, ocultos incluídos) e, só para o monstro de modelo 676, com `getInvocations()` (invocações inimigas). Não há
aliado como alvo, então a IA 2 e a IA 3 já atacam só inimigos, como em `ia2_reach_items`. Nenhuma mudança de código.

**Diferenças que a leitura mostra (e que ficam como pendência, não mudam nesta volta):**
1. Ordem dos alvos: o caminho mais curto somado a `getPm()` quando o alvo está oculto. Nosso `path_length` não soma nada.
   Para a IA 2 e a IA 3 o oculto não existe no nosso lutador (pendência de §35); fica para quando o campo existir.
2. Alvo oculto: `getEnemies(true)` inclui ocultos; nosso `ia1_ranked` não sabe o que é oculto, então conta todos.
3. Modelo 676 (invocação contra invocação): a referência troca a lista de alvos. Nosso `ia2_reach_items` ainda não
   tem essa troca (já era pendência de §31, item 6). Precisa do modelo do monstro no nosso dado.
4. Feitiço de alcance 0 (`maxPO == 0`): a referência só o lança com distância 1 e a partir da própria casa
   (`canCastSpell1` na casa do monstro). Nosso `may_cast_at` testa a casa do alvo com o alcance 0 até 0, que nunca passa
   para um inimigo a distância 1. Isso é uma diferença de regra de alcance: fica como pendência para a volta de
   feitiço de alcance 0 (não feita aqui).
5. Feitiços com efeito 6 (linha) e 4 (teletransporte) não estão portados nos alvos da IA 2 e 3 (§31, item 5).

**O `friend` que existe no nosso código é o da IA 1** (`ia1_turn`, §29). A leitura da §27 diz que ele é permanente na
luta; a §29 registrou que o nosso é por turno e marcou "a conferir". Não lido de novo nesta volta. Fica como pendência
(ver a lista de "Para a próxima rodada"); a regra não é inventada por nós, mas a duração (turno ou luta) ainda não foi
confirmada, e a regra do autor manda deixar a parte incerta de fora quando não há confirmação.

## 37. A casa da invocação é sorteada entre as livres (rodada 4, volta 3)

Base: `util/newia/ (86 linhas, lido nesta volta, uma vez), §9 (a regra da invocação) e §22
(`PathFinding.getAvailableCellArround` sorteia a ordem das direções e devolve a primeira casa livre e andável em luta).

**O que a referência faz.** Para cada inimigo, em ordem de caminho, e cada feitiço de invocação que `canLaunchSpell`
aceita no alvo:
- a casa de ancoragem é a casa do monstro, se o alcance máximo do feitiço é 1 ou menos; senão, a casa do inimigo;
- a casa da invocação é a primeira livre e andável ao redor da ancoragem, em ordem sorteada. Na prática, cada casa livre
  tem a mesma chance: é um sorteio uniforme entre as casas livres ao redor da ancoragem;
- a casa sorteada ainda passa por `canCastSpell1` (alcance e PA a partir do monstro). Se não passa, esse par
  inimigo-feitiço não dá item, e a lista segue para o próximo par.
- os itens de alcance 1 ou menos entram no começo da lista (`addFirst`); os demais no fim. O primeiro item é o que roda.

**O que muda em nosso código.** Hoje `summon_step` escolhe a primeira casa válida numa ordem fixa das 8 direções. Passa a:
1. montar a lista de itens na ordem da referência (`summon_items`): inimigo em ordem de caminho, feitiço de efeito 181
   que `monster_may_launch` e o alcance aceitam na casa do inimigo, ancoragem como acima;
2. sortear a casa entre as livres ao redor da ancoragem com um sorteio semeado (`spells::pick`, uma escolha uniforme,
   a semente é detalhe de implementação, marcado como nosso) e exigir `may_cast_at` na casa sorteada;
3. usar o primeiro item válido; um item sem efeito de invocação (falha ou crítico sem o 181) segue o laço como antes.

**Livre** quer dizer: dentro da grade de luta e andável, sem lutador vivo, e diferente da casa do próprio monstro.

**Nossas escolhas (marcadas).** A semente do sorteio (é o único ponto em que a referência sorteia com o aleatório dela;
o resultado com a mesma semente é fixo). A ordem dos inimigos com caminho igual segue a ordem por casa, como antes.

**Testes.** (a) Com um feitiço de alcance 2 a 3 e um herói a distância 4 do monstro, as casas que saem em 300 turnos
(números de turno diferentes) são exatamente as livres ao redor do herói que estão no alcance; nenhuma fora do alcance
sai, e todas as válidas saem. (b) Uma casa ocupada nunca sai. (c) Os testes de invocação existentes continuam verdes.

## 38. O melhor buff do Lapino pela influência (rodada 4, volta 4)

Lidos nesta volta:  `getBestBuffSpell` (1866-1892), `calculInfluence` inteiro (1519-1650, em três janelas)
e  `getMiddleJet` (linhas 125-150, uma janela). Não foi achada outra forma de `getMiddleJet`.

**`getBestBuffSpell`.** Começa com influência -1500000. Percorre os feitiços do monstro (ordem do mapa da referência,
não lida: nossa ordem é a da lista de feitiços do monstro, marcado). Para cada um, calcula `calculInfluence`; guarda o
feitiço se a influência atual é menor que a dele (estrito: vence o primeiro de maior influência) **e** é de tipo 1.

**`calculInfluence(ss, C, T)`.** Soma sobre os efeitos do feitiço. O valor `inf` de cada efeito é:
- 5: 500 x meio; 77 e 84: 1500 x meio; 89: 200 x meio; 91 a 95: 150 x meio; 96 a 100: 100 x meio; 101: 1000 x meio;
- 106: -900; 111: -1000 x meio; 121: -100 x meio; 127: 1000 x meio; 128: -1000 x meio; 131: 300 x meio; 132: 2000;
- 138: -50 x meio; 150: -2000; 168 e 169: 1000 x meio; 210 a 214: -300 x meio; 215 a 219: 300 x meio;
- 265: cai no `case 765` sem `break` (a linha 265 calcula -250 x meio, mas o 765 põe -1000 em seguida): vale **-1000**;
- 765: -1000; 786: -1000; qualquer outro efeito: 0.
Depois, se `C` e `T` são do mesmo time, subtrai `inf`; senão soma. O total é a influência.

**`getMiddleJet(jet)`.** Com o jet `<des>d<faces>+<add>`: `(1 + faces) / 2 * des + add` (divisão inteira antes do
produto). Se o jet não lê, vale 0 (a referência cai no `catch` e devolve 0). Nosso `Dice` tem `count`, `faces` e `add`.

**Suposição marcada.** Usamos o campo de jet do `feiticos.txt` (o sexto campo do efeito, ex.: `0d0+0`) como o
`getJet()` da referência. Com `0d0+0` o meio vale 0: a influência fica 0 para o efeito, e o empate deixa o primeiro
tipo 1 (como antes). Essa suposição não foi conferida no carregamento de `SpellEffect`; fica como pendência.

**O que muda no Lapino (fase 0, §18 e §34).** A escolha entre os buffs de tipo 1 que passam os nossos filtros (PA paga,
aliado ainda não carrega o feitiço, alcance e regra de lançar) passa a ser a de maior influência, pela regra de
`getBestBuffSpell` acima. Os filtros continuam nossos (a referência escolhe entre todos os tipo 1 e depois tenta
lançar; o caminho de fallback não foi lido). A cura da §15 não muda: `calculInfluenceHeal` ainda é nosso (média de
min e max), pendência.

**Testes.** (a) Unitários: 96 com jet `0d0+1` (meio 1) vale 100 para aliado e -100 para o próprio time; 265 vale -1000
com qualquer jet; o meio de `2d6+1` é 7; jet ilegível vale 0. (b) Lapino com dois buffs: o primeiro na ordem (132, -2000
no aliado) e o de maior influência (96 com `0d0+1`, -100): escolhe o segundo. (c) Os testes do Lapino de §34 seguem verdes.

## 39. O Chafer (IA 100) e o Tonneau (IA 107) nesta rodada: bloqueados (rodada 4, volta 5, sem código)

Nesta volta não houve leitura nova do Chafer: a §23 já diz o que a referência faz, e o que bloqueia o porte completo
continua o mesmo. Para não repetir o erro da volta 23 (código que tinha regras sem fonte), nada foi portado.

**Bloqueios, na ordem em que aparecem no passo do Chafer:**
1. Fases 1 a 3: `getBestSpellForTargetDopeul` ( 1388-1444) não lido. Sem ele, a escolha do feitiço de
   dano não tem fonte (o primeiro que cabe foi o erro da volta 23).
2. Fase 0 com inimigo ao redor da casa: `moveautourIfPossible`, que depende de `getNearestCellAroundGA` (§22, não
   localizado) e de `getEnemyFighterArround` (, não localizado nas janelas lidas).
3. Fase -1 (modelo 1108) e o buff em si: `getBuffSpell` (894-922) não lido nesta rodada.
4. `getNearestFriend` (1217-1236) e `getNearestEnnemy` (1238-1257): não lidos; a regra de invocação do aliado fica aberta.
5. `count` inicial e `getMaxLaunchByTarget` (campo do feitiço que o nosso `feiticos.txt` não traz).

**O que já está fechado e pode ser usado quando o código vier:** o sorteio de 1 em 3 para o aliado (quando não há alvo,
no começo do passo; senão o inimigo), `flag++` em todo passo com alvo, a regra "alvo vira inimigo" pelo aliado, e a
parada com PA e PM zerados (§23).

**Tonneau (IA 107).** Depende dos efeitos de invocação de , não lido nesta rodada; fica pendente (§24).

**Para a próxima rodada:** ler  1388-1444 e 894-922 (uma janela cada) e `getNearestFriend`/`getNearestEnnemy`
(1217-1257, uma janela); localizar `getEnemyFighterArround` e `getNearestCellAroundGA` em  (720-1399).

## 40. Os "nossos" de `fight.rs` que são regra de jogo (rodada 4, volta 6)

Lista dos comentários com "Ours" ou "ours" em `crates/game-server/src/fight.rs` (33 marcas), com a classe de cada uma.
Nenhuma foi desligada nesta rodada: o comportamento atual é o que os testes de luta cobrem, e desligá-lo sem a fonte
mudaria a IA inteira. Fica registrado como pendência; quem pegar a rodada decide cada item.

| Linha (aprox.) | O que é | Classe | Estado |
|---|---|---|---|
| 1973 | IA 1, segunda decisão: aliados nunca são atingidos (modo `friend` não portado) | regra de jogo | pendente: §27 e §29 (friend) |
| 1447 | estado "oculto" (não lido) | regra de jogo | pendente |
| 1820 | ordem dos lutadores por id, não por vida (a referência é mapa) | ordem que muda a escolha | pendente |
| 1833 | desempate do alvo mais próximo pelo menor id | ordem | pendente (§13) |
| 1900 e 2836 | influência de cura pela média de min e max (a referência usa o jet, §42) | regra de jogo (`calculInfluenceHeal`) | pendente: `getMiddleJet` agora lido (§38), mas com o jet `0d0+0` da cura o meio vale 0; conferir o jet de 108 antes de trocar |
| 2467 | estado da IA 1 vale só o turno | regra de jogo | pendente (§27, pendência 6) |
| 2658 | filtros do buff do Lapino (PA, aliado sem o buff, alcance) | filtros nossos; o fallback da referência não lido | pendente (§38) |
| 2700 | alcance sem linha de visão no Lapino | regra de jogo | pendente |
| 1426 | `setCurPm` só para o lançador | regra de jogo | pendente |
| 1503 e 1504 | duração de um efeito e mensagem de ganho | regra de jogo (duração) e mensagem | pendente |
| 1279 | direção entre duas casas | geometria | pendente (dúvidas da spec 43) |
| 2859 | ordem das checagens de entrada na luta | regra de jogo | pendente |
| 143 | dados do buff de início de turno para a lista | formato | implementação |
| 345, 687, 1597, 1656 | mensagens, formato de ficha e armaduras | implementação ou pendente | pendente para armaduras (265) |
| 63, 2373, 2576, 3813 | tope de passos, laço, tempo zero | implementação | não é regra |
| 2751, 2727 | diagonais, borda, casa do andar | geometria e implementação | pendente junto com §43 |
| 2040, 1978 | casa da invocação: sorteio semeado | implementação do sorteio (§37) | feito nesta rodada |
| 2338 | desempate de candidatos da cura | ordem | pendente (ordem do conjunto da referência) |
| 9, 1924 | tabela de valores e melhor cura | implementação e escolha de cura | pendente (cura da §35 e §15) |

**Um erro de regra a corrigir antes de tudo (achado ao ler o `AttackFighterMind`, §36).** O alcance 0 (`maxPO == 0`) dos
ataques da IA 2 e da IA 3 não é lançado a partir da casa do monstro, como a referência faz; nosso `may_cast_at` testa a
casa do inimigo com alcance 0 até 0, que nunca passa a distância 1. Corrigido na rodada 5 (§41, 42832d7).

## 41. Alcance 0 da IA 2 e da IA 3: lançar da própria casa (rodada 5, volta 1)

**Leitura (uma vez, `util/newia/, 107 linhas).** No `init()`, para cada alvo inimigo e cada feitiço
que não tem efeito 6 nem 4 (o ramo de linha e o de teletransporte não estão portados nesta volta), o bloco de alcance 0
é este:

1. se `getMaxPO() == 0`, a distância entre a casa do monstro e a casa do alvo é calculada;
2. se essa distância é exatamente 1 **e** `canCastSpell1` passa com a casa do próprio monstro como alvo, entra na lista de
   prioridade alta um ataque cuja casa é a do monstro, e o laço segue para o próximo feitiço (`continue`);
3. se não, cai no teste comum: `canCastSpell1` na casa do alvo. Com alcance 0 isso só passa para o próprio monstro, então
   um alvo a outra casa não entra por esse caminho.

**Regra que fica (confirmada na leitura):** um feitiço de alcance 0 contra um inimigo só é lançado quando o inimigo está
encostado no monstro, e o lançamento é feito a partir da casa do monstro. Não existe lançamento de alcance 0 contra um
inimigo a distância 2 ou mais.

**Nosso (antes desta volta):** `may_cast_at` testava a casa do alvo com o alcance 0, o que nunca passa para um inimigo
encostado (distância 1). Por isso o feitiço de alcance 0 nunca era lançado contra inimigo.

**Como fica no código:** uma função `attack_cell` decide a casa de lançamento de um item de ataque. Para alcance 0 contra
um alvo que não é o próprio monstro: se a distância é 1 e a checagem de lançamento passa a partir da casa do monstro, a
casa é a do monstro; senão, não há casa (o item não entra). Para os demais casos vale a casa do alvo, como antes. A lista
de ataque da IA 2 e da IA 3 (`ia2_reach_items`) e a execução (`Ia1Item::Cast`) usam a mesma função, então o que entra na
lista é o que é lançado.

**Não muda:** a IA 1 não gera itens de alcance 0 contra inimigo (o alcance dela testa a casa do alvo), então a execução
dela fica igual. Os buffs de alcance 0 em si mesmo não mudam.

**Pendências desta volta:**
- `canCastSpell1` e `canLaunchSpell` não foram localizados no  de referência. O `tryCastSpell` (
  linha aproximada 2848) chama `canCastSpell1`, mas as janelas lidas (1380-1410, 1650-1710, 2200-2230, 2400-2403,
  2560-2590, 2700-2730, 2770-2830, 2845-2900, 3300-3340, 3600, 3700-3740, 3900-3960, 4060-4090, 4200-4260,
  5000-5003, 5600-5660) não têm sua definição. A busca de texto e a semântica do CI não alcançam o ref `original`.
  A checagem de alcance 0 segue o que a leitura do `AttackFighterMind` mostra; a checagem de AP e de limite segue
  `monster_may_launch`, como antes.
- Feitiços com efeito 6 (linha) e 4 (teletransporte) continuam fora da lista da IA 2 e da IA 3 (§31, item 5).

## 42. Chafer (IA 100), jet da cura e armadilhas: leitura da rodada 5, volta 2 (sem código)

Leituras desta volta, uma janela cada (, , , , `traps/`).
Nenhum código novo: as três partes que ainda faltam dependem de funções que não foram achadas.

**Chafer, peças lidas.**
- `getInfluence` ( 1350-1386), para feitiço de dano: efeitos 91 a 100 valem 500 x meio do jet; 101 vale
  1000 x máximo do jet; 168 vale 1500 x máximo; 950 vale 2500; qualquer outro efeito vale o meio do jet (sem o peso
  fixo). A soma é a influência do feitiço. Diferente do `calculInfluence` de buff (§38): aqui não há sinal por time e o
  efeito 101 e o 168 usam o máximo.
- `getBestSpellForTargetDopeul` (1388-1444): só feitiço de tipo 0 que passa `canCastSpell1` até a casa do alvo.
  Escolhe a melhor combinação de até três feitiços de dano dentro dos PA. Ponto a notar: quando a combinação vence, a
  referência guarda `ss = SS` (o primeiro feitiço do laço externo), não o da combinação. Copiar isso exatamente, com nota,
  quando o código vier.
- `getNearestFriend` (1217-1236): aliado vivo, sem oculto, diferente de quem pede; invocação entra só se quem pede é
  invocação. Não é igual ao nosso `nearest_friend_no_summon` (que exclui invocação sempre): diferença a corrigir no
  Chafer, não antes.
- `getNearestEnnemy` (1238-1257): inimigo vivo, sem oculto, de outro `getTeam2()`; invocação entra com a flag. Distância
  pelo caminho de `PathFinding.getDistanceBetween`, com desempate do primeiro da lista (estrito `<`).
- `getBuffSpell` (894-922): para o colecionador, vê as magias da guilda; para o monstro, percorre as magias do mob e
  escolhe o tipo 1 de maior influência (`calculInfluence`) que passa `canCastSpell1` a partir de si mesmo (alvo: `T`).
  Estrito `>`, começa em -1500000 e não exige influência positiva. O colecionador e a guilda não são nosso caso ainda.

**Chafer, ainda sem fonte.**
1. `getMaxLaunchByTarget` (campo do feitiço): nosso dado não traz; sem ele a regra "outro inimigo ao redor" não tem como
   rodar. Pendente.
2. `getEnemyFighterArround` e `getNearestCellAroundGA` (, arquivo em `servidor-java/game/org/the reference/locos/common/`,
   1399 linhas): a janela 1000-1030 é de `getPathWith...` (laço de caminho), não das duas funções. Achar com mais janelas
   (720-1000 e 1030-1399). Pendente.
3. `canCastSpell1`: a chamada existe em `tryCastSpell` ( 2848 em diante) e em , mas a definição
   não foi achada nas janelas lidas de  (ver a lista de janelas na §41). Sem ela, as fases 1 a 3 usam a nossa
   checagem (`reach_ok` e `monster_may_launch`) e isso fica como suposição marcada.

**Jet da cura (item 4 da rodada 5): fórmula errada, troca adiada.**
- A referência calcula a influência de cura com `100 * getMiddleJet(SE.getJet())` ( 1505-1517, dado de
  `calculInfluenceHeal`). `SE.getJet()` é o sexto campo do `args` (`SpellEffect` construtor, linhas 1-51:
  `value = args[0]`, `turns = args[3]`, `chance = args[4]`, `jet = args[5]`, padrão `"0d0+0"`).
- Nosso `heal_influence` usa `(min + max) / 2`, que não é o jet. Está errado pela referência.
- Não trocamos agora: pelo que está em §35 e §38, o jet dos feitiços de cura no nosso dado é `0d0+0`, e a troca
  zeraria a influência de todas as curas, e com ela `best_heal` (que exige influência > 0). Antes, é preciso conferir no
  dado gerado o jet do efeito 108 (o `args[5]`). Pendente, com esta nota.
- `Dice::range` e `middle_jet` (fórmula `(1 + faces) / 2 * count + add`) batem com `getMiddleJet`. Efeito sem dado usa o
  primeiro valor (`value`), como a referência; isso já é nosso.

**Armadilhas e glifos (`fight/traps/`, lidos:  136 linhas inteiras;  até a linha 60).**
Veja a §43 (`43-efeitos-de-feitico.md`, seção "Armadilhas e glifos") para a colocação, o disparo e a exibição.

**Pendências desta volta, na ordem.**
1. Achar `getEnemyFighterArround` e `getNearestCellAroundGA` em  (janelas 720-1000 e 1030-1399).
2. Achar `canCastSpell1` e `canLaunchSpell` em  (janelas restantes).
3. `getMaxLaunchByTarget`: onde fica no dado do feitiço.
4. Conferir o jet do efeito 108 no dado gerado antes de trocar `heal_influence`.
5. Achar o disparo da armadilha na movimentação de  (`onTrapped` é chamado de algum lugar) e o  restante.

## 43. `getNearestCellAroundGA` portada (rodada 6, volta 1)

Localização confirmada: `servidor-java/game/org/the reference/locos/common/, assinatura na linha 962, corpo até a linha 980. Lida por janelas nesta volta: 938-995, 1-240, 240-380, 380-472, 472-600, 600-720, 720-860, 860-900, 901-1030, 1030-1112, 1112-1399 (parcial; ver pendências).

Corpo, em palavras nossas: começa com `dist = 1000` e `cellID = startCell`; `forbidens` nulo vira lista vazia. Percorre as oito direções `a` a `h`, nessa ordem, com `GetCaseIDFromDirection(startCell, d, map, true)`. Uma casa `c` só vale se: existe; `dis < dist`, onde `dis` é a distância de `endCell` até `c`; é andável em luta; não tem lutador; e não está em `forbidens`. Quando vale, guarda `dist` e `cellID`. No fim devolve -1 se `cellID == startCell`, senão `cellID`. Não há sorteio: empate fica com a primeira direção da ordem a-h, porque a comparação é estrita.

Tradução nossa: `Fight::nearest_cell_around_ga` em `fight.rs`, com a grade passada por parâmetro (como `nearest_foe`). Usa `Grid::neighbor(c, d, true)` com `d` = índice da letra (a=0 ... h=7), que já devolve -1 para as direções pares em luta (as letras a, c, e, g), e `Grid::walkable(c, true)`. Forbidens vira fatia de ids de casa.

Diferença deliberada: a referência tira o morto da casa; nós guardamos o lutador com `life` zero na lista, então a casa só conta como ocupada com vida acima de zero. Igual ao que `nearest_foe` já faz.

Pendências desta seção:
1. `getEnemyFighterArround` (chamado na linha ~225 de , dentro da função que confere cada passo do caminho em luta, com a chamada `getEnemyFighterArround(lastPos, map, fight, true)`; §23 diz que o Chafer também usa): não localizada. A busca por texto do CI não indexa esse ref. Ficaram trechos sem leitura (512-540, 916-938, 1045-1100, 1192-1200). Enquanto não achar, nada é portado dele. A nota "primeiro inimigo vivo ao redor, por id" da linha 500 não corresponde a nenhuma função Rust que encontramos (`nearest_foe` ordena por distância); a nota fica como está até a leitura.
2. Nenhum caller do `nearest_cell_around_ga` existe ainda (`moveautourIfPossible` do Chafer, §21/§25), então ele entra com `#[allow(dead_code)]` e testes de luta.

## 44. `getNearestFriend` (aliado mais próximo, com regra de invocação) (rodada 6, volta 2)

Lido em `servidor-java/game/org/the reference/locos/fight/ia/util/, linhas 1217-1236 (uma janela de 42 linhas). A regra:
- conta o `f` se: não está morto; `f` não é invocação, ou quem pede é invocação; `f` não está oculto; `f` não é quem pede; e `f` tem o mesmo `getTeam()` de quem pede;
- a distância é a de `PathFinding.getDistanceBetween`; o primeiro de menor distância vence (comparação estrita, `d < dist`), então o empate fica com quem vem antes na lista `fight.getFighters(3)`.

Diferença para `getNearestFriendNoInvok` (§13, nosso `nearest_friend_no_summon`): aquele sempre exclui invocação; este só exclui invocação quando quem pede não é invocação. Por isso o nosso `nearest_friend_no_summon` fica como está (é o certo para o Lapino) e a regra nova entra em outra função.

Tradução nossa: `Fight::nearest_friend` em `fight.rs`, com `summoner.is_some()` como "é invocação", `life > 0` como "não está morto", `team` como `getTeam()`. Não há lutador oculto no nosso jogo, então essa condição não entra. Empate: a referência usa a ordem de `getFighters(3)`; a nossa ordem é a do vetor `fighters`, e não sabemos se as duas batem. Por isso o empate mantém o primeiro do vetor, e a nota fica pendente (abaixo).

Pendências:
1. A ordem de `fight.getFighters(3)` contra a do nosso vetor `fighters`: só afeta empate. Não confirmado.
2. Nenhum caller ainda: o Chafer (IA 100) entra depois, com `#[allow(dead_code)]`.

## 45. Chafer (IA 100): lido inteiro, sem código (rodada 6, volta 3)

Lido: `servidor-java/game/org/the reference/locos/fight/ia/type/invocations/, linhas 1-118 em três janelas. O código não entra nesta volta porque os pedaços que ele chama não existem no nosso lado. A ordem da lógica, na referência:

- Construtor: se o template do mob é 1108, `flag = -1`; senão `flag = 0`.
- `apply()`, só se `!stop`, `canPlay()` e `count > 0`. `friend` = `getNearestFriend` (§44); `enemy` = `getNearestEnnemy(..., true)`. Se não há alvo: com `friend` não nulo e `Formulas.getRandomValue(1, 3) == 1` (uma chance em três), o alvo é `friend`; senão é `enemy`.
- Sem alvo: `moveFarIfPossible` dá o tempo.
- Com alvo, pela `flag`:
  - `-1`: `getBuffSpell(fight, fighter, fighter)`; se há magia, `canLaunchSpell` na própria casa e `tryCastSpell` devolve 0, tempo 1500.
  - `0`: guarda a casa. Se `getEnemyFighterArround(casa, map, fight, true)` acha inimigo, `moveautourIfPossible` e tempo 1500. Senão, se `moveNearIfPossible` anda, tempo 1500. Senão, se não saiu da casa, tempo 0 e, se `friend` existe e `getDistanceBetweenTwoCase(casa, friend)` passa de 1, o alvo vira `enemy`, `count = 4` e `flag = -1`.
  - `1`, `2`, `3`: `getBestSpellForTargetDopeul` com a lista das magias do mob. Se a magia existe e `tryCastSpell` devolve 0: se `getMaxLaunchByTarget() == 1`, lista `getEnemyFighterArround(casa, map, fight, false)`, tira o alvo da lista se estiver nela, e sorteia um dos restantes como alvo (uniforme); se a lista está vazia, o alvo vira `friend` quando era `enemy`, senão `enemy`. Depois `count = 4`, `flag = -1`. Se o limite por alvo não é 1: `count = 4`, `flag = -1`, alvo nulo, tempo 1000. Se a magia não sai e `moveNearIfPossible` anda, tempo 2000; senão `stop = true`, tempo 1000.
- Depois do `switch`: `flag++`. Com PA e PM zerados, `stop = true`, tempo 1000. Por fim `addNext(decrementCount, time)`.

Dois pontos para o porte, com a regra de não inventar:
1. Estado morto: depois da fase 3, `flag` passa de 3 e chega a 4. Nenhum `case` pega 4, então a IA só faz `flag++` e desconta `count` a cada turno. Esse caminho também sai quando `moveNearIfPossible` anda (fase 1-3 sem cast), porque nesse ramo `flag` não volta a -1. Vale copiar assim, com nota.
2. Na fase 0 a comparação de distância usa `getDistanceBetweenTwoCase`, não `getDistanceBetween` (§44 usa o segundo). Não confirmamos se os dois dão o mesmo número para casas vizinhas; copiar o que está lido.

Bloqueios (cada um sem código hoje):
- `getEnemyFighterArround(casa, map, fight, bool)`: não localizado (§43, pendência 1). Aparece nas fases 0 e 1-3, nas duas formas (`true` e `false`).
- `moveautourIfPossible` (depende do item anterior e de `getNearestCellAroundGA`, já portada em §43).
- `moveFarIfPossible`: não portado.
- `getBestSpellForTargetDopeul` (§39): não portado.
- `getBuffSpell` ( 894-922): lido só em parte.
- `getMaxLaunchByTarget`: nosso `per_target` (`spells.rs`, campo lido de `feiticos-alvos.txt`) é o candidato. Não confirmado que é o mesmo número da referência; o `fight.rs` já o usa como limite por alvo (linha ~949). Fica pendente confirmar o mapeamento.

**Jet da cura (item 4, §42): não trocado, pendente pelo dado.** Nesta volta conferimos o que temos: `spells.rs` lê o sexto campo do efeito como `Dice` (`Dice::parse`, `draw` pela semente); `middle_jet` (fórmula de §38) existe. O dado gerado (`feiticos.txt`, com a linha de cada feitiço) não está neste repositório nem no disco desta sessão; o gerador é externo. Os testes de luta (`fight.rs` 3337, 3391, 4100, 4153, 4173, 4888) usam `108,10,10,0,100,0d0+0`, e só o teste de 4734 usa dado com jet (`1d1+5`). Ou seja, o `0d0+0` que temos vem de fixture. Trocar `heal_influence` para `100 × middle_jet` com o dado atual zera a influência de toda cura e, com ela, `best_heal` (que exige influência acima de zero). Por isso a troca fica pendente até conferir o jet real do efeito 108 no `feiticos.txt` gerado.

## 46. `getInfluence`, `getBestSpellForTargetDopeul` e `getBuffSpell`: lidos (rodada 7, volta 1, sem código)

Lidos nesta volta, uma janela cada:  1350-1387 (`getInfluence`), 1388-1444 (`getBestSpellForTargetDopeul`) e 894-923 (`getBuffSpell`). Não há mudança em Rust.

**`getInfluence(fight, SS)`, tabela de dano (a conferir com  1350-1387).** Sem `fight`, devolve 0. Soma por efeito: ids 91 a 100 valem 500 vezes o jet médio; 101 vale 1000 vezes o jet máximo; 168 vale 1500 vezes o jet máximo; 950 vale 2500 fixo; qualquer outro id vale o jet médio. Essa tabela é outra, diferente da de `calculInfluence` (§38, `effect_influence` em `fight.rs`). Não confundir as duas.

**`getBestSpellForTargetDopeul(fight, F, T, launch, lista)`, feitiço de dano (1388-1444).**
- Só considera feitiços do tipo 0 (dano). Sem `fight`, devolve nulo.
- Um feitiço entra se `canCastSpell1(F, SS, casa do alvo, launch)` aceita e a influência não é zero.
- O primeiro escolhido é o de maior influência. Depois, para cada um dos outros, o código tenta somar um segundo e um terceiro feitiço dentro dos PA do monstro (`getMob().getPa()`), e atualiza o máximo sem trocar o feitiço devolvido.
- **Ponto de cópia (escrito como a referência faz):** o retorno é sempre o primeiro feitiço (`ss = SS`), mesmo quando a soma com um segundo ou terceiro vence. Os feitiços 2 e 3 só mudam o valor do máximo, não o que sai.
- **Pormenor de PA:** `usedPA[1]` só recebe o custo do segundo feitiço quando a soma com ele vence. O terceiro é conferido com `PA - usedPA[0] - usedPA[1]`, então, se o segundo não venceu, ele é conferido com `usedPA[1] = 0`. Copiar assim.

**`getBuffSpell(fight, F, T)`, buff de si ou de aliado (894-923).**
- Ramo de coletor (`CollectorFighter`): percorre as magias da guilda. Fora do escopo, porque não temos coletor; fica na lista de deixados de fora.
- Ramo de monstro: percorre `F.getMob().getSpells()`. Para cada magia do tipo 1, calcula `calculInfluence(SS, F, T)` (§38, `buff_influence`) e exige `canCastSpell1(F, SS, casa do alvo, -1)`. O corte é estrito (`infl < inf`), então empata fica o primeiro.
- O valor inicial é -1500000, então uma magia de influência negativa ainda pode ser escolhida no ramo de monstro. Só o ramo de coletor exige influência acima de zero.

**Bloqueios (sem código):**
1. `canCastSpell1(fight, SS, célula, launch)`: é a função que decide se a magia pode ser lançada da casa dada. Não foi localizada em  (o índice cobre o arquivo inteiro). Próxima volta: procurar em  por amostragem, como pede o item 2 da fila.
2. `Formulas.getMaxJet` e `Formulas.getMiddleJet` (usados pela `getInfluence`): temos `middle_jet` (§38). Falta confirmar o jet máximo na nossa `Dice` antes de portar a parte de `getMaxJet`.
3. `getEnemyFighterArround`: continua não localizado.  inteiro está no índice (§12) e não o tem;  foi lido inteiro (§43). Falta  e `fight/traps/`.
4. Coletor (ramo de `getBuffSpell`): deixado de fora, sem coletor no nosso jogo.

**Decisão para a próxima volta:** portar `getInfluence` como função pura (tabela acima), com teste unitário dos cinco ramos, se o `Formulas.getMaxJet` puder ser confirmado no dado. `getBestSpellForTargetDopeul` e `getBuffSpell` ficam para depois de `canCastSpell1`.

## 47. `canCastSpell1` ( 3013-3185): lido, sem código (rodada 7, volta 2)

Localização: a busca em  (§12) não a achou. Varredura de  em janelas de 15 linhas, a cada 300 (6267 linhas no total), e depois a leitura da função em janelas de 60: a assinatura está na linha 3013. Assinatura: `canCastSpell1(Fighter caster, SortStats spell, GameCase cell, int targetCell)`. A função mora na classe `Fight`, não em `Function`, por isso o índice não a tinha.

Ordem das checagens, em palavras nossas (o caminho do monstro; as ramificações de classe do jogador ficam de fora, ver abaixo):
1. Sem luta corrente (`getFighterByGameOrder` nulo): falso.
2. A célula de conjuração é `targetCell`, ou a própria casa do lançador se `targetCell <= -1`.
3. Feitiço nulo: falso. Lutador da vez diferente do lançador: falso.
4. Com célula: se o feitiço tem efeito 400 e há armadilha na célula, falso.
5. Estados: falso se o feitiço tem estado inválido para o lançador, ou se não tem o estado necessário.
6. Custo de PA: `getPACost()`. Se o PA atual é menor, falso.
7. Célula nula: falso.
8. Linha (`isLineLaunch`): falso se as duas casas não estão na mesma linha (`casesAreInSameLine`, `'z'`, 70).
9. Visão: para o feitiço 67, checa a linha de visão a partir da casa vizinha na direção do alvo (`checkLoS`); senão, se `hasLDV` e não há `Formulas.checkLos` entre as casas, falso.
10. Alcance: `dist = getDistanceBetween`; `maxAlc = getMaxPO`; `minAlc = getMinPO`. No ramo do monstro, se `isModifPO`, soma o efeito 117 do lançador ao máximo; se o máximo fica menor que o mínimo, o máximo vira mínimo + 1 (comparação com `<`). Depois, `maxAlc < minAlc` faz `maxAlc = minAlc`, que não pode mais disparar após a linha anterior. (O ramo de classe usa `<=` e fica de fora.) Se `dist` cai fora de `[minAlc, maxAlc]`, falso.
11. Recarga: `LaunchedSpell.cooldownGood`; falso se não está boa.
12. Limite por turno: `getMaxLaunchbyTurn`. Falso se `numLunch - getNbLaunch <= 0` e `numLunch > 0`.
13. `checkKrakenState`: falso se não passa.
14. Limite por alvo: `getMaxLaunchByTarget` (o `numLunchT`) contra `getNbLaunchTarget` na casa do primeiro lutador. Verdadeiro se `numLunchT - nb > 0` ou se `numLunchT <= 0`. Limite zero ou negativo quer dizer sem limite.

**Ramos de classe do jogador (de fora):** `caster.getType() == 1` com `getObjectsClassSpell` (valores 281, 282, 285, 288, 289, 290, 291). Nossos monstros não têm objetos de classe, então este porte cobre só o monstro. Mensagens `Im` (1169 a 1175, 1229) são só para o jogador; o retorno booleano é o que o monstro usa.

**Mapeamento para o nosso código (para a próxima volta):**
- Alcance: `spell_range` (`fight.rs` 964) já faz o passo 10 com o efeito de alcance (`RANGE`). Igual à referência para o monstro, com a diferença do `<=` do ramo de classe, que não se aplica.
- Linha e visão: `SpellLevel` tem `line_only` e `sight` (`spells.rs`). A função de linha da nossa grade não foi conferida ainda.
- Recarga, limite por turno e por alvo: `launches` (`fight.rs` 1754) e os limites de `per_turn` e `per_target` (`fight.rs` 949, 1068). O `launches` é a conta de lançamentos desta luta.
- Estados e checagem de krakens: não temos. Ficam de fora, e a lista de pendências registra isso.

**Bloqueios para o porte de `getBestSpellForTargetDopeul` e `getBuffSpell` (§46):**
1. `Formulas.getMaxJet`: ainda não lido. A busca de código do CI não indexa o ref `original` (devolveu vazio para `getMaxJet` e `getMiddleJet`), e o arquivo  não foi localizado por amostragem. Sem ele, `getInfluence` não sai inteiro (o ramo 101 e 168 usam o jet máximo).
2. Estados (`hasInvalidState`, `hasNeededState`) e `checkKrakenState`: não temos. Ficam de fora do porte, listados.
3. Linha de visão e `casesAreInSameLine`: conferir se a nossa grade tem a mesma regra antes de dizer que o passo 8 e 9 são iguais.

## 48. `getInfluence` portada (rodada 7, volta 3)

Fonte:  1350-1387 (lido na volta 1, §46). Falta lido e agora fechado: `Formulas.getMaxJet` e `getMiddleJet` em `servidor-java/game/org/the reference/locos/common/, linhas 71-143 (lidas nesta volta, por janelas de 60). Resultado:
- `getMaxJet(jet)` = `des` vezes `faces`, mais `add`. Sem o caso especial de `0d0` (esse caso é só do `getRandomJet`).
- `getMiddleJet(jet)` = `(1 + faces) / 2 * des + add`, igual ao nosso `middle_jet` (§38).

Porte, em palavras nossas, `get_influence(effects)` em `fight.rs`, por efeito, soma:
- ids 91 a 100: 500 vezes o jet médio;
- id 101: 1000 vezes o jet máximo;
- id 168: 1500 vezes o jet máximo;
- id 950: 2500 fixo;
- qualquer outro id: o jet médio.

Efeito sem dado de jet (`dice` nulo) vale 0 em ambos os jets, como já vale em §38. Função pura, sem sorteio.

**Fora deste porte:** `getInfluence` devolve 0 sem `fight` na referência. Aqui não há `fight` como argumento; a função recebe só os efeitos, então esse ramo não existe.

**Não ligado ainda:** nenhum chamador. `getBestSpellForTargetDopeul` (§46) e `getBuffSpell` (§46) ainda estão bloqueados pelo lado de `canCastSpell1` (estados e krakens, §47). Por isso `get_influence` entra com `#[allow(dead_code)]` e testes unitários, como `nearest_cell_around_ga` em §43.

**Testes:** cinco ramos (91 a 100, 101, 168, 950, padrão) mais um caso com efeito sem dado.
## 55. Sinal `friend` da IA 1: o que a referência faz e quanto tempo dura (rodada c, volta 1)

Leitura desta volta, cada arquivo uma vez: `type/ (74 linhas, já citado na §27),  (137 linhas),
 (20 linhas) e `util/newia/ (72 linhas).

**O que a referência faz com `friend`:**
- `friend` é campo da própria IA 1, começa falso, e é o único sinal que a fase 2 guarda entre passos.
- Na fase 2 a lista de ataque é montada de novo a cada passo com o valor atual de `friend`. Com ele ligado, o
  `RandomAttackFighterMind` pula os lutadores do mesmo time do monstro, tanto na lista de alta quanto na de baixa.
- Depois que um ataque é executado, `friend` liga se o alvo é nulo ou do mesmo time que o monstro. Na prática a lista
  de ataque só tem lutadores, então o alvo nulo não entra, e `friend` liga quando o monstro acerta um aliado.
- A repetição do alvo guardado (`last`) não olha `friend`: enquanto o lançamento é aceito, ele se repete no aliado.
  O `run()` da IA 1 chama `tryCastSpell` antes de qualquer fase.

**Quanto tempo dura.** `IAHandler.select` cria `new IA1(fight, fighter, 4)` a cada chamada, com fase 0 e contagem 4
no construtor, e agenda `apply` com 250 ms (`addNext`). Logo `friend`, `last`, a fase e a contagem pertencem a um
objeto só, e esse objeto vive uma vez por chamada de `select`. Concluímos que o estado dura o turno do monstro, e não a
luta. Parcial: a chamada de `select` em  (uma por turno do monstro) não foi lida; o desenho acima é o que
se vê no `IAHandler`. Fica como pendência 1 (§58).

**O que já estava no nosso código.** `ia1_turn` guarda `friend` no turno (o mesmo que a referência), e
`ia1_attack_items(…, friend)` pula os aliados com `friend` ligado, então a regra já estava portada. Havia um comentário
órfão em `fight.rs` (antes de `summon_step`) dizendo que "os aliados nunca são atingidos (o modo friend não é portado)".
Ele descrevia uma função que saiu com a IA 1 nova; foi retirado nesta volta, sem efeito no comportamento.

**Diferença de detalhe, nossa e sem efeito hoje.** A referência testa o alvo nulo com o primeiro lutador da célula, vivo
ou morto. Nós testamos só vivos. A lista de ataque nunca tem alvo morto, então o resultado é o mesmo.

**Testes desta volta:** `ia_1_friend_flag_skips_allies_in_its_attack_list` (com `friend` falso a lista tem o aliado
e o inimigo, com `friend` ligado só o inimigo; ambos a 1 casa do monstro). Nenhum teste existente mudou.
## 60. Feitiço de linha (efeito 6) na fase 3 da IA 2 e da IA 3 (rodada 8, volta 1)

**Leitura (`util/newia/, já lido na §41; uma vez mais só o ramo de linha).** Um feitiço entra na lista
de ataque do monstro por dois filtros do construtor. O primeiro: se o feitiço tem exatamente um efeito 6, só entra quando o
caminho do monstro até o inimigo tem mais passos que o PM atual (`getShortestPath().size() - 1 > getCurPm`), isto é, quando o
inimigo está fora do alcance de andar. O segundo: o feitiço tem de passar em `canLaunchSpell` com a casa do inimigo (PA,
espera, limite por turno e por alvo). No `init()`, o ramo de linha testa `casesAreInSameLine(mapa, casa do monstro, casa do
inimigo, maxPO)`; se passa, a ação de ataque na casa do inimigo entra na lista de prioridade alta com `addFirst`, isto é, na
frente das outras. O ramo de linha não chama `canCastSpell1`.

**Nosso (antes desta volta):** `ia2_reach_items` só olhava o tipo 0 com `attack_cell`; um feitiço de linha nunca entrava na
lista de ataque sem andar, nem na fase 3 da IA 2 e da IA 3.

**Como fica:** para cada inimigo e cada feitiço do tipo 0 com exatamente um efeito 6:

1. o caminho do monstro até o inimigo tem de ter mais passos que o PM atual (sem caminho, não entra: a referência daria
   tamanho -1);
2. a casa do inimigo está na mesma reta a partir da casa do monstro (`sight::straight_direction`, as quatro diagonais) e a
   distância é de no máximo o alcance máximo do nível. Esta é a nossa leitura de `casesAreInSameLine`, que não foi lida na
   referência (ver pendências);
3. `monster_may_launch` na casa do inimigo, e `may_cast_at` na mesma casa (o alcance, a visão e a checagem de linha da §62).
   Passando, a lista recebe o ataque na casa do inimigo. Como a execução (`ia1_do`) testa `may_cast_at` na mesma casa, o que
   está na lista é o que é lançado.

A posição na lista segue o `addFirst`: cada ataque de linha entra na frente dos já listados.

**Não muda:** a IA 1 (lista de ataque da §29 e da §30) e o ataque de alcance 0 da §41. O feitiço de linha que não está
na reta continua fora.

**Pendências desta volta:**
- `PathFinding.casesAreInSameLine` não foi localizada no `original`; a regra de reta usada é a nossa (as quatro diagonais
  e o alcance máximo), não a da referência. Conferir quando o arquivo for achado.
- O `addFirst` foi lido, mas a ordem entre os inimigos segue `ia1_ranked`, não a de `fightersCases` da referência (que
  desempata de outra forma quando há caminhos iguais).

## 61. Teletransporte (efeito 4) na fase 3 da IA 2 e da IA 3 (rodada 8, volta 2)

**Leitura (mesmo arquivo).** Um feitiço com exatamente um efeito 4 entra no construtor sem outro teste de caminho além do
`canLaunchSpell` com a casa do inimigo. No `init()`, o ramo de teletransporte só age quando o caminho do monstro até o
inimigo tem mais passos que o PM atual. Nesse caso a casa de destino é `Function.getMaxCellForTP(fight, monstro, inimigo,
maxPO)`, e a ação entra na lista de prioridade alta com `addLast` se `canLaunchSpell` passa com essa casa.

`getMaxCellForTP` ( 267-294, lido nesta volta): sem a casa do inimigo encostada na do monstro (`isNextTo`
falso), toma o caminho A* do monstro até o inimigo, percorre as casas do caminho enquanto o índice é menor que `dist`, e
guarda a última casa sem lutador e diferente da casa do inimigo. Devolve essa casa, ou -1 quando não há caminho ou nenhuma
casa livre (também -1 quando `dist` é menor que 1 ou a casa do inimigo está encostada). Como o caminho da referência inclui
a casa do próprio monstro (que tem o monstro, e por isso não conta), a conta vale só para as casas do caminho que vêm
depois da primeira, até a `dist`-ésima.

**Nosso (antes desta volta):** o teletransporte não entrava na lista de ataque da IA 2 e da IA 3.

**Como fica:** para cada inimigo e cada feitiço do tipo 0 com exatamente um efeito 4, com o caminho até o inimigo maior que o
PM atual:

1. `tp_cell` calcula a casa como a referência (`getMaxCellForTP`): as primeiras `maxPO - 1` casas do caminho (sem contar a
   do monstro), a última livre e diferente da do inimigo; sem casa, o item não entra;
2. `monster_may_launch` na casa, e `may_cast_at` na casa (o alcance e a visão da §62 também valem aqui: a casa está a no
   máximo `maxPO` do monstro, mas o mínimo do alcance pode excluí-la; isto é nosso, para a lista e a execução baterem);
3. o item é `Ia1Item::TeleportCast` com a casa. Ele entra na lista de ataque com `push` (`addLast`). A execução (`ia1_do`)
   testa de novo `may_cast_at` e lança na casa guardada. A repetição da fase 3 guarda o feitiço e a casa, como o ataque comum.

**Não muda:** o teletransporte da IA 1 (fora da lista da IA 2 e da IA 3 e fora da §29).

**Pendências desta volta:**
- O `AStarPathFinding` da referência trata os lutadores como obstáculos? Lemos só o uso (`getShortestPath`); nosso caminho usa
  `occupied`, como o resto do módulo.
- Se o teletransporte cabe quando a casa está fora do alcance mínimo: a referência não testa o alcance aqui; nós testamos, por
  consistência com a execução. Pendente de conferir na referência.

## 62. Feitiço 67 e a reta do feitiço (`Im1173`, `Im1174`), para a escolha do monstro (rodada 8, volta 3)

**Leitura.** `Fight.canCastSpell1` (o lugar das checagens de lançamento na referência) não foi localizado no
`original`, nem nesta volta (ver §41 e §43). O que temos da §43 é a ordem de recusa do personagem: reta (`Im1173`),
feitiço 67 sem visão da casa vizinha do lançador (`Im1174`), visão (`Im1174`), alcance (`Im1171`). Essas checagens valem
para o personagem em `Fight::cast`, mas a escolha do monstro (`may_cast_at`) não as tinha: um monstro podia escolher um
feitiço de linha fora da reta, ou um feitiço 67 cuja visão a regra recusaria. Essa é a pendência 2 da §43 e a 1 da §43
para o 67.

**Como fica:** a checagem de reta e a do 67 viram uma única função (`direction_rules`), na mesma ordem. `Fight::cast` a usa
para o personagem (mesmas mensagens `Im1173` e `Im1174`), e `may_cast_at` a usa para o monstro. A checagem do 67 só age
quando o alvo está numa das quatro diagonais (`sight::straight_direction`), como antes: sem reta, a direção "do alvo" não
está definida para nós, e não inventamos.

**Pendências desta volta:**
- Direção do 67 fora da reta: a referência usa a direção entre duas casas (provavelmente um `getDirBetweenTwoCase`), que
  não foi achado. Sem ela, o 67 fora da reta não é checado nem para o personagem nem para o monstro.
- `Im1174` só é checado quando a casa vizinha existe no mapa; a vizinha fora do mapa não é tratada à parte.

## 63. Testes desta rodada (rodada 8)

- `a_line_spell_on_a_foe_out_of_walking_reach_is_listed_and_launched_from_the_foe_cell`: monstro com o feitiço de efeito 6 a
  duas casas do herói, em reta, com PM 0: o ataque está na lista e é lançado; gasta os PA.
- `a_line_spell_is_not_listed_while_the_foe_is_within_walking_reach`: com PM 2 (o caminho tem 2 passos), não entra.
- `a_line_spell_off_the_diagonals_is_not_listed`: casa fora das diagonais, não entra.
- `a_teleport_is_listed_on_the_cell_next_to_the_foe_and_lands_there`: monstro a três casas, em reta; o teletransporte entra
  com a casa encostada no herói (a última livre do caminho dentro do alcance) e leva o monstro até ela.
- `a_teleport_is_not_listed_for_a_foe_next_to_the_monster`: sem casa de destino, sem teletransporte.
- `a_monster_does_not_choose_a_line_only_spell_off_a_diagonal`: feitiço com `line` 1 fora da diagonal não é escolhido; na
  diagonal, é (controle).
- `a_monster_does_not_choose_spell_67_without_the_sight_from_its_neighbour`: com a visão livre, entra; com a casa vizinha
  bloqueada na direção do herói, não entra (controle com a mesma casa livre).

Os testes usam uma grade com a visão livre (`free_sight`), porque a grade padrão dos testes bloqueia visão em alguns
pontos: um teste sem esse cuidado passaria por motivo errado.

## 64. Estado ao fim desta rodada (rodada 8)

Feito: §60 (linha, código e testes), §61 (teletransporte, código e testes), §62 (reta e 67 para o monstro, código e
testes). Pendências: `casesAreInSameLine` e a direção do 67 fora da reta, não achadas no `original`; `canCastSpell1` e
`canLaunchSpell` seguem não localizados (ver §41); a posição exata do `AStarPathFinding` da referência (§61).

### Adendo (rodada 8, volta 4): `canCastSpell1` (§47) comparado com `may_cast_at`

Pedido da coordenação: conferir, ponto a ponto, a ordem da §47 com as checagens de lançamento do monstro. Resultado:

| passo da §47 | nosso | situação |
|---|---|---|
| 1-3 (sem luta, casa, feitiço nulo, vez) | sempre há casa e feitiço | igual para o monstro |
| 4 (efeito 400 e armadilha) | não há armadilha na luta | pendente: sem o dado de armadilha, a checagem é vazia |
| 5 (estados) | não temos | pendente (§47, bloqueio 2) |
| 6 (PA) | `monster_may_launch` | igual |
| 8 (linha, `isLineLaunch`) | `direction_rules`, `Im1173` | igual (a reta é a nossa, ver §60) |
| 9 (visão) | **diferença**: a referência trata o 67 e a visão comum como ramos de um `se`/`senão`; o 67 só faz a checagem da casa vizinha | corrigido nesta volta |
| 10 (alcance) | `spell_range` | igual (`max.max(min)`) |
| 11-12 (recarga, por turno) | `on_cooldown`, `launches` | igual |
| 13 (kraken) | não temos | pendente |
| 14 (por alvo) | `monster_may_launch` com o lutador da casa | igual |

**Diferença corrigida (passo 9).** Antes, o feitiço 67 com o sinal de visão ligado fazia a visão comum (a da casa do
lançador até o alvo) além da checagem da vizinha. A referência faz uma ou outra. Como o sinal de visão do 67 nos dados
não foi conferido, a regra fica assim: o sinal de visão do 67 é desligado ao ler o `feiticos-alvos`, e a checagem da
vizinha (`direction_rules`) é a única para ele. Efeito: um 67 com visão ligada passa quando a vizinha vê o alvo, mesmo
que a casa do meio entre o lançador e o alvo bloqueie a visão.

**Pendências deste adendo:** o efeito 400 (armadilha) e os estados (passo 5) e o kraken (passo 13) continuam fora,
porque a luta ainda não tem armadilhas nem estados; o passo 8 segue com a reta nossa (§60).

## 56. Ordem dos inimigos por PDV na referência: a seleção é por vida, a saída é por id (rodada c, volta 2)

Leitura desta volta:  1259-1298 (`getLowHpEnnemyList`, 40 linhas, uma janela). Fica a leitura de
§21 e a dúvida que ela deixou (o retorno é um `HashMap`), agora decidida pelo código.

**O que a função faz, passo a passo:**
1. `ennemy` é um `HashMap<Integer, Fighter>` com os lutadores de `fight.getFighters(3)` que estão vivos, não estão
   ocultos, são diferentes de quem pede e são de outro `getTeam2()`. Entram na ordem de `getFighters(3)`.
2. Seleção: repete enquanto há inimigos no mapa `ennemy`. Em cada passo percorre o mapa na ordem dele e troca o
   escolhido só quando acha PDV **estritamente** menor (`<`). Então, no empate de PDV, vale o primeiro que o mapa
   percorre. O escolhido vai para `list` e sai de `ennemy`.
3. Devolve `list`, um `HashMap<Integer, Fighter>` que recebeu os escolhidos **na ordem da seleção** (PDV crescente).

**O que o consumidor vê.** A intenção do nome é o PDV crescente, mas o retorno é um `HashMap`. Quem percorre `list`
(o laço de `moveautourIfPossible` e o de `moveNearIfPossible`, §21) recebe a ordem do próprio `HashMap`: por balde, e
dentro de um balde pela ordem de entrada. O balde é `hash & (capacidade - 1)`, com `hash = h ^ (h >>> 16)` e `h` o
id como `int` (`Integer.hashCode`). A capacidade começa em 16 e dobra quando o número de entradas passa de 75% dela
(12 entradas cabem em 16; a 13ª leva a 32). Ids negativos (os monstros, `FIRST_MONSTER_ID = -2000`) entram no mesmo
cálculo.

Conta com o id -2000 (balde 15 numa capacidade 16) e -2001 (balde 0): o consumidor vê -2001 antes de -2000, mesmo que
o de -2000 tenha PDV menor. Esta é a ordem observável da referência, e não a do PDV.

**Nossa versão até aqui** (`Fight::foes_low_life_first`, marcado `dead_code`): ordena por (PDV, id). A intenção do nome
está certa para a seleção, mas a saída não é a da referência; e o comentário dizia que a referência usa "ordem por id",
o que só vale para o consumidor e não para a seleção.

**Decisão desta volta (regra da referência, sem sorteio):** portar as duas partes. A seleção é por PDV, com o empate no
primeiro do mapa `ennemy`. A saída segue a ordem de balde do `HashMap` de Java com a capacidade que a quantidade de
entradas dá. A conta é determinística e não tem escolha nossa além de ler o mapa na ordem de entrada da nossa lista de
lutadores (pendência 3 da §27: a ordem dos times na referência não foi conferida; fica).

**Limites que ficam de fora desta volta:**
- Árvores de balde do `HashMap` (um balde com 8 ou mais entradas e capacidade 64 ou mais) não são simuladas. Com as
  nossas quantidades de lutadores não se chega lá; fica como pendência 2 (§58).
- O filtro de oculto não entra (nossa luta não tem ocultos, §57).
- Nenhum consumidor usa `foes_low_life_first` ainda: `moveautourIfPossible` não está portado. Então o efeito desta
  volta é só o do teste.

**Testes desta volta:** `hash_bucket_order` com os ids -2000 e -2001 (balde 15 e 0), com um caso de 13 entradas que leva a
capacidade 32; e `foes_low_life_first` na luta de teste com os dois monstros, PDV 10 e 30: a seleção põe o de PDV 10
primeiro, e a saída põe -2001 antes de -2000 (a ordem de balde).

## 57. Estado "oculto" como alvo da IA: pendente (rodada c, volta 3, sem código)

**Onde a referência testa o oculto (leitura de §27, §44 e §56).** `isHidden()` aparece em quatro filtros de alvo:
- `BuffFighterMind`: candidatos do buff são os aliados vivos e não escondidos (§27);
- `RandomAttackFighterMind`: candidatos do ataque são os aliados e os inimigos vivos e não escondidos (§27);
- `getLowHpEnnemyList`: inimigos vivos, não escondidos, de outro time (§56);
- `getNearestFriend` e `getNearestEnnemy` ( 1217-1257, §44): vivos e não escondidos.

**Onde a referência põe o estado.** Não foi lido. O efeito que liga e desliga `isHidden` não foi localizado nas leituras
desta rodada, e os filtros acima só mostram o uso.

**O que temos.** Nossa luta não tem estado oculto: `grep` de "invisib" e "oculto" em `crates/retro-game` e no
`crates/game-server/src/fight.rs` não acha nada, e o comentário de `fight.rs` perto da linha 1447 já diz que o estado
oculto não é lido. Por isso os filtros de oculto que a referência faz não são portados: nenhum lutador nosso pode estar
oculto, e o filtro vazio seria uma regra nossa, sem efeito.

**Decisão desta volta.** Nada portado. Na regra do autor, o filtro só entra com o efeito que o põe (a fonte da
mudança de estado). Pendente: ler o efeito que liga `isHidden` na referência (a busca por texto do CI não indexa
este ref; a leitura é por arquivo), e só então decidir o estado e os filtros. A lista de alvos da IA 1 (§55, §29) e a
ordem por PDV (§56) já estão prontas para o filtro: quando o estado existir, o filtro entra nos mesmos pontos.

## 58. Pendências desta rodada (c)

1. Sinal `friend` e alvo guardado: a chamada de `IAHandler.select` em  (uma por turno do monstro) não foi
   lida. Hoje o estado dura o turno (§55); a conferência fecha a dúvida da pendência 6 de §27.
2. Árvores do `HashMap` de Java (balde com 8 ou mais entradas, capacidade 64 ou mais): não simuladas em `hash_bucket_order`
   (§56). Não chega com as nossas quantidades de lutadores hoje.
3. Ordem dos times na referência para o empate de `getLowHpEnnemyList` e dos candidatos da IA 1 (§27, pendência 3): não
   conferida; a nossa ordem é a da lista de lutadores.
4. Estado oculto: o efeito que liga `isHidden` (§57).
5. `moveautourIfPossible` (§21): ainda não portado; é o primeiro consumidor de `foes_low_life_first`, e a ordem
   dele (§56) já está pronta.
6. Filtro de `RandomAttackFighterMind` com alvo nulo: a referência testa o primeiro lutador da célula, vivo ou morto
   (§55); nós testamos vivos. Sem efeito hoje.

## 59. Fechamento da rodada c (25/11/2026)

- Volta 1 (§55): sinal `friend` da IA 1 confirmado como já portado; comentário órfão retirado; teste novo. Commit ac495c8.
- Volta 2 (§56): ordem dos inimigos por PDV: seleção por PDV e saída pela ordem de balde do `HashMap` da referência
  (`hash_bucket_order`). Teste de `the_foes_come_lowest_life_first...` adaptado (ele afirmava a saída ordenada por PDV,
  que a referência não dá). Commit 270039b.
- Volta 3 (§57): estado oculto pendente; sem código.
- Testes: 612 no `cargo test --workspace` depois do rebase da volta 1; 614 depois da volta 2 (dois testes novos:
  `java_map_order_walks...` e `the_low_life_helper...`). Um teste de `retro-game/tests/character_windows.rs` (troca) falhou uma vez sob carga
  e passou em três reexecuções seguidas; fora da nossa área, não mexido.

## 50. `getBuffSpell` e `getBestSpellForTargetDopeul` portadas em cima de `get_influence` (rodada h, volta 1)

Fonte:  894-923 (`getBuffSpell`) e 1388-1444 (`getBestSpellForTargetDopeul`), lidas de novo nesta volta. Os
dois dependem de `canCastSpell1` (§47); no nosso código, a checagem equivalente é `may_cast_at` (alcance, linha de visão,
PA, espera, limite por turno e por alvo), que já existe e não foi alterada aqui.

**`getBuffSpell` (ramo de monstro, o único portado).** Percorre as magias do monstro na ordem da lista. Só entra magia do
tipo 1 que pode ser lançada na casa do alvo agora. A influência é `calculInfluence` (`buff_influence`, com o sinal pelo
time de quem lança e do alvo). A comparação é estrita e começa em -1 500 000: uma influência negativa ainda pode ser
escolhida, e entre iguais fica a primeira. O ramo de coletor fica de fora (não temos coletor).

**`getBestSpellForTargetDopeul` (ramo de dano).** Só tipo 0, que pode ser lançada na casa do alvo e tem `get_influence`
diferente de zero. O laço externo e os dois internos são copiados como na referência, com as variáveis `Infl1`, `Infl2`
e `usedPA` do mesmo jeito. Dois pontos copiados de propósito:
1. O retorno é sempre o feitiço do laço externo que mexeu no máximo (`ss = SS`), mesmo quando o melhor é uma soma com
   um segundo ou um terceiro. Com uma lista em que a soma de dois feitiços vence, o retorno pode ser o de menor
   influência isolada. É um comportamento da referência, não um erro nosso a corrigir.
2. Os PA usados ficam como na referência: `usedPA[1]` só recebe o custo do segundo quando a soma com ele vence.

**Diferenças e suposições, anotadas.**
- O PA do monstro na referência é `F.getMob().getPa()` (PA do modelo). Usamos `max_ap` do lutador (o PA do modelo na
  criação). Não conferi se os dois valores são sempre iguais; é suposição.
- `launch` da referência é a célula de conjuração (-1 quer dizer a própria casa). Nesta porte, o alvo é sempre dado pela
  casa dele: a checagem de alcance e de linha usa a casa do alvo, como a referência faz com `T.getCell()`. Para o ramo
  de buff, a referência também confere a casa do alvo com `-1`; a conjuração em si sai da casa do monstro. Igual no
  alcance; a diferença fica só no que o `may_cast_at` vê como conjuração.
- Nenhum chamador de produção ainda: o primeiro é o Chafer (§45), que está bloqueado por `getEnemyFighterArround` (§51).
  Por isso as duas funções novas têm `#[allow(dead_code)]` com o motivo, e `get_influence` também, porque só é alcançada
  por `getBestSpellForTargetDopeul`.

**Testes planejados (nesta volta).** `get_influence` nos cinco ramos e no caso sem jet; `get_buff_spell` com a
escolha pela maior influência, a escolha de uma influência negativa quando é a única, e a magia sem PA que é pulada;
`best_spell_for_target` com um feitiço só, com a soma de dois, e a regra de retorno do laço externo (§50, ponto 1).
## 65. Buff do Lapino pela referência: escolha sem filtros nossos (rodada i, volta 1)

**Lido nesta volta.**  inteiro de novo (71 linhas, `invocations/, caminho novo: a pasta
`fight/ia/type/invocations/`). `Function.getBestBuffSpell` inteiro (1866-1892). `Function.tryCastSpell` com os
três overloads que o Lapino chama (1951-1968, só até o de `IA`). `Fight.canCastSpell1` (3011-3050, já lido). E
 3186-3230: o trecho final de uma checagem de lançamento (PA, cooldown, limite por turno e por alvo);
o nome da função que contém esse trecho não foi visto, então não é o `canLaunchSpell` inteiro.

**Regra da referência, fase 0 (buff).**
- `getBestBuffSpell(fight, lapino, aliado)`: percorre **todos** os feitiços do monstro, sem filtro de PA, de
  alcance nem de buff já no aliado. Guarda o de maior influência (`calculInfluence`) entre os de tipo 1, com
  início em -1500000 (estrito: vence o primeiro). Se nenhum é de tipo 1, devolve nulo.
- Depois: `canLaunchSpell(lapino, feitiço, célula do aliado)`. Se falso (inclusive quando o feitiço é nulo), a
  fase não faz nada neste passo. **Não há tentativa com outro buff**: a referência não cai no segundo melhor.
- Se passa: `moveToAttack` (anda até poder lançar, §17). Se andou, `count = 4`, `flag = -1`. Se não andou,
  `tryCastSpell(lapino, aliado, id)` e, com resultado 0, espera. Em qualquer caso a fase soma 1 depois do passo.

**Nosso, antes desta volta.** `lapino_buff` filtrava antes de escolher: PA do buff, aliado que já carrega o feitiço
e alcance (`monster_may_launch`). Assim o Lapino trocava para um buff mais fraco quando o melhor não cabia, e
deixava de buffar um aliado que já tinha o melhor buff. Nenhum desses filtros existe na referência no ponto da
escolha.

**O que muda nesta volta.**
- `lapino_buff` passa a escolher pela regra de `getBestBuffSpell`: entre os feitiços de tipo 1 do monstro, o de maior
  influência, sem PA, sem buff já no aliado e sem alcance. Só a influência (com o mesmo time ou não) decide.
- O passo continua pelas checagens de lançamento que já existem (`move_to_cast` e `reaches_from`, que pedem PA e
  alcance). Quando o melhor buff não cabe, o passo termina sem lançar nada e sem trocar de buff. Isso é a regra da
  referência acima.
- O "aliado já carrega o buff" sai da escolha. A referência não o confere no Lapino nem em `getBestBuffSpell`.

**Conferido no GitHub (commit 038dd96, a referência agora).**  (`fight/ia/type/invocations/`, 80 linhas) tem
a mesma máquina de estados e a mesma chamada `canLaunchSpell(fighter, spell, cell do aliado)` antes de
`moveToAttack`. `Function.getBestBuffSpell` também começa em -1500000 e não filtra PA, alcance nem buff. Nada do GitHub
difere do que foi portado aqui.

**Pendências (não portadas).**
1. `canLaunchSpell` (o nome e o corpo completos) não foi lido por inteiro. Nosso teste continua sendo a PA e o
   alcance. A referência também confere cooldown e limite de lançamentos por turno e por alvo (trecho de
    3186-3230). Esses limites ficam fora até a leitura.
2. `Fight.tryCastSpell` (o que a luta confere antes de lançar, inclusive se um buff repetido é recusado pelo
   próprio lançamento) não foi lido. Se a referência recusar o buff repetido ali, o Lapino não repete o buff por
   isso; se não recusar, ele repete o buff a cada turno. Nesta volta o nosso segue sem o filtro e não fica
   sabido qual dos dois acontece.
3. Alcance sem linha de visão (marca "range without line of sight", §40, antiga 2700): a referência confere a
   visão no lançamento de monstro (`canCastSpellMob` com `hasLDV`), e o nosso `reach_ok` não confere. Não mudou
   nesta volta, porque depende de `Fight.tryCastSpell` (pendência 2).

**Testes.**
- `the_lapino_buffs_its_ally_with_the_best_influence_not_the_first_buff` (§38): segue verde, com a mesma escolha.
- Novo: o melhor buff sem PA não é trocado por um mais fraco que cabe; o Lapino não lança nada nesse passo.
- Novo: o aliado que já carrega o melhor buff ainda recebe a escolha (a regra da referência); o teste de luta
  `a_lapino_buffs_its_hurt_ally...` segue verde.

## 51. `getEnemyFighterArround`: busca registrada, não localizada (rodada h, volta 2, sem código)

Chamada, na leitura do Chafer (, linha 45 do trecho lido nesta volta): `PathFinding.getEnemyFighterArround(cell, map, fight, bool)`.
O prefixo `PathFinding` manda o arquivo a `servidor-java/game/org/the reference/locos/common/. Lugares lidos:
-  (1399 linhas): nenhuma declaração com esse nome nas janelas das rodadas 6 e 7 (quase todo o arquivo,
  §43 e a nota da rodada 6, volta 4). Nesta volta foram lidas as lacunas que a nota registrava: 512-541, 916-939,
  1045-1101 e 1192-1201. Nenhuma delas tem a função. Ficam sem leitura algumas linhas soltas (540-541, 939-960, 1101-1191
  onde não foi relido, 1201 em diante), que a nota da rodada 6 já dizia serem poucas.
- : fora do índice (§12) e fora de `getBuffSpell` e `getBestSpellForTargetDopeul` (§50).
- : lidas só as linhas 71-143 (§48). A chamada é `PathFinding.`, então não é o lugar esperado.
- : não varrido para este nome. Não é o lugar pelo prefixo da chamada.

**Parada deste item (regra da fila, item 2).** Sem o nome em , não há porte. Ficam bloqueados por ele:
`moveautourIfPossible` (§21), a fase 0 do Chafer, e a regra "outro inimigo ao redor" das fases 1-3 (`getEnemyFighterArround(..., false)`).
Pendência: achar a declaração em outro ref (ou confirmar que a original a perdeu) antes de portar qualquer coisa.

## 52. Armadilhas e glifos: pendências para o porte (rodada h, volta 3, sem código)

Objetivo da fila: colocar uma armadilha e disparar quando um lutador entra na zona, com os pacotes da §43. Não portado,
porque faltam estes pontos, e nenhum é possível fechar com o que temos:
1. **Efeito de colocação.** O efeito que põe a armadilha, pela checagem de `canCastSpell1` (§47, passo 4), é o 400. O
   `spells.rs` não trata o 400 (não há constante nem ramo para ele; o tipo 5 de feitiço só aparece num comentário). Pela regra
   "só efeito que o `spells.rs` já lê", não entra. Pendente: ler o id 400 na referência (`SpellEffect`) e ver os campos dele.
2. **Cor da armadilha.** `Constant.getTrapsColor(spellId)` (§43) é tabela do servidor e não vem no nosso dado. Pendente.
3. **Geometria da zona.** O disparo soma vizinhos nas direções `b`, `d`, `f`, `h` (§43). A correspondência com as nossas
   direções de célula não está conferida. Pendente.
4. **Ponto de disparo.** `onTrapped` é chamado na movimentação de , depois do passo. Esse ponto não foi achado
   (§43, pendência 5). Sem ele não há gatilho para ligar.
5. **Glifo.**  está lido só até a linha 60 (§43); a regra de `onTrapped` com os feitiços 1072 e 1073 não foi lida.
6. **Lançador clone.** O efeito da armadilha é aplicado com um clone do lançador na casa da armadilha (§43), e isso depende de
   `applySpellEffectToFight`, que não está portado.

Não há código de armadilha nesta rodada. Os pacotes `999` (`GDZ+`, `GDZ-`, `GDC`) e `307` ficam para o volta em que os
pontos 1 a 4 forem fechados.

## 53. Chafer (IA 100): estado depois da rodada h (sem código novo)

- Portado nesta rodada: `getBuffSpell` (fase -1) e `getBestSpellForTargetDopeul` (fases 1 a 3), em §50, com
  `#[allow(dead_code)]` porque ainda não há chamador de produção.
- Bloqueado: fase 0 e fases 1 a 3 pelo `getEnemyFighterArround` (§51); `moveFarIfPossible` (não portado);
  `getMaxLaunchByTarget` (campo do feitiço: a referência a usa para escolher o alvo da lista, §45, e o nosso `per_target` é
  só candidato, não confirmado); e `canCastSpell1` sem estados e sem krakens (§47).
- Sem o Chafer, o `getBuffSpell` e o `getBestSpellForTargetDopeul` continuam sem chamador; a fase -1 e as fases 1 a 3 só
  entram quando a fase 0 e o alvo do Chafer existirem.

## 54. Fechamento da rodada h (volta 4, parada)

Voltas desta rodada: volta 1 (§50, código e testes, commit `ff43e28` em main); volta 2 (§51, busca, sem código); volta 3 (§52,
pendências de armadilha, sem código). A fila foi feita até o ponto em que cada item tem bloqueio fechado e registrado.
Parada por bloqueio, não por tempo: a próxima volta de código depende de `getEnemyFighterArround` (§51) ou dos pontos de
§52 que estão em aberto. Os dois itens da fila que dependiam deles (Chafer e armadilhas) não têm porte possível hoje.

## 66. Direção entre duas casas e borda: a referência é o the reference do GitHub (rodada i, volta 2)

**Referência nova.** Pelo aviso do coordenador, a referência passa a ser o the reference aberto (GitHub, commit 038dd96,
clone local ``, só leitura). Onde ele difere da original do CI, vale o GitHub. Os
números de linha abaixo são do GitHub, salvo quando dito o contrário.

**Lido nesta volta.**
- `common/ (GitHub): `GetCaseIDFromDirection` (214-241), `getDirBetweenTwoCase` (684-703),
  `getOpositeDirection` (390 em diante), `newCaseAfterPush` nas duas variantes (292-330 e 334-365), `casesAreInSameLine`
  (565-582), `getDirEntreDosCeldas` (1122-1135).
- `area/map/ (GitHub): `isEdgeCell`, `getOrthY`, `getOrthXFromY`, `isEdgeCellOrth`.
- original (CI) das linhas 1100-1340 de , para a mesma função `getDirEntreDosCeldas` e
  para `getCellArroundByDir`, conferidas contra o GitHub.

**Regra da referência: letras e deslocamentos.** `GetCaseIDFromDirection` manda, em luta, as letras `a` a `h` para
`+1`, `+w`, `+2w-1`, `+w-1`, `-1`, `-w`, `-(2w-1)`, `-w+1`. Em luta, `a`, `c`, `e` e `g` (as retas) dão -1. Isso é a
mesma tabela de `Grid::neighbor` com os índices 0 a 7. Conferido com as coordenadas de `Grid::x` e `Grid::y`: `b`, `d`,
`f`, `h` são as diagonais de índice 1, 3, 5 e 7 nosso.

**Regra da referência: `getDirBetweenTwoCase(c1, c2)`.** Em luta, tenta `b`, `d`, `f`, `h`, nessa ordem; em cada uma
anda até 65 casas a partir de `c1` e devolve a primeira direção cuja reta passa por `c2`. Se nenhuma reta passa por
`c2`, devolve 0. Ou seja: é a reta diagonal que contém o alvo, não "a diagonal mais próxima". Fora dessas retas não há
direção.

**Regra da referência: empurrão (`newCaseAfterPush`, variante de 5 argumentos).** A direção é
`getDirBetweenTwoCase(origem, alvo)`; no puxão a direção é a oposta. Com direção 0, `GetCaseIDFromDirection(casa, 0)`
dá -1, que não é andável, então o alvo não anda e a função devolve um valor negativo. O alvo fora de uma reta
diagonal, portanto, não é empurrado.

**Borda.** `isEdgeCell` (GitHub) calcula `y = (c % t) % w - c / t` (com `t = 2w-1`), `x = (c + y(w-1)) / w`, e
testa `x-y == 0`, `x+y == 2(w-1)`, `x-y == 2(h-1)` e `x+y == 0`. Nosso `Grid::on_edge` faz a mesma conta, com o mesmo
`y`. Conferido: a borda é a mesma. Nada a mudar na borda.

**Nosso, antes desta volta.** `diagonal_towards` (`fight.rs`) pegava a diagonal cujo passo mais segue o vetor entre
origem e alvo, e sempre devolvia uma. Assim empurrava (e puxava) um alvo que não está numa reta diagonal da origem,
que a referência não move. Esta é a dúvida 1 da §43, agora respondida pelo GitHub.

**O que muda nesta volta.**
- `Fight::displace_target` (empurrão e puxão, efeitos 5 e 6) usa `sight::straight_direction` (crate `retro-game`), que
  é a mesma regra de `getDirBetweenTwoCase` para a luta: as diagonais `1, 3, 5, 7` nessa ordem, 65 passos. Sem reta,
  nada se move e nada é mandado.
- `diagonal_towards` sai (só tinha esse chamador).

**Fora desta volta (pendências).**
1. `getDirEntreDosCeldas` (GitHub 1122-1135) é outra função: dá sempre uma das quatro letras pelo maior eixo entre as
   coordenadas. Não tem chamador no empurrão. Não foi portada; onde a referência a usa (não localizado nesta volta) fica
   por ler.
2. `casesAreInSameLine(map, c1, c2, max)` (GitHub 565-580) usa `getDirBetweenTwoCase` e anda até `max` casas. O nosso
   equivalente é `sight::straight_direction` mais a distância; a comparação de `max` não foi conferida nesta volta.
3. Vizinhança de `Function` que chama `getDirBetweenTwoCase` (GitHub  200, 479, 1001, 1092, 1700, 1730)
   usa a mesma regra; nenhum deles está portado, então nada muda neles.

**Testes.**
- Unitários (`sight.rs`, crate `retro-game`): `straight_direction` acha cada uma das quatro diagonais a três casas;
  uma casa fora das retas (dois passos em diagonais diferentes) dá nenhuma direção; a mesma casa dá nenhuma.
- De luta: a empurrão de um alvo fora da reta da origem não move o alvo e não manda `GA;5`. Os testes de empurrão e
  puxão já existentes (diagonal) seguem verdes.

## 67. Ganho de PM "no turno" só para o lançador (rodada i, volta 3)

**Lido nesta volta (GitHub, commit 038dd96, a referência agora).** `fight/ `setCurPm` (816-818, soma
ao `curFighterPm` da luta) e `canPlay` (164-166, um campo `canPlay`, ligado em  1860 e 1951). Em
`fight/spells/: 1178-1185 (ganho de PM do próprio lançador), 3130-3150 (efeito 115 e o ganho de
PM dos demais efeitos de PM) e 4590-4602 (efeito 233, dentro de um `switch` de efeitos especiais).

**Regra da referência.**
- Ganho de PM com buff (efeitos 115, 128 e o total do lançador em 1178-1185): só sobe o PM do turno se
  `target == caster` e `canPlay()`. Quem não é o lançador só recebe o buff, e o PM sobe no próximo turno.
- Efeito 233 (`switch` de efeitos especiais, 4590-4602): adiciona o buff de 128 ao alvo e chama
  `setCurPm(1)` no alvo **sem** a checagem de `canPlay` e sem `target == caster`. Isso é uma exceção da regra
  acima, na referência. Não está portado (não há ramo 233 em `fight.rs`).

**Nosso.** `Fight::gain_mp` (`fight.rs`, 1496) sobe o PM do lançador no ato se `target == caster` e
`is_active(caster)`. Nosso `is_active` é "é a vez dele na ordem", e a referência usa o campo `canPlay`; para o
lançador que lança na sua vez, os dois dão o mesmo. A morte do lançador no meio do turno não aparece no teste de
`is_active` (nosso); ele não lança morto, então o caso não ocorre pelo fluxo. Conclusão: o marcador "só para o
lançador" é a regra da referência para 128 e 115, e o nosso já a segue. Nada muda no código de produção.

**Pendências.**
1. Efeito 233: fica fora (não portado). Quando for portado, a exceção (sem checagem de `canPlay` nem de `caster`)
   precisa entrar com o teste próprio.
2. `canPlay` da referência é um campo (ligado no início e desligado no fim da vez, em `Fight` 1860 e 1951); o nosso é a
   ordem da luta. Não há caso conhecido em que difiram para o lançador; não foi conferido o fim de vez de quem
   morre.

**Testes.**
- `an_mp_gain_on_oneself_is_a_buff_and_raises_the_mp_of_the_turn_at_once` (já existia, segue verde).
- Novo: o ganho de PM dado a um aliado (`target != caster`) não sobe o PM do aliado no ato; ele só ganha o buff.

## 75. `PathFinding.getEnemyFighterArround` portada, e a busca da §51 corrigida (agente l, volta 1)

**Achado.** A função está em `common/ do clone de GitHub (commit 038dd96), entre as linhas que as leituras
anteriores não cobriram. A §51 dizia que ela não existia no arquivo; isso estava errado. A pendência da §51 e da §43 fica
fechada por esta volta.

**O que a referência faz, em palavras nossas.** Olha só as quatro direções `b`, `d`, `f` e `h`, nessa ordem. Em cada uma
pega o vizinho da casa; se o vizinho existe e tem um lutador (o primeiro da casa), guarda esse lutador quando ele é do
mesmo combate, não está oculto e é de time diferente do lutador da vez (`fight.getFighterByGameOrder()`). Com `returnNull`
verdadeiro, devolve nulo quando a lista está vazia ou quando tem quatro inimigos; sem a flag, devolve a lista (que pode ser
vazia). Mapa nulo devolve lista vazia.

**Mapeamento para o nosso código.** As direções `b`, `d`, `f`, `h` são os índices 1, 3, 5 e 7 de `Grid::neighbor`
(`+w`, `+w-1`, `-w`, `-w+1`), a mesma aritmética de `GetCaseIDFromDirection`. A flag `fight` da chamada é `false`, mas só
essas quatro letras são usadas, e elas não dependem dela. Ours: uma casa tem no máximo um lutador vivo; por isso o
"primeiro lutador da casa" é o único lutador vivo naquela casa. Não há lutador oculto no nosso combate, então esse filtro
não entra. O time é o do monstro que joga.

**Porte.** `enemy_fighter_around(grid, cell, team, return_null) -> Option<Vec<i64>>` em `fight.rs`, com os testes da volta.
A função é só de leitura, sem sorteio.

**Pendências desta peça:** nenhuma no lado de dados. A ordem da lista (b, d, f, h) importa para a escolha aleatória da
§77 (o alvo sorteado entre os inimigos restantes), e por isso fica fixa.

## 76. `moveautourIfPossible` portada (agente l, volta 1)

Fonte: `fight/ia/util/, lido inteiro nesta volta. Chamador: fase 0 do Chafer (§77).

**Ordem da referência.**
1. Sem `fight`, sem `F`, sem `T`, sem mapa ou sem casa: não faz nada. PM de `F` zero ou menos: não faz nada.
2. Se `F` já está ao lado de `T` (`PathFinding.isNextTo`): não faz nada.
3. Pede a casa livre ao lado de `T` mais perto de `F` (`getNearestCellAroundGA(mapa, casa de T, casa de F, null)`, §43).
4. Se essa busca dá -1, percorre os inimigos de `F` pela lista de menor vida (`getLowHpEnnemyList`, §56) e usa a primeira
   casa que a busca achar ao lado do inimigo. Fica a primeira que dá certo.
5. Caminho mais curto de `F` até essa casa (`AStarPathFinding`). Sem caminho, ou caminho vazio, não faz nada.
6. Anda pelos primeiros `PM de F` passos do caminho; nunca para antes do fim do PM, mesmo que chegue ao lado de `T`.
7. Manda o movimento (`onFighterMovement`). Se o combate recusa, devolve 0. Senão devolve `passos * 500`, que é o tempo
   de espera.

**Pontos de cópia e diferenças.**
- `isNextTo` da referência só olha os deslocamentos de ±(w-1) e ±w, ou seja, as quatro direções diagonais de tela. Ours:
  `is_next_to` olha os vizinhos `1, 3, 5, 7` do `Grid`. Mesmo conjunto.
- O tempo devolvido (`passos * 500`) não entra no porte: a IA nossa não tem atraso entre passos, como a IA 102 (§18). O
  Chafer ignora o valor de qualquer modo (sempre põe 1500 depois da chamada). Ours devolve só se andou.
- `AStarPathFinding`, lido agora: trata lutadores vivos como obstáculos nos passos (`haveFighterOnThisCell`), exceto a casa
  de destino. Nosso `find_path` com `occupied` = todos os vivos, menos quem anda, dá o mesmo caminho. Pendência: o
  construtor da referência troca a casa de destino quando ela não tem casa livre em volta (`getCellsAvailableAround`
  vazio), e esse desvio não foi portado. Fica pendente: não medimos com que frequência a casa de destino cai nesse caso.

**Testes desta volta:** a casa de destino é a primeira que a busca acha; sem casa livre em volta de `T`, cai no inimigo de
menor vida; anda só o PM; não anda quando está ao lado de `T`, sem PM ou sem caminho.
## 70. Teletransporte sem o mínimo do alcance, e a casa da referência do GitHub (rodada k, volta 1)

**Referência.** A partir desta volta a referência é a cópia aberta do the reference (commit 038dd96, Java em
`src/org/the reference/locos/`), e onde ela difere da leitura do `original` vale a cópia aberta. Lidas: `Function.getMaxCellForTP`
(`fight/ia/util/ 226-246), o construtor e o `init()` de `AttackFighterMind` (`fight/ia/util/newia/`), e o
`AStarPathFinding.getPath`.

**Diferenças encontradas e portadas.**
1. O caminho do A* da referência **não inclui a casa do monstro** (`getPath` para antes do início). Por isso o laço
   `for a < dist` olha as primeiras `dist` casas depois da do monstro. Nosso `tp_cell` olhava `dist - 1` (suposição da
   leitura antiga, que contava a casa do monstro); agora olha `dist`.
2. A condição de caminho: no construtor (feitiço de efeito 6) e no `init()` (teletransporte), a referência compara
   `getShortestPath().size() - 1` com o PM. Nosso `path_steps` é o tamanho do caminho sem a casa inicial, por isso o
   teste passa a ser `passos - 1 > PM`. Antes era `passos > PM`, uma casa a mais de alcance.
3. Na escolha da casa, a referência pula a casa com lutador e a casa cujo número é igual ao id do lutador alvo
   (`T.getId() == temp.getId()`, comparação que ela faz com id de lutador e de casa). Portamos as duas, como estão.

**Como fica.** O mínimo do alcance sai da escolha e da execução do teletransporte. A função `teleport_may_cast_at` testa,
na casa de destino: (a) a distância do monstro até a casa no máximo o alcance do nível (`spell_range`, lado máximo);
(b) a visão da casa do monstro, só quando o nível pede visão; (c) `direction_rules` (reta e feitiço 67, §62);
(d) `monster_may_launch` (PA, espera, por turno e por alvo; o `canLaunchSpell` da §60). Os itens (b) e (c) ficam porque
são checagens de lançamento nossas (§47, passos 8 e 9; §43) que a referência não testa no ramo de teletransporte: pendência
da §73. `ia2_reach_items` (ramo de teletransporte e de linha) e `ia1_do` (item `TeleportCast`) usam as regras novas.

**Testes que mudaram.** Nenhum teste nosso afirmava a exclusão pelo mínimo nem a casa antiga de `dist - 1`; nenhum foi
adaptado. Entram três testes novos (§72).

## 71. Direção entre duas casas: `getDirBetweenTwoCase` (rodada k, volta 2)

**Achado.** A função que o pedido procurava existe na cópia aberta: `PathFinding.getDirBetweenTwoCase(cell1, cell2, map,
combat)` (`common/ 684). Com `combat = true`, testa as direções `b`, `d`, `f`, `h`, nessa ordem, andando
até 65 passos em cada uma (`i <= 64`), e devolve a primeira que chega à segunda casa; 0 quando nenhuma chega.
`Fight.canCastSpell1` ( 2849) usa essa direção para o feitiço 67, e `casesAreInSameLine(map, c1, c2, 'z', 70)`
( 565 e 582, com `'z'` = as quatro diagonais) é a checagem de reta do feitiço de linha.

**Equivalência com o nosso.** `sight::straight_direction` (crate `retro-game`) já faz essa busca: as direções 1, 3, 5, 7
(= `b`, `d`, `f`, `h` da referência), na mesma ordem, até 65 passos. Por isso `direction_rules` já era o port de
`getDirBetweenTwoCase` para casas na diagonal; nenhum código novo foi necessário nesta volta. O limite de 70 de
`casesAreInSameLine` não muda o resultado: o mapa é menor que 70 passos em qualquer diagonal.

**Pendência que sobra da §62.** Com a direção 0 (alvo fora das diagonais), a referência chama
`checkLoS(map, GetCaseIDFromDirection(casterCell, 0), cell)`, isto é, com a casa -1 como vizinha. O resultado depende de
como `getLoSBotheringIDCases` trata a casa -1 (aritmética de coordenadas com valor negativo, 300 passos). Não replicamos
isso sem inventar, por isso o feitiço 67 fora da diagonal continua sem checagem (§73).

## 72. Testes desta volta (rodada k, volta 1 e 2)

- `a_teleport_with_a_minimum_range_is_listed_on_its_landing_cell`: mínimo 3, máximo 4, monstro a três casas com PM 0; a
  casa de destino (a duas casas do monstro, abaixo do mínimo) entra na lista e é executada.
- `the_teleport_landing_is_the_last_free_cell_among_the_first_reach_cells`: alcance 2, monstro a três casas; a casa de
  destino é a encostada no herói (a última livre das duas primeiras do caminho), não a primeira.
- `a_line_spell_is_not_listed_when_the_monster_can_walk_next_to_the_foe`: caminho de dois passos com PM 1; `passos - 1`
  é 1, não acima do PM, e o feitiço de linha não entra (antes entrava).

## 73. Pendências desta rodada (k)

- Feitiço 67 com alvo fora das diagonais: depende de `checkLoS` com a casa -1 (§71). Fica sem checagem.
- No ramo de teletransporte, a referência não testa visão nem direção (§70, item 'a' e 'b' das regras). Mantivemos as duas
  como checagens nossas; decidir na próxima leitura de `Fight.canCastSpell1` ( 2774).
- A referência chama `canLaunchSpell` mesmo quando `getMaxCellForTP` devolve -1 (casa nula). Nós não lançamos nesse caso
  (o item não entra); a referência não está clara sobre o efeito.
- Se o `getFirstFighter` da referência conta lutador morto, nosso `life > 0` diverge. Não conferido.
- O `AStarPathFinding` da referência trata lutadores como obstáculos com `haveFighterOnThisCell(astar = true)`; o nosso
  usa `occupied`. Não conferido nos detalhes.

## 74. Estado ao fim da rodada k

Feito: §70 (regra do teletransporte sem mínimo; casa e condição de caminho portadas da cópia aberta; código e testes).
§71 lido: `getDirBetweenTwoCase` existe e é `straight_direction`, sem código novo. Pendências da §73.

## 77. Chafer (IA 100) portado a partir do GitHub (agente l, volta 2)

Fonte: `fight/ia/type/invocations/ (122 linhas) no commit 038dd96 do clone de GitHub, lido inteiro nesta volta.
A ordem é a da §45. Este texto anota só o que mudou, o que a leitura do GitHub confirmou e o que os dois dizem diferente.

**Estado por turno (diferença da §45, que não dizia).** `IAHandler.select` cria um `new Chafer(fight, fighter, 4)` a cada
turno da criatura (). Então `flag`, `target` e `count` começam do zero em todo turno: `flag` 0 (ou -1 no
template 1108), alvo nulo, contagem 4. Não há estado guardado entre turnos, diferente do Lapino (§18). No porte, o estado é
local ao turno.

**Ordem do porte (cada passo da referência, uma vez):**
1. `friend` = `getNearestFriend` (§44, `nearest_friend`); `enemy` = `getNearestEnnemy(..., true)` (`nearest_foe`).
2. Sem alvo: `friend` não nulo e um sorteio 1 em 3 dá 1 → alvo é `friend`; senão alvo é `enemy`. O sorteio só acontece se
   `friend` existe (curto-circuito, como na referência).
3. Sem alvo depois disso: `moveFarIfPossible` (`far_from_foes`) e nada mais. Não entra no `flag++` (a referência só soma
   `flag` no ramo com alvo). O teste de PA e PM roda mesmo assim.
4. Com alvo, pelo `flag`:
   - `-1`: `getBuffSpell(F, F)` (`get_buff_spell`). Se achou, lança na própria casa.
   - `0`: se `getEnemyFighterArround(casa, true)` acha inimigo (um a três, não quatro, §75), `moveautourIfPossible` (§76).
     Senão `moveNearIfPossible`. Se não andou, e `friend` existe e a distância por diagonal até ele passa de 1, o alvo vira
     `enemy`, a contagem vai a 4 e o `flag` a -1. Ver o ponto 3 abaixo sobre a distância.
   - `1`, `2`, `3`: `getBestSpellForTargetDopeul` (`best_spell_for_target`, com a casa do alvo). Se achou e o lançamento
     deu certo: se `getMaxLaunchByTarget() == 1`, lista os inimigos ao redor (`getEnemyFighterArround(casa, false)`), tira o
     alvo atual da lista e sorteia um dos que sobram (uniforme); se a lista está vazia, o alvo vira `friend` quando o
     alvo era `friend` vira `enemy`, e nos outros casos vira `friend` (ver o ponto 4). Contagem 4, `flag` -1, sem zerar o alvo. Se o limite não é
     1: contagem 4, `flag` -1, alvo nulo. Se não achou ou não lançou: `moveNearIfPossible`; se andou, segue; senão para.
5. `flag++` (só depois do ramo com alvo).
6. PA e PM zerados: para.
7. O laço `decrementCount` (§44, ): a contagem cai a cada passo, e a IA para quando ela chega a 0 ou
   quando para.

**Diferenças em relação à §45, anotadas:**
1. O `flag` 4 (estado morto, §45 ponto 1) é só o efeito do `flag++` sem `case`; no porte o `flag` nunca passa de 4 num turno,
   porque a contagem já acaba. Nenhuma correção.
2. O `getEnemyFighterArround` da fase 0 é com `returnNull = true`: devolve nulo também com **quatro** inimigos ao redor.
   Com quatro, a fase 0 não chama `moveautour`; cai em `moveNear`. A §45 não tinha esse caso.
3. A distância da fase 0 é `PathFinding.getDistanceBetweenTwoCase`, não a de Manhattan (§44). Lido agora
   ( depois de `getDistanceBetweenTwoCase`): anda pelas direções `b`, `d`, `f`, `h` e conta os passos até
   chegar à outra casa; devolve **0** quando a outra casa não está numa dessas diagonais. Então a troca para `enemy` só
   acontece quando o `friend` está numa diagonal da casa do Chafer, a mais de um passo. Ours: `diagonal_steps`, com os
   mesmos vizinhos de `Grid::neighbor` (1, 3, 5, 7).
4. Troca de alvo quando a lista está vazia: a referência faz `target == friend ? enemy : friend`. §45 dizia "senão enemy",
   que dá o mesmo resultado para alvo igual a `friend` ou a `enemy`. Diferença só quando o alvo é um sorteado da lista
   (nem `friend` nem `enemy`): a referência dá `friend`; §45 dava `enemy`. Porte: copia a expressão da referência.
5. Caso `-1`: a referência usa `fight.canLaunchSpell` e `fight.tryCastSpell` (da luta, não da `Function`). A checagem
   nossa é `may_cast_at` (alcance, linha, PA, espera, limites), a mesma que a IA 1 e o Lapino usam. Para a própria casa a
   diferença é só a checagem de PA, que `may_cast_at` já faz.
6. `moveautourIfPossible` na fase 0 não é lida no retorno: o tempo é 1500 mesmo se não andou. Ours: o retorno não muda o
   fluxo.
7. `flag++` é dentro do ramo com alvo; o teste de PA e PM é fora (e vale para o ramo sem alvo também).
8. `getFightersInline`, `tryCastSpell`, `findSpell`: o caminho é o mesmo de §45 (a `Function.tryCastSpell` só acha a magia e
   chama o da luta). Ours: `try_cast_at` chama `launch_at`, que já tem a falha (`GA302`) e o crítico.
9. `if(fighters != null)` na fase 1-3 nunca é falso (com `returnNull = false` a referência nunca devolve nulo, §75). Sem
   porte.

**Não portado nesta volta (pendências):**
- Template 1108 (`Chaferfu lanceiro`): a referência começa com `flag = -1`. O nosso `Fighter` não guarda o template da
  criatura; o IA chega só pelo número. Pendente: guardar o template no lutador (fora da área desta volta: ator e invocação).
- Sorteio "uniforme" da escolha entre os inimigos da lista: ours usa `roll(seed, k) % n`, um índice com viés mínimo em
  listas pequenas. A referência usa `Formulas.random.nextInt`. Não é o mesmo número, mas a mesma distribuição de
  escolha; fica anotado.
- `getMaxLaunchByTarget` (ver §78).

**Testes desta volta.** Quatro de luta: o Chafer ao lado do alvo lança sem andar e encerra com o PA gasto (fase 0 que não
anda, depois fase 1 que lança); o Chafer a três casas anda dois passos com o PM e então lança; com limite de um lançamento
por alvo ele passa para o outro inimigo ao redor (os dois são atingidos); sem o limite, o segundo lançamento volta para o
inimigo mais perto (o outro não é atingido). Um teste de `diagonal_steps` (aligned, fora das diagonais, mesma casa). O
caminho da fase 0 com quatro inimigos e o sorteio 1 em 3 do amigo não têm teste de luta: o sorteio é coberto só pelo
código. O ajuste do porte à fixture: a tabela do Chafer leva dado de jet (`1d1+0`), senão a influência seria 0 e a fase
1 não escolheria magia (a fixture antiga, sem dado, é de outros testes e não muda).

## 78. `getMaxLaunchByTarget` e o `per_target` nosso (agente l, volta 2)

- Referência:  devolve `maxLaunchbyByTarget`, que  lê de `stat[13]` (a 14ª coluna da linha
  de estatísticas da magia), e que é o limite de lançamentos no mesmo alvo.
- Nosso: `spells.rs:384-401`, campo `per_target`, lido do 8º campo da linha de alcance e alvo (a ordem é a mesma: por turno,
  por alvo, espera). Zero quer dizer sem limite, igual à referência (`numLunchT <= 0`).
- Mapeamento confirmado pelo significado: o campo nosso é o `MaxByTarget` da referência. **Não conferimos a coluna**: o
  arquivo de dados gerado não está no repositório, então a posição no arquivo cru fica como suposição.
- Uso do Chafer: só a comparação com 1 (§77, ponto 4 do passo 4). Os outros limites já são usados pelo `monster_may_launch`.

## 79. Tonneau (IA 107): lido, sem código; pendências (agente l, volta 3)

Fonte: `fight/ia/type/invocations/ (64 linhas) no commit 038dd96 do clone de GitHub, lido inteiro. Não foi
portado: o que ele precisa não existe no nosso lado, e a regra manda deixar de fora o que não tem dado.

**Ordem da referência.** Com o alvo carregado (`getHoldedBy` não nulo), lança o feitiço 1675 em si mesmo; se lançou, tempo
2500. Sem carga: procura, com `getFightersInline(feitiço 1674)`, os lutadores de outro time (ou com o estado de alma) que
não estão ao lado do barril, estão na mesma linha reta (`casesAreInSameLine`, distância 666) e que o `canCastSpell1` aceita
com o 1674. Tira os que já estão na lista do próprio barril. Se sobra algum, lança o 1674 no primeiro e o guarda na lista.
A contagem cai a cada passo (quatro).

**Bloqueios (um por item, cada um fechado por leitura):**
1. Efeito "segurar" (carregar): não existe no nosso servidor. Não há `getHoldedBy`, nem o estado de carregamento. Sem ele,
   o ramo com carga não tem o que testar.
2. Feitiços 1674 e 1675: não estão nos dados do repositório (busca em `crates/` e nos `.txt` não acha).
3. Estado de alma (`ETAT_SAOUL`): não temos estados (também pendente nas §47 e §52).
4. `casesAreInSameLine` e `getDirBetweenTwoCase` (modo de combate): não lidos nesta volta; nossa linha de vista existe em
   `retro-game/src/sight.rs`, mas a regra de linha reta do barril não foi conferida.

**Porte futuro, quando 1 a 3 existirem:** a mesma forma do Chafer (§77): contagem 4 por turno, estado por turno.

## 80. Fechamento da rodada (agente l, 25/11/2026)

Voltas: volta 1 (§75, §76: `getEnemyFighterArround` achada e portada, `moveautourIfPossible` portada; commit 39a4f27 no
main); volta 2 (§77, §78: Chafer a partir do GitHub, `get_buff_spell`, `best_spell_for_target` e `get_influence` ligadas,
os `dead_code` tirados); volta 3 (§79: Tonneau pendente, sem código).

Pendências abertas (todas com a sua seção):
- Template 1108 (flag -1 no começo do Chafer): o lutador não guarda o template (§77).
- Estados e krakens em `canCastSpell1` (§47), e estado de alma (§79).
- Efeito "segurar" e feitiços 1674 e 1675 (§79).
- Coluna do `per_target` no arquivo cru não conferida (§78).
- Construtor da `AStarPathFinding` que troca o destino sem casa livre em volta (§76).
## 81. IA do clone (efeito 180): `Blocker` na referência (agente p, volta 1)

**Achado.** `IAHandler.select` (`fight/ia/) dá `Blocker` (contagem 4) a todo lutador sem modelo de
monstro (`getMob() == null`) que seja `CloneFighter`, antes de olhar o número de IA. Um clone é um `CloneFighter`
(`fight/) e `Fighter.getMob()` devolve `null` (`fight/). A classe está em
`fight/ia/type/invocations/ do clone de GitHub (commit 038dd96).

**O que a referência faz, em palavras nossas.** A IA nasce a cada vez que o turno começa (), então a
"fase" e a contagem zeram a cada turno. A cada passo:
- Acha o inimigo vivo mais perto, com invocações (`getNearestEnnemy(..., true)`). Sem inimigo, o passo não muda a fase
  e só gasta a contagem.
- Com inimigo, na fase 0: se consegue andar até ficar ao lado dele (`moveNearIfPossible`), passa a fase para 1; senão,
  se consegue andar em volta dele (`moveautourIfPossible` com resultado acima de 0), a contagem volta a 4 e a fase a -1.
  Se nenhum dos dois anda, a fase também avança para 1.
- Nas fases 1, 2 e 3 a IA tenta lançar um feitiço do modelo do monstro. Para o clone, `getMob()` é `null`, então a
  linha `if(this.fighter.getMob() == null) break;` sai sem lançar nada. O clone nunca lança.
- Cada passo desconta 1 da contagem; com a contagem em 0 o turno acaba (`AbstractIA.decrementCount`).

Na prática: o clone anda até o inimigo mais perto, ou anda em volta dele enquanto tiver PM e a contagem voltar a 4; sem
ter o que andar, gasta os 4 passos e termina o turno. Não lança nada.

**O que o porte faz.** O clone (o campo `clone` do lutador, criado por `clone_hero`) joga pelo `blocker_turn`, escolhido
antes do número de IA em `monster_turn`, como a referência escolhe pela classe do lutador e não pelo número. A IA 0 de
um monstro comum continua sendo a IA em branco. Não há atraso de tempo (`time`): a nossa convenção, como nas outras IAs.

**Pendências desta volta.**
- O ramo `else` da referência (quando o lutador não pode jogar: `canPlay()` falso) só põe `stop` e não encerra o turno
  pela própria IA. No porte o turno do clone sempre acaba no fim dos passos; não há caso de teste para esse ramo.
- A fase 4 ou mais (depois do `-1` mais os avanços) não tem `case`: nada acontece. O porte copia isso.

## 82. `blocker_turn` portada e testes do clone (agente p, volta 1)

**Feito.** `blocker_turn` em `crates/game-server/src/fight.rs`, chamada por `monster_turn` antes do número de IA para todo
lutador `clone`. A fase e a contagem começam em 0 e 4 a cada turno. Sem inimigo vivo, o passo só gasta a contagem.
Nas fases 1 a 3 nada acontece (o clone não tem modelo). Quando anda em volta do inimigo, a contagem volta a 4 e a fase
vai a -1, como na referência.

**Testes (fight-level).**
- `a_clone_walks_next_to_its_nearest_foe_and_never_casts`: o clone anda até ficar ao lado do monstro, mesmo com número
  de IA 1 (o número não importa para o clone), não gasta PA, não lança e termina o turno.
- `a_clone_with_no_move_points_stays_where_it_is_and_its_turn_ends`: sem PM máximo, não anda e o turno acaba.
  O PM volta ao máximo no início do turno, então o teste zera o máximo, não só o atual.

**Não coberto ainda.** O caminho "anda em volta do inimigo" (`moveautourIfPossible`) só tem teste de unidade
(`move_autour_*`), não de turno de clone. Pendência para uma próxima volta.

## 83. Limites de lançamento (espera, por turno, por alvo) na referência do GitHub (agente p, volta 2)

**Leitura.** O `canLaunchSpell` do clone de GitHub (commit 038dd96) está em `fight/. Ele confere,
nesta ordem: estados (`hasInvalidState` e `hasNeededState`), PA (`getCurFighterPa() < PACost`), espera
(`LaunchedSpell.cooldownGood`), limite por turno e, se há célula, limite por alvo, com o lutador da célula
(`cell.getFirstFighter()`). Os monstros lançam por outra função, `canCastSpellMob` (), que tem as
mesmas três conferências de limite e acrescenta linha, visão, alcance, o estado do Kraken (`checkKrakenState`) e a
exigência de que o lançador seja o lutador da vez.

**O que a referência faz com os registros.**
- `LaunchedSpell.cooldownGood` (`fight/spells/): bloqueia se existe registro do feitiço com
  espera acima de 0.
- `getNbLaunch` (`:33`) conta os registros do feitiço do lançador, sem olhar o alvo. `getNbLaunchTarget` (`:41`) conta
  os registros cujo alvo é o lutador da célula, e devolve 0 quando a célula não tem lutador. Assim, numa célula vazia o
  limite por alvo não bloqueia.
- O registro guarda o alvo como `cell.getFirstFighter()` no momento do lançamento ( e `:2751`), e a espera
  do nível. Um lançamento com falha crítica (`isEc`, ) não grava registro.

**Diferença para a §43.** A §43 diz que a contagem regressiva é feita no fim do turno do lutador, junto com
`end_turn_buffs`. No clone de GitHub ela é feita no **início** do turno do próprio lançador: `Fight.startTurn()`
() chama `current.refreshLaunchedSort()` (`:1839`), que faz `decrementCooldown` e tira os registros
que chegam a 0 ou menos (). A diferença de tempo não muda nenhuma conferência, porque as três
consultas só olham os registros do próprio lançador, e ele só age no próprio turno. Um registro de espera 1 bloqueia o
resto do turno e some antes do turno seguinte, nos dois casos. Um registro de espera 2 bloqueia o turno seguinte, nos
dois casos, e some no turno depois dele. Um registro de espera 0 conta no limite por turno até o fim do turno do
lançador, nos dois casos.

**Outras diferenças da §43, sem efeito no nosso porte.** O `canLaunchSpell` do GitHub tem a conferência de estados que
a §43 não lista. O nosso lutador não tem modelo de estados (não há `haveState` no porte), então a conferência fica sem
porte: é pendência. O Kraken (`checkKrakenState`, feitiços 1097 a 1099 e 1106) também fica pendente pelo mesmo motivo.
A redução de espera de classe (objeto 286) vale só para jogadores (`LaunchedSpell` usa `getType() == 1`), então não entra
na IA.

**Nosso lado.** `Fight::monster_may_launch` (`fight.rs`) confere PA (`f.ap < l.ap`), espera (`on_cooldown`), por turno e
por alvo, como o `canLaunchSpell`. Não há diferença de regra a corrigir: a comparação mostrou que os três limites
batem com o GitHub. Nenhum código de limite muda nesta volta.

## 84. Testes dos limites de lançamento do monstro (agente p, volta 2)

**Feito.** Nenhum limite mudou de regra; a volta trava com testes o que a referência faz, visto pelas três conferências
do lançador:
- `a_monster_wait_of_one_blocks_its_turn_and_frees_it_at_the_next`: espera 1 bloqueia o turno em que lançou e fica livre
  depois do fim do turno.
- `a_monster_wait_of_two_blocks_the_next_turn_too_and_frees_it_after_it`: espera 2 bloqueia o turno seguinte e fica livre
  só depois dele.
- `a_monster_per_turn_limit_counts_the_casts_that_still_wait_across_turns`: com limite por turno 1 e espera 2, o lançamento
  do turno anterior ainda conta no turno seguinte; só volta a valer depois.
- `a_monster_cast_with_no_wait_counts_for_the_rest_of_its_turn_only`: espera 0 conta no limite por turno até o fim do
  turno do próprio lançador, e depois some.

**Pendências.**
- Estados (`hasInvalidState`, `hasNeededState`) e o Kraken (`checkKrakenState`): sem modelo de estados no porte.
- A checagem de limite por alvo com a célula ocupada por lutador morto: a referência usa `getFirstFighter()` e não
  mostra se um morto sai da célula; o nosso porte exige lutador vivo. Não testado.
- A invocação segue sem limite por alvo (pendência da §43, não mudou).

## Para a próxima rodada

- Ponto de parada da rodada 7 (25/11, 15:50, por contexto): próximo passo, portar `canCastSpell1` (§47) com os ramos de monstro, sem estados nem krakens (que ficam listados), e com `Fight::launches`, `spell_range` e a linha de visão da nossa grade. Depois, `getBuffSpell` (§46) e `getBestSpellForTargetDopeul` (§46) sobre ele, com `get_influence` (§48). O Chafer segue bloqueado por `getEnemyFighterArround`, não localizado em  nem em , e só uma amostragem de  (21 janelas de 15 linhas, sem o nome) foi feita. Item 3 (armadilhas) não começou.
- Rodada 7, volta 3 (25/11, tarde): `getInfluence` portada (§48), com testes unitários. `getMaxJet` lido em  (§48). Ainda bloqueados: `getBestSpellForTargetDopeul` e `getBuffSpell`, pelo lado de estados e krakens em `canCastSpell1` (§47).
- Rodada 7, volta 2 (25/11, tarde): `canCastSpell1` lido (§47), sem código. Falta `Formulas.getMaxJet` e conferir a linha de visão da nossa grade.
- Rodada 7, volta 1 (25/11, tarde): `getInfluence`, `getBestSpellForTargetDopeul` e `getBuffSpell` lidos (§46), sem código. Bloqueados por `canCastSpell1` (, não localizado) e por `Formulas.getMaxJet`.
- Rodada 6, volta 3 (25/11, tarde): Chafer lido inteiro (§45), sem código; jet da cura pendente pelo dado (§45). Bloqueado por `getEnemyFighterArround`, `moveFarIfPossible`, `getBestSpellForTargetDopeul` e `getBuffSpell` (inteiro).
- Rodada 6, volta 2 (25/11, tarde): `Fight::nearest_friend` (§44), a regra de invocação do `getNearestFriend`, com teste de luta. Nota de processo: o código desta volta foi escrito antes desta seção; a seção foi escrita antes do commit, mas não antes do código.
- Rodada 6, volta 1 (25/11, tarde): `getNearestCellAroundGA` lida e portada (§43), com testes de luta. `getEnemyFighterArround` continua não localizado.
- Rodada 5 (25/11, tarde), feito: volta 1, alcance 0 da IA 2 e da IA 3 pela casa do monstro (§41, 42832d7, 3 testes); volta 2, leitura do Chafer, do jet da cura e das armadilhas (§42 e §43, sem código). Testes: 604.
- Próximos passos, na ordem: (1) achar `getEnemyFighterArround` e `getNearestCellAroundGA` em `common/ (janelas 720-1000 e 1030-1399); (2) achar `canCastSpell1` em  (fora das janelas de §41 e §42); (3) só então portar o Chafer (§39, §42); (4) conferir o jet do efeito 108 no dado gerado antes de trocar `heal_influence`; (5) o disparo da armadilha em  (§43).

- Rodada 4 (25/11, tarde), feito: volta 1, cura da IA 2 e da IA 3 pela fase 4 (§35, 4bfe7e6); volta 2, o `AttackFighterMind` não tem `friend` (§36, d5ec6d2, só leitura); volta 3, casa da invocação sorteada entre as livres (§37, 0750969); volta 4, melhor buff do Lapino pela influência (§38, 18a4635); volta 5, Chafer e Tonneau seguem bloqueados (§39, b26e705); volta 6, classificação dos "nossos" de `fight.rs` (§40), nenhum desligado.
- Próximos passos, na ordem: (1) corrigir o alcance 0 da IA 2 e da IA 3 (§36, item 4 e §40); (2) ler  1388-1444 e 894-922 e `getNearestFriend`/`getNearestEnnemy` (1217-1257) para o Chafer (§39); (3) localizar `getEnemyFighterArround` e `getNearestCellAroundGA` em ; (4) conferir o jet da cura (108) antes de trocar a influência de cura (§40); (5) o `friend` da IA 1 e a duração do estado (§27, §29, §40).
- Rodada 3 (25/11), feito: volta 1, IA 2 pelas seis fases (§32, c9bf2ae); volta 2, IA 3 com a fase 6 de afastar-se (§33, 3c4a540);
  volta 3, Lapino pelas listas por tipo (§34, b6dfc2d); cadeia antiga removida (volta 2).
- Pendências abertas da rodada 3, na ordem: (1) , uma leitura, para a fase 4 da IA 2 e da IA 3 (candidatos,
  ordem e lista do tipo 3); (2) efeito 132 e `fight.getFighters(3)` para o buff de inimigo da fase 6 (§31, pendências 1 e 2); (3)
  armadilha (tipo 5) e a casa sorteada da referência (nossa escolha por ora); (4) o `friend` do `AttackFighterMind` (§32); (5) os
  Chafer e o Tonneau, que ainda não têm código.
- Rodada de 25/11 (IA 1 da referência): volta 1 (leitura, §27), volta 2 (leitura do tipo, §28: `feiticos-tipos.txt`) e
  volta 3 (IA 1 nova pelas listas por tipo e pelas 4 fases, §29, com testes de luta) feitas. Parou aqui por contexto.
- Rodada 2, volta 2: IA 2 lida e especificada (§31), sem código. Próximo passo: ler as pendências 1 a 5 de §31, depois codar `ia2_turn`.
- Próximo passo (volta 4 da rodada): IA 2 e IA 3 pela mesma regra. Ler, uma vez cada, `type/, `type/,
  `util/newia/, ,  (7 passos cada, §6, §8, §9, §10
  deste documento dizem a cadeia atual). Trocar `chain` em `monster_turn` por `ia1_turn` análogo (`fight.rs`, ver
  `ia1_turn` e `launch_at`), com os testes de luta de §29 adaptados. O Lapino (§18) depois, com o tipo 1 e 3.
- Pendências novas da volta 2 e 3 (§29, escolhas (a) a (e); (c) e (e) revistas na §30): `friend` e alvo guardado só no turno (confirmar o
  `IAHandler`); repetição de feitiço de custo 0 não feita; tope de 64 passos; buff não posto em quem já o carrega
  (conferir `canCastSpell1` na referência).
- Revisão da tabela no fim desta seção: a linha "Ações por turno" vale para a IA 1 agora (4 passos reais, §29); o resto
  da tabela segue.
- Estado anterior: volta 28 reverteu o Chafer (513b661) e descartou a colheita inventada (volta 27). Testes: 528.
- Pendências, na ordem (todas com caminho de arquivo e linhas acima):
  1.  1217-1257 (`getNearestFriend`, `getNearestEnnemy`): ler antes de qualquer Chafer.
  2.  1388-1444 (`getBestSpellForTargetDopeul`) e 894-922 (`getBuffSpell`).
  3. `common/ 720-1399 (`getNearestCellAroundGA`, `getEnemyFighterArround`).
  4. `type/ fases 4 e 5 (para a fase 6).
  5. Colheita: achar no `original` o tratamento de `GA500` (procurar em `servidor-java/game/org/the reference/locos/`
     os arquivos com "interactive"/"job" fora de `job/`).
- Lapino (§18): `count` 4 e `stop` por turno também não lidos; ver §24 da volta 23 e a seção 18.

## Revisão das regras inventadas (25/11/2026, tarde)

Regra do autor a partir de hoje: só as regras do Dofus (a referência, the reference); nada inventado. Quando a referência não
for achada, o comportamento fica de fora e o item vai para as pendências. Conferido nesta revisão:

| Regra | Referência | Agora |
|---|---|---|
| Invocação morre com quem a invocou | regra do jogo confirmada pelo autor: as invocações morrem com o invocador; o invocador não morre com elas | igual; marca de "nosso" retirada |
| Limite de invocações | personagem: efeito 182 com base 1 (valores de base de `Stats`); monstro: o 182 do grau, quarto número de `statsInfos` (`MonsterGrade`) | personagem 1 mais buffs de 182; monstro pelo 182 da ficha de luta (`i4`, lido de `monstros-fichas.txt` com os campos opcionais da volta 1 de 25/11 tarde), e sem ele 0 (não invoca) |
| Ações por turno | `IAHandler.select`: IA 1 com 4, IA 2 e IA 3 com 7, Chafer 4, Lapino 4, Tonneau 4, chefes conforme o número | Lapino 4 confirmado; IA 1 com 4 passos; IA 2 e IA 3 com 7 passos e o laço de seis fases (§32 e §33) |
| Monstro sem IA portada | `IAHandler.select` dá `Blank` aos números que não conhece; `Blank.apply` encerra o turno | o monstro não faz nada no turno (o comportamento de reserva saiu) |
| Golpe sem feitiço | não existe: monstro só fere com feitiço | o golpe fixo de 5 saiu |
| Inimigo mais próximo | `getNearestEnnemy(..., true)` na IA 1: invocações contam; percorre os lutadores da luta e só troca quando acha um estritamente mais perto, então no empate vale o primeiro da lista | igual, pela ordem da nossa lista de lutadores (a ordem dos times na referência não foi conferida) |
| Efeito sem dados | a referência usa o primeiro valor do efeito (`SpellEffect.value`) e não sorteia | igual (o sorteio uniforme saiu) |
| Cura e dano no mesmo feitiço | cada efeito atinge os lutadores da sua área (`porteeType`, duas letras por efeito) filtrados pela máscara `effectTarget` do feitiço (bits: 1 não aliados, 2 não o lançador, 4 só aliados, 8 só invocações, 16 não invocações, 32 só o lançador e soma o lançador, 64 aliados menos o lançador, 1024 ninguém) — `Spell.SortStats.applySpellEffectToFight` | igual, por `Fight::apply_spell` e `Fight::effect_targets` (voltas 2 e 3 de 25/11 tarde), com `feiticos-alvos.txt` opcional; as recusas nossas saíram. Pendente: o teletransporte e a invocação (181) ainda atuam uma vez, sobre o lançador e a célula; a regra de célula deles não foi conferida; bits de `TE` além de 0, 1, 2, 3, 4, 5, 6 e 10 não são lidos |
| Entrar em luta em andamento | só no posicionamento (comportamento conhecido do Dofus) | igual; o trecho do  não foi achado |

Pendências desta revisão: o gerador exportar os campos `c1..c5` e `i1..i4` (a leitura já existe); regra de célula do
teletransporte e da invocação (181); bits de alvo não lidos; laço de ações das IAs 2 e 3. A escolha de magia e de célula
do monstro continua nossa (a IA aplica a magia pela regra de alvos).

Atualização da rodada 6 (25/11, tarde), nesta revisão:
- Nenhuma escolha nossa foi desligada nesta rodada. `getNearestCellAroundGA` (§43) e `nearest_friend` (§44) são regras lidas da referência, sem sorteio novo.
- A linha "1900 e 2836" (influência de cura) segue pendente, pelo dado gerado (§45).
- A linha "primeiro inimigo vivo ao redor" (linha 500, `getEnemyFighterArround`) segue sem leitura: a função não foi localizada (§43, pendência 1).

Busca de `getEnemyFighterArround` (rodada 6, volta 4, só leitura): o  (1399 linhas) foi lido quase inteiro por janelas (faltam só trechos de poucas linhas entre 1-1399, sem declaração nova). Nenhuma declaração tem esse nome, e a chamada da linha ~225 e a do Chafer usam a forma `PathFinding.getEnemyFighterArround(casa, map, fight, bool)`. A pasta `common/` do `original` tem só `ConditionParser`, `CryptManager`, `Formulas`, `PathFinding`, `SocketManager`;  é o próximo lugar a conferir. A busca por texto do CI não indexa este ref. Próximo passo: ler  por janelas procurando o nome; se não aparecer, a função pode ter sido perdida na original, e então fica registrada como ausente, sem porte.
