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
| 1350-1386 | `getInfluence` | Pontua um feitiço de dano pela soma dos efeitos (tabela de pesos). |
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

## Para a próxima rodada

- Volta 18 feita (seção 18): o Lapino, com dois testes de luta. Testes: 524, todos verdes.
- Próximo passo (volta 19): `Chafer` (IA 100), ainda não lido: ler `fight/ia/type/invocations/ em janelas
  de até 120 linhas e escrever a seção 19 antes do código. Depois, `Tonneau` (IA 107) na volta 20.
- Dúvidas abertas do Lapino: a contagem (4 por turno, nosso); se a contagem desce antes ou depois do passo; o buff
  pela ordem de feitiço (sem `calculInfluence`); `canLaunchSpell` (não localizado, é o teste de PA); `canCastSpell1`
  sem linha de visão (§17); passo de afastamento (`minPO`) e linha de lançamento (§17).
- Outras dúvidas: `moveNearIfPossible` (laço de fallback sem efeito, seção 12); `case 265` sem `break` em
  `calculInfluence`; o limite de invocações (seção 9); de onde vem o campo `ia` para as IAs de invocação (seção 11).
- `Blocker` segue bloqueado (sem clones na luta).
- Fase 6 da IA 3 (seção 10): `moveFarIfPossible` pronto (§14); falta o buff de inimigo e a armadilha (não portados).
- Pontos de parada anteriores: volta 15 (§15), volta 16 (§16), volta 17 (§17).
