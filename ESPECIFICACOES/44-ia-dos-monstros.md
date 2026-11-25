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

## Para a próxima rodada

- Ponto de parada (volta 11): item 5 bloqueado (seção 11): `Blocker` e `Lapino` lidos, faltam os auxiliares de 
  (`moveFarIfPossible` e outros). Próximo passo: localizar os auxiliares (seção 11) e a fase 6 da IA 3 (seção 10).
  Antes, volta 9: recuo do alcance mínimo (volta 7), fase 3 da IA 2 sem andar (volta 8) e a invocação da IA 2
  (volta 9; a IA 1 não invoca). Próximo passo: item 4, a IA 3 (`type/). Dúvida aberta: o limite de invocações (seção 9). Antes, decidir como
  deduzir o tipo do feitiço ou pedir o campo ao gerador da ferramentas externas.

