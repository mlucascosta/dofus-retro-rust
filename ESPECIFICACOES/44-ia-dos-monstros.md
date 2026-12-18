# 44. IA dos monstros

Estado em 25/11/2026. O que segue são regras do jogo, escritas com nossas palavras.
**Regras ainda não confirmadas contra o jogo.**

## 1. De onde vem o número da IA de um monstro

- O servidor escolhe a IA olhando o **grau** do monstro na luta: o grau traz o
  modelo, e o modelo traz um número inteiro de IA. Esse número decide qual IA o monstro usa.
- Se o grau não tem modelo, o jogo para a IA na hora. Se o lutador é de clone, usa a IA da invocação `Blocker`;
  se é coletor, a IA de coletor. Sem grau, o monstro fica sem IA (não joga).
- Números de IA que o jogo liga a comportamentos (só os que importam agora):
  - `1` → IA 1, `2` → IA 2, `3` → IA 3;
  - `10`, `11`, `17`, `18`, `20`, `22`, `23` → chefes;
  - `100` → `monstro da IA 100`, `102` → `monstro da IA 102`, `107` → `monstro da IA 107` (invocações);
  - `110` a `121` → invocações do tipo "IA 110 a 121" (uma por classe de personagem, sem ligação com este passo);
  - qualquer outro número → sem IA (não joga).
- O número de passos de decisão que cada IA dá por turno (3, 4, 5, 6, 7...) é a contagem de passos
  (`count`); não é alcance.

**Nosso caminho.** Hoje a tabela `monstros.txt` tem 8 campos por linha (`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível`)
e não diz a IA. O gerador de tabelas precisa exportar a IA como **nono campo opcional** (`...:nível:ia`). O nosso
leitor aceita 8 ou 9 campos: sem o nono, a IA é `0`, que quer dizer "não portada, usa o comportamento atual"
(nosso *fallback*). Assim as tabelas antigas continuam valendo.

## 2. O que a IA 1 faz por turno (ordem de decisão)

> Leitura anterior (volta 2). Onde ela difere da regra atual, vale a §27, lida na rodada de 25/11.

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

**Nossas escolhas (o que as regras não fixam):**
- o tempo de espera depois de andar é o do jogo (o dobro de 200 ms por PM gasto quando são até 3 PM, de 100 ms
  por PM acima disso); no nosso servidor a ordem de jogo vem das mensagens de ação, não do relógio;
- o sorteio de alvos empatados é determinístico (semente da luta e do monstro), nunca relógio;
- o limite de passos por turno (3 a 4) fica como está no jogo.

## 3. Dúvidas em aberto

- Pendente: a numeração de equipes (aliados em `equipe + 1`; inimigos em `2` quando `equipe + 1` é `1`, senão `1`) parece uma
  numeração de equipes (0/1 contra 1/2) mas não está claro se é uma escolha ou um desencontro. Vamos seguir a
  regra "aliado é da mesma equipe do monstro, inimigo é o outro lado", que é o que a luta pede.
- Pendente: o valor exato de `count` para cada IA (3 ou 4); não sabemos se isso muda com o grau.
- Pendente: a regra exata de andar até o alcance e o algoritmo de caminho mais curto; a fase 3 depende deles (volta 3).

## 4. Plano das voltas

- Volta 1 (esta): esta especificação e o nono campo opcional `ia` em `monstros.txt`, lido e testado; sem IA nova.
- Volta 2: fase 1 e fase 2 da IA 1 em Rust, com o laço de passos e o *fallback* para os modelos sem IA portada.
- Volta 3: fase 3 (andar), com `moveToAttack` e o caminho.
- Depois: IA 2 e IA 3, e as invocações (`Blocker`, `monstro da IA 107`, `monstro da IA 102`, `monstro da IA 100`).

## 5. O que está em Rust (volta 2)

- `Sheet.ia` e `Fighter.ia`: o número da IA vem do campo `ia` de `monstros.txt`, pela tabela de graus; o herói e
  os invocados comuns ficam com `0`.
- Fase 1 da IA 1, só a parte de **buff em si mesmo** (`Fight::monster_buff`): antes da decisão de feitiço de dano,
  o monstro com IA 1 lança o primeiro feitiço do grau que (a) não tem dano, cura nem invocação, (b) tem efeito com
  duração, (c) tem alcance 0, (d) ele pode pagar e (e) ainda não tem como buff. Nosso: a tabela `feiticos.txt` não
  traz o tipo do feitiço (o jogo tem), então o tipo é deduzido dos efeitos.
- Volta 3: a fase 1 aceita buff em **aliado** do mesmo time vivo, dentro do alcance do feitiço, ordenado pela
  distância (ele mesmo primeiro, pela distância zero). Nosso: sem linha de visão nesta volta, porque o jogo
  pede a checagem completa de lançamento e nós ainda não temos a verificação de linha para buff.
- Volta 4: fase 2 em Rust: dano em inimigo **adjacente**, sem andar, antes de qualquer caminhada (`Fight::adjacent_cast`).
  Nosso: só inimigos (aliados nunca), por número de identidade; o modo `friend` do jogo não está portado.
- Correção: a IA 1 do jogo **não cura** (a fase 1 lê só os buffs de aliado; a lista de curas não entra na IA 1).
  Cura de aliado fica para as IAs que a usam, quando as lermos.
- Volta 5: o monstro com IA 1 escolhe como alvo o inimigo vivo **mais próximo** (distância de grade, depois o menor
  número), anda até ele e o acerta (`Fight::nearest_foe`). Nosso: a regra exata de andar até o alcance (§7) não está portada; o
  andar segue o caminho que já existia.
- Falta: o modo `friend` da fase 2 (aliados como alvo), a regra exata de andar da fase 3, e o laço de passos
  (`count`). O monstro sem IA portada segue como antes.

## 6. A IA 2 (leitura de 25/11, volta 6)

Ordem de decisão do jogo, por fases (laço com contagem de 7 passos):

1. **Invocação**: invoca quando pode (ainda não portado; as invocações são outra volta).
2. **Buff**: igual à fase 1 da IA 1 (buff em si e em aliado).
3. **Ataque de alta prioridade**: ataque sem andar (regra detalhada na §8).
4. **Cura**: entre os aliados vivos com vida abaixo do máximo (o próprio monstro conta, primeiro),
   lança feitiço de **cura** (efeito 108 no nosso caso) que o alcance permita, sem andar; se não pode, anda até lançar
   (prioridade baixa).
5. **Ataque** de novo: alta prioridade, senão andar e atacar.
6. **Fim**: vai até o inimigo mais próximo; antes tenta buff de inimigo (efeito 132, com as contas
   de buffs do alvo) e armadilha (não portados); se sobra PM, anda até ele (`moveToAttack`), espera 1250 ms e volta à
   fase 5 enquanto houver PM.

**Nosso (volta 6):** a IA 2 usa a mesma sequência que a IA 1 (buff, ataque adjacente, andar até o mais próximo) com a
**cura de aliado** colocada depois do ataque adjacente e antes do andar. A cura: aliado vivo com vida abaixo do máximo,
mais próximo primeiro (o próprio monstro conta na ordem de distância); o feitiço é o que tem o efeito 108 e cabe no
alcance e no PA. Não portamos: invocação, a fase 5 de novo e o buff de inimigo (132) e armadilhas.

**Dúvida (resolvida na §8):** supomos que o ataque de alta prioridade da fase 3 é o ataque adjacente, como o da IA 1.

- Volta 6: a IA 2 no código: buff, ataque adjacente, **cura** de aliado ferido (`Fight::monster_heal`, o próprio conta,
  o mais próximo primeiro), depois andar até o mais próximo. A IA 1 não cura (teste à parte).

## 7. O andar até o alcance (volta 7)

Regra do jogo para andar até o alcance (leitura de 25/11): o monstro só anda se não pode lançar o feitiço de onde
está e não está colado ao alvo. Antes de andar, se o alcance mínimo do feitiço é maior que 1 e ele está perto demais,
procura uma casa vizinha livre mais longe do alvo, uma de cada vez, até o alcance mínimo (no máximo 30 tentativas).
Se não está perto demais, anda pelo caminho mais curto e para na primeira casa de onde o feitiço alcança o alvo, sem
passar do PM.

**O que é nosso nesta volta:**
- o recuo: `Fight::retreat` anda uma casa por vez para a primeira vizinha livre mais longe do alvo (ordem das direções,
  o primeiro achado, como o jogo), até chegar ao alcance mínimo ou gastar o PM;
- o andar normal (`walk_monster`) já parava na primeira casa dentro do alcance, então não mudou;
- não portamos a linha de visão nem a escolha de casa para feitiço de linha: nosso alcance é só de
  distância, como já era em `monster_turn`.

**Dúvidas:** o jogo testa se o feitiço pode ser lançado, o que inclui linha de visão quando o feitiço a exige; nós não temos esse
dado no `Chosen`, então o alcance é só por distância. O jogo também desiste quando o caminho para o alvo não
passa por uma casa de alcance; aqui o recuo simplesmente para quando não há vizinha mais longe.

**Testes:** `a_monster_too_close_for_its_spell_steps_back_and_then_casts_it` (fight-level: o monstro colado ao herói
recua a distância 2 e lança; o herói perde só os 4 do feitiço, sem golpe corpo a corpo).

## 8. A fase 3 da IA 2 é o ataque sem andar de qualquer alcance (volta 8)

Regra lida em 25/11. A dúvida da seção 6 fica resolvida: a fase 3 **não** é só o
ataque adjacente.

- Alvos: os inimigos vivos, ordenados pelo tamanho do caminho até eles (menor primeiro).
- Prioridade alta, para cada alvo e feitiço de dano: se o feitiço alcança o alvo **de onde o monstro está** (alcance do
  feitiço, e a linha quando é o caso), ele entra como ação de alta prioridade. Não anda.
- Prioridade baixa (só se não houve alta): andar até um lugar de onde o feitiço alcance e atacar. É a fase 5 da IA 2.
- Os feitiços de teletransporte (efeito 4) e de linha (efeito 6) têm regras próprias; não os portamos.

**O que muda para nós (volta 8):** na IA 2, o ataque sem andar passa a valer para qualquer inimigo ao alcance, não só
para o adjacente, e vem **antes** da cura (fase 3 antes da fase 4), como no jogo. A IA 1 continua só com
adjacentes, porque é o que a seção 2 registra.

**Nosso:** o alvo é o inimigo ao alcance mais próximo (distância de grade, depois o menor número), no lugar do caminho
mais curto; o feitiço é o primeiro da lista do grau que cabe no alcance e no PA, como já era. A linha de visão continua
de fora (nosso `Chosen` não tem o dado).

**Nota:** a jogada sem andar a alcance já existia no caminho geral de `monster_turn` (depois da cura). A mudança é só de
ordem para a IA 2 e de alcance para o ataque antes da cura.

## 9. O passo de invocação (volta 9)

- **IA 1 não invoca.** Regra de 25/11: as fases são buff, ataque aleatório
  e andar até o mais próximo. Não há passo de invocação; por isso a IA 1 não ganha nada.
- **IA 2 invoca primeiro** (antes do buff): só se o número de invocações vivas é menor que o
  total da característica 182. Alvos: inimigos, pelo caminho mais curto. Feitiço de invocação que alcança uma casa
  livre: se o alcance máximo é 1 ou menos, a casa é vizinha do próprio monstro; senão, vizinha do alvo.

**O que é nosso:**
- `Fight::summon_step` (IA 2): usa o primeiro feitiço do grau com efeito 181 que cabe no PA e tem casa livre; a casa é
  vizinha do monstro (alcance até 1) ou vizinha do inimigo mais perto. O efeito 181 é o `summon_effect` que já existia;
  o gasto de PA e a mensagem do lançamento só saem se a invocação saiu de fato.
- Uma invocação por turno; depois a IA 2 segue com buff, ataque e cura no mesmo turno. O jogo repete a fase 1
  enquanto couber (o laço de passos não está portado).
- O limite de invocações é o nosso `summon_limit` (um, mais o que os buffs de 182 somarem). **Dúvida:** o jogo
  compara com o total da característica 182 do monstro; não sabemos se o valor base de um monstro é zero (então nunca
  invocaria sem buff) ou se o nosso um é o certo para o grau. Ficou o nosso, a confirmar.

**Testes:** `ia_2_summons_next_to_the_nearest_foe_once_while_it_has_room_and_ia_1_does_not` (fight-level: a
invocação aparece vizinha do herói, não surge segunda enquanto a primeira vive, e a IA 1 não invoca).

**Ficou de fora:** os chefes e os feitiços de invocação de classe (a invocação por estados 35 a 38, com os
monstros 424, 1091 e 1092): dependem de estado de luta que ainda não existe.

## 10. A IA 3 (leitura de 25/11, volta 10)

Regra de 25/11: seis fases em laço, com a mesma ordem da IA 2 nas cinco primeiras:
1. invocação; 2. buff; 3. ataque de alta prioridade, sem andar; 4. cura; 5. ataque (alta
prioridade, senão andar e atacar). Até aqui, a IA 3 é a IA 2.
6. **Sexta fase, não portada:** sem alvo ao alcance, a IA 3 tenta buff de inimigo e armadilha (não portados) e depois
   afasta-se do inimigo mais próximo (regra ainda não confirmada; ver §14).

**Nosso (volta 10):** a IA 3 usa a cadeia da IA 2 (invocação, buff, ataque sem andar, cura, andar até o alcance) e
não tem a fase 6: quando não há o que atacar, ela se comporta como antes (anda até o alcance, como a IA 2). Isso é a
diferença que fica de fora. Teste: `ia_2_and_ia_3_attack_a_foe_in_reach_before_they_heal_an_ally` e o teste de invocação
cobrem a IA 3 nas mesmas decisões.

## 11. As IAs de invocação (item 5, volta 11): bloqueado, em parte confirmado

- **`Blocker` (clone):** regra lida em 25/11. Ordem: achar o inimigo mais próximo; andar ao lado dele ou andar em volta
  dele; depois lançar o melhor feitiço de dano para o alvo (a versão IA 110 a 121) e repetir.
  **Bloqueado:** (a) nossas lutas não têm clones (nenhum lutador de clone no modelo), então não há quem use a IA;
  (b) pendente: as regras de andar ao lado e de andar em volta.
- **`monstro da IA 102` (IA 102):** regra lida em 25/11. Ordem: achar o aliado mais próximo que não é invocação; sem aliado, anda
  para longe; com aliado, buff, depois cura (com o limite 95); a base é a regra geral de feitiço com necessidade.
  **Bloqueado:** pendente: as regras de cura com limite, de andar para longe, de aliado mais próximo sem invocação e a
  base de feitiço com necessidade (ver §12 a §14).
- **`monstro da IA 100` (IA 100) e `monstro da IA 107` (IA 107):** pendente; não confirmados nesta volta.
- Os números 100, 102 e 107 vêm da tabela `monstros.txt`; não dá para contar aqui quais monstros as usam.
- **Pendente:** a regra de andar para longe (também usada na fase 6 da IA 3, seção 10) é a que destrava mais coisas.
  Próximo passo: confirmar as regras de andar ao lado, de andar em volta, de cura com limite e de aliado mais próximo
  sem invocação.

## 12. Pendências das regras de apoio (volta 12, só documentação)

Nada aqui foi portado. O que segue é só o que falta confirmar.

- Confirmadas nesta volta: as regras de andar ao lado, de andar em volta, de andar para longe, de cura com limite e de
  aliado mais próximo sem invocação. Com elas, o bloqueio da seção 11 acaba.
- Pendente: a base de feitiço com necessidade do monstro da IA 102.
- Dúvida: na regra de andar ao lado, o laço de reserva não atualiza a célula escolhida. Quem portar deve decidir se
  copia o efeito real (nenhum) ou a intenção aparente. Nosso: copiar o efeito real.
- Pendente: na regra de influência de efeitos, o efeito 265 não para e cai no 765. Copiar exatamente, com nota.

## 13. Helper de aliado mais próximo sem invocação (volta 13)

Regra do jogo: entre os lutadores da luta, o aliado mais próximo do próprio lutador
que esteja vivo, não seja ele mesmo e não seja invocação. A condição de invocação, confirmada, reduz-se a "não é invocação".
Devolve nenhum se não há aliado.

**Ordem:** percorre os lutadores; a distância é a da grade (`grid.distance`); o menor vence.

**Nosso:** "invocação" é `summoner.is_some()` (o campo que a volta 9 já usa). Empate de distância vence o id menor, como em `nearest_foe` (nosso; o jogo fica com o primeiro da lista).

**Nada chama o helper ainda.** O teste de luta (`Fight::pass` isolando a decisão) vem com o monstro da IA 102 (volta seguinte),
que é o primeiro a usá-lo. Nesta volta, o teste é só do helper.

**Dúvidas:** o jogo compara o time por um campo próprio, que pode não ser o mesmo que o nosso `team`. Assumimos que são
iguais para monstros e personagem (um lado da luta cada). Se o gerador de tabelas mostrar o contrário, revisar.

## 14. Helper de andar para longe (volta 14, usado pela fase 6 da IA 3 e pelo monstro da IA 102 sem aliado)

Regra do jogo: o monstro anda para longe dos inimigos, um passo de cada vez, nunca mais que os PM. A cada passo, escolhe
entre as quatro células vizinhas em diagonal (desvios +15, +14, -15, -14) a que deixa mais inimigos mais longe do que
estão agora. Ao fim, anda pelo caminho até a célula escolhida, no máximo até os PM. Devolve o número de passos (x 500,
valor que o chamador não usa como distância).

**Ordem do jogo:**
1. Lista dos dez inimigos vivos mais próximos, por distância a partir do monstro, sem repetir célula.
2. Até PM + 1 passos: a partir da célula atual, testa as quatro vizinhas; conta quantos inimigos da lista ficam mais
   longe da vizinha do que do monstro; escolhe a vizinha com mais inimigos afastados (estritamente mais que zero).
   A célula escolhida entra na lista de usadas, e não se volta a ela.
3. Destino inválido (fora de 15 a 463, igual à própria célula ou não andável) ou sem PM: nada.
4. Caminho A* até o destino, cortado nos PM.

**Nosso:**
- Vizinhas: `grid.neighbor` com as direções ímpares (1, 3, 5, 7), que são as quatro diagonais do modo de luta (as
  mesmas somas +15, +14, -15, -14). A checagem de borda do jogo já está dentro de `neighbor`, que devolve -1 na borda.
- Checagem de borda a partir da célula em que o passo começa. O jogo, depois de escolher uma vizinha, testa as
  seguintes a partir da escolhida (não da de partida). Isso é um detalhe de implementação, não uma regra de jogo:
  não copiamos.
- Ocupação: célula com lutador vivo (fora o próprio monstro) não serve; igual ao `retreat`.
- Caminho: `find_path` com os obstáculos da luta; o monstro anda no máximo pelos PM.
- O jogo repete o destino duas vezes na lista de usadas quando não há melhora; nós não guardamos a repetição.
- Sem inimigo, nada anda (a conta dá zero em todo passo).

**Ainda sem chamada na luta.** O teste de luta (`Fight::pass`) vem com a fase 6 da IA 3 ou com o monstro da IA 102. Esta volta
testa só o helper `Fight::far_from_foes`, que devolve as células a andar, e a luta não muda.

**Dúvidas:** o número de passos do jogo é PM + 1 (`i <= PM`); nós usamos PM (o corte do caminho cobre o resto).
Se a fase 6 mostrar diferença, revisar.

## 15. Helper de cura com limite (volta 15, usado pelo monstro da IA 102)

Nota de processo: nesta volta o código saiu antes da escrita desta seção (erro meu, corrigido aqui). A regra abaixo é
a confirmada na volta 15 (forma com inteiro; a forma com booleano não é usada pelo monstro da IA 102).

**Regra do jogo:** com autocura, o lutador cura a si mesmo se a sua fração de vida (`pdv * 100 / pdvMax`) está
abaixo do limite e abaixo de 95. Sem autocura, cura o aliado vivo de menor fração abaixo do limite e de 95, desde que
um feitiço de cura alcance a célula dele; o limite passa a ser a fração desse aliado a cada escolha. Feitiço de cura é
o que só tem efeito 108 (a regra de influência de cura), com influência 100 pelo valor médio. Devolve 0 quando curou;
diferente de 0 quando não (o monstro da IA 102 testa `== 0`).

**Nosso:**
- `heal_if_possible` devolve `true` quando curou (o 0 do jogo). Aliados em ordem de id, para o empate ficar
  estável; o jogo segue a ordem da lista.
- Influência: média de `min` e `max` no lugar do valor médio do dado, que ainda não temos.
- Alcance e PA: `best_heal` exige o PA e o alcance do feitiço, como a checagem de lançamento do jogo.
- O corpo do lançamento saiu de `monster_heal` para `cast_heal`, sem mudar o comportamento (testes da IA 2 seguem verdes).

**Ainda sem chamada na luta:** o monstro da IA 102 é o primeiro chamador. Testes: `the_heal_goes_to_the_hurt_ally_with_the_lowest_share_first`,
`a_monster_heals_itself_only_under_the_limit_and_not_above_95_percent`, `an_ally_above_the_limit_or_a_monster_without_a_heal_spell_is_not_healed`.

**Dúvidas:** o jogo pode curar com um feitiço que não alcança a célula escolhida se a checagem de alcance usar a
célula errada; não verificado. Nosso: alcance da célula do aliado, como na leitura.

**Decisão (volta 15):** as regras de andar ao lado e de andar em volta não serão portadas enquanto só o `Blocker`
as usa, e o `Blocker` continua bloqueado (sem clones na luta).

## 16. A base de feitiço com necessidade e o que o monstro da IA 102 usa dela (volta 16)

Regra lida nesta volta: a base de feitiço com necessidade (inteira), o monstro da IA 102 (inteiro) e a escolha do melhor buff.

**Regra do jogo:** a base monta cinco listas a partir dos feitiços do monstro:
- `BUFF`: feitiços de tipo 1;
- `GLYPH`: tipo 4;
- `INVOCATION`: feitiços com efeito 181;
- `CAC`: tipo 0, sem efeito 4 nem 6, com alcance máximo menor que 3;
- `HIGHEST`: tipo 0, sem efeito 4 nem 6 (ou o 805), com alcance máximo maior que 1.

O monstro da IA 102 não usa as listas `GLYPH`, `INVOCATION`, `CAC` nem `HIGHEST`. Ele só depende de dois pontos da base: a
montagem das listas, de que ele usa só `buffs`, e a escolha do melhor buff, que filtra o tipo 1 e escolhe pela
influência (a regra de influência de efeitos, ainda não portada). A escolha do melhor buff percorre os feitiços do
monstro e guarda o de maior influência entre os de tipo 1.

**Ordem do monstro da IA 102 (volta 17, não nesta):** sem aliado não-invocação, anda para longe; com aliado, na fase 0, escolhe o
melhor buff para o aliado e lança (ou anda até poder lançar); nas fases 1 e 2 tenta cura; na fase 3 anda para longe.

**Nosso nesta volta:**
- A tabela `feiticos.txt` não traz o tipo (já dito na seção 2). O tipo 1 é deduzido dos efeitos, como em
  `Fight::monster_buff`: sem dano, sem cura, sem invocação e com algum efeito de duração.
- Esse critério sai de `monster_buff` e vira uma função pura (`is_buff_level`), usada pelos dois. O comportamento não
  muda; os testes da IA 1 continuam os mesmos.
- A escolha do melhor buff (a regra de influência de efeitos) continua não portada. Enquanto isso, o nosso fica com a
  primeira regra de `monster_buff` (ordem de id e de feitiço), e não com a maior influência.
- As listas `GLYPH`, `INVOCATION`, `CAC` e `HIGHEST` ficam fora: nenhuma IA portada as usa ainda. Quando `monstro da IA 100` ou
  `monstro da IA 107` as pedirem (volta 19 ou 20), porta-se a que faltar.

**Dúvidas:**
- A dedução "buff = sem dano, sem cura, sem invocação e com duração" pode pegar feitiços que o jogo não tem como
  tipo 1, e deixar de fora outros. Não verificado com os tipos reais: nosso, até a tabela trazer o tipo.
- O jogo ordena os buffs pela influência; sem ela, o monstro da IA 102 pode lançar um buff diferente do que o jogo escolheria.

## 17. O andar até poder lançar para um aliado (volta 17)

Regra lida nesta volta: a forma com alvo do andar até poder lançar. Só o caminho com `doneMove = true` (é o único que
o monstro da IA 102 chama) entra nesta volta.

**Regra do jogo:** o monstro anda até poder lançar o feitiço no alvo, se:
1. tem PM;
2. não pode lançar daqui (a checagem de lançamento completa falha), o feitiço pode ser lançado, e o alvo não está
   encostado nele;
3. há caminho (A*) até a célula do alvo.

Então anda pelo caminho, no máximo o PM do monstro e até a primeira célula de onde pode lançar (inclusive). Se nenhuma
célula do caminho serve, anda o PM inteiro na direção do alvo. Devolve verdadeiro se andou. Se o PM acaba antes da
célula de lançamento, a parada é a última célula alcançada.

**Fora desta volta (nosso ou adiado):**
- Passo de afastamento quando o alvo está perto demais (distância menor que o alcance mínimo, com alcance mínimo acima
  de 1): não portado. Nenhum dos feitiços de cura dos monstros portados tem alcance mínimo acima de 1; se tiver, o jogo
  anda para longe antes.
- Linha de lançamento (escolha de célula na mesma linha do alvo): não portada. Ajustar a célula do alvo para ficar
  na mesma linha.
- `doneMove = false` (só dizer se pode andar até lançar, sem andar): não portado, sem chamador.

**Nosso:**
- A checagem de lançamento completa vira: AP do monstro cobre o custo e a distância está no alcance do nível. Sem linha
  de visão, como `best_heal` (não temos a verificação de linha ainda).
- Pendente: a regra de "pode ser lançado" ainda não confirmada (a busca não a localizou nas fontes disponíveis). Nosso:
  o mesmo teste de AP. Dúvida aberta.
- O caminho é o `find_path` da nossa grade, com a célula do aliado livre como destino, como `approach` faz com o herói.
- A função devolve se andou; quem chama (o monstro da IA 102, volta 18) decide o que vem depois.

**Teste:** a função é privada, então o teste de luta (`Fight`) a chama direto, como os testes de `approach`. Cenários:
o monstro longe anda até o alcance e para na primeira célula de lançamento; já no alcance, não anda; sem PA, não anda;
com PM 1, anda uma célula e para.

## 18. O monstro da IA 102 (IA 102, volta 18)

**Regra do jogo, por passo:**
- Se parado, sem vez ou sem contagem, para de vez (`stop`).
- Sem aliado não-invocação: anda para longe (regra da §14). A fase NÃO avança.
- Com aliado, pela fase (`flag`):
  - **fase 0 (buff):** pega o melhor buff para o aliado. Se pode lançar daí, tenta andar até poder lançar; se andou,
    `count = 4`, `flag = -1` (a fase 0 volta depois do passo). Se não andou, lança no aliado.
  - **fases 1 e 2 (cura):** pega a melhor cura para o aliado. Sem cura, não faz nada. Se a cura tem alcance 0, cura a
    si mesma (`count = 4`, `flag = 0`). Senão, anda até poder curar o aliado (`count = 3`, `flag = 0`). Senão, cura
    a aliado de menor fração abaixo de 95 (a regra de cura com limite, §15, devolve falso; `count = 3`, `flag = 0`).
    Senão, cura a si mesma abaixo de 95 e para de vez (`stop = true`).
  - **fase 3:** anda para longe (regra da §14).
- A fase soma 1 depois de cada passo com aliado (a fase 3 vai a 4 e não tem mais ação).
- A contagem desce 1 depois de cada passo.

**Nosso:**
- Contagem de 4 por turno (o jogo fixa o valor no construtor; não confirmado, seção 3: 3 ou 4). Dúvida.
- Estado (`flag` e `stop`) fica no lutador, de um turno para o outro, como no jogo. A contagem começa em 4 a cada
  turno (nosso; o jogo não repõe no turno, só no passo que age). Dúvida.
- Melhor buff: o primeiro buff (regra de `is_buff_level`, §16) que o PA paga, sem buff igual já no aliado. Sem a regra
  de influência de efeitos, então não é o de maior influência. Dúvida.
- a checagem de lançamento = PA do feitiço (seção 17).
- Cura: `best_heal` (volta 15, influência média), e a regra de cura com limite (volta 15).
- Lançamento de buff no aliado: o corpo de `cast_heal` (que serve a qualquer feitiço de alvo, apesar do nome).
- Tempos de espera (1000 a 2000 ms) fora.
- O monstro da IA 102 não ataca: é o único caminho do turno dele (não passa pelas fases 1 a 3 da IA 2).

**Dúvidas:**
- Se a contagem desce antes ou depois do próximo passo (aqui: depois do passo, como a regra descrita).
- Se o monstro da IA 102 começa com a contagem do jogo ou com a do grau.
- O buff escolhido pela influência pode ser outro.

**Feito (volta 18):** `Fight::ia102_turn` (máquina de estados com `flag` e `stop` guardados no lutador, em
`IaState`, e contagem de 4 por turno), ligada em `monster_turn` pelo número `IA_102` (102). Testes de luta:
`a_ia102_buffs_its_hurt_ally_and_then_heals_it_in_the_same_turn` e
`a_ia102_without_a_friend_walks_away_from_its_foes`. Testes: 524, todos verdes; clippy limpo.

## 19. O monstro da IA 100 (IA 100, volta 19): regra conhecida, sem código ainda

Os auxiliares que ele usa estão na lista de pendências da §12.

**Correção de nota antiga:** as seções 11 e 15 dizem que as regras de andar ao lado, de andar em volta e de aliado
mais próximo sem invocação "não foram confirmadas". A §12 já as confirma. O que falta é portá-las, e a §15 adiou o
porte só porque o `Blocker` era o único que as usava.

**Regra do jogo, por passo:**
- Começa na fase -1 se o monstro é o modelo 1108; senão, na fase 0.
- Sem alvo, sorteia (1 em 3) entre o aliado mais próximo e o inimigo mais próximo. Sem alvo nenhum, anda para longe.
- **Fase -1 (buff em si):** o buff de tipo 1 de si mesmo; se pode lançar e lança, 1500 ms.
- **Fase 0 (aproximar):** se há inimigo ao redor da célula, anda em volta do alvo (regra de andar em volta); senão anda
  até ficar ao lado dele (regra de andar ao lado); se não andou e o aliado está a mais de 1, o alvo vira o inimigo,
  `count = 4` e `flag = -1`.
- **Fases 1, 2 e 3 (lançar):** o melhor feitiço para o alvo (versão IA 110 a 121). Se lança:
  - com limite de um lançamento por alvo: escolhe outro inimigo ao redor (aleatório), ou troca amigo e inimigo;
    `count = 4`, `flag = -1`;
  - sem limite: `count = 4`, `flag = -1`, alvo nulo, 1000 ms.
  Se não lança: anda até ficar ao lado do alvo (2000 ms); se não pode, para de vez.
- Ao fim de cada passo com alvo: `flag++`. Com PA e PM zerados, para de vez.

**Nosso (a decidir na volta de código):**
- O sorteio (aleatório do jogo) não é reproduzível: nosso é determinístico (a regra vai ser escolhida quando o código
  sair; candidato: o aliado se há um, senão o inimigo).
- a checagem de lançamento = PA (como no monstro da IA 102, §17).
- A escolha do buff de si = a primeira buff de si que o PA paga (como o monstro da IA 102, §18), sem a regra de influência de efeitos.
- A regra de inimigo ao redor da célula (fora do índice): não confirmada. Nosso: primeiro inimigo vivo ao redor, por id.
- Limite de lançamento por alvo: o nosso `feiticos.txt` não traz esse campo. Dúvida: tratar como sem limite.

**O que bloqueia o código, em ordem:**
1. A regra de andar ao lado: ver §20. Nota: o laço de reserva não atualiza a célula escolhida (§12).
2. A regra de andar em volta: ver §21.
3. A regra de aliado mais próximo e a de inimigo mais próximo: nosso tem `nearest_friend_no_summon` e `nearest_foe`;
   falta a regra de invocação (aliado mais próximo só se o próprio for invocação).
4. A regra do melhor feitiço para o alvo (versão IA 110 a 121): combina até três feitiços de dano dentro do PA; precisa da
   regra de influência de efeitos para dano, que o `Blocker` também pede. Pode ficar para depois da fase 0.
5. A regra de inimigo ao redor da célula: fora do índice, confirmar quando for preciso.

**Dúvidas:** o sorteio (1 em 3) e o limite de lançamento por alvo são os maiores pontos sem confirmação de dados.

## 20. Regra de andar ao lado (volta 20): especificada antes do código

Vale para qualquer lutador com PM que queira ficar ao lado de um alvo; o `Blocker` (clone) continua sem uso, porque
não temos clones.

**Regra, na ordem do jogo** (F é quem anda, T é o alvo):
1. Sem luta, sem F, sem T, ou com PM de F zerado (`F.getCurPm <= 0`): não anda (falso).
2. Sem célula de F ou sem célula de T: não anda.
3. Se F já está ao lado de T: não anda.
4. Calcula a célula ao redor de T mais perto de F. Se der -1, percorre os inimigos de menor vida num laço procurando
   outra célula. **Esse laço não atualiza a célula escolhida**, e ela não é usada depois: o caminho é sempre até a
   célula de T. Efeito real desse passo: nenhum. **Nosso:** não portar o cálculo, porque ele não muda nada; esta nota
   é o registro.
5. Caminho mais curto de F até a célula de T (caminho A*). **Nosso:** as outras criaturas vivas são obstáculos; a célula
   de T fica livre para o próprio caminho (o mesmo critério de `move_to_cast`).
6. Anda pelos primeiros `min(PM de F, tamanho do caminho)` passos e **para na primeira célula ao lado de T** (nosso).
   O jogo não corta ao lado de T; ele corta só pelos PM. **Nosso:** o corte ao lado de T segue a descrição da regra
   (§12, "até ficar ao lado do alvo"). Dúvida: se o caminho A* já para ao lado do alvo, o corte é redundante e o
   resultado é o mesmo.
7. O movimento sai como em `walk_steps`: gasta um PM por passo, manda o caminho e o gasto de PM. Se a luta recusa o
   movimento, o resultado é falso e nada muda.

**Dúvidas:** (a) o jogo acha a direção entre duas células e, se der 0, devolve falso antes de mover; nossos passos vêm
de uma grade já validada, então o caso não aparece aqui; (b) "ao lado" é a distância 1 (igual a `move_to_cast`).

**Testes previstos (luta já iniciada):** anda até o PM e fica longe do alvo quando o alvo está longe; para ao lado do
alvo quando ele está ao alcance; não anda quando já está ao lado ou sem PM; nenhuma casa do caminho é de outro lutador.

## 21. Inimigo de menor PDV e regra de andar em volta (volta 21): parte portada

A regra de andar em volta ainda não foi portada, porque depende da regra de célula ao redor (versão GA, ver §22),
que ainda não está confirmada (próxima volta).

**Regra do inimigo de menor PDV:** os inimigos de F são os vivos, não ocultos, de outro time, que não são F. A regra
escolhe o de menor PDV a cada passo (comparação estrita, então o primeiro achado ganha o empate) e devolve a lista
inteira.
**Dúvida que muda o resultado:** o retorno é um mapa de hash indexado pelo id. Quem percorre esse mapa (o laço de
reserva da regra de andar em volta e o da regra de andar ao lado) vê a ordem do próprio mapa, que segue o id, e não o
PDV. Ou seja, a intenção "menor PDV primeiro" se perde no consumidor. **Nosso:** portar a intenção do nome (PDV
crescente; empate pelo menor id, para ser determinístico). Não reproduzimos a ordem de baldes do mapa de origem. Nossa
luta não tem ocultos, então esse filtro fica sem efeito (nosso).

**Regra de andar em volta (o que já se sabe):**
1. As mesmas guardas da regra de andar ao lado (§20), mas o resultado é um número: 0 quando não anda.
2. A célula escolhida é a da regra de célula ao redor de T (versão GA), e aqui ela **é usada**: se der -1, o laço dos
   inimigos de menor PDV troca a célula pela primeira célula ao redor deles que achar. Diferente do §20.
3. Caminho mais curto de F até a célula escolhida; anda pelos primeiros `min(PM, tamanho)` passos, contando cada passo.
4. Se a luta recusa o movimento, o resultado é 0; senão, é `passos x 500`. Nosso: a contagem de passos vai para o
   chamador; o fator 500 é a pontuação do jogo e só entra quando houver chamador que a use.
5. Diferença para §20: aqui o caminho vai até a célula escolhida ao redor de T, não para ao lado de T.

**Pendente:** o significado exato da regra de célula ao redor de T (versão GA: qual célula, e a regra de desempate),
que decide o destino. Próxima volta: confirmar essa regra antes de portar a regra de andar em volta.

## 22. Pendências da célula ao redor (volta 22): sem código

- Vizinhança entre células: vizinhas quando a segunda é a+14, a+15, a-14 ou a-15 (id de casa, não distância). Confere
  com nossa `grid.distance == 1` na grade atual; a confirmar com o mapa real (nosso).
- Célula livre ao redor (versão sem GA): sorteia a ordem das direções e devolve a primeira casa livre, andável em
  luta e fora das células indisponíveis; senão 0. Isso é aleatório. Não diz como é a versão GA, que é a que a regra de
  andar em volta usa.
- Casa em linha (versão GA): escolhe a casa que aproxima do destino dentro da distância mínima do início, evitando
  glifos (feitiço 476 é exceção). Não é a regra pedida.
- **Pendente:** a regra de célula ao redor (versão GA), que ainda não foi confirmada. Falta confirmar essa parte do jogo.

## 23. O monstro da IA 100 (IA 100, volta 23): regra confirmada na volta 28; código revertido

O código portado na volta 23 foi revertido na volta 28, porque tinha regras que não estavam confirmadas no jogo.

**Regra do jogo, por passo:**
- Chamado a cada passo: `friend` = aliado mais próximo, `enemy` = inimigo mais próximo (com invocações).
- Se não há alvo: sorteia um número de 1 a 3, e 1 escolhe o aliado (`friend`, só se existe); senão o inimigo
  (`enemy`). **Essa é a probabilidade: 1 em 3 para o aliado, 2 em 3 para o inimigo.** O sorteio é feito só quando o
  alvo é nulo, no começo do passo.
- Sem alvo depois do sorteio: anda para longe (ver §14).
- Fase -1 (começa nela se o modelo do monstro é 1108): buff em si, 1500 ms.
- Fase 0: se acha inimigo ao redor da casa do monstro da IA 100, anda em volta do alvo (1500 ms); senão anda até ficar ao lado
  dele (1500 ms); se não andou e a casa não mudou, e o aliado (`friend`) está a mais de 1 casa de distância, o alvo vira
  `enemy`, `count = 4` e `flag = -1`.
- Fases 1, 2 e 3: o melhor feitiço para o alvo (versão IA 110 a 121). Se lança: se o limite de lançamentos por alvo é 1,
  escolhe outro inimigo ao redor, aleatório; senão `count = 4`, `flag = -1`, alvo nulo, 1000 ms. Se não lança: anda até
  ficar ao lado do alvo (2000 ms); se não andou, `stop = true`.
- Depois da fase: `flag++` em todo passo com alvo (inclusive andar). Não há fase 4: com a fase 4 nada acontece.
- Com PA e PM zerados: `stop = true`.

**O que ficou sem código (bloqueado, com o motivo):**
1. O melhor feitiço para o alvo (versão IA 110 a 121): não confirmado. Sem ele, as fases 1 a 3 não têm escolha de feitiço.
2. Aliado mais próximo e inimigo mais próximo: não confirmados. Usamos `nearest_friend_no_summon` (regra do monstro da IA 102) e
   `nearest_foe`, mas não sabemos se o jogo exclui invocações do aliado.
3. Buff de si e o modelo 1108: sem a fase -1.
4. Regra de andar em volta: depende da regra de célula ao redor (§22) e da regra de inimigo ao redor (não confirmada).
5. `count` inicial: o valor não está confirmado. O 4 que usamos no monstro da IA 102 também não.
6. Limite de lançamentos por alvo: vem do feitiço; o nosso `feiticos.txt` não traz o campo.

**Erros do código revertido (para não repetir):** o alvo da fase 0 virou o inimigo de menor PDV (o jogo diz o inimigo
mais próximo); a condição de virar foi sobre o alvo (o jogo fala do aliado); a fase voltava a 0 depois da 3 (o jogo
não tem fase 4, fica parada); andar não contava como passo; o feitiço era o primeiro que cabia (o jogo escolhe pelo
melhor feitiço para o alvo, versão IA 110 a 121).

**Confirmado e certo (pode ser reaproveitado):** o sorteio de 1 em 3 e o momento dele; a regra "alvo vira inimigo" (o
condicional é no aliado); `flag++` em todo passo com alvo; a parada com PA e PM zerados.

## 24. O monstro da IA 107 (IA 107, volta 24): regra conhecida, bloqueado, sem código

**Regra do jogo, por passo:**
- Só age se não está parado (`stop`), pode jogar (`canPlay`) e tem contagem (maior que 0); senão para de vez.
- Se está segurado por alguém: lança o feitiço 1675 em si mesmo; se lança, 2500 ms.
- Senão: pega os lutadores em linha de outro time ou com o estado 1, que não estão ao lado, estão na mesma linha reta
  (distância 666) e que o lançador pode atingir com o 1674 (checagem completa de lançamento). Tira os que já estão na
  lista do próprio barril. Se sobra algum, lança o 1674 no primeiro e o guarda na lista. Depois decrementa a contagem.

**Bloqueado:** o efeito "segurar" não existe no nosso servidor (sem estado 1, sem campo de quem segura); os feitiços
1674 e 1675 não estão nos dados (a busca nos dados não acha); a regra de linha reta e a de direção entre duas células
não estão confirmadas. Não portado.

## 25. Pendências de regras (volta 26, sem código)

- Regra de célula ao redor (versão GA, §22): pendente; sem código.
- Regra de inimigo ao redor (usada pelo monstro da IA 100, fase 0): pendente.
- Regra de andar em volta (§21): não portada; depende das duas pendências acima.
- Fase 6 da IA 3 (`far_from_foes` para a IA 3): tentada na volta 25 e revertida. O teste não isolou a fase: pelo nosso
  `monster_turn`, a IA 3 já anda até o alcance ou até o lado do alvo antes, e a comparação com a IA 2 deu o mesmo
  resultado. Sem a ordem exata das fases 4 e 5 da IA 3, a fase 6 fica pendente.

## 26. Colheita (S13): bloqueada na volta 27

Pendente: a regra do servidor para `GA500` em objeto interativo e o que ele envia (`GA0;501`, `GKK0`, `OAKO`, `IQ`).
A regra do cliente está em `ESPECIFICACOES/28-colheita.md`. Um servidor de colheita com habilidade 6, trigo 100 e
quantidade 2 foi escrito e **descartado** por ser regra inventada. Nada no repositório.

## 27. IA 1 (volta 1 da rodada de 25/11, regras completas)

Esta seção **substitui a §2** onde as duas divergirem (ver "Correções" abaixo).

**Passo e contagem.** A IA tem um número de fase (`flag`, começa em 0) e uma contagem (`count`, valor inicial 4 para a
IA 1). Cada passo: se a contagem está em zero, o monstro não pode jogar ou a luta acabou, o turno termina. Senão roda a
fase atual, soma 1 à fase e tira 1 da contagem; se a contagem chega a zero, o turno termina. A fase que uma ação grava
vale para o passo seguinte, e a contagem gravada também: ela é **reposta**, não só consumida.

**As fases** (a fase 0 não tem ação: é o primeiro passo, ocioso):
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

**Lista de buff.** Candidatos: os aliados vivos e não escondidos, **incluindo o próprio monstro**, cada um com o caminho
mais curto a partir do monstro e os feitiços de buff de aliado (tipo 1) que o monstro pode lançar nele. Ordem dos
candidatos: pelo tamanho do caminho, do menor (sem caminho conta 999).
- Alta prioridade: para cada candidato e cada feitiço, se a checagem completa de lançamento passa na célula do
  candidato, entra um item de lançar. Um feitiço de alcance 0 sobre o próprio monstro entra **no início** da lista (é
  inserido à frente); os demais entram no fim, na ordem dos candidatos.
- Baixa prioridade (só se a alta está vazia): para cada candidato e feitiço que pode ser lançado (regra de lançar) e
  para o qual o andar sem executar (só checar) acha caminho, entra um item de andar e depois um item de lançar.

**Lista de ataque.** Candidatos: os aliados vivos e não escondidos (incluindo o monstro) e os inimigos vivos e não
escondidos; cada um com o caminho mais curto e os feitiços de ataque (tipo 0) que o lançador pode lançar na célula
dele. Ordem: pelo tamanho do caminho (sem caminho, 999). Alta prioridade: para cada candidato (pulado se `friend` está
ligado e ele é do mesmo time do monstro), para cada feitiço, se a distância de mapa até ele é **1** e a checagem
completa de lançamento passa, entra um ataque na célula dele. A lista de baixa prioridade existe no jogo mas a fase 2
não a usa; por isso não a portamos.

**Fase 3, andar (sem feitiço).** Alvo: o inimigo vivo mais próximo, com invocações contando (já portado em
`nearest_foe`). Anda só se: tem PM; o alvo não está encostado nele; e há caminho até a célula do alvo. Anda pelo caminho
mais curto até gastar o PM. Sem feitiço não há "primeira casa de onde lança": a parada é só o PM (e o que o caminho
permitir: ver pendências). Sem caminho, não anda.

**Correções à §2 (o que a revisão mudou):**
- A §2 dizia que o lançamento de ataque acontece no passo seguinte. **Errado:** a ação de ataque lança já no passo, e só
  a repetição sobre o mesmo alvo acontece no passo seguinte.
- A §2 dizia que o limite é de 3 a 4 passos. A contagem é reposta a cada buff (4) e a cada ataque (3); o que para o
  monstro de verdade é a falta de PA, de alcance ou de espera, não a contagem.
- A §2 dizia que o sinal `friend` é "permanente na luta". Não confirmado: ele é campo da própria IA 1. Se a IA 1 é criada
  uma vez por turno, o sinal vale só no turno. Pendência abaixo.
- A §2 dizia que o sorteio de empate é nosso e determinístico. No jogo a ordem de empate vem de coleções de hash (ver
  pendências): não há regra a copiar; nossa escolha continua determinística e fica marcada.

**Pendências desta seção (não portadas ou escolhas sem confirmação):**
1. **Tipo do feitiço (resolvida na volta 1 da rodada: §28, `feiticos-tipos.txt`).** A regra do jogo separa os feitiços
   pelo tipo: 0 ataque, 1 buff de aliado, 2 buff de inimigo, 3 cura, 4 teletransporte, 5 armadilha; invocação é o efeito
   181. Nosso `feiticos.txt` não traz o tipo. Sem ele, a IA 1 não separa as listas. Deduzir o tipo pelos efeitos (como a
   volta 2 de 25/11 fez) está fora pela regra do autor. Caminho: um campo ou arquivo opcional de tipo gerado pelo dono
   dos dados, do jeito que o campo `ia` de `monstros.txt`.
2. Ordem dos feitiços do monstro: o jogo usa um mapa de feitiços do monstro; a ordem de iteração não foi confirmada.
3. Ordem de empate entre candidatos: o jogo monta os candidatos num conjunto de hash (sem ordem definida) e o time num
   mapa. Nosso empate segue a ordem da lista de lutadores.
4. A checagem completa de lançamento com feitiço nulo (fase 3): não confirmada. Supomos falso, porque sem feitiço nada
   pode ser lançado e é o que deixa a fase 3 andar até o alvo.
5. Caminho até um alvo ocupado: o jogo faz o caminho até a célula do alvo; não confirmamos se o caminho para ao lado do
   alvo ou entra nele. Nosso caminho para ao lado (como `walk_monster`).
6. Confirmar se uma IA 1 nasce por turno (o `friend` vale o turno) e o `count` 4 inicial.
7. Estado `stop` (PA e PM zerados: espera de 1000 ms e fim): não portado como estado; na nossa simulação dá no mesmo,
   porque sem PA nem PM nenhuma fase age.
8. Esperas (`time`): não portadas; a ordem vem das mensagens de ação.
9. Repetições sem contagem: não há tope no jogo; param por PA, espera e limite por turno. Portamos sem tope; um feitiço
   de custo 0 que repetisse sem parar seria um laço, e isso não foi visto (nada de custo 0 foi conferido).

## 28. Tipo do feitiço no nosso dado (volta 1 da rodada de 25/11, tarde)

Arquivo `feiticos-tipos.txt`, que o gerador de tabelas escreve ao lado de `feiticos.txt`. Uma linha por feitiço:
`feitico:tipo`. O tipo é o campo de tipo do jogo (0 ataque, 1 buff de aliado, 2 buff de inimigo, 3 cura,
4 teletransporte, 5 armadilha). O tipo é do feitiço, não do nível: o jogo guarda um valor por feitiço.

Leitura (opcional; sem o arquivo, nenhum feitiço tem tipo e nenhuma lista da IA 1 entra):
- linhas vazias e as que começam com `#` são ignoradas;
- uma linha com dois campos; feitiço e tipo são números; o tipo cabe em 8 bits;
- um feitiço que não aparece em `feiticos.txt` em nível nenhum é recusado com o número da linha (como o alvo, na volta
  2 de 25/11);
- o mesmo feitiço em duas linhas é recusado com o número da segunda;
- um tipo fora de 0 a 5 é guardado como vem, mas nenhuma lista da IA usa esse valor.

Não entra nesta volta: a montagem das listas da IA (volta 2), a ordem dos feitiços do monstro (pendência 2 da §27) e
a escolha da IA. Nenhuma regra de jogo nova: o arquivo só leva para o programa um dado que o gerador já lê da tabela de
feitiços do jogo.

## 29. A IA 1 nova, pelas listas por tipo (volta 2 da rodada de 25/11, tarde)

Base: §27 (passos, fases, repetição, listas) e §28 (tipos). Nada além do que a §27 descreve; onde a §27 pede, o que
segue é a nossa escolha, marcada.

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
não põe um buff em quem já o tem (escolha nossa, ver abaixo): o jogo não filtra, e a regra que o faria (a checagem
completa de lançamento) não foi confirmada. Se ela não recusar, o filtro sai.

**Lista de ataque (só alta).** Para cada candidato (pulado se é do time do monstro e o sinal `friend` está ligado),
para cada feitiço de tipo 0 com a distância de mapa até ele igual a 1 e com alcance e regra de lançar: entra um item.

**Passos.** Fase e contagem começam em 0 e 4 (a IA 1 começa com 4). Cada passo: se ainda há alvo guardado, tenta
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

**Nossas escolhas e tope.** (a) O `friend` vale só o turno, o alvo guardado também (pendência 6 da §27: o jogo pode
manter o estado de um turno para o outro; sem confirmação, não guardamos). (b) Repetição de feitiço de custo 0 não é
feita (sem isso o laço seria infinito). (c) Como os buffs não filtram e feitiços de custo 0 não gastam PA, um turno tem
um tope de 64 passos; é guarda técnica nossa, não regra de jogo, e fica na pendência. (d) O lançamento de um item usa a
mesma função dos outros caminhos (`launch_at`, extraída de `cast_without_moving`): PA, falha, crítico, o efeito pela
regra de alvos (`apply_spell`), a espera.
(e) Um buff não é posto de novo em quem já o carrega, nem na lista nem na repetição (`carries_at`). Pendência: conferir
a checagem completa de lançamento no jogo; se ela não recusa, o filtro sai e os testes `ia_1_buffs_itself...` mudam.

**Fora da IA 1 nova:** o lançamento de dano a distância (`monster_spell`, o andar até o alcance do feitiço de dano do
grau) não é da IA 1 pela §27: a IA 1 só ataque adjacente e andar até o inimigo. As IAs 2 e 3 e o monstro da IA 102 ficam como
estão (`is_buff_level` continua neles). Testes de luta que afirmavam essas escolhas nossas de IA 1 são adaptados e
dizem isso na nota da volta.

## 30. Limpeza das escolhas nossas da IA 1 (rodada de 25/11, volta 1 da rodada 2)

Regra do autor: só regra do Dofus Retro; o que o jogo não faz sai. Esta volta revisa as escolhas (a) a (e) da §29.

- **(e) Buff em quem já o carrega: sai.** O jogo não filtra: a lista de alta põe o feitiço em todo candidato que passa
  na checagem completa de lançamento, sem checar buff já presente. Não confirmamos se essa checagem recusa; pelo que se
  sabe, o jogo não recusa. Saiu o filtro na lista e na repetição (`carries_at` removida). Efeito: um buff de alcance 0
  se repete enquanto o PA paga (6 PA com buff de 2 PA: 3 buffs no próprio monstro). Testes adaptados:
  `ia_1_buffs_itself_before_it_acts_and_repeats_the_buff_while_the_ap_pays`, `ia_1_buffs_an_ally_in_range...` (3 buffs
  no aliado), `ia_1_buffs_itself_first_and_repeats_the_buff_while_the_ap_pays` (sem ataque: o PA acaba nos buffs).
- **Repetição de feitiço de custo 0: o guarda de PA saiu.** Pedido do autor: depender do orçamento de passos. Pela §27,
  a repetição **não gasta contagem** no jogo: a contagem só cai nas fases. Logo, para um feitiço de custo 0 sem outro
  limite, os 4 passos não terminam o turno; o jogo repetiria sem fim. Só o tope de 64 para. Esta é a divergência que o
  autor precisa ver: a volta ficou com o tope como único freio, e o teste
  `ia_1_repeats_a_zero_ap_buff_until_the_loop_guard_stops_it` afirma 63 lançamentos (o primeiro passo é a fase 0,
  ociosa). Pendência: confirmar no jogo o limite de lançamentos por turno (checagem completa de lançamento e regra de
  lançar), para ver se existe algum limite real para esse caso.
- **Tope de 64 passos: fica, como guarda de laço.** Conta todas as iterações, repetições incluídas. Não é regra do jogo.
  Os 4 passos **não** batem o tope nos casos de repetição (ver acima), então o tope só é uma guarda, não o orçamento.
- **Sinal `friend` e alvo guardado só no turno: a conferir.** A regra de seleção da IA ainda não foi confirmada no jogo.
  Mantido o comportamento atual; marcado "a conferir", não "nosso como regra".

Testes: 589 passam (588 + 1 novo).

## 31. A IA 2 (volta 2 da rodada 2, só regras: código na próxima rodada)

**Passo.** Roda a fase, depois soma 1 à fase, depois agenda a queda da contagem com uma espera. Igual à IA 1 (§27).
Repetir uma ação desfaz o passo: fase e contagem ficam como estavam. A parada por PA e PM zerados (`stop`, 1000 ms)
segue sem porte (pendência 7 da §27).

**Listas por tipo.** Não são por efeito: ataque = tipo 0; buff de aliado = tipo 1; buff de inimigo = tipo 2; cura =
tipo 3; teletransporte = tipo 4; armadilha = tipo 5; invocação = o feitiço que tem o efeito 181. A lista de tipo vem do
`feiticos-tipos.txt` (§28); a invocação ainda pede o efeito 181 do próprio feitiço, que o nosso dado já traz.

**Fases da IA 2 (a fase 0 é ociosa: é o primeiro passo; a contagem inicial é 7).** Fase 1 é o primeiro passo com ação;
a de número 7 não tem ação, então o passo não faz nada.

| Fase | Ação | Só com | Lista | Depois (fase, contagem) |
|---|---|---|---|---|
| 1 | invocação | PA > 0 | alta; se vazia, baixa | (0, 7) se agiu |
| 2 | buff | PA > 0 | alta; se vazia, baixa | (1, 6); guarda o alvo se foi ataque |
| 3 | ataque | PA > 0 | **só alta** | (2, 5); guarda o alvo |
| 4 | cura | PA > 0 | alta; se vazia, baixa | (3, 4); guarda o alvo se foi ataque |
| 5 | ataque | PA > 0 **ou** PM > 0 | alta; se vazia, baixa | (4, 3); guarda o alvo |
| 6 | inimigo (abaixo) | nada | — | (5, 2) só se ainda há PM depois de andar |

Diferenças para a IA 1 (§27): a IA 2 tem fases de invocação, cura e a fase 6 (inimigo); a fase de ataque 3 não usa lista
baixa; a fase 5 usa lista baixa quando PA é zero e PM não; e a contagem é reposta com um valor por fase (7, 6, 5, 4, 3, 2),
não com 4 e 3. Quem não tem PA nem PM na fase 1 a 5 não faz nada, e a contagem anda igual.

**Repetição (`last`).** Guardada por ataque, buff, cura e ataque (fases 2 a 5), nunca pela invocação nem pela fase 6.
No passo seguinte, se há alvo guardado com célula, o jogo tenta lançar de novo na mesma célula. Aceito: o alvo continua
guardado, fase e contagem não mudam. Recusado: o alvo é esquecido e este passo não faz mais nada (fase e contagem também
não mudam; a fase certa roda no passo seguinte). Ou seja, como na IA 1, a repetição não gasta contagem; um feitiço de
custo 0 sem outro limite repetiria sem fim no jogo. O guarda de §30 (tope de passos) é nosso.

**Fase 6 (inimigo).** Alvo: o inimigo vivo mais próximo (com invocações). Nesta ordem, parando na primeira que age:
1. Buff de inimigo: para cada inimigo de um conjunto de lutadores (ver pendências) e cada feitiço de buff de inimigo
   (tipo 2): se o feitiço tem o efeito 132, pula o inimigo quando ele tem mais de 2 buffs de aliados do monstro ou no
   máximo 1 buff de inimigo (conta os buffs pelo time de quem lançou). Senão, anda até o alcance do feitiço (com o
   feitiço): se andou, grava (2, 3). Senão, tenta lançar nele: se lançou, grava (0, 5).
2. Armadilha: sem armadilhas (tipo 5), não faz nada. Escolhe uma célula livre ao redor do alvo, fora das células ao redor
   do lançador e fora da célula do alvo. O jogo escolhe a célula por sorteio; nós escolheríamos de forma determinística,
   marcado como nosso. Lança a armadilha nela: se lançou, grava (2, 2).
3. Anda até o alvo (sem feitiço) com PM > 0; andou e ainda há PM: grava (5, 2).

**Mapa para o nosso código (para a próxima rodada).** A cadeia atual de `monster_turn` (`summon_step`, `monster_buff`,
`cast_without_moving`, `monster_heal`, `monster_spell` e o passo de andar até o alcance) é nossa, não do jogo: sai
inteira quando a IA 2 nova entrar. A IA 3 (§10) usa a mesma cadeia e a fase 6 da IA 3 vem depois (§14, §20). O
`ia1_turn` (volta 3 da rodada anterior) serve de modelo: fase, contagem, alvo guardado e repetição são os mesmos.

**Pendências (não confirmadas ou sem regra definida; nada disso foi inventado).**
1. Quais lutadores entram no conjunto de buff de inimigo (vivos? invocações? ordem?). Pendente.
2. Efeito 132: o que é e por que o feitiço o carrega. Pendente: a regra da fase 6 depende dele.
3. Contagem de buffs e time de quem lançou o buff (nosso `Buff` tem `caster`? conferir).
4. Célula livre ao redor (versão sem GA) e célula máxima para teletransporte (pendência 3 de §27): a invocação (fase 1)
   e o teletransporte do ataque (efeito 4) dependem delas.
5. Regra de linha reta (linha de visão do ataque com efeito 6, fases 3 e 5): conferir se é o nosso `sight_between`.
6. Ataque: o ataque de feitiço de alcance 0 só se a distância é 1 e a checagem completa de lançamento passa (nosso
   `ia1_attack_items` já faz isso); o caso especial de invocações contra invocações (modelo 676) ainda não confere com
   nada nosso.
7. Retorno de lançamento (0 é sucesso?) e checagem completa de lançamento com célula vazia (fases 2 e 5): conferir com
   a nossa regra de lançar.
8. Sorteio da casa da armadilha: escolha nossa quando o código entrar.
9. Esperas (1250 e outras): não portadas; a ordem vem das mensagens de ação.

Nenhuma regra de jogo inventada nesta volta: só regras e mapa. Testes: 589, sem mudança de código.

## 32. A IA 2 nova, pelas seis fases do jogo (rodada 3, volta 1)

Base: §31 (fases, contagens, repetição, fase 6), §8 (ataque sem andar), §9 (invocação) e §29 (listas de buff e a
repetição da IA 1). Nenhuma regra nova nesta volta: o que a §31 deixou em aberto fica de fora, como pendência. A IA 2
não usa mais a cadeia antiga (`summon_step`, `monster_buff`, `cast_without_moving`, `monster_heal`); a IA 3 continua nela
até a sua volta (§33).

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
   feitiço de tipo 0, se a regra de lançar passa e há caminho até uma casa de onde o feitiço alcança, anda e depois lança
   (§8). Se agiu, grava o alvo e o feitiço, (4, 3).
6. **Andar até o inimigo mais próximo.** Só com PM > 0. Alvo: o inimigo vivo mais próximo (`nearest_foe`, com
   invocações). Anda até ficar ao lado dele ou gastar o PM (`move_near`). Se andou e ainda sobra PM, grava (5, 2): a
   fase 6 roda de novo. Buff de inimigo e armadilha, que vêm antes do andar no jogo, ficam de fora (pendência).

**Nossas escolhas (marcadas).**
- Casa da invocação: o jogo escolhe uma casa livre ao acaso (§22: a ordem das direções é sorteada). Nós escolhemos a
  primeira casa válida nessa ordem fixa. É escolha nossa, não regra do jogo.
- Empate de alvos: a ordem da lista de lutadores (como na §29, pendência 3).
- O sinal `friend` não entra na IA 2: a regra de ataque (§8) não o cita. Fica como pendência.
- O teletransporte (efeito 4) e o ataque em linha (efeito 6) do ataque sem andar não são portados (§8).

**Fora da IA 2 nesta volta (pendências, não inventadas).**
1. Cura (fase 4): a §31 diz "lista alta, senão baixa, feitiço de tipo 3", mas os candidatos e a ordem da regra de cura
   não ficaram anotados. Sem eles, a fase 4 não age. Próximo passo: confirmar a regra de cura da IA 2.
2. Buff de inimigo (efeito 132, fase 6): depende do conjunto de lutadores e do efeito 132 (§31, pendências 1 e 2),
   não confirmados.
3. Armadilha (tipo 5, fase 6): sem armadilhas no nosso dado, e a escolha da casa é sorteada no jogo.
4. Esperas (`time`) e o estado `stop`: não portados (§31, pendências 7 e 9).

**Mudança de comportamento.** A IA 2 deixa de curar e de lançar o feitiço de dano sem andar pela cadeia antiga; passa a
seguir as fases acima. O feitiço de cura antigo (efeito 108) não é mais escolhido pela IA 2: era escolha nossa (§6).

**Testes.** Fight-level por fase: invocação (1 por vez, pelo caminho), buff, ataque sem andar antes da cura de quem
quer que seja, ataque com andar, andar até o mais próximo com repetição da fase 6 enquanto sobra PM. Testes antigos de
IA 2 que afirmavam a cura e a cadeia antiga são adaptados e dizem isso na nota da volta.

## 33. A IA 3 nova, pelas seis fases do jogo (rodada 3, volta 2)

Esta volta confirma a §10 (fases 1 a 5 iguais às da IA 2), fecha a pendência 4 da §25 (fases 4 e 5) e a fase 6, que a
§10 deixava de fora.

**Passo e repetição.** Igual à §32, com uma leitura a mais: a repetição grava primeiro fase-1 e contagem+1 (desfaz o
passo) e só então tenta o lançamento. Aceito, o passo fica desfeito e o alvo continua guardado. Recusado, o alvo é
esquecido e o passo termina sem rodar fase. A contagem começa em 7.

**Fases 1 a 5.** Iguais às da IA 2 (§32): invocação (0, 7), buff (1, 6), ataque sem andar só com a alta (2, 5), cura
(3, 4), ataque alta-ou-baixa com PA ou PM (4, 3). A gravação do alvo vale para todo lançamento: no jogo, só a ação de
lançar grava; andar não grava. A cura segue fora, pela mesma pendência da §32 (candidatos e ordem da regra de cura).

**Fase 6 (diferente da IA 2).** Alvo: o inimigo vivo mais próximo, com invocações.
- Com alvo: primeiro o buff de inimigo e a armadilha, que ficam fora (pendências 1 a 3 da §31 e a escolha da casa da
  armadilha, sorteada no jogo). Se nenhum deles age e há PM, **anda para longe** (regra da §14, `far_from_foes`, um
  passo de cada vez, no máximo PM). Se andou e sobra PM, grava (5, 2).
- Sem alvo: anda para longe, o que não faz nada, pois sem inimigo a conta da §14 dá zero.
A espera de 1250 ms (e 1000 ms sem alvo) não é portada, como em toda a §31.

**Diferença que importa:** a IA 2 da §32 vai até o inimigo mais próximo na fase 6; a IA 3 se afasta dele. Por isso a
IA 3 reusa o mesmo laço da IA 2, com a fase 6 de recuo.

**Nossas escolhas e fora (marcados).**
- Fase 4 (cura) fora, como na IA 2. Pendência: confirmar a regra de cura (uma rodada só para isso).
- Buff de inimigo e armadilha fora (§31, pendências 1 a 3 e 8).
- Esperas (1250, 1000 ms) não portadas.

**Limpeza que a volta faz.** Com a IA 3 no laço novo, a cadeia antiga de `monster_turn` (`monster_buff`,
`cast_without_moving`, `monster_heal`, `monster_spell`, o recuo e o andar da cadeia) não tem mais quem a chame, e sai.
`summon_step` continua, pois é a fase 1 do laço novo. Os testes que afirmavam a cadeia antiga são adaptados e dizem isso
na nota da volta.

**Testes.** Fight-level: a IA 3 ataca sem andar antes de qualquer outro passo; a fase 6 da IA 3 se afasta do inimigo
(distância cresce) e a da IA 2 se aproxima. O teste de cura do volta anterior passa a afirmar que a IA 3 também não cura
(a fase 4 está fora para as duas): é adaptação, dita na nota da volta.

## 34. O monstro da IA 102 pelas listas por tipo (rodada 3, volta 3)

Base: §18 (regra do monstro da IA 102), §15 (regra de cura com limite e influência de cura) e §28 (tipos).

**O que muda.** A escolha dos feitiços do monstro da IA 102 deixa de adivinhar pelo efeito e passa a seguir o tipo do dado:
- **Buff do aliado** (fase 0): só feitiços de tipo 1 (buff de aliado), na ordem do monstro, o primeiro que o PA
  paga e que o aliado ainda não carrega. Antes: `is_buff_level`, um palpite pelos efeitos (duração e nenhum dano,
  cura ou invocação).
- **Cura** (fases 1 e 2, `best_heal` e a regra de cura com limite): só feitiços de tipo 3 (cura). A ordem entre eles
  segue a influência de §15 (`heal_influence`), e um feitiço cuja influência é zero (efeito que não é cura pura, pela
  regra de §15) continua fora. Antes: "todos os efeitos são cura (108)".

**O que não muda.** Contagem de 4 por turno, `flag` e `stop` no lutador, a fuga da fase 3 (§18). Escolha de qual buff
entre os de tipo 1 (o primeiro) continua nossa e marcada como dúvida de §18: o jogo escolhe pelo melhor buff, que não
está confirmado. A casa e o alcance são os de `monster_may_launch` e `reach_ok`.

**Feitiço sem tipo.** Sem linha em `feiticos-tipos.txt`, o feitiço não entra em nenhuma lista do monstro da IA 102: o monstro da IA 102 não o
lança nem o cura com ele. Isso segue a regra da §28.

**Limpeza.** `is_buff_level` perde o último uso de produção (o monstro da IA 102). Se não houver mais chamada, sai junto com o
teste de classificação por efeito (`a_buff_level_is_a_timed_effect...`), que afirmava o palpite; o teste de tipo do
monstro da IA 102 cobre o lugar dele.

**Testes.** monstro da IA 102 com tipos: buffa o aliado com feitiço de tipo 1 e não com um de efeito parecido de outro tipo; cura
com feitiço de tipo 3 e não com um de efeito 108 sem tipo. Testes de cura da regra de cura com limite ganham o tipo 3 na
tabela (o palpite antigo saiu). Testes da luta do monstro da IA 102 recebem os tipos na tabela.

## 35. A fase 4 (cura) da IA 2 e da IA 3 (rodada 4, volta 1)

Esta volta fecha a pendência 1 da §32 e a fase 4 que a §33 deixou fora.

**Quem é candidato.** Os lutadores do time do monstro, vivos e não ocultos, e o próprio monstro entra (ele está no
time). Só entra quem está abaixo do máximo de vida (`pdv * 100 / pdvMax < 100`, com divisão inteira).

**Ordem dos candidatos.** O jogo ordena por tamanho do caminho mais curto (A*) do monstro até o candidato; o próprio
monstro tem caminho de tamanho zero e vem primeiro. Empate: a ordem do conjunto do jogo, que não é determinística; nós
usamos a ordem da nossa lista de lutadores (por id), marcado como escolha nossa.

**Feitiços.** Os de tipo 3 (cura, §28 e §34), na ordem do monstro.

**Lista alta (com PA > 0).** Para cada candidato, na ordem, cada feitiço de cura que o monstro pode lançar nele agora
(a checagem completa de lançamento = alcance, PA e a regra de lançar de §17). Feitiço de alcance 0 lançado no próprio
monstro vai para o início da lista; os demais vão para o fim.

**Lista baixa (só se a alta estiver vazia).** Para cada candidato, na ordem, cada feitiço de cura que a regra de lançar
aceita na casa do candidato e que um andar leva ao alcance: o andar e depois o lançamento (andar até o alcance, sem a
conta de §17). É a mesma montagem da fase 5 (§32), com o tipo 3 no lugar do tipo 0.

**Efeito na fase.** A fase 4 age com PA > 0. Se age, grava (3, 4) (fase 3, contagem 4). Não grava alvo: o jogo guarda o
alvo só para ataque e buff (§31, repetição). Se não age, a fase avança, como nas outras.

**Nossas escolhas (marcadas).** Desempate de candidatos (ordem por id). A regra de "oculto" não existe no nosso lutador:
todo lutador vivo conta como visível até termos o campo (pendência). O buff da cura depois do andar fica como na fase 5.

**Repetição (achado ao testar).** Como a fase 1 (invocação), a cura repete enquanto o aliado estiver ferido e a PA pagar:
o passo que cura grava (3, 4), e a fase 4 roda de novo no passo seguinte. Com 6 PA e feitiço de 2 PA, são três curas.
Isso segue a estrutura do jogo (a lista é refeita a cada passo); não é uma escolha nossa.

**Testes (fight-level).** (a) IA 2 e IA 3 curam o aliado ferido ao alcance até a PA acabar (20 para 50); (b) o monstro
ferido se cura e a vida nunca passa do máximo (55 para 60); (c) aliado cheio não é candidato e o ferido recebe a cura,
o monstro cheio não muda; (d) aliado ferido a 5 casas com 6 PM: anda e cura no mesmo turno. (e) Os testes da §33 que
afirmavam "sem cura" foram adaptados (dito na nota da volta).

## 36. O sinal `friend` na regra de ataque da IA 2 e da IA 3 (rodada 4, volta 2: só regras)

Esta volta fecha o item 2 da lista da rodada 4.

**Resultado: a regra de ataque não tem sinal `friend`.** Os alvos são os inimigos vivos (ocultos incluídos) e, só para o
monstro de modelo 676, as invocações inimigas. Não há aliado como alvo, então a IA 2 e a IA 3 já atacam só inimigos,
como em `ia2_reach_items`. Nenhuma mudança de código.

**Diferenças que a regra mostra (e que ficam como pendência, não mudam nesta volta):**
1. Ordem dos alvos: o caminho mais curto somado ao valor de PM do lutador quando o alvo está oculto. Nosso `path_length`
   não soma nada. Para a IA 2 e a IA 3 o oculto não existe no nosso lutador (pendência de §35); fica para quando o campo
   existir.
2. Alvo oculto: a lista de inimigos inclui ocultos; nosso `ia1_ranked` não sabe o que é oculto, então conta todos.
3. Modelo 676 (invocação contra invocação): o jogo troca a lista de alvos. Nosso `ia2_reach_items` ainda não tem essa
   troca (já era pendência de §31, item 6). Precisa do modelo do monstro no nosso dado.
4. Feitiço de alcance 0 (alcance máximo zero): o jogo só o lança com distância 1 e a partir da própria casa (checagem
   completa de lançamento na casa do monstro). Nosso `may_cast_at` testa a casa do alvo com o alcance 0 até 0, que nunca
   passa para um inimigo a distância 1. Isso é uma diferença de regra de alcance: fica como pendência para a volta de
   feitiço de alcance 0 (não feita aqui).
5. Feitiços com efeito 6 (linha) e 4 (teletransporte) não estão portados nos alvos da IA 2 e 3 (§31, item 5).

**O `friend` que existe no nosso código é o da IA 1** (`ia1_turn`, §29). A §27 diz que o sinal é permanente na luta; a
§29 registrou que o nosso é por turno e marcou "a conferir". Fica como pendência (ver a lista de "Para a próxima
rodada"): a duração (turno ou luta) ainda não foi confirmada. A regra em si não é invenção nossa, mas a regra do autor
manda deixar a parte incerta de fora quando não há confirmação.

## 37. A casa da invocação é sorteada entre as livres (rodada 4, volta 3)

Base: §9 (a regra da invocação) e §22 (a regra de célula livre ao redor sorteia a ordem das direções e devolve a primeira
casa livre e andável em luta).

**O que o jogo faz.** Para cada inimigo, em ordem de caminho, e cada feitiço de invocação que a regra de lançar aceita no
alvo:
- a casa de ancoragem é a casa do monstro, se o alcance máximo do feitiço é 1 ou menos; senão, a casa do inimigo;
- a casa da invocação é a primeira livre e andável ao redor da ancoragem, em ordem sorteada. Na prática, cada casa livre
  tem a mesma chance: é um sorteio uniforme entre as casas livres ao redor da ancoragem;
- a casa sorteada ainda passa pela checagem completa de lançamento (alcance e PA a partir do monstro). Se não passa, esse
  par inimigo-feitiço não dá item, e a lista segue para o próximo par.
- os itens de alcance 1 ou menos entram no começo da lista; os demais no fim. O primeiro item é o que roda.

**O que muda em nosso código.** Hoje `summon_step` escolhe a primeira casa válida numa ordem fixa das 8 direções. Passa a:
1. montar a lista de itens na ordem do jogo (`summon_items`): inimigo em ordem de caminho, feitiço de efeito 181 que
   `monster_may_launch` e o alcance aceitam na casa do inimigo, ancoragem como acima;
2. sortear a casa entre as livres ao redor da ancoragem com um sorteio semeado (`spells::pick`, uma escolha uniforme;
   a semente é detalhe de implementação, marcado como nosso) e exigir `may_cast_at` na casa sorteada;
3. usar o primeiro item válido; um item sem efeito de invocação (falha ou crítico sem o 181) segue o laço como antes.

**Livre** quer dizer: dentro da grade de luta e andável, sem lutador vivo, e diferente da casa do próprio monstro.

**Nossas escolhas (marcadas).** A semente do sorteio (é o único ponto em que o jogo sorteia com o aleatório dele; o
resultado com a mesma semente é fixo). A ordem dos inimigos com caminho igual segue a ordem por casa, como antes.

**Testes.** (a) Com um feitiço de alcance 2 a 3 e um herói a distância 4 do monstro, as casas que saem em 300 turnos
(números de turno diferentes) são exatamente as livres ao redor do herói que estão no alcance; nenhuma fora do alcance
sai, e todas as válidas saem. (b) Uma casa ocupada nunca sai. (c) Os testes de invocação existentes continuam verdes.

## 38. O melhor buff do monstro da IA 102 pela influência (rodada 4, volta 4)

Esta volta confirma a regra do melhor buff e a da influência de efeitos. Não há outra forma da regra do valor médio do dado.

**Melhor buff.** Começa com influência -1500000. Percorre os feitiços do monstro (ordem do mapa do jogo, não confirmada:
nossa ordem é a da lista de feitiços do monstro, marcado). Para cada um, calcula a influência; guarda o feitiço se a
influência atual é menor que a dele (estrito: vence o primeiro de maior influência) **e** é de tipo 1.

**Influência de um feitiço (`ss` é o feitiço, `C` quem lança, `T` o alvo).** Soma sobre os efeitos do feitiço. O valor
`inf` de cada efeito é:
- 5: 500 x meio; 77 e 84: 1500 x meio; 89: 200 x meio; 91 a 95: 150 x meio; 96 a 100: 100 x meio; 101: 1000 x meio;
- 106: -900; 111: -1000 x meio; 121: -100 x meio; 127: 1000 x meio; 128: -1000 x meio; 131: 300 x meio; 132: 2000;
- 138: -50 x meio; 150: -2000; 168 e 169: 1000 x meio; 210 a 214: -300 x meio; 215 a 219: 300 x meio;
- 265: não para e cai no caso 765 (o ramo 265 calcularia -250 x meio, mas o 765 põe -1000 em seguida): vale **-1000**;
- 765: -1000; 786: -1000; qualquer outro efeito: 0.
Depois, se `C` e `T` são do mesmo time, subtrai `inf`; senão soma. O total é a influência.

**Valor médio do dado (jet).** Com o jet `<des>d<faces>+<add>`: `(1 + faces) / 2 * des + add` (divisão inteira antes do
produto). Se o jet não lê, vale 0 (o jogo devolve 0). Nosso `Dice` tem `count`, `faces` e `add`.

**Suposição marcada.** Usamos o campo de jet do `feiticos.txt` (o sexto campo do efeito, ex.: `0d0+0`) como o jet do jogo.
Com `0d0+0` o meio vale 0: a influência fica 0 para o efeito, e o empate deixa o primeiro tipo 1 (como antes). Essa
suposição não foi conferida no carregamento dos efeitos de feitiço; fica como pendência.

**O que muda no monstro da IA 102 (fase 0, §18 e §34).** A escolha entre os buffs de tipo 1 que passam os nossos filtros (PA paga,
aliado ainda não carrega o feitiço, alcance e regra de lançar) passa a ser a de maior influência, pela regra de melhor
buff acima. Os filtros continuam nossos (o jogo escolhe entre todos os tipo 1 e depois tenta lançar; o caminho de
fallback não está confirmado). A cura da §15 não muda: a influência de cura ainda é nossa (média de min e max), pendência.

**Testes.** (a) Unitários: 96 com jet `0d0+1` (meio 1) vale 100 para aliado e -100 para o próprio time; 265 vale -1000
com qualquer jet; o meio de `2d6+1` é 7; jet ilegível vale 0. (b) monstro da IA 102 com dois buffs: o primeiro na ordem (132, -2000
no aliado) e o de maior influência (96 com `0d0+1`, -100): escolhe o segundo. (c) Os testes do monstro da IA 102 de §34 seguem verdes.

## 39. O monstro da IA 100 (IA 100) e o monstro da IA 107 (IA 107) nesta rodada: bloqueados (rodada 4, volta 5, sem código)

Nesta volta não houve regra nova do monstro da IA 100: a §23 já diz o que o jogo faz, e o que bloqueia o porte completo continua o
mesmo. Para não repetir o erro da volta 23 (código que tinha regras não confirmadas), nada foi portado.

**Bloqueios, na ordem em que aparecem no passo do monstro da IA 100:**
1. Fases 1 a 3: o melhor feitiço para o alvo (versão IA 110 a 121) não confirmado. Sem ele, a escolha do feitiço de dano não
   tem regra (o primeiro que cabe foi o erro da volta 23).
2. Fase 0 com inimigo ao redor da casa: a regra de andar em volta, que depende da regra de célula ao redor (§22, não
   confirmada) e da regra de inimigo ao redor (não confirmada).
3. Fase -1 (modelo 1108) e o buff em si: a regra de buff de si não confirmada nesta rodada.
4. Aliado mais próximo e inimigo mais próximo: não confirmados; a regra de invocação do aliado fica aberta.
5. `count` inicial e o limite de lançamentos por alvo (campo do feitiço que o nosso `feiticos.txt` não traz).

**O que já está fechado e pode ser usado quando o código vier:** o sorteio de 1 em 3 para o aliado (quando não há alvo,
no começo do passo; senão o inimigo), `flag++` em todo passo com alvo, a regra "alvo vira inimigo" pelo aliado, e a
parada com PA e PM zerados (§23).

**monstro da IA 107 (IA 107).** Depende dos efeitos de invocação do monstro da IA 107, não confirmados nesta rodada; fica pendente (§24).

**Pendente para a próxima rodada:** confirmar o melhor feitiço para o alvo (versão IA 110 a 121), a regra de buff de si, a de
aliado e inimigo mais próximos, e as regras de inimigo ao redor e de célula ao redor (ver §22).

## 40. Os "nossos" de `fight/` que são regra de jogo (rodada 4, volta 6)

Lista dos comentários com a marca de origem usada no código, em `crates/game-server/src/fight/` (33 marcas), com a classe de cada uma.
Nenhuma foi desligada nesta rodada: o comportamento atual é o que os testes de luta cobrem, e desligá-lo sem a regra
mudaria a IA inteira. Fica registrado como pendência; quem pegar a rodada decide cada item.

| Linha (aprox.) | O que é | Classe | Estado |
|---|---|---|---|
| 1973 | IA 1, segunda decisão: aliados nunca são atingidos (modo `friend` não portado) | regra de jogo | pendente: §27 e §29 (friend) |
| 1447 | estado "oculto" (não confirmado) | regra de jogo | pendente |
| 1820 | ordem dos lutadores por id, não por vida (o jogo usa mapa) | ordem que muda a escolha | pendente |
| 1833 | desempate do alvo mais próximo pelo menor id | ordem | pendente (§13) |
| 1900 e 2836 | influência de cura pela média de min e max (o jogo usa o jet, §42) | regra de jogo (influência de cura) | pendente: a regra do valor médio do dado agora confirmada (§38), mas com o jet `0d0+0` da cura o meio vale 0; conferir o jet de 108 antes de trocar |
| 2467 | estado da IA 1 vale só o turno | regra de jogo | pendente (§27, pendência 6) |
| 2658 | filtros do buff do monstro da IA 102 (PA, aliado sem o buff, alcance) | filtros nossos; o fallback do jogo não confirmado | pendente (§38) |
| 2700 | alcance sem linha de visão no monstro da IA 102 | regra de jogo | pendente |
| 1426 | `setCurPm` só para o lançador | regra de jogo | pendente |
| 1503 e 1504 | duração de um efeito e mensagem de ganho | regra de jogo (duração) e mensagem | pendente |
| 1279 | direção entre duas casas | geometria | pendente (dúvidas da spec 43) |
| 2859 | ordem das checagens de entrada na luta | regra de jogo | pendente |
| 143 | dados do buff de início de turno para a lista | formato | implementação |
| 345, 687, 1597, 1656 | mensagens, formato de ficha e armaduras | implementação ou pendente | pendente para armaduras (265) |
| 63, 2373, 2576, 3813 | tope de passos, laço, tempo zero | implementação | não é regra |
| 2751, 2727 | diagonais, borda, casa do andar | geometria e implementação | pendente junto com §43 |
| 2040, 1978 | casa da invocação: sorteio semeado | implementação do sorteio (§37) | feito nesta rodada |
| 2338 | desempate de candidatos da cura | ordem | pendente (ordem do conjunto do jogo) |
| 9, 1924 | tabela de valores e melhor cura | implementação e escolha de cura | pendente (cura da §35 e §15) |

**Um erro de regra a corrigir antes de tudo (achado ao revisar a regra de ataque, §36).** O alcance 0 (alcance máximo zero)
dos ataques da IA 2 e da IA 3 não é lançado a partir da casa do monstro, como o jogo faz; nosso `may_cast_at` testa a
casa do inimigo com alcance 0 até 0, que nunca passa a distância 1. Corrigido na rodada 5 (§41).

## 41. Alcance 0 da IA 2 e da IA 3: lançar da própria casa (rodada 5, volta 1)

**Regra confirmada nesta volta** (regra de ataque da IA 2 e da IA 3). Para cada alvo inimigo e cada feitiço que não tem
efeito 6 nem 4 (o ramo de linha e o de teletransporte não estão portados nesta volta), o bloco de alcance 0 é este:

1. se o alcance máximo é zero, a distância entre a casa do monstro e a casa do alvo é calculada;
2. se essa distância é exatamente 1 **e** a checagem completa de lançamento passa com a casa do próprio monstro como
   alvo, entra na lista de prioridade alta um ataque cuja casa é a do monstro, e o laço segue para o próximo feitiço;
3. se não, cai no teste comum: a checagem completa de lançamento na casa do alvo. Com alcance 0 isso só passa para o
   próprio monstro, então um alvo a outra casa não entra por esse caminho.

**Regra que fica:** um feitiço de alcance 0 contra um inimigo só é lançado quando o inimigo está encostado no monstro, e o
lançamento é feito a partir da casa do monstro. Não existe lançamento de alcance 0 contra um inimigo a distância 2 ou
mais.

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
- A definição da checagem completa de lançamento e a de "pode ser lançado" não estão confirmadas. A checagem de alcance 0
  segue a regra de ataque (§36); a checagem de AP e de limite segue `monster_may_launch`, como antes.
- Feitiços com efeito 6 (linha) e 4 (teletransporte) continuam fora da lista da IA 2 e da IA 3 (§31, item 5).

## 42. monstro da IA 100 (IA 100), jet da cura e armadilhas: regras da rodada 5, volta 2 (sem código)

Nenhum código novo: as três partes que ainda faltam dependem de regras ainda não confirmadas.

**monstro da IA 100, peças confirmadas.**
- A influência de feitiço de dano: efeitos 91 a 100 valem 500 x meio do jet; 101 vale 1000 x máximo do jet; 168 vale
  1500 x máximo; 950 vale 2500; qualquer outro efeito vale o meio do jet (sem o peso fixo). A soma é a influência do
  feitiço. Diferente da influência de buff (§38): aqui não há sinal por time e o efeito 101 e o 168 usam o máximo.
- O melhor feitiço para o alvo (versão IA 110 a 121): só feitiço de tipo 0 que passa a checagem completa de lançamento até a
  casa do alvo. Escolhe a melhor combinação de até três feitiços de dano dentro dos PA. Ponto a notar: quando a
  combinação vence, o jogo guarda o primeiro feitiço do laço externo, não o da combinação. Copiar isso exatamente, com
  nota, quando o código vier.
- Aliado mais próximo (com regra de invocação): aliado vivo, sem oculto, diferente de quem pede; invocação entra só se
  quem pede é invocação. Não é igual ao nosso `nearest_friend_no_summon` (que exclui invocação sempre): diferença a
  corrigir no monstro da IA 100, não antes.
- Inimigo mais próximo: inimigo vivo, sem oculto, de outro time; invocação entra com a flag. Distância pelo caminho, com
  desempate do primeiro da lista (estrito `<`).
- Buff de si: para o monstro, percorre os feitiços do mob e escolhe o tipo 1 de maior influência que passa a checagem
  completa de lançamento a partir de si mesmo (alvo: `T`). Estrito `>`, começa em -1500000 e não exige influência
  positiva. O colecionador (que vê as magias da guilda) não é nosso caso ainda.

**monstro da IA 100, ainda não confirmado.**
1. Limite de lançamentos por alvo (campo do feitiço): nosso dado não traz; sem ele a regra "outro inimigo ao redor" não
   tem como rodar. Pendente.
2. Regra de inimigo ao redor e regra de célula ao redor (versão GA): pendentes; ver §43.
3. A checagem completa de lançamento: a definição não está confirmada (ver §41). Sem ela, as fases 1 a 3 usam a nossa
   checagem (`reach_ok` e `monster_may_launch`) e isso fica como suposição marcada.

**Jet da cura (item 4 da rodada 5): fórmula errada, troca adiada.**
- O jogo calcula a influência de cura com 100 vezes o valor médio do jet do efeito. O jet é o sexto campo do efeito
  (`value` é o primeiro campo, `turns` o quarto, `chance` o quinto, `jet` o sexto; padrão `"0d0+0"`).
- Nosso `heal_influence` usa `(min + max) / 2`, que não é o jet. Está errado pela regra do jogo.
- Não trocamos agora: pelo que está em §35 e §38, o jet dos feitiços de cura no nosso dado é `0d0+0`, e a troca zeraria a
  influência de todas as curas, e com ela `best_heal` (que exige influência > 0). Antes, é preciso conferir no dado
  gerado o jet do efeito 108 (o sexto campo). Pendente, com esta nota.
- `Dice::range` e `middle_jet` (fórmula `(1 + faces) / 2 * count + add`) batem com a regra do valor médio do dado. Efeito
  sem dado usa o primeiro valor (`value`), como o jogo; isso já é nosso.

**Armadilhas e glifos.** Veja a §43 (`43-efeitos-de-feitico.md`, seção "Armadilhas e glifos") para a colocação, o disparo
e a exibição.

**Pendências desta volta, na ordem.**
1. Confirmar a regra de inimigo ao redor e a de célula ao redor (versão GA).
2. Confirmar a checagem completa de lançamento e a de "pode ser lançado".
3. Limite de lançamentos por alvo: onde fica no dado do feitiço.
4. Conferir o jet do efeito 108 no dado gerado antes de trocar `heal_influence`.
5. Confirmar o disparo da armadilha na movimentação e o restante das regras de glifo.

## 43. Regra de célula ao redor (versão GA) portada (rodada 6, volta 1)

Regra confirmada nesta volta.

Corpo, em palavras nossas: começa com distância 1000 e célula igual à inicial; lista de proibidas nula vira lista vazia.
Percorre as oito direções `a` a `h`, nessa ordem, com a casa vizinha na direção (modo de luta). Uma casa `c` só vale se:
existe; `dis < dist`, onde `dis` é a distância de `endCell` até `c`; é andável em luta; não tem lutador; e não está nas
proibidas. Quando vale, guarda `dist` e `cellID`. No fim devolve -1 se `cellID == startCell`, senão `cellID`. Não há
sorteio: empate fica com a primeira direção da ordem a-h, porque a comparação é estrita.

Nosso: `Fight::nearest_cell_around_ga` em `fight/`, com a grade passada por parâmetro (como `nearest_foe`). Usa
`Grid::neighbor(c, d, true)` com `d` = índice da letra (a=0 ... h=7), que já devolve -1 para as direções pares em luta (as
letras a, c, e, g), e `Grid::walkable(c, true)`. Proibidas vira fatia de ids de casa.

Diferença deliberada: o jogo tira o morto da casa; nós guardamos o lutador com `life` zero na lista, então a casa só conta
como ocupada com vida acima de zero. Igual ao que `nearest_foe` já faz.

Pendências desta seção:
1. Regra de inimigo ao redor (chamada dentro da função que confere cada passo do caminho em luta; §23 diz que o monstro da IA 100
   também usa): não confirmada. Enquanto não for, nada é portado dela. A nota "primeiro inimigo vivo ao redor, por id"
   não corresponde a nenhuma função Rust que encontramos (`nearest_foe` ordena por distância); a nota fica como está
   até a regra ser confirmada.
2. Nenhum caller da regra de célula ao redor existe ainda (a regra de andar em volta do monstro da IA 100, §21/§25), então ela entra
   com `#[allow(dead_code)]` e testes de luta.

## 44. Aliado mais próximo, com regra de invocação (rodada 6, volta 2)

Regra confirmada nesta volta:
- conta o `f` se: não está morto; `f` não é invocação, ou quem pede é invocação; `f` não está oculto; `f` não é quem pede;
  e `f` tem o mesmo time de quem pede;
- a distância é a do caminho; o primeiro de menor distância vence (comparação estrita, `d < dist`), então o empate fica
  com quem vem antes na lista de lutadores do jogo.

Diferença para a regra de §13 (nosso `nearest_friend_no_summon`): aquela sempre exclui invocação; esta só exclui
invocação quando quem pede não é invocação. Por isso o nosso `nearest_friend_no_summon` fica como está (é o certo para o
monstro da IA 102) e a regra nova entra em outra função.

Nosso: `Fight::nearest_friend` em `fight/`, com `summoner.is_some()` como "é invocação", `life > 0` como "não
está morto", `team` como time. Não há lutador oculto no nosso jogo, então essa condição não entra. Empate: o jogo usa a
ordem da lista de lutadores; a nossa ordem é a do vetor `fighters`, e não sabemos se as duas batem. Por isso o empate
mantém o primeiro do vetor, e a nota fica pendente (abaixo).

Pendências:
1. A ordem da lista de lutadores do jogo contra a do nosso vetor `fighters`: só afeta empate. Não confirmado.
2. Nenhum caller ainda: o monstro da IA 100 (IA 100) entra depois, com `#[allow(dead_code)]`.

## 45. monstro da IA 100 (IA 100): regra completa, sem código (rodada 6, volta 3)

Regra confirmada nesta volta. O código não entra nesta volta porque os pedaços que ele chama não existem no nosso lado.
A ordem da lógica, no jogo:

- Construtor: se o modelo do monstro é 1108, `flag = -1`; senão `flag = 0`.
- Passo só se não está parado, pode jogar e tem contagem maior que 0. `friend` = aliado mais próximo (§44); `enemy` =
  inimigo mais próximo (com invocações). Se não há alvo: com `friend` não nulo e um sorteio de 1 a 3 dando 1 (uma chance
  em três), o alvo é `friend`; senão é `enemy`.
- Sem alvo: anda para longe (§14), e isso dá o tempo.
- Com alvo, pela `flag`:
  - `-1`: buff de si; se há magia, a regra de "pode ser lançado" na própria casa e o lançamento dá certo, tempo 1500.
  - `0`: guarda a casa. Se a regra de inimigo ao redor acha inimigo, anda em volta, tempo 1500. Senão, se a regra de
    andar ao lado anda, tempo 1500. Senão, se não saiu da casa, tempo 0 e, se `friend` existe e a distância entre a casa
    e o aliado passa de 1, o alvo vira `enemy`, `count = 4` e `flag = -1`.
  - `1`, `2`, `3`: o melhor feitiço para o alvo (versão IA 110 a 121) com a lista das magias do mob. Se a magia existe e o
    lançamento dá certo: se o limite por alvo é 1, lista os inimigos ao redor (versão sem invocações), tira o alvo da
    lista se estiver nela, e sorteia um dos restantes como alvo (uniforme); se a lista está vazia, o alvo vira `friend`
    quando era `enemy`, senão `enemy`. Depois `count = 4`, `flag = -1`. Se o limite por alvo não é 1: `count = 4`,
    `flag = -1`, alvo nulo, tempo 1000. Se a magia não sai e o andar ao lado anda, tempo 2000; senão `stop = true`,
    tempo 1000.
- Depois da fase: `flag++`. Com PA e PM zerados, `stop = true`, tempo 1000. Por fim, a contagem desce.

Dois pontos para o porte, com a regra de não inventar:
1. Estado sem fase: depois da fase 3, `flag` passa de 3 e chega a 4. Nenhuma fase age com 4, então a IA só faz `flag++` e
   desconta `count` a cada turno. Esse caminho também sai quando o andar ao lado anda (fases 1 a 3 sem lançamento),
   porque nesse ramo `flag` não volta a -1. Vale copiar assim, com nota.
2. Na fase 0 a comparação de distância usa a distância entre duas casas, não a distância entre lutadores (§44 usa a
   segunda). Não confirmamos se as duas dão o mesmo número para casas vizinhas; copiar o que está confirmado.

Bloqueios (cada um sem código hoje):
- Regra de inimigo ao redor: não confirmada (§43, pendência 1). Aparece nas fases 0 e 1 a 3, nas duas formas (com e sem
  invocações).
- Regra de andar em volta: depende da de inimigo ao redor e da de célula ao redor (esta já portada em §43).
- Andar para longe: não portado (o helper de §14 existe, sem chamador).
- Melhor feitiço para o alvo (versão IA 110 a 121, §39): não portado.
- Buff de si: confirmado só em parte.
- Limite de lançamentos por alvo: nosso `per_target` (`spells.rs`, campo lido de `feiticos-alvos.txt`) é o candidato. Não
  confirmado que é o mesmo número do jogo; o `fight/` já o usa como limite por alvo. Fica pendente confirmar o
  mapeamento.

**Jet da cura (item 4, §42): não trocado, pendente pelo dado.** Nesta volta conferimos o que temos: `spells.rs` lê o sexto
campo do efeito como `Dice` (`Dice::parse`, `draw` pela semente); a regra do valor médio do dado (§38) existe. O dado
gerado (`feiticos.txt`, com a linha de cada feitiço) não está neste repositório; o gerador é externo. Os testes de luta
usam `108,10,10,0,100,0d0+0`, e só um teste usa dado com jet (`1d1+5`). Ou seja, o `0d0+0` que temos vem de fixture.
Trocar `heal_influence` para `100 × middle_jet` com o dado atual zera a influência de toda cura e, com ela, `best_heal`
(que exige influência acima de zero). Por isso a troca fica pendente até conferir o jet real do efeito 108 no
`feiticos.txt` gerado.

## 46. Influência de dano, melhor feitiço para o alvo e buff de si: regras confirmadas (rodada 7, volta 1, sem código)

Confirmadas nesta volta. Não há mudança em Rust.

**Influência de dano (`getInfluence`, a conferir).** Sem a luta como argumento, devolve 0. Soma por efeito: ids 91 a 100
valem 500 vezes o jet médio; 101 vale 1000 vezes o jet máximo; 168 vale 1500 vezes o jet máximo; 950 vale 2500 fixo;
qualquer outro id vale o jet médio. Essa tabela é outra, diferente da de §38 (a tabela de efeitos em `fight/`, `effect_influence`). Não confundir as duas.

**Melhor feitiço para o alvo (versão IA 110 a 121), feitiço de dano.**
- Só considera feitiços do tipo 0 (dano). Sem a luta, devolve nulo.
- Um feitiço entra se a checagem completa de lançamento aceita e a influência não é zero.
- O primeiro escolhido é o de maior influência. Depois, para cada um dos outros, o código tenta somar um segundo e um
  terceiro feitiço dentro dos PA do monstro, e atualiza o máximo sem trocar o feitiço devolvido.
- **Ponto de cópia (escrito como o jogo faz):** o retorno é sempre o primeiro feitiço (`ss = SS`), mesmo quando a soma com
  um segundo ou terceiro vence. Os feitiços 2 e 3 só mudam o valor do máximo, não o que sai.
- **Pormenor de PA:** `usedPA[1]` só recebe o custo do segundo feitiço quando a soma com ele vence. O terceiro é conferido
  com `PA - usedPA[0] - usedPA[1]`, então, se o segundo não venceu, ele é conferido com `usedPA[1] = 0`. Copiar assim.

**Buff de si ou de aliado (o buff de si).**
- Ramo de coletor: percorre as magias da guilda. Fora do escopo, porque não temos coletor; fica na lista de deixados de fora.
- Ramo de monstro: percorre as magias do monstro. Para cada magia do tipo 1, calcula a influência (§38, `buff_influence`)
  e exige a checagem completa de lançamento (casa do alvo, com `-1`). O corte é estrito (`infl < inf`), então empata
  fica o primeiro.
- O valor inicial é -1500000, então uma magia de influência negativa ainda pode ser escolhida no ramo de monstro. Só o
  ramo de coletor exige influência acima de zero.

**Bloqueios (sem código):**
1. A checagem completa de lançamento: é a função que decide se a magia pode ser lançada da casa dada. Não foi localizada
   no arquivo de funções; próxima volta: procurar no arquivo de luta, como pede o item 2 da fila.
2. Jet máximo e valor médio do dado (usados pela influência de dano): temos o médio (`middle_jet`, §38). Falta confirmar o
   jet máximo na nossa `Dice` antes de portar a parte do máximo.
3. Regra de inimigo ao redor: continua não confirmada. Falta ver a parte de luta e de armadilhas.
4. Coletor (ramo de buff de si): deixado de fora, sem coletor no nosso jogo.

**Decisão para a próxima volta:** portar a influência de dano como função pura (tabela acima), com teste unitário dos
cinco ramos, se o jet máximo puder ser confirmado no dado. O melhor feitiço para o alvo e o buff de si ficam para depois
da checagem completa de lançamento.

## 47. Checagem completa de lançamento: regra confirmada, sem código (rodada 7, volta 2)

Confirmada nesta volta. A função não estava no arquivo de funções; ela mora no arquivo de luta. Assinatura: quem lança,
o feitiço, a célula e a casa alvo (com -1 para "a própria casa").

Ordem das checagens, em palavras nossas (o caminho do monstro; as ramificações de classe do jogador ficam de fora, ver abaixo):
1. Sem luta corrente: falso.
2. A célula de conjuração é a casa alvo, ou a própria casa do lançador se a casa alvo é -1 ou menos.
3. Feitiço nulo: falso. Lutador da vez diferente do lançador: falso.
4. Com célula: se o feitiço tem efeito 400 e há armadilha na célula, falso.
5. Estados: falso se o feitiço tem estado inválido para o lançador, ou se não tem o estado necessário.
6. Custo de PA. Se o PA atual é menor, falso.
7. Célula nula: falso.
8. Linha: falso se as duas casas não estão na mesma linha (parâmetros `'z'` e 70).
9. Visão: para o feitiço 67, checa a linha de visão a partir da casa vizinha na direção do alvo; senão, se o feitiço exige
   linha de visão e não há linha de visão entre as casas, falso.
10. Alcance: distância entre as casas; alcance máximo e mínimo do feitiço. No ramo do monstro, se o alcance pode ser
    modificado, soma o efeito 117 do lançador ao máximo; se o máximo fica menor que o mínimo, o máximo vira mínimo + 1
    (comparação estrita). Depois, máximo menor que mínimo faz máximo = mínimo, que não pode mais disparar após a linha
    anterior. (O ramo de classe usa comparação não estrita e fica de fora.) Se a distância cai fora do intervalo, falso.
11. Recarga: falso se o feitiço ainda não está pronto.
12. Limite por turno: falso se `limite - lançamentos_feitos <= 0` e `limite > 0`.
13. Estado especial de krakens: falso se não passa.
14. Limite por alvo: o limite do feitiço contra os lançamentos feitos na casa do primeiro lutador. Verdadeiro se
    `limite - feitos > 0` ou se `limite <= 0`. Limite zero ou negativo quer dizer sem limite.

**Ramos de classe do jogador (de fora):** tipo de lutador 1 com objetos de classe (valores 281, 282, 285, 288, 289, 290,
291). Nossos monstros não têm objetos de classe, então este porte cobre só o monstro. As mensagens de imagem de feitiço
são só para o jogador; o retorno booleano é o que o monstro usa.

**Mapeamento para o nosso código (para a próxima volta):**
- Alcance: `spell_range` já faz o passo 10 com o efeito de alcance (`RANGE`). Igual ao jogo para o monstro, com a
  diferença da comparação do ramo de classe, que não se aplica.
- Linha e visão: `SpellLevel` tem `line_only` e `sight` (`spells.rs`). A função de linha da nossa grade não foi conferida ainda.
- Recarga, limite por turno e por alvo: `launches`, `per_turn` e `per_target` em `fight/`. O `launches` é a conta de
  lançamentos desta luta.
- Estados e checagem de krakens: não temos. Ficam de fora, e a lista de pendências registra isso.

**Bloqueios para o porte da influência de dano, do melhor feitiço para o alvo e do buff de si (§46):**
1. Jet máximo: ainda não confirmado (confirmado depois, §48). Sem ele, a influência de dano não sai inteira (os efeitos
   101 e 168 usam o jet máximo).
2. Estados e krakens: não temos. Ficam de fora do porte, listados.
3. Linha de visão e regra de linha reta: conferir se a nossa grade tem a mesma regra antes de dizer que os passos 8 e 9
   são iguais.

## 48. Influência de dano portada (rodada 7, volta 3)

Regra do jet máximo e médio confirmada nesta volta (ver §46). Resultado:
- `getMaxJet(jet)` = `des` vezes `faces`, mais `add`. Sem o caso especial de `0d0` (esse caso é só do sorteio do jet).
- O meio do dado = `(1 + faces) / 2 * des + add`, igual ao nosso `middle_jet` (§38).

Porte, em palavras nossas, `get_influence(effects)` em `fight/`, por efeito, soma:
- ids 91 a 100: 500 vezes o jet médio;
- id 101: 1000 vezes o jet máximo;
- id 168: 1500 vezes o jet máximo;
- id 950: 2500 fixo;
- qualquer outro id: o jet médio.

Efeito sem dado de jet (`dice` nulo) vale 0 em ambos os jets, como já vale em §38. Função pura, sem sorteio.

**Fora deste porte:** no jogo, a influência devolve 0 sem a luta como argumento. Aqui a função recebe só os efeitos, então
esse ramo não existe.

**Não ligado ainda:** nenhum chamador. O melhor feitiço para o alvo (§46) e o buff de si (§46) ainda estão bloqueados pelo
lado da checagem completa de lançamento (estados e krakens, §47). Por isso `get_influence` entra com `#[allow(dead_code)]`
e testes unitários, como `nearest_cell_around_ga` em §43.

**Testes:** cinco ramos (91 a 100, 101, 168, 950, padrão) mais um caso com efeito sem dado.

## 55. Sinal `friend` da IA 1: o que o jogo faz e quanto tempo dura (rodada c, volta 1)

Regra confirmada nesta volta.

**O que o jogo faz com `friend`:**
- `friend` é campo da própria IA 1, começa falso, e é o único sinal que a fase 2 guarda entre passos.
- Na fase 2 a lista de ataque é montada de novo a cada passo com o valor atual de `friend`. Com ele ligado, a regra de
  ataque aleatório pula os lutadores do mesmo time do monstro, tanto na lista de alta quanto na de baixa.
- Depois que um ataque é executado, `friend` liga se o alvo é nulo ou do mesmo time que o monstro. Na prática a lista
  de ataque só tem lutadores, então o alvo nulo não entra, e `friend` liga quando o monstro acerta um aliado.
- A repetição do alvo guardado não olha `friend`: enquanto o lançamento é aceito, ele se repete no aliado. A IA 1 tenta o
  lançamento guardado antes de qualquer fase.

**Quanto tempo dura.** A cada chamada de seleção de IA, o jogo cria uma IA 1 nova, com fase 0 e contagem 4, e agenda o
passo com 250 ms. Logo `friend`, `last`, a fase e a contagem pertencem a um objeto só, e esse objeto vive uma vez por
chamada de seleção. Concluímos que o estado dura o turno do monstro, e não a luta. Parcial: a chamada de seleção na luta
(uma por turno do monstro) não está confirmada; o desenho acima é o que se vê na seleção. Fica como pendência 1 (§58).

**O que já estava no nosso código.** `ia1_turn` guarda `friend` no turno (o mesmo que o jogo), e
`ia1_attack_items(…, friend)` pula os aliados com `friend` ligado, então a regra já estava portada. Havia um comentário
órfão em `fight/` (antes de `summon_step`) dizendo que "os aliados nunca são atingidos (o modo friend não é portado)".
Ele descrevia uma função que saiu com a IA 1 nova; foi retirado nesta volta, sem efeito no comportamento.

**Diferença de detalhe, nossa e sem efeito hoje.** O jogo testa o alvo nulo com o primeiro lutador da célula, vivo ou
morto. Nós testamos só vivos. A lista de ataque nunca tem alvo morto, então o resultado é o mesmo.

**Testes desta volta:** `ia_1_friend_flag_skips_allies_in_its_attack_list` (com `friend` falso a lista tem o aliado
e o inimigo, com `friend` ligado só o inimigo; ambos a 1 casa do monstro). Nenhum teste existente mudou.

## 60. Feitiço de linha (efeito 6) na fase 3 da IA 2 e da IA 3 (rodada 8, volta 1)

**Regra do ramo de linha (já confirmada na §41; só o ramo de linha).** Um feitiço entra na lista de ataque do monstro por
dois filtros da montagem. O primeiro: se o feitiço tem exatamente um efeito 6, só entra quando o caminho do monstro até o
inimigo tem mais passos que o PM atual, isto é, quando o inimigo está fora do alcance de andar. O segundo: o feitiço tem
de passar na regra de lançar com a casa do inimigo (PA, espera, limite por turno e por alvo). Na montagem, o ramo de
linha testa a regra de reta (casa do monstro, casa do inimigo e alcance máximo); se passa, a ação de ataque na casa do
inimigo entra na lista de prioridade alta no começo, na frente das outras. O ramo de linha não chama a checagem completa
de lançamento.

**Nosso (antes desta volta):** `ia2_reach_items` só olhava o tipo 0 com `attack_cell`; um feitiço de linha nunca entrava na
lista de ataque sem andar, nem na fase 3 da IA 2 e da IA 3.

**Como fica:** para cada inimigo e cada feitiço do tipo 0 com exatamente um efeito 6:

1. o caminho do monstro até o inimigo tem de ter mais passos que o PM atual (sem caminho, não entra: o jogo daria tamanho -1);
2. a casa do inimigo está na mesma reta a partir da casa do monstro (`sight::straight_direction`, as quatro diagonais) e a
   distância é de no máximo o alcance máximo do nível. Esta é a nossa leitura da regra de reta, que não foi confirmada no
   jogo (ver pendências);
3. `monster_may_launch` na casa do inimigo, e `may_cast_at` na mesma casa (o alcance, a visão e a checagem de linha da §62).
   Passando, a lista recebe o ataque na casa do inimigo. Como a execução (`ia1_do`) testa `may_cast_at` na mesma casa, o que
   está na lista é o que é lançado.

A posição na lista segue o início: cada ataque de linha entra na frente dos já listados.

**Não muda:** a IA 1 (lista de ataque da §29 e da §30) e o ataque de alcance 0 da §41. O feitiço de linha que não está
na reta continua fora.

**Pendências desta volta:**
- A regra de reta do jogo não está confirmada; a usada é a nossa (as quatro diagonais e o alcance máximo). Conferir quando
  for confirmada.
- A posição no início está confirmada, mas a ordem entre os inimigos segue `ia1_ranked`, não a do jogo (que desempata de
  outra forma quando há caminhos iguais).

## 61. Teletransporte (efeito 4) na fase 3 da IA 2 e da IA 3 (rodada 8, volta 2)

**Regra do teletransporte (mesmo arquivo).** Um feitiço com exatamente um efeito 4 entra na montagem sem outro teste de
caminho além da regra de lançar com a casa do inimigo. A montagem do ramo de teletransporte só age quando o caminho do
monstro até o inimigo tem mais passos que o PM atual. Nesse caso a casa de destino é a da regra de casa máxima para
teletransporte, e a ação entra na lista de prioridade alta no fim se a regra de lançar passa com essa casa.

**Casa máxima para teletransporte (regra do jogo).** Sem a casa do inimigo encostada na do monstro, toma o caminho A* do
monstro até o inimigo, percorre as casas do caminho enquanto o índice é menor que a distância, e guarda a última casa
sem lutador e diferente da casa do inimigo. Devolve essa casa, ou -1 quando não há caminho ou nenhuma casa livre (também
-1 quando a distância é menor que 1 ou a casa do inimigo está encostada). Como o caminho do jogo inclui a casa do próprio
monstro (que tem o monstro, e por isso não conta), a conta vale só para as casas do caminho que vêm depois da primeira,
até a distância-ésima.

**Nosso (antes desta volta):** o teletransporte não entrava na lista de ataque da IA 2 e da IA 3.

**Como fica:** para cada inimigo e cada feitiço do tipo 0 com exatamente um efeito 4, com o caminho até o inimigo maior que o
PM atual:

1. `tp_cell` calcula a casa como o jogo (regra de casa máxima para teletransporte): as primeiras `maxPO - 1` casas do
   caminho (sem contar a do monstro), a última livre e diferente da do inimigo; sem casa, o item não entra;
2. `monster_may_launch` na casa, e `may_cast_at` na casa (o alcance e a visão da §62 também valem aqui: a casa está a no
   máximo `maxPO` do monstro, mas o mínimo do alcance pode excluí-la; isto é nosso, para a lista e a execução baterem);
3. o item é `Ia1Item::TeleportCast` com a casa. Ele entra na lista de ataque no fim (`addLast`). A execução (`ia1_do`)
   testa de novo `may_cast_at` e lança na casa guardada. A repetição da fase 3 guarda o feitiço e a casa, como o ataque comum.

**Não muda:** o teletransporte da IA 1 (fora da lista da IA 2 e da IA 3 e fora da §29).

**Pendências desta volta:**
- O caminho A* do jogo trata os lutadores como obstáculos? Só se confirmou o uso; nosso caminho usa `occupied`, como o
  resto do módulo.
- Se o teletransporte cabe quando a casa está fora do alcance mínimo: o jogo não testa o alcance aqui; nós testamos, por
  consistência com a execução. Pendente de conferir no jogo.

## 62. Feitiço 67 e a reta do feitiço (mensagens 1173 e 1174), para a escolha do monstro (rodada 8, volta 3)

**Regra confirmada.** A checagem completa de lançamento (o lugar das checagens de lançamento no jogo) não está confirmada,
nem nesta volta (ver §41 e §43). O que temos da §43 é a ordem de recusa do personagem: reta (mensagem 1173), feitiço 67
sem visão da casa vizinha do lançador (mensagem 1174), visão (mensagem 1174), alcance (mensagem 1171). Essas checagens
valem para o personagem em `Fight::cast`, mas a escolha do monstro (`may_cast_at`) não as tinha: um monstro podia escolher
um feitiço de linha fora da reta, ou um feitiço 67 cuja visão a regra recusaria. Essa é a pendência 2 da §43 e a 1 da §43
para o 67.

**Como fica:** a checagem de reta e a do 67 viram uma única função (`direction_rules`), na mesma ordem. `Fight::cast` a usa
para o personagem (mesmas mensagens 1173 e 1174), e `may_cast_at` a usa para o monstro. A checagem do 67 só age quando o
alvo está numa das quatro diagonais (`sight::straight_direction`), como antes: sem reta, a direção "do alvo" não está
definida para nós, e não inventamos.

**Pendências desta volta:**
- Direção do 67 fora da reta: o jogo usa a direção entre duas casas, que não foi confirmada. Sem ela, o 67 fora da reta não
  é checado nem para o personagem nem para o monstro.
- A mensagem 1174 só é checada quando a casa vizinha existe no mapa; a vizinha fora do mapa não é tratada à parte.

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
testes). Pendências: a regra de reta e a direção do 67 fora da reta, não confirmadas; a checagem completa de lançamento e
"pode ser lançado" seguem não confirmadas (ver §41); a posição exata do caminho A* do jogo (§61).

### Adendo (rodada 8, volta 4): checagem completa de lançamento (§47) comparada com `may_cast_at`

Pedido da coordenação: conferir, ponto a ponto, a ordem da §47 com as checagens de lançamento do monstro. Resultado:

| passo da §47 | nosso | situação |
|---|---|---|
| 1-3 (sem luta, casa, feitiço nulo, vez) | sempre há casa e feitiço | igual para o monstro |
| 4 (efeito 400 e armadilha) | não há armadilha na luta | pendente: sem o dado de armadilha, a checagem é vazia |
| 5 (estados) | não temos | pendente (§47, bloqueio 2) |
| 6 (PA) | `monster_may_launch` | igual |
| 8 (linha) | `direction_rules`, mensagem 1173 | igual (a reta é a nossa, ver §60) |
| 9 (visão) | **diferença**: o jogo trata o 67 e a visão comum como ramos de um se/senão; o 67 só faz a checagem da casa vizinha | corrigido nesta volta |
| 10 (alcance) | `spell_range` | igual (`max.max(min)`) |
| 11-12 (recarga, por turno) | `on_cooldown`, `launches` | igual |
| 13 (kraken) | não temos | pendente |
| 14 (por alvo) | `monster_may_launch` com o lutador da casa | igual |

**Diferença corrigida (passo 9).** Antes, o feitiço 67 com o sinal de visão ligado fazia a visão comum (a da casa do
lançador até o alvo) além da checagem da vizinha. O jogo faz uma ou outra. Como o sinal de visão do 67 nos dados não foi
conferido, a regra fica assim: o sinal de visão do 67 é desligado ao ler o `feiticos-alvos`, e a checagem da vizinha
(`direction_rules`) é a única para ele. Efeito: um 67 com visão ligada passa quando a vizinha vê o alvo, mesmo que a casa do
meio entre o lançador e o alvo bloqueie a visão.

**Pendências deste adendo:** o efeito 400 (armadilha) e os estados (passo 5) e o kraken (passo 13) continuam fora,
porque a luta ainda não tem armadilhas nem estados; o passo 8 segue com a reta nossa (§60).

## 56. Ordem dos inimigos por PDV: a seleção é por vida, a saída segue a ordem do mapa (rodada c, volta 2)

Regra confirmada nesta volta. Fecha a dúvida da §21: o retorno é um mapa de hash, agora decidido pelo jogo.

**O que a regra faz, passo a passo:**
1. O conjunto de inimigos é um mapa de hash por id com os lutadores da luta que estão vivos, não estão ocultos, são
   diferentes de quem pede e são de outro time. Entram na ordem da lista de lutadores.
2. Seleção: repete enquanto há inimigos no mapa. Em cada passo percorre o mapa na ordem dele e troca o escolhido só quando
   acha PDV **estritamente** menor (`<`). Então, no empate de PDV, vale o primeiro que o mapa percorre. O escolhido vai
   para a lista de saída e sai do conjunto.
3. Devolve a lista de saída, um mapa de hash que recebeu os escolhidos **na ordem da seleção** (PDV crescente).

**O que o consumidor vê.** A intenção do nome é o PDV crescente, mas o retorno é um mapa de hash. Quem percorre a lista de
saída (o laço da regra de andar em volta e o da regra de andar ao lado, §21) recebe a ordem do próprio mapa: por balde,
e dentro de um balde pela ordem de entrada. O balde é `hash & (capacidade - 1)`, com `hash = h ^ (h >>> 16)` e `h` o id
como inteiro (`Integer.hashCode`). A capacidade começa em 16 e dobra quando o número de entradas passa de 75% dela (12
entradas cabem em 16; a 13ª leva a 32). Ids negativos (os monstros, `FIRST_MONSTER_ID = -2000`) entram no mesmo cálculo.

Conta com o id -2000 (balde 15 numa capacidade 16) e -2001 (balde 0): o consumidor vê -2001 antes de -2000, mesmo que o de
-2000 tenha PDV menor. Esta é a ordem observável do jogo, e não a do PDV.

**Nossa versão até aqui** (`Fight::foes_low_life_first`, marcado `dead_code`): ordena por (PDV, id). A intenção do nome
está certa para a seleção, mas a saída não é a do jogo; e o comentário dizia que o jogo usa "ordem por id", o que só vale
para o consumidor e não para a seleção.

**Decisão desta volta (regra do jogo, sem sorteio):** portar as duas partes. A seleção é por PDV, com o empate no primeiro
do mapa de entrada. A saída segue a ordem de balde do mapa de hash com a capacidade que a quantidade de entradas dá. A
conta é determinística e não tem escolha nossa além de ler o mapa na ordem de entrada da nossa lista de lutadores
(pendência 3 da §27: a ordem dos times no jogo não foi conferida; fica).

**Limites que ficam de fora desta volta:**
- Árvores de balde do mapa de hash (um balde com 8 ou mais entradas e capacidade 64 ou mais) não são simuladas. Com as
  nossas quantidades de lutadores não se chega lá; fica como pendência 2 (§58).
- O filtro de oculto não entra (nossa luta não tem ocultos, §57).
- Nenhum consumidor usa `foes_low_life_first` ainda: a regra de andar em volta não está portada. Então o efeito desta
  volta é só o do teste.

**Testes desta volta:** `hash_bucket_order` com os ids -2000 e -2001 (balde 15 e 0), com um caso de 13 entradas que leva a
capacidade 32; e `foes_low_life_first` na luta de teste com os dois monstros, PDV 10 e 30: a seleção põe o de PDV 10
primeiro, e a saída põe -2001 antes de -2000 (a ordem de balde).

## 57. Estado "oculto" como alvo da IA: pendente (rodada c, volta 3, sem código)

**Onde o jogo testa o oculto (regras de §27, §44 e §56).** O estado de oculto aparece em quatro filtros de alvo:
- buff: candidatos do buff são os aliados vivos e não escondidos (§27);
- ataque aleatório: candidatos do ataque são os aliados e os inimigos vivos e não escondidos (§27);
- inimigo de menor PDV: inimigos vivos, não escondidos, de outro time (§56);
- aliado e inimigo mais próximos (§44): vivos e não escondidos.

**Onde o jogo põe o estado.** Não confirmado. O efeito que liga e desliga o oculto não foi confirmado nesta rodada, e os
filtros acima só mostram o uso.

**O que temos.** Nossa luta não tem estado oculto: busca de "invisib" e "oculto" em `crates/retro-game` e no
`crates/game-server/src/fight/` não acha nada, e o comentário de `fight/` sobre o estado oculto já diz que ele não é
lido. Por isso os filtros de oculto do jogo não são portados: nenhum lutador nosso pode estar oculto, e o filtro vazio
seria uma regra nossa, sem efeito.

**Decisão desta volta.** Nada portado. Na regra do autor, o filtro só entra com o efeito que o põe (a fonte da mudança de
estado). Pendente: confirmar o efeito que liga o oculto no jogo, e só então decidir o estado e os filtros. A lista de alvos
da IA 1 (§55, §29) e a ordem por PDV (§56) já estão prontas para o filtro: quando o estado existir, o filtro entra nos
mesmos pontos.

## 58. Pendências desta rodada (c)

1. Sinal `friend` e alvo guardado: a chamada de seleção de IA na luta (uma por turno do monstro) não está confirmada. Hoje o
   estado dura o turno (§55); a conferência fecha a dúvida da pendência 6 de §27.
2. Árvores do mapa de hash (balde com 8 ou mais entradas, capacidade 64 ou mais): não simuladas em `hash_bucket_order`
   (§56). Não chega com as nossas quantidades de lutadores hoje.
3. Ordem dos times no jogo para o empate do inimigo de menor PDV e dos candidatos da IA 1 (§27, pendência 3): não
   conferida; a nossa ordem é a da lista de lutadores.
4. Estado oculto: o efeito que liga o oculto (§57).
5. A regra de andar em volta (§21): ainda não portada; é o primeiro consumidor de `foes_low_life_first`, e a ordem dele
   (§56) já está pronta.
6. Filtro da regra de ataque aleatório com alvo nulo: o jogo testa o primeiro lutador da célula, vivo ou morto (§55);
   nós testamos vivos. Sem efeito hoje.

## 59. Fechamento da rodada c (25/11/2026)

- Volta 1 (§55): sinal `friend` da IA 1 confirmado como já portado; comentário órfão retirado; teste novo.
- Volta 2 (§56): ordem dos inimigos por PDV: seleção por PDV e saída pela ordem de balde do mapa de hash do jogo
  (`hash_bucket_order`). Teste de `the_foes_come_lowest_life_first...` adaptado (ele afirmava a saída ordenada por PDV, que o
  jogo não dá).
- Volta 3 (§57): estado oculto pendente; sem código.
- Testes: 612 no `cargo test --workspace` depois do rebase da volta 1; 614 depois da volta 2 (dois testes novos:
  `java_map_order_walks...` e `the_low_life_helper...`). Um teste de `retro-game/tests/character_windows.rs` (troca) falhou
  uma vez sob carga e passou em três reexecuções seguidas; fora da nossa área, não mexido.

## 50. Buff de si e melhor feitiço para o alvo, em cima de `get_influence` (volta 1)

Regras relidas nesta volta. As duas dependem da checagem completa de lançamento (§47); no nosso código, a checagem
equivalente é `may_cast_at` (alcance, linha de visão, PA, espera, limite por turno e por alvo), que já existe e não foi
alterada aqui.

**o buff de si (ramo de monstro, o único portado).** Percorre as magias do monstro na ordem da lista. Só entra magia do
tipo 1 que pode ser lançada na casa do alvo agora. A influência é a de buff (`buff_influence`, com o sinal pelo time de
quem lança e do alvo). A comparação é estrita e começa em -1 500 000: uma influência negativa ainda pode ser escolhida, e
entre iguais fica a primeira. O ramo de coletor fica de fora (não temos coletor).

**o melhor feitiço para o alvo (ramo de dano).** Só tipo 0, que pode ser lançada na casa do alvo e tem influência de dano
diferente de zero. O laço externo e os dois internos são copiados como no jogo, com as variáveis `Infl1`, `Infl2` e
`usedPA` do mesmo jeito. Dois pontos copiados de propósito:
1. O retorno é sempre o feitiço do laço externo que mexeu no máximo (`ss = SS`), mesmo quando o melhor é uma soma com um
   segundo ou um terceiro. Com uma lista em que a soma de dois feitiços vence, o retorno pode ser o de menor influência
   isolada. É um comportamento do jogo, não um erro nosso a corrigir.
2. Os PA usados ficam como no jogo: `usedPA[1]` só recebe o custo do segundo quando a soma com ele vence.

**Diferenças e suposições, anotadas.**
- O PA do monstro no jogo é o PA do modelo. Usamos `max_ap` do lutador (o PA do modelo na criação). Não conferi se os dois
  valores são sempre iguais; é suposição.
- `launch` do jogo é a célula de conjuração (-1 quer dizer a própria casa). Neste porte, o alvo é sempre dado pela casa
  dele: a checagem de alcance e de linha usa a casa do alvo, como o jogo faz com a célula do alvo. Para o ramo de buff, o
  jogo também confere a casa do alvo com `-1`; a conjuração em si sai da casa do monstro. Igual no alcance; a diferença
  fica só no que o `may_cast_at` vê como conjuração.
- Nenhum chamador de produção ainda: o primeiro é o monstro da IA 100 (§45), que está bloqueado pela regra de inimigo ao redor (§51).
  Por isso as duas funções novas têm `#[allow(dead_code)]` com o motivo, e `get_influence` também, porque só é alcançada
  por o melhor feitiço para o alvo.

**Testes planejados (nesta volta).** `get_influence` nos cinco ramos e no caso sem jet; `get_buff_spell` com a escolha pela
maior influência, a escolha de uma influência negativa quando é a única, e a magia sem PA que é pulada;
`best_spell_for_target` com um feitiço só, com a soma de dois, e a regra de retorno do laço externo (§50, ponto 1).

## 65. Buff do monstro da IA 102 pela regra do jogo: escolha sem filtros nossos (rodada i, volta 1)

**Regras relidas nesta volta:** o monstro da IA 102 inteiro, a regra do melhor buff, a regra de lançamento do monstro e o trecho
final da checagem de lançamento (PA, cooldown, limite por turno e por alvo). O nome da função que contém esse trecho não
foi confirmado, então não é a regra de lançar inteira.

**Regra do jogo, fase 0 (buff).**
- Melhor buff para o aliado: percorre **todos** os feitiços do monstro, sem filtro de PA, de alcance nem de buff já no
  aliado. Guarda o de maior influência entre os de tipo 1, com início em -1500000 (estrito: vence o primeiro). Se nenhum é
  de tipo 1, devolve nulo.
- Depois: a regra de lançar com a célula do aliado. Se falso (inclusive quando o feitiço é nulo), a fase não faz nada neste
  passo. **Não há tentativa com outro buff**: o jogo não cai no segundo melhor.
- Se passa: anda até poder lançar (§17). Se andou, `count = 4`, `flag = -1`. Se não andou, lança no aliado e, com resultado
  0, espera. Em qualquer caso a fase soma 1 depois do passo.

**Nosso, antes desta volta.** `ia102_buff` filtrava antes de escolher: PA do buff, aliado que já carrega o feitiço e
alcance (`monster_may_launch`). Assim o monstro da IA 102 trocava para um buff mais fraco quando o melhor não cabia, e deixava de
buffar um aliado que já tinha o melhor buff. Nenhum desses filtros existe no jogo no ponto da escolha.

**O que muda nesta volta.**
- `ia102_buff` passa a escolher pela regra do melhor buff: entre os feitiços de tipo 1 do monstro, o de maior influência,
  sem PA, sem buff já no aliado e sem alcance. Só a influência (com o mesmo time ou não) decide.
- O passo continua pelas checagens de lançamento que já existem (`move_to_cast` e `reaches_from`, que pedem PA e
  alcance). Quando o melhor buff não cabe, o passo termina sem lançar nada e sem trocar de buff. Isso é a regra do jogo acima.
- O "aliado já carrega o buff" sai da escolha. O jogo não o confere no monstro da IA 102 nem na escolha do melhor buff.

**Conferido de novo.** A mesma máquina de estados e a mesma checagem de lançamento antes de andar; o início em -1500000 e
a falta de filtros são iguais. Nada difere do que foi portado aqui.

**Pendências (não portadas).**
1. A regra de lançar (o nome e o corpo completos) não está confirmada por inteiro. Nosso teste continua sendo a PA e o
   alcance. O jogo também confere cooldown e limite de lançamentos por turno e por alvo. Esses limites ficam fora até a
   confirmação.
2. A checagem de lançamento da luta (o que ela confere antes de lançar, inclusive se um buff repetido é recusado pelo
   próprio lançamento) não está confirmada. Se o jogo recusar o buff repetido ali, o monstro da IA 102 não repete o buff por isso; se
   não recusar, ele repete o buff a cada turno. Nesta volta o nosso segue sem o filtro e não fica sabido qual dos dois acontece.
3. Alcance sem linha de visão (marca "range without line of sight", §40, antiga 2700): o jogo confere a visão no lançamento
   de monstro, e o nosso `reach_ok` não confere. Não mudou nesta volta, porque depende da checagem de lançamento da luta
   (pendência 2).

**Testes.**
- `the_ia102_buffs_its_ally_with_the_best_influence_not_the_first_buff` (§38): segue verde, com a mesma escolha.
- Novo: o melhor buff sem PA não é trocado por um mais fraco que cabe; o monstro da IA 102 não lança nada nesse passo.
- Novo: o aliado que já carrega o melhor buff ainda recebe a escolha (a regra do jogo); o teste de luta
  `a_ia102_buffs_its_hurt_ally...` segue verde.

## 51. Inimigo ao redor: regra não confirmada, sem código (volta 2)

A regra aparece na leitura do monstro da IA 100: a regra de inimigo ao redor de uma casa, com a flag de invocações. A chamada é de
caminhos, então o lugar esperado é o arquivo de caminhos. Lugares procurados:
- Arquivo de caminhos: nenhuma declaração com esse nome nas janelas lidas nas rodadas 6 e 7 (quase todo o arquivo, §43 e a
  nota da rodada 6, volta 4). Nesta volta foram lidas as lacunas que a nota registrava. Nenhuma tem a função. Ficam sem
  leitura algumas linhas soltas, que a nota da rodada 6 já dizia serem poucas.
- Arquivo de funções de IA: fora do índice (§12) e fora da regra de buff de si e do melhor feitiço para o alvo (§50).
- Arquivo de fórmulas: lidas só as linhas 71-143 (§48).
- Arquivo de luta: não varrido para este nome.

**Parada deste item (regra da fila, item 2).** Sem o nome no arquivo de caminhos, não há porte. Ficam bloqueados por ele: a
regra de andar em volta (§21), a fase 0 do monstro da IA 100, e a regra "outro inimigo ao redor" das fases 1-3 (com a flag de
invocações desligada). Pendência: achar a declaração em outro lugar (ou confirmar que ela não existe) antes de portar qualquer coisa.

## 52. Armadilhas e glifos: pendências para o porte (volta 3, sem código)

Objetivo da fila: colocar uma armadilha e disparar quando um lutador entra na zona, com os pacotes da §43. Não portado,
porque faltam estes pontos, e nenhum é possível fechar com o que temos:
1. **Efeito de colocação.** O efeito que põe a armadilha, pela checagem de lançar (§47, passo 4), é o 400. O `spells.rs` não
   trata o 400 (não há constante nem ramo para ele; o tipo 5 de feitiço só aparece num comentário). Pela regra "só efeito
   que o `spells.rs` já lê", não entra. Pendente: confirmar o id 400 no jogo (campos do efeito).
2. **Cor da armadilha.** A cor vem de uma tabela do servidor (§43), que não está no nosso dado. Pendente.
3. **Geometria da zona.** O disparo soma vizinhos nas direções `b`, `d`, `f`, `h` (§43). A correspondência com as nossas
   direções de célula não está conferida. Pendente.
4. **Ponto de disparo.** O gatilho fica depois de cada passo de movimento (§43, pendência 5), e esse ponto não foi confirmado.
   Sem ele não há gatilho para ligar.
5. **Glifo.** A regra do glifo está confirmada só em parte (§43); a regra de disparo com os feitiços 1072 e 1073 não foi confirmada.
6. **Lançador clone.** O efeito da armadilha é aplicado com um clone do lançador na casa da armadilha (§43), e isso depende
   da aplicação de efeito em luta, que não está portada.

Não há código de armadilha nesta rodada. Os pacotes `999` (`GDZ+`, `GDZ-`, `GDC`) e `307` ficam para a volta em que os
pontos 1 a 4 forem fechados.

## 53. monstro da IA 100 (IA 100): estado nesta etapa (sem código novo)

- Portado nesta rodada: a regra de buff de si (fase -1) e a do melhor feitiço para o alvo (fases 1 a 3), em §50, com
  `#[allow(dead_code)]` porque ainda não há chamador de produção.
- Bloqueado: fase 0 e fases 1 a 3 pela regra de inimigo ao redor (§51); andar para longe (não portado); limite de
  lançamentos por alvo (campo do feitiço: o jogo o usa para escolher o alvo da lista, §45, e o nosso `per_target` é só
  candidato, não confirmado); e a checagem completa de lançamento sem estados e sem krakens (§47).
- Sem o monstro da IA 100, a regra de buff de si e a do melhor feitiço para o alvo continuam sem chamador; a fase -1 e as fases 1 a 3
  só entram quando a fase 0 e o alvo do monstro da IA 100 existirem.

## 54. Fechamento da etapa (volta 4, parada)

Voltas desta rodada: volta 1 (§50, código e testes, em main); volta 2 (§51, regra não confirmada, sem código); volta 3
(§52, pendências de armadilha, sem código). A fila foi feita até o ponto em que cada item tem bloqueio fechado e registrado.
Parada por bloqueio, não por tempo: a próxima volta de código depende da regra de inimigo ao redor (§51) ou dos pontos de
§52 que estão em aberto. Os dois itens da fila que dependiam deles (monstro da IA 100 e armadilhas) não têm porte possível hoje.

## 66. Direção entre duas casas e borda: regra do jogo (rodada i, volta 2)

**Conferido nesta volta.** Onde a conferência difere da leitura anterior, vale a conferência. Os números de linha abaixo
não são citados: a regra é descrita em palavras nossas.
- Caminho de células: casa vizinha na direção, direção entre duas casas, direção oposta, empurrão nas duas variantes,
  reta entre duas casas e direção entre células.
- Projeção ortogonal: borda e coordenadas.

**Regra do jogo: letras e deslocamentos.** A casa vizinha manda, em luta, as letras `a` a `h` para `+1`, `+w`, `+2w-1`,
`+w-1`, `-1`, `-w`, `-(2w-1)`, `-w+1`. Em luta, `a`, `c`, `e` e `g` (as retas) dão -1. Isso é a mesma tabela de
`Grid::neighbor` com os índices 0 a 7. Conferido com as coordenadas de `Grid::x` e `Grid::y`: `b`, `d`, `f`, `h` são as
diagonais de índice 1, 3, 5 e 7 nosso.

**Regra do jogo: direção entre duas casas.** Em luta, tenta `b`, `d`, `f`, `h`, nessa ordem; em cada uma anda até 65 casas
a partir de `c1` e devolve a primeira direção cuja reta passa por `c2`. Se nenhuma reta passa por `c2`, devolve 0. Ou
seja: é a reta diagonal que contém o alvo, não "a diagonal mais próxima". Fora dessas retas não há direção.

**Regra do jogo: empurrão (variante de 5 argumentos).** A direção é a direção entre duas casas (origem, alvo); no puxão a
direção é a oposta. Com direção 0, a casa vizinha dá -1, que não é andável, então o alvo não anda e a função devolve um
valor negativo. O alvo fora de uma reta diagonal, portanto, não é empurrado.

**Borda.** A regra de borda (projeção ortogonal) calcula `y = (c % t) % w - c / t` (com `t = 2w-1`), `x = (c + y(w-1)) / w`,
e testa `x-y == 0`, `x+y == 2(w-1)`, `x-y == 2(h-1)` e `x+y == 0`. Nosso `Grid::on_edge` faz a mesma conta, com o mesmo
`y`. Conferido: a borda é a mesma. Nada a mudar na borda.

**Nosso, antes desta volta.** `diagonal_towards` (`fight/`) pegava a diagonal cujo passo mais segue o vetor entre origem
e alvo, e sempre devolvia uma. Assim empurrava (e puxava) um alvo que não está numa reta diagonal da origem, que o jogo não
move. Esta é a dúvida 1 da §43, agora respondida pela conferência.

**O que muda nesta volta.**
- `Fight::displace_target` (empurrão e puxão, efeitos 5 e 6) usa `sight::straight_direction` (crate `retro-game`), que é a
  mesma regra de direção entre duas casas para a luta: as diagonais `1, 3, 5, 7` nessa ordem, 65 passos. Sem reta, nada se
  move e nada é mandado.
- `diagonal_towards` sai (só tinha esse chamador).

**Fora desta volta (pendências).**
1. A direção entre células é outra função: dá sempre uma das quatro letras pelo maior eixo entre as coordenadas. Não tem
   chamador no empurrão. Não foi portada; onde o jogo a usa (não confirmado nesta volta) fica por confirmar.
2. A reta entre duas casas usa a direção entre duas casas e anda até `max` casas. O nosso equivalente é
   `sight::straight_direction` mais a distância; a comparação de `max` não foi conferida nesta volta.
3. As funções de `Function` que chamam a direção entre duas casas usam a mesma regra; nenhuma está portada, então nada muda neles.

**Testes.**
- Unitários (`sight.rs`, crate `retro-game`): `straight_direction` acha cada uma das quatro diagonais a três casas;
  uma casa fora das retas (dois passos em diagonais diferentes) dá nenhuma direção; a mesma casa dá nenhuma.
- De luta: o empurrão de um alvo fora da reta da origem não move o alvo e não manda `GA;5`. Os testes de empurrão e puxão
  já existentes (diagonal) seguem verdes.

## 67. Ganho de PM "no turno" só para o lançador (rodada i, volta 3)

**Regra confirmada nesta volta.** `setCurPm` soma ao PM da luta; `canPlay` é um campo do lutador, ligado no início da vez e
desligado no fim. Os efeitos de PM são: o ganho do próprio lançador no ato, o efeito 115 e os demais ganhos de PM, e o
efeito 233, num switch de efeitos especiais.

**Regra do jogo.**
- Ganho de PM com buff (efeitos 115, 128 e o total do lançador): só sobe o PM do turno se `target == caster` e `canPlay`.
  Quem não é o lançador só recebe o buff, e o PM sobe no próximo turno.
- Efeito 233: adiciona o buff de 128 ao alvo e chama `setCurPm(1)` no alvo **sem** a checagem de `canPlay` e sem
  `target == caster`. É uma exceção da regra acima, no jogo. Não está portado (não há ramo 233 em `fight/`).

**Nosso.** `Fight::gain_mp` (`fight/`) sobe o PM do lançador no ato se `target == caster` e `is_active(caster)`. Nosso
`is_active` é "é a vez dele na ordem", e o jogo usa o campo `canPlay`; para o lançador que lança na sua vez, os dois dão o
mesmo. A morte do lançador no meio do turno não aparece no teste de `is_active` (nosso); ele não lança morto, então o caso
não ocorre pelo fluxo. Conclusão: o marcador "só para o lançador" é a regra do jogo para 128 e 115, e o nosso já a segue.
Nada muda no código de produção.

**Pendências.**
1. Efeito 233: fica fora (não portado). Quando for portado, a exceção (sem checagem de `canPlay` nem de `caster`) precisa
   entrar com o teste próprio.
2. `canPlay` do jogo é um campo (ligado no início e desligado no fim da vez); o nosso é a ordem da luta. Não há caso
   conhecido em que difiram para o lançador; não foi conferido o fim de vez de quem morre.

**Testes.**
- `an_mp_gain_on_oneself_is_a_buff_and_raises_the_mp_of_the_turn_at_once` (já existia, segue verde).
- Novo: o ganho de PM dado a um aliado (`target != caster`) não sobe o PM do aliado no ato; ele só ganha o buff.

## 75. Regra de inimigo ao redor portada, e confirmada (volta 1)

**Achado.** A regra está na parte de caminhos da conferência, num trecho que as leituras anteriores não cobriram. A §51
dizia que ela não existia no arquivo; isso estava errado. A pendência da §51 e da §43 fica fechada por esta volta.

**O que o jogo faz, em palavras nossas.** Olha só as quatro direções `b`, `d`, `f` e `h`, nessa ordem. Em cada uma pega o
vizinho da casa; se o vizinho existe e tem um lutador (o primeiro da casa), guarda esse lutador quando ele é do mesmo
combate, não está oculto e é de time diferente do lutador da vez. Com a flag de nulo ligada, devolve nulo quando a lista
está vazia ou quando tem quatro inimigos; sem a flag, devolve a lista (que pode ser vazia). Mapa nulo devolve lista vazia.

**Mapeamento para o nosso código.** As direções `b`, `d`, `f`, `h` são os índices 1, 3, 5 e 7 de `Grid::neighbor` (`+w`,
`+w-1`, `-w`, `-w+1`), a mesma aritmética da casa vizinha. A flag `fight` da chamada é `false`, mas só essas quatro letras
são usadas, e elas não dependem dela. Nosso: uma casa tem no máximo um lutador vivo; por isso o "primeiro lutador da casa"
é o único lutador vivo naquela casa. Não há lutador oculto no nosso combate, então esse filtro não entra. O time é o do
monstro que joga.

**Porte.** `enemy_fighter_around(grid, cell, team, return_null) -> Option<Vec<i64>>` em `fight/`, com os testes da volta.
A função é só de leitura, sem sorteio.

**Pendências desta peça:** nenhuma no lado de dados. A ordem da lista (b, d, f, h) importa para a escolha aleatória da §77
(o alvo sorteado entre os inimigos restantes), e por isso fica fixa.

## 76. Regra de andar em volta portada (volta 1)

Regra conferida nesta volta. Chamador: fase 0 do monstro da IA 100 (§77).

**Ordem do jogo.**
1. Sem luta, sem `F`, sem `T`, sem mapa ou sem casa: não faz nada. PM de `F` zero ou menos: não faz nada.
2. Se `F` já está ao lado de `T` (regra de ao lado): não faz nada.
3. Pede a casa livre ao lado de `T` mais perto de `F` (regra de célula ao redor, versão GA, §43).
4. Se essa busca dá -1, percorre os inimigos de `F` pela lista de menor vida (regra de menor PDV, §56) e usa a primeira casa
   que a busca achar ao lado do inimigo. Fica a primeira que dá certo.
5. Caminho mais curto de `F` até essa casa (caminho A*). Sem caminho, ou caminho vazio, não faz nada.
6. Anda pelos primeiros `PM de F` passos do caminho; nunca para antes do fim do PM, mesmo que chegue ao lado de `T`.
7. Manda o movimento. Se o combate recusa, devolve 0. Senão devolve `passos * 500`, que é o tempo de espera.

**Pontos de cópia e diferenças.**
- A regra de ao lado do jogo só olha os deslocamentos de ±(w-1) e ±w, ou seja, as quatro direções diagonais de tela. Nosso:
  `is_next_to` olha os vizinhos `1, 3, 5, 7` do `Grid`. Mesmo conjunto.
- O tempo devolvido (`passos * 500`) não entra no porte: a IA nossa não tem atraso entre passos, como a IA 102 (§18). O
  monstro da IA 100 ignora o valor de qualquer modo (sempre põe 1500 depois da chamada). Nosso devolve só se andou.
- O caminho A* do jogo trata lutadores vivos como obstáculos nos passos, exceto a casa de destino. Nosso `find_path` com
  `occupied` = todos os vivos, menos quem anda, dá o mesmo caminho. Pendência: o jogo troca a casa de destino quando ela
  não tem casa livre em volta (casas livres ao redor vazias), e esse desvio não foi portado. Fica pendente: não medimos com
  que frequência a casa de destino cai nesse caso.

**Testes desta volta:** a casa de destino é a primeira que a busca acha; sem casa livre em volta de `T`, cai no inimigo de
menor vida; anda só o PM; não anda quando está ao lado de `T`, sem PM ou sem caminho.

## 70. Teletransporte sem o mínimo do alcance, e a casa de conferência (rodada k, volta 1)

**Conferência.** Nesta volta a regra foi conferida numa cópia aberta; onde ela difere da leitura anterior, vale a cópia.
Conferidas: a regra de casa máxima para teletransporte, o construtor e a montagem da IA de ataque, e a regra de caminho A*.

**Diferenças encontradas e portadas.**
1. O caminho A* do jogo **não inclui a casa do monstro** (a busca para antes do início). Por isso o laço olha as primeiras
   `dist` casas depois da do monstro. Nosso `tp_cell` olhava `dist - 1` (suposição da leitura antiga, que contava a casa
   do monstro); agora olha `dist`.
2. A condição de caminho: no construtor (feitiço de efeito 6) e na montagem (teletransporte), o jogo compara o tamanho do
   caminho menos 1 com o PM. Nosso `path_steps` é o tamanho do caminho sem a casa inicial, por isso o teste passa a ser
   `passos - 1 > PM`. Antes era `passos > PM`, uma casa a mais de alcance.
3. Na escolha da casa, o jogo pula a casa com lutador e a casa cujo número é igual ao id do lutador alvo (comparação do id
   do alvo com o número da casa, que ela faz entre tipos diferentes). Portamos as duas, como estão.

**Como fica.** O mínimo do alcance sai da escolha e da execução do teletransporte. A função `teleport_may_cast_at` testa,
na casa de destino: (a) a distância do monstro até a casa no máximo o alcance do nível (`spell_range`, lado máximo);
(b) a visão da casa do monstro, só quando o nível pede visão; (c) `direction_rules` (reta e feitiço 67, §62);
(d) `monster_may_launch` (PA, espera, por turno e por alvo; a regra de lançar da §60). Os itens (b) e (c) ficam porque são
checagens de lançamento nossas (§47, passos 8 e 9; §43) que o jogo não testa no ramo de teletransporte: pendência da §73.
`ia2_reach_items` (ramo de teletransporte e de linha) e `ia1_do` (item `TeleportCast`) usam as regras novas.

**Testes que mudaram.** Nenhum teste nosso afirmava a exclusão pelo mínimo nem a casa antiga de `dist - 1`; nenhum foi
adaptado. Entram três testes novos (§72).

## 71. Direção entre duas casas: regra do jogo (rodada k, volta 2)

**Achado.** A regra de direção entre duas casas está confirmada na conferência: ela testa as direções `b`, `d`, `f`, `h`,
nessa ordem, andando até 65 passos em cada uma (`i <= 64`), e devolve a primeira que chega à segunda casa; 0 quando nenhuma
chega. A checagem completa de lançamento usa essa direção para o feitiço 67, e a checagem de reta com os parâmetros `'z'`
e 70 (com `'z'` = as quatro diagonais) é a do feitiço de linha.

**Equivalência com o nosso.** `sight::straight_direction` (crate `retro-game`) já faz essa busca: as direções 1, 3, 5, 7
(= `b`, `d`, `f`, `h` do jogo), na mesma ordem, até 65 passos. Por isso `direction_rules` já era o port da regra de direção
entre duas casas para casas na diagonal; nenhum código novo foi necessário nesta volta. O limite de 70 da checagem de reta
não muda o resultado: o mapa é menor que 70 passos em qualquer diagonal.

**Pendência que sobra da §62.** Com a direção 0 (alvo fora das diagonais), o jogo checa a linha de visão a partir de uma
casa vizinha inexistente (-1). O resultado depende de como o jogo trata a casa -1 (aritmética de coordenadas com valor
negativo, 300 passos). Não replicamos isso sem inventar, por isso o feitiço 67 fora da diagonal continua sem checagem (§73).

## 72. Testes desta volta (rodada k, volta 1 e 2)

- `a_teleport_with_a_minimum_range_is_listed_on_its_landing_cell`: mínimo 3, máximo 4, monstro a três casas com PM 0; a
  casa de destino (a duas casas do monstro, abaixo do mínimo) entra na lista e é executada.
- `the_teleport_landing_is_the_last_free_cell_among_the_first_reach_cells`: alcance 2, monstro a três casas; a casa de
  destino é a encostada no herói (a última livre das duas primeiras do caminho), não a primeira.
- `a_line_spell_is_not_listed_when_the_monster_can_walk_next_to_the_foe`: caminho de dois passos com PM 1; `passos - 1`
  é 1, não acima do PM, e o feitiço de linha não entra (antes entrava).

## 73. Pendências desta rodada (k)

- Feitiço 67 com alvo fora das diagonais: depende da linha de visão com a casa -1 (§71). Fica sem checagem.
- No ramo de teletransporte, o jogo não testa visão nem direção (§70, itens 'a' e 'b' das regras). Mantivemos as duas como
  checagens nossas; decidir na próxima leitura da checagem completa de lançamento.
- O jogo chama a regra de lançar mesmo quando a casa máxima para teletransporte devolve -1 (casa nula). Nós não lançamos
  nesse caso (o item não entra); o jogo não está claro sobre o efeito.
- Se a busca do primeiro lutador conta lutador morto, nosso `life > 0` diverge. Não conferido.
- O caminho A* do jogo trata lutadores como obstáculos com o teste de ocupação do caminho; o nosso usa `occupied`. Não
  conferido nos detalhes.

## 74. Estado ao fim da rodada k

Feito: §70 (regra do teletransporte sem mínimo; casa e condição de caminho portadas da conferência; código e testes).
§71 conferido: a direção entre duas casas é a `straight_direction`, sem código novo. Pendências da §73.

## 77. monstro da IA 100 (IA 100) portado (volta 2)

Regra conferida nesta volta. A ordem é a da §45. Este texto anota só o que mudou e o que a conferência mostrou diferente.

**Estado por turno (diferença da §45, que não dizia).** A seleção de IA cria a IA do monstro da IA 100 com contagem 4 a cada turno da
criatura. Então `flag`, alvo e contagem começam do zero em todo turno: `flag` 0 (ou -1 no modelo 1108), alvo nulo, contagem 4.
Não há estado guardado entre turnos, diferente do monstro da IA 102 (§18). No porte, o estado é local ao turno.

**Ordem do porte (cada passo do jogo, uma vez):**
1. `friend` = aliado mais próximo (regra da §44, `nearest_friend`); `enemy` = inimigo mais próximo com invocações (`nearest_foe`).
2. Sem alvo: `friend` não nulo e um sorteio 1 em 3 dá 1 → alvo é `friend`; senão alvo é `enemy`. O sorteio só acontece se
   `friend` existe (curto-circuito, como no jogo).
3. Sem alvo depois disso: regra de andar para longe (`far_from_foes`) e nada mais. Não entra no `flag++` (o jogo só soma `flag` no
   ramo com alvo). O teste de PA e PM roda mesmo assim.
4. Com alvo, pelo `flag`:
   - `-1`: regra de buff de si (`get_buff_spell`). Se achou, lança na própria casa.
   - `0`: se a regra de inimigo ao redor acha inimigo (um a três, não quatro, §75), andar em volta (§76). Senão andar ao lado.
     Se não andou, e `friend` existe e a distância por diagonal até ele passa de 1, o alvo vira `enemy`, a contagem vai a 4 e o
     `flag` a -1. Ver o ponto 3 abaixo sobre a distância.
   - `1`, `2`, `3`: a regra do melhor feitiço para o alvo (`best_spell_for_target`, com a casa do alvo). Se achou e o lançamento
     deu certo: se o limite por alvo é 1, lista os inimigos ao redor (versão sem invocações), tira o alvo atual da lista e sorteia
     um dos que sobram (uniforme); se a lista está vazia, o alvo vira `friend` quando era `enemy`, e nos outros casos vira
     `friend` (ver o ponto 4). Contagem 4, `flag` -1, sem zerar o alvo. Se o limite não é 1: contagem 4, `flag` -1, alvo nulo.
     Se não achou ou não lançou: andar ao lado; se andou, segue; senão para.
5. `flag++` (só depois do ramo com alvo).
6. PA e PM zerados: para.
7. A regra de descontar a contagem (§44): a contagem cai a cada passo, e a IA para quando ela chega a 0 ou quando para.

**Diferenças em relação à §45, anotadas:**
1. O `flag` 4 (estado sem fase, §45 ponto 1) é só o efeito do `flag++` sem fase; no porte o `flag` nunca passa de 4 num
   turno, porque a contagem já acaba. Nenhuma correção.
2. A regra de inimigo ao redor da fase 0 devolve nulo também com **quatro** inimigos ao redor. Com quatro, a fase 0 não
   anda em volta; cai em andar ao lado. A §45 não tinha esse caso.
3. A distância da fase 0 é a distância entre duas casas pela regra do jogo, não a de Manhattan (§44). Conferido: anda pelas
   direções 2, 4, 6 e 8 (no sentido das diagonais, em código: `b`, `d`, `f`, `h`) e conta os passos até chegar à outra casa;
   devolve **0** quando a outra casa não está numa dessas diagonais. Então a troca para `enemy` só acontece quando o `friend`
   está numa diagonal da casa do monstro da IA 100, a mais de um passo. Nosso: `diagonal_steps`, com os mesmos vizinhos de
   `Grid::neighbor` (1, 3, 5, 7).
4. Troca de alvo quando a lista está vazia: o jogo faz `target == friend ? enemy : friend`. §45 dizia "senão enemy", que dá o
   mesmo resultado para alvo igual a `friend` ou a `enemy`. Diferença só quando o alvo é um sorteado da lista (nem `friend`
   nem `enemy`): o jogo dá `friend`; §45 dava `enemy`. Porte: copia a expressão do jogo.
5. Caso `-1`: o jogo usa a checagem de lançar da luta (não a de feitiço). A nossa é `may_cast_at` (alcance, linha, PA, espera,
   limites), a mesma que a IA 1 e o monstro da IA 102 usam. Para a própria casa a diferença é só a checagem de PA, que `may_cast_at` já faz.
6. Andar em volta na fase 0: o retorno não é usado no fluxo; o tempo é 1500 mesmo se não andou. Nosso: o retorno não muda o fluxo.
7. `flag++` fica dentro do ramo com alvo; o teste de PA e PM fica fora (e vale para o ramo sem alvo também).
8. A busca de lutadores em linha, a de lançamento e a de feitiço seguem o mesmo caminho de §45 (a função de feitiço só acha a
   magia e chama a da luta). Nosso: `try_cast_at` chama `launch_at`, que já tem a falha (`GA302`) e o crítico.
9. O teste de lista não nula na fase 1 a 3 nunca é falso (com a flag de nulo desligada o jogo nunca devolve nulo, §75).
   Sem porte.

**Não portado nesta volta (pendências):**
- Modelo 1108 (`Ia100fu lanceiro`): o jogo começa com `flag = -1`. Nosso `Fighter` não guarda o modelo da criatura; a IA
  chega só pelo número. Pendente: guardar o modelo no lutador (fora da área desta volta: ator e invocação).
- Sorteio "uniforme" da escolha entre os inimigos da lista: nosso usa `roll(seed, k) % n`, um índice com viés mínimo em
  listas pequenas. O jogo usa o sorteio aleatório dele. Não é o mesmo número, mas a mesma distribuição de escolha; fica anotado.
- Limite por alvo (ver §78).

**Testes desta volta.** Quatro de luta: o monstro da IA 100 ao lado do alvo lança sem andar e encerra com o PA gasto (fase 0 que não
anda, depois fase 1 que lança); o monstro da IA 100 a três casas anda dois passos com o PM e então lança; com limite de um lançamento
por alvo ele passa para o outro inimigo ao redor (os dois são atingidos); sem o limite, o segundo lançamento volta para o
inimigo mais perto (o outro não é atingido). Um teste de `diagonal_steps` (alinhado, fora das diagonais, mesma casa). O
caminho da fase 0 com quatro inimigos e o sorteio 1 em 3 do aliado não têm teste de luta: o sorteio é coberto só pelo
código. Ajuste do porte à fixture: a tabela do monstro da IA 100 leva dado de jet (`1d1+0`), senão a influência seria 0 e a fase 1 não
escolheria magia (a fixture antiga, sem dado, é de outros testes e não muda).

## 78. Limite de lançamentos por alvo (volta 2)

- Regra do jogo: o limite de lançamentos no mesmo alvo é o campo de estatísticas que guarda o máximo por alvo (14ª coluna da
  linha de estatísticas do feitiço). Zero quer dizer sem limite.
- Nosso: `per_target` (`spells.rs`), lido do 8º campo da linha de alcance e alvo (a ordem é a mesma: por turno, por alvo,
  espera). Zero quer dizer sem limite, igual ao jogo.
- Mapeamento confirmado pelo significado. **A posição da coluna no arquivo cru não foi conferida**: o arquivo de dados gerado
  não está no repositório, então a posição fica como suposição.
- Uso do monstro da IA 100: só a comparação com 1 (§77, ponto 4 do passo 4). Os outros limites já são usados pelo `monster_may_launch`.

## 79. monstro da IA 107 (IA 107): regra conhecida, sem código; pendências (volta 3)

Não foi portado: o que ele precisa não existe no nosso lado, e a regra manda deixar de fora o que não tem dado.

**Ordem do jogo.** Com o alvo carregado (campo de quem segura não nulo), lança o feitiço 1675 em si mesmo; se lançou, tempo
2500. Sem carga: procura, com a busca de lutadores em linha para o feitiço 1674, os lutadores de outro time (ou com estado de
alma) que não estão ao lado do barril, estão na mesma linha reta (distância 666) e que a checagem completa de lançamento aceita
com o 1674. Tira os que já estão na lista do próprio barril. Se sobra algum, lança o 1674 no primeiro e o guarda na lista. A
contagem cai a cada passo (quatro).

**Bloqueios (um por item):**
1. Efeito "segurar" (carregar): não existe no nosso servidor. Não há campo de quem segura, nem o estado de carregamento. Sem ele,
   o ramo com carga não tem o que testar.
2. Feitiços 1674 e 1675: não estão nos dados do repositório (busca em `crates/` e nos `.txt` não acha).
3. Estado de alma: não temos estados (também pendente nas §47 e §52).
4. Regra de reta do barril e a direção entre duas casas (modo de combate): não conferidas nesta volta; nossa linha de vista
   existe em `retro-game/src/sight.rs`, mas a regra de linha reta do barril não foi conferida.

**Porte futuro, quando 1 a 3 existirem:** a mesma forma do monstro da IA 100 (§77): contagem 4 por turno, estado por turno.

## 80. Fechamento da rodada (25/11/2026)

- Volta 1 (§75, §76): regra de inimigo ao redor portada; andar em volta portado.
- Volta 2 (§77, §78): monstro da IA 100 portado, com a regra de buff de si, a do melhor feitiço para o alvo e a influência ligadas, sem
  código morto.
- Volta 3 (§79): monstro da IA 107 pendente, sem código.

Pendências abertas ligadas a esta rodada (todas com a sua seção):
- Modelo 1108 (flag -1 no começo do monstro da IA 100): o lutador não guarda o modelo (§77).
- Estados e krakens na checagem completa de lançamento (§47), e estado de alma (§79).
- Efeito "segurar" e feitiços 1674 e 1675 (§79).
- Posição da coluna do limite por alvo no arquivo cru, não conferida (§78).
- Caminho A* que troca o destino sem casa livre em volta (§76).

## 81. IA do clone (efeito 180): `Blocker` (volta 1)

**Regra conferida.** A seleção de IA dá `Blocker` (contagem 4) a todo lutador sem modelo de criatura que seja clone, antes de
olhar o número de IA. Um clone não tem modelo de criatura (o modelo devolvido é nulo). A IA nasce a cada vez que o turno
começa, então a fase e a contagem zeram a cada turno. A cada passo:
- Acha o inimigo vivo mais perto, com invocações. Sem inimigo, o passo não muda a fase e só gasta a contagem.
- Com inimigo, na fase 0: se consegue andar até ficar ao lado dele, passa a fase para 1; senão, se consegue andar em volta
  dele (com resultado acima de 0), a contagem volta a 4 e a fase a -1. Se nenhum dos dois anda, a fase também avança para 1.
- Nas fases 1, 2 e 3 a IA tenta lançar um feitiço do modelo do monstro. Para o clone não há modelo, então a checagem de modelo
  nulo sai sem lançar nada. O clone nunca lança.
- Cada passo desconta 1 da contagem; com a contagem em 0 o turno acaba.

Na prática: o clone anda até o inimigo mais perto, ou anda em volta dele enquanto tiver PM e a contagem voltar a 4; sem ter o
que andar, gasta os 4 passos e termina o turno. Não lança nada.

**O que o porte faz.** O clone (o campo `clone` do lutador, criado por `clone_hero`) joga pelo `blocker_turn`, escolhido antes
do número de IA em `monster_turn`, como o jogo escolhe pela classe do lutador e não pelo número. A IA 0 de um monstro comum
continua sendo a IA em branco. Não há atraso de tempo (`time`): a nossa convenção, como nas outras IAs.

**Pendências desta volta.**
- O ramo em que o lutador não pode jogar (`canPlay()` falso) só põe `stop` e não encerra o turno pela própria IA. No porte o
  turno do clone sempre acaba no fim dos passos; não há caso de teste para esse ramo.
- A fase 4 ou mais (depois do `-1` mais os avanços) não tem caso: nada acontece. O porte copia isso.

## 82. `blocker_turn` portada e testes do clone (volta 1)

**Feito.** `blocker_turn` em `crates/game-server/src/fight/`, chamada por `monster_turn` antes do número de IA para todo
lutador `clone`. A fase e a contagem começam em 0 e 4 a cada turno. Sem inimigo vivo, o passo só gasta a contagem. Nas fases
1 a 3 nada acontece (o clone não tem modelo). Quando anda em volta do inimigo, a contagem volta a 4 e a fase vai a -1, como o
jogo faz.

**Testes (nível de luta).**
- `a_clone_walks_next_to_its_nearest_foe_and_never_casts`: o clone anda até ficar ao lado do monstro, mesmo com número de
  IA 1 (o número não importa para o clone), não gasta PA, não lança e termina o turno.
- `a_clone_with_no_move_points_stays_where_it_is_and_its_turn_ends`: sem PM máximo, não anda e o turno acaba.
  O PM volta ao máximo no início do turno, então o teste zera o máximo, não só o atual.

**Não coberto ainda.** O caminho "anda em volta do inimigo" (andar em volta) só tem teste de unidade (`move_autour_*`),
não de turno de clone. Pendência para uma próxima volta.

## 83. Limites de lançamento (espera, por turno, por alvo) (volta 2)

**Regra conferida.** A checagem completa de lançamento do clone confere, nesta ordem: estados inválidos e necessários, PA
(PA atual menor que o custo), espera, limite por turno e, se há célula, limite por alvo com o lutador da célula. Os monstros
lançam por outra função, que tem as mesmas três conferências de limite e acrescenta linha, visão, alcance, a checagem do
estado do Kraken e a exigência de que o lançador seja o lutador da vez.

**O que o jogo faz com os registros.**
- Espera: bloqueia se existe registro do feitiço com espera acima de 0.
- Limite por turno: conta os registros do feitiço do lançador, sem olhar o alvo. Limite por alvo: conta os registros cujo
  alvo é o lutador da célula, e devolve 0 quando a célula não tem lutador. Assim, numa célula vazia o limite por alvo não bloqueia.
- O registro guarda o alvo como o lutador da célula no momento do lançamento, e a espera do nível. Um lançamento com falha
  crítica não grava registro.

**Diferença de tempo para a §43.** A §43 diz que a contagem regressiva é feita no fim do turno do lutador, junto com os efeitos
de fim de turno. No jogo ela é feita no **início** do turno do próprio lançador: ali os registros têm a espera reduzida e somem
os que chegam a 0 ou menos. A diferença de tempo não muda nenhuma conferência, porque as três consultas só olham os registros do
próprio lançador, e ele só age no próprio turno. Um registro de espera 1 bloqueia o resto do turno e some antes do turno seguinte,
nos dois casos. Um registro de espera 2 bloqueia o turno seguinte, nos dois casos, e some no turno depois dele. Um registro de
espera 0 conta no limite por turno até o fim do turno do lançador, nos dois casos.

**Outras diferenças, sem efeito no nosso porte.** A checagem completa de lançamento do jogo tem a conferência de estados que a
§43 não lista. O nosso lutador não tem modelo de estados (não há `haveState` no porte), então essa conferência fica sem porte:
é pendência. O Kraken (checagem do estado, feitiços 1097 a 1099 e 1106) também fica pendente pelo mesmo motivo. A redução de
espera de classe (objeto 286) vale só para jogadores (tipo 1), então não entra na IA.

**Nosso lado.** `Fight::monster_may_launch` (`fight/`) confere PA (`f.ap < l.ap`), espera (`on_cooldown`), por turno e por alvo,
como a checagem de lançamento do jogo. Não há diferença de regra a corrigir: a comparação mostrou que os três limites batem com
o jogo. Nenhum código de limite muda nesta volta.

## 84. Testes dos limites de lançamento do monstro (volta 2)

**Feito.** Nenhum limite mudou de regra; a volta trava com testes o que o jogo faz, visto pelas três conferências do lançador:
- `a_monster_wait_of_one_blocks_its_turn_and_frees_it_at_the_next`: espera 1 bloqueia o turno em que lançou e fica livre
  depois do fim do turno.
- `a_monster_wait_of_two_blocks_the_next_turn_too_and_frees_it_after_it`: espera 2 bloqueia o turno seguinte e fica livre
  só depois dele.
- `a_monster_per_turn_limit_counts_the_casts_that_still_wait_across_turns`: com limite por turno 1 e espera 2, o lançamento
  do turno anterior ainda conta no turno seguinte; só volta a valer depois.
- `a_monster_cast_with_no_wait_counts_for_the_rest_of_its_turn_only`: espera 0 conta no limite por turno até o fim do turno
  do próprio lançador, e depois some.

**Pendências.**
- Estados (estados inválidos e necessários) e o Kraken (checagem do estado): sem modelo de estados no porte.
- A checagem de limite por alvo com a célula ocupada por lutador morto: o jogo usa o lutador da célula e não mostra se um morto
  sai da célula; o nosso porte exige lutador vivo. Não testado.
- A invocação segue sem limite por alvo (pendência da §43, não mudou).

## Pendências das rodadas anteriores

Lista das pendências que as rodadas anteriores deixaram, sem o caminho de arquivo nem o histórico de cada volta. Algumas
já foram tratadas nas seções 77 a 84; cada uma diz onde.

- Checagem completa de lançamento (§47): os ramos de monstro, estados e krakens; nossa contagem de lançamentos, alcance e
  linha de visão da grade. Pendente: estados e krakens (ver §83).
- Buff de si e melhor feitiço para o alvo (§46) com a influência (§48): portados na §77. Pendente: buff não posto em quem já o
  carrega (conferir a checagem completa, §47).
- Armadilhas (item 3 do plano): não começaram. Pendente: efeito 400 e as regras de armadilha e glifo (§52).
- IA 3, fases 4 e 5 (para a fase 6): candidatos e ordem da cura, e a lista do tipo 3 (§33). Pendente: efeito 132 e lista de
  lutadores para o buff de inimigo da fase 6 (§31, pendências 1 e 2).
- Armadilha (tipo 5) e casa sorteada: escolha nossa por ora (§37).
- `friend` do `AttackFighterMind` (§32) e `friend` e alvo guardado só no turno (confirmar a seleção de IA, §55 e §58).
- monstro da IA 102 (§18): `count` 4 e `stop` por turno ainda não conferidos (ver §24).
- Colheita (tratamento do GA500, ação de coleta): não achado no jogo; pendente.
- Repetição de feitiço de custo 0 não feita; tope de 64 passos (§29, §30).
- Ordem dos times para empates (§27, pendência 3; §56).
- Jet da cura (efeito 108) no dado gerado, antes de trocar a influência de cura (§42, §45).
- Ordem das ações da IA 2 e da IA 3 (laço de seis fases) (§32, §33).

## Revisão das regras inventadas (25/11/2026, tarde)

Regra do autor: só as regras do Dofus Retro; nada inventado. Quando a regra não for confirmada, o comportamento fica de fora e
o item vai para as pendências. Conferido nesta revisão:

| Regra | Regra do jogo | Agora |
|---|---|---|
| Invocação morre com quem a invocou | regra do jogo confirmada pelo autor: as invocações morrem com o invocador; o invocador não morre com elas | igual; marca de "nosso" retirada |
| Limite de invocações | personagem: efeito 182 com base 1 (valores de base das estatísticas); monstro: o 182 do grau, quarto número das estatísticas do grau | personagem 1 mais buffs de 182; monstro pelo 182 da ficha de luta (`i4`, lido de `monstros-fichas.txt` com os campos opcionais da volta 1 de 25/11 tarde), e sem ele 0 (não invoca) |
| Ações por turno | seleção de IA: IA 1 com 4, IA 2 e IA 3 com 7, monstro da IA 100 4, monstro da IA 102 4, monstro da IA 107 4, chefes conforme o número | monstro da IA 102 4 confirmado; IA 1 com 4 passos; IA 2 e IA 3 com 7 passos e o laço de seis fases (§32 e §33) |
| Monstro sem IA portada | a seleção dá "sem IA" aos números que não conhece; sem IA, o turno acaba | o monstro não faz nada no turno (o comportamento de reserva saiu) |
| Golpe sem feitiço | não existe: monstro só fere com feitiço | o golpe fixo de 5 saiu |
| Inimigo mais próximo | inimigo mais próximo com invocações na IA 1: percorre os lutadores da luta e só troca quando acha um estritamente mais perto, então no empate vale o primeiro da lista | igual, pela ordem da nossa lista de lutadores (a ordem dos times no jogo não foi conferida) |
| Efeito sem dados | o jogo usa o primeiro valor do efeito e não sorteia | igual (o sorteio uniforme saiu) |
| Cura e dano no mesmo feitiço | cada efeito atinge os lutadores da sua área (duas letras por efeito), filtrados pela máscara de alvos do feitiço (bits: 1 não aliados, 2 não o lançador, 4 só aliados, 8 só invocações, 16 não invocações, 32 só o lançador e soma o lançador, 64 aliados menos o lançador, 1024 ninguém) | igual, por `Fight::apply_spell` e `Fight::effect_targets` (voltas 2 e 3 de 25/11 tarde), com `feiticos-alvos.txt` opcional; as recusas nossas saíram. Pendente: o teletransporte e a invocação (181) ainda atuam uma vez, sobre o lançador e a célula; a regra de célula deles não foi conferida; bits de alvo além de 0, 1, 2, 3, 4, 5, 6 e 10 não são lidos |
| Entrar em luta em andamento | só no posicionamento (comportamento conhecido do Dofus) | igual; o trecho de entrada não foi confirmado |

Pendências desta revisão: o gerador de dados exportar os campos `c1..c5` e `i1..i4` (a leitura já existe); regra de célula do
teletransporte e da invocação (181); bits de alvo não lidos; laço de ações das IAs 2 e 3. A escolha de magia e de célula do
monstro continua nossa (a IA aplica a magia pela regra de alvos).

Atualização (25/11, tarde): nenhuma escolha nossa foi desligada. A regra de célula ao redor (§43) e a de aliado mais próximo
(§44) são regras confirmadas, sem sorteio novo. A linha da influência de cura segue pendente pelo dado gerado (§45). A regra
de inimigo ao redor (§43, pendência 1) segue sem confirmação no jogo: o comportamento de inimigo ao redor da fase 0 é o da §75,
e a regra de primeiro inimigo vivo ao redor não foi confirmada. Próximo passo: confirmar a regra no jogo.

## R9-OURS — Teletransporte da IA 2 e da IA 3: sai a visão e a direção nossas (rodada 9, volta 2)

Esta volta tira do ramo de teletransporte duas checagens que não são do jogo. Os outros itens da lista de regras
inventadas estão na §42 (R9-OURS, volta 1, que trata do teto de PA/PM perdidos).

**1. O que o jogo faz no ramo de teletransporte.** Com um feitiço de exatamente um efeito 4 e o caminho até o inimigo
maior que o PM atual, o jogo toma a casa da regra de casa máxima para teletransporte (§61) e a põe na lista de prioridade
alta se a checagem de lançamento do jogo passa com essa casa. Essa checagem é só a do lançamento: PA disponível, estado
exigido e proibido, tempo de espera, limite por turno e limite por alvo. Não há teste de visão, não há teste de reta
nem de direção, e não há teste de alcance (a casa já sai da busca limitada ao alcance máximo).

**2. O que era nosso.** `teleport_may_cast_at` exigia, além do alcance e da checagem de lançamento (`monster_may_launch`):
- a visão da casa de destino, quando o nível pede visão (`line_of_sight`);
- `direction_rules` (a reta do nível que só anda em reta e a regra do feitiço 67, §62).

Essas duas eram checagens de lançamento nossas (§70, pendência da §73). Saem. Como antes, a execução (`ia1_do`, item
`TeleportCast`) usa a mesma função, então o item listado e o executado continuam iguais.

**3. Como fica.**
- `teleport_may_cast_at`: (a) a distância até a casa de destino não passa do alcance máximo; (b) `monster_may_launch`
  na casa (PA, espera, por turno, por alvo). A checagem (a) é um guarda nosso: a casa vem de `tp_cell`, que já está no
  alcance, então ela não recusa nada que o jogo aceite.
- Sem visão e sem direção.

**4. Pesquisa em fontes da comunidade.** A busca sobre a visão do teletransporte trouxe só guias de feitiços, sem o
trecho que trata do assunto; nenhuma fonte da comunidade confirma ou nega a checagem. Por isso vale o código de
referência, que não testa a visão nesse ramo, e a regra fica como está.

**5. Testes.**
- Novo: um teletransporte de nível com visão exigida, com um lutador entre o monstro e a casa de destino (a visão está
  bloqueada, o teste confirma isso antes de agir). A casa entra na lista e a execução leva o monstro até ela. No código
  antigo a casa não entrava, por causa da visão; este teste falha no código antigo.
- A checagem de direção saiu junto; não há teste novo para ela, porque com o feitiço 67 só a reta com o vizinho
  bloqueado a recusava, e o cenário pede um mapa com obstáculos que os testes de luta não montam.
- Os testes existentes de teletransporte (§70, §72) não afirmavam a exclusão por visão nem por direção; nenhum foi adaptado.

**6. Pendente.**
- O alcance mínimo continua fora (volta da §70, igual ao jogo).
- A checagem (a) de distância máxima é nossa, mas nunca recusa uma casa que `tp_cell` devolve; fica no código até alguém
  decidir tirá-la, sem efeito no resultado.
- Regra de estado exigido e proibido (`hasInvalidState` / `hasNeededState` do jogo) não entra no ramo de teletransporte
  nosso; pendente, como o resto da §60.

## R9-OURS (volta 3) — Influência de cura: o meio do dado do jogo, não a média de mínimo e máximo

**1. O que o jogo faz.** A influência de uma cura é 100 vezes o meio do jet de cada efeito 108. O meio de um jet
`n d f + a` é `((1 + f) / 2) * n + a`, com divisão inteira no meio do dado (o jogo trata `(1 + f) / 2` como inteiro).
Um efeito 108 sem jet (`0d0+0`) vale 0 no jogo.

**2. O que era nosso.** `heal_influence` usava `(mínimo + máximo) / 2` em todo efeito. Isso só coincide com o jogo quando
o jet tem um dado só (`1d5+6`: 9 nos dois). Com dois dados, `2d6+0`, a nossa conta dava 7 e a do jogo dá 6. A média
de mínimo e máximo era a nossa regra, não a do jogo.

**3. Como fica.**
- Efeito com jet (`dice` presente): o meio é `((1 + faces) / 2) * count + add`, como o jogo.
- Efeito sem jet (`dice` ausente): o pacote de dados não traz o jet do efeito 108 com segurança (ver pendência 1). Até
  conferir, mantemos a média de mínimo e máximo nesse caso. Esse ramo é nosso e fica marcado como pendente, não como
  regra do jogo.

**4. Pesquisa em fontes da comunidade.** A busca sobre a cura dos monstros não trouxe texto que descreva a conta de
influência; não há o que confirmar fora do código de referência. Vale a conta do código de referência.

**5. Testes.**
- Novo: efeito 108 com `2d6+0` (mínimo 2, máximo 12): a influência é 600 (meio 6), e o código antigo dava 700.
  Este teste falha no código antigo.
- Novo: efeito 108 com `1d5+6` continua em 900 (meio 9, igual nos dois códigos): protege o caso que já batia.

**6. Pendente.**
- O jet do efeito 108 no pacote de dados: confirmar se o gerador exporta o jet da cura (o `0d0+0` atual faz o ramo sem
  jet valer a média). Quando o pacote trouxer o jet de toda cura, o ramo sem jet sai.
- O desempate do melhor feitiço de cura (§15) e a ordem do conjunto do jogo continuam como estão.

## R10 — Entrada na luta, monstro da IA 102, oculto, `friend` e ordem de iteração (rodada ours2, volta única)

Esta seção fecha os cinco itens de `fight/` que ainda estavam marcados como escolhas nossas (§40). Para cada um: o que o
jogo faz, o que era nosso, como fica, o que a pesquisa na comunidade trouxe e o que ficou pendente. Pesquisa: os artigos de
estados e de combate da comunidade não descrevem nenhum desses pontos em detalhe; a regra vem do código de referência.

**1. Ordem das checagens de entrada na luta.**
- *O que o jogo faz.* Um pedido de entrada é recusado, nesta ordem: se quem entra já está numa luta ou está morto; se a luta
  já começou (com aviso ao quem entra); nas lutas de ataque e de conquista, se há outro lutador do mesmo IP; se o time já tem
  oito lutadores ou não há casa de posicionamento livre (recusa silenciosa).
- *O que era nosso.* `join_refusal` testava primeiro o mapa, depois o início e por último o time cheio.
- *Como fica.* Início e time cheio seguem a ordem do jogo. A checagem de mapa passa para o fim e continua nossa: o pedido
  de entrada do jogo não traz mapa, e não achamos checagem de mapa nesse caminho. Quando o pedido vem de outro mapa, a
  resposta ao cliente é a mesma (`GA;0`); só muda o motivo que a função devolve.
- *Pendente.* A checagem de IP e a de alinhamento não são portadas (nosso personagem não tem esses dados na luta). Não há
  estado de morto no personagem, então a recusa por morto não existe. Se o jogo aceita entrada de outro mapa, nosso guarda
  está errado; não confirmado.

**2. monstro da IA 102: filtros do buff e alcance sem linha de visão.**
- *Filtros do buff.* O jogo não filtra a escolha do buff por PA, por aliado que já tem o buff nem por alcance; a checagem de
  lançar vem depois, no lançamento. Isso já era assim (§65). Nada muda.
- *Alcance e visão.* No lançamento do buff e da cura, o jogo confere o alcance mínimo e máximo e a linha de visão quando o
  nível a exige (a mesma checagem de lançamento da §43). Nossa checagem de alcance já usa o sinal de visão do nível. Os
  comentários que diziam "sem linha de visão" estavam errados; o comportamento já batia com o jogo.
- *Como fica.* Sem mudança de regra. Um teste novo fixa o caso: um buff que exige visão, com um lutador entre o monstro da IA 102 e o
  aliado, não é lançado sem PM para andar; sem o lutador no meio, é lançado.

**3. Estado oculto como filtro de alvo da IA.**
- *O que o jogo faz.* Um lutador está oculto quando tem o buff de invisibilidade (buff 150). O efeito 150 põe esse buff no
  alvo pela duração do feitiço, e não põe em quem já está oculto ou segurado; os feitiços 525, 546, 547 e 548 põem o
  buff no próprio lançador por três turnos.
- *Onde o jogo exclui os ocultos.* Candidatos de buff da IA 1 (aliados vivos) e de ataque da IA 1 (aliados e inimigos
  vivos); inimigo mais próximo; aliado mais próximo (exceto invocação); inimigo de menor PDV (§56). Não exclui o aliado mais
  próximo do monstro da IA 102: a busca dele não olha o oculto.
- *O que era nosso.* Nenhum filtro; o comentário dizia que nossa luta não tinha ocultos.
- *Como fica.* Os filtros entram, com o oculto lido como o buff 150 do lutador. O efeito 150 ainda não é aplicado pelo motor
  de feitiços; por isso, na luta de hoje, os filtros não mudam nada. Os testes põem o buff à mão.
- *Pendente.* O efeito 150 no motor de feitiços (§43 e spec 43). A checagem de célula ao redor (§75) segue sem oculto.

**4. Modo `friend` da IA 1 sobre aliados.**
- *O que o jogo faz.* Já confirmado na §55: com o sinal ligado, a lista de ataque pula os aliados; o sinal liga quando o alvo
  é nulo ou do mesmo time. A repetição do alvo guardado não olha o sinal.
- *Como fica.* Igual ao que já estava portado. O comentário órfão que falava do modo `friend` saiu na §55. Nada muda.
- *Pendente.* Só a duração do sinal (turno ou luta), que é a pendência 1 da §58.

**5. Ordem dos feitiços e dos lutadores onde a IA percorre.**
- *5a. Feitiços.* O jogo guarda os feitiços do monstro num mapa de hash com chave o id do feitiço. As escolhas de buff, de
  cura, a lista de tipos da IA 1 e a escolha do feitiço por alvo percorrem esse mapa; com influência igual, vence o primeiro.
  A ordem do mapa segue os buckets: 16 no início, dobra quando passa de 12 entradas; cada feitiço vai ao bucket do seu id
  (com o bit alto misturado), e dentro do bucket fica a ordem de inserção. Isso resolve a pendência 2 da §29.
- *5b. Lutadores nas buscas de mais próximo.* O jogo percorre a lista da luta com os monstros (time 1) primeiro e depois os
  do time 0, cada time na ordem do mapa de hash pelo id. Nas buscas de inimigo mais próximo, de aliado mais próximo e de
  aliado sem invocação, vence o primeiro de menor distância (comparação estrita). Nossa busca passa a seguir essa ordem.
- *5c. Empate dos candidatos da IA 1.* O jogo monta os candidatos de ataque e de buff num conjunto sem ordem reproduzível
  (a ordem depende da identidade do objeto). Não há regra a copiar; fica a ordem da lista de lutadores. Isso é a pendência 3
  da §29, agora com o motivo.
- *5d. Inimigos de menor PDV.* Já usam a ordem do mapa (§56); passam a montar o mapa na ordem da luta do jogo, o que muda só
  o desempate dentro de um mesmo bucket.

**Testes desta volta.**
- Entrada: com a luta começada e o lutador de outro mapa, o motivo é `Started`, não `OtherMap` (falha no código antigo).
- monstro da IA 102 com buff que exige visão: caso com visão livre e caso com lutador no meio (passam nos dois códigos: fixam o
  comportamento já batido).
- Oculto: um aliado com o buff 150 sai da busca de aliado mais próximo, do inimigo mais próximo, do inimigo de menor PDV e
  da lista de candidatos da IA 1 (falham no código antigo). O aliado oculto continua na busca do monstro da IA 102 (teste que passa nos
  dois códigos).
- Ordem dos feitiços: o monstro da IA 102 com dois buffs de mesma influência, `42` antes de `40` na lista do monstro, escolhe `40`
  (falha no código antigo, que escolhe `42`).
- Ordem dos lutadores: três monstros, `-2000` (monstro da IA 102), `-2001` e `-2002` à mesma distância; o monstro da IA 102 escolhe `-2001` (falha
  no antigo, que escolhe `-2002` pelo menor id). Com a lista trocada, a busca de aliado mais próximo também escolhe `-2001`.

**Pendente desta seção.**
1. O efeito 150 (invisibilidade) no motor de feitiços: sem ele, o oculto nunca é verdadeiro na luta.
2. A duração do sinal `friend` (§58, pendência 1).
3. O empate dos candidatos da IA 1 (conjunto sem ordem reproduzível): fica a ordem da lista.
4. Os ids dos lutadores: supomos que, para a ordem do mapa, nossos ids são os do jogo (monstros negativos); não conferido
   com o pacote de dados.
5. O tamanho do mapa do time: usamos os lutadores do time que a luta tem agora (com os mortos); não conferido se o jogo
   tira o morto do mapa.
6. A checagem de mapa na entrada (guarda nossa, no fim), e as checagens de IP e alinhamento, não portadas.
7. Fora desta seção: a checagem de oculto na célula ao redor (§75) e a ordem dos candidatos do ataque (item 3 acima).

## 85. Taclagem do monstro que anda (volta TK2)

Regra do jogo: todo movimento do monstro, de qualquer IA, passa pela checagem de taclagem que o personagem também sofre
(spec 47 §16 e §21). O monstro que sai de uma casa vizinha de inimigos vivos é sorteado contra eles, na ordem `b`, `d`,
`f`, `h`, com a chance da agilidade dos dois. Quando a taclagem acontece, o monstro não anda, o PM dele vai a zero e
a perda de PA sai com os pacotes da taclagem (sem número de ação, como no personagem). Sem taclagem, o caminho anda
como antes.

O que muda para a IA: a rotina que pediu o caminho recebe "não andou", como recebe quando o caminho é recusado. Os
efeitos seguintes valem para os turnos de todas as IAs portadas:

- o PM zero recusa qualquer nova tentativa de andar no turno, antes do sorteio: a aproximação e a volta em volta
  conferem o PM antes de montar o caminho, e a fuga sem caminho devolve caminho vazio. Por isso um corte não se repete
  no mesmo turno;
- o turno segue pela próxima opção do monstro, com a contagem que já tinha (o passo do corte conta);
- a volta em volta do alvo, quando a aproximação falha, tenta com PM zero e recusa: nenhum segundo sorteio.

O sorteio é semeado (spec 47 §21): a semente é a da luta, o número da ação do monstro e um contador de checagens da luta.
Assim duas checagens do mesmo turno usam números diferentes, e a primeira checagem da luta é a mesma do personagem.

Não portado: a parada no meio do caminho ao lado de um inimigo e as armadilhas (spec 47 §18.2 e §23.4), que valem
também para o monstro; e os desafios depois de uma taclagem (spec 47 §23.5).

**Testes desta volta.** Em `crates/game-server/src/fight/`:

- um monstro ao lado do personagem, com chance que sempre tacla: não anda, sai `GA;104`, `GA;129` e `GA;102`, e o PM
  dele fica zero; no turno do monstro da IA 102 (que tenta andar em todos os passos) há um só sorteio e um só pacote `GA;104`;
- com chance que nunca tacla, o monstro anda e nenhum pacote de taclagem sai;
- com sorteio semeado, a taclagem do monstro acontece exatamente quando o sorteio passa da chance (mesma conta do §16);
- duas checagens no mesmo número de ação não repetem o sorteio;
- o monstro enraizado anda sem sorteio; um inimigo enraizado ou carregado não é sorteado.

**Pendente desta seção.**
1. Sorteio (código de referência) contra o tacle determinístico que a comunidade descreve (devblog de 2011, de uma
   versão posterior à de referência). Seguimos o código. Confirmar com um cliente real.
2. O número de ação dos pacotes de taclagem do monstro: o código de referência o escreve como zero para a IA; nosso
   protocolo não tem essa forma. Sai sem número. Confirmar com um cliente real.
3. A taclagem do monstro invisível: a comunidade diz que o invisível não tacla; o código não tem essa exceção. Não
   portado (efeito 150 é de outra volta).

## 86. monstro da IA 107 (IA 107) e o auxiliar do chefe (IA 23) portados (rodada l, volta 1)

**Fila de modelos.** Dos 25 modelos de IA do jogo, estão portados 1, 2, 3, 100, 102 e o do clone. Contagem de monstros por
modelo nos dados do jogo (o que ainda falta, do mais usado ao menos): 11 (6 monstros), 18, 20 e 112, 114 (4, 4, 2, 2), 107 e 23
(2 cada), e os de um monstro só (10, 17, 22, 110, 111, 113, 115 a 121). Esta volta porta o 107 (pedido) e o 23, que é de duas
linhas e do mesmo tamanho.

**Revisão da §79.** Os bloqueios 1 e 3 caíram: o campo de quem segura (`carried_by`) e os estados do lutador existem agora, e
os feitiços 1674 e 1675 vêm da tabela de feitiços em tempo de execução, como qualquer outro (o teste usa uma tabela sintética).
O bloqueio 4 também: a regra de linha reta é a da §71 (`sight::straight_direction`).

**Regra do jogo, monstro da IA 107 (contagem 4 por turno, uma IA nova a cada turno, então a lista do barril recomeça vazia).** Cada
passo:
1. Se o barril está carregado por alguém: lança o 1675 na própria casa (feitiço da lista do monstro; sem ele, nada).
2. Senão: percorre os lutadores na ordem do jogo e fica com os vivos que são de outro time ou têm o estado 1 (alma), que
   não estão ao lado do barril (nenhuma das quatro vizinhas em diagonal), estão numa das quatro retas diagonais do barril
   (a direção é medida do alvo para o barril; a distância 666 nunca limita) e que a checagem completa de lançamento do 1674
   aceita (alcance, linha, direção e limites do monstro). Tira os que já estão na lista do barril. Se sobra algum, lança o
   1674 no primeiro e o põe na lista, tenha o lançamento acontecido ou não.
3. A contagem cai um por passo, lançando ou não (o tempo de espera do jogo não existe aqui).

**Regra do jogo, IA 23 (contagem 3).** Cada passo: o amigo mais perto que não seja invocação (a mesma regra do §41 sem
invocações, `nearest_friend_no_summon`); se não anda até ele (sem amigo, sem PM ou já ao lado), tenta curar (a cura de aliado
da §15 com limite 100, a escolha do aliado com menos vida; o lançador só cura aliados, como no jogo). A contagem cai um por
passo.

**Nosso.** Sem tempos de espera. Os dois modelos entram em `monster_turn`.

**Testes.** monstro da IA 107: carregado, lança o 1675 em si; sem carga, lança o 1674 no inimigo em linha e não repete no mesmo alvo no
turno; não lança no inimigo ao lado, nem fora das retas, nem no aliado sem estado; com o estado 1, lança no aliado.
IA 23: anda até o amigo; ao lado dele, cura o ferido.

**Pendências.**
1. O estado de alma (1) só conta se algum efeito o pôr; o efeito que o põe não é desta área.
2. O barril carregado e a casa da carga: o 1675 sai da casa do próprio barril; o que ele faz é dos efeitos.
3. Os outros modelos (11, 18, 20, 22, 110 a 121, 10, 17) seguem sem código.

## 87. Tentáculo do Kraken (IA 11) portado (rodada l, volta 2)

Segundo da fila (6 monstros). Contagem 2 por turno, uma IA nova a cada turno, passo sem espera nossa.

**Regra do jogo, passo.**
1. A lança do Kraken (abaixo).
2. Acha o inimigo mais perto com distância de 0 a 10; sem ele, de 0 a 50. A busca anda os lutadores na ordem do jogo, ignora
   mortos e ocultos, e primeiro tenta sem as invocações (se o monstro não é invocação); só se não achar nada tenta de novo
   com elas. Um lutador de outro time entra quando a distância é menor ou igual à melhor até então: no empate o último da
   volta vence (diferente da busca do §2, que fica com o primeiro).
3. Se não há inimigo numa das quatro casas vizinhas, anda até o inimigo achado (quando há). Com inimigo vizinho, não anda.
4. A lança do Kraken de novo, e depois o outro feitiço (abaixo).

**Lança do Kraken.** Em ordem, o primeiro que existir na lista do monstro: o feitiço 1096 (sem estado), o 1097 (estado 31), o
1098 (estado 32), o 1099 (estado 33). Para um com estado: sem o estado, passa ao seguinte; com o estado seguinte (32, 33, 34)
já posto, a lança termina sem lançar. No 1096, com exatamente 4 PA lança antes o 261 na própria casa. Depois sorteia um dos
inimigos nas quatro casas vizinhas (a regra do §75 com a flag) e lança o feitiço nele, se houve sorteio; e lança sempre o
mesmo feitiço na própria casa. Termina a lança (com ou sem lançar de fato).

**Outro feitiço.** O primeiro que existir entre 261, 1100, 1101, 1102. Procura a melhor zona (abaixo) a partir da própria
casa; sem zona, sorteia um inimigo vizinho; com zona, usa a casa dela. Lança nessa casa se ela não for 0.

**Melhor zona.** Sem zona de feitiço, ou com zona que começa por "Pa", nada. As casas de lançamento são a própria casa, ou, com
alcance máximo diferente de 0, o círculo de raio igual a esse alcance (no máximo 20) em volta dela. Para cada uma que a checagem
completa de lançamento aceita, conta os lutadores de outro time na zona do feitiço centrada nela; fica com a primeira que
passa a contagem anterior (estritamente maior), e ignora a que tem um aliado em cima. A zona é a do jogo para esta busca:
círculo (de dentro para fora, direções `b`, `d`, `f`, `h`), cruz, linha (na direção do lançador à casa) e, para as demais
letras, só a própria casa. Devolve a casa mais mil vezes a contagem, ou 0.

**Nosso.** A zona desta busca não é a `sight::zone` (que tem as formas completas): é uma função própria, como a do jogo.
O sorteio é semeado.

**Pendências.**
1. Sem nenhum dos feitiços 261, 1100, 1101, 1102, o jogo falha; aqui a etapa não faz nada.
2. A informação de "estático" do lutador só existe numa luta especial do jogo; não portada.
3. O "primeiro lutador da casa" não tem a regra dos ocultos (fora desta rodada).

## 88. Modelos que faltam e o que cada um pede (rodada l, volta 3, sem código)

Portados: 1, 2, 3, 10 (ver o item 3), 11, 23, 100, 102, 107 e o do clone. A leitura desta volta dos que sobram mostra, para cada grupo, o que
falta antes de portar (nada foi inventado; nenhum código novo):

1. **Modelos 18 (4 monstros) e 20 (4):** dependem das glifos do lutador (casa de glifo, tamanho e feitiço de cada uma, e o
   efeito 128 posto na casa de um glifo). Aguardam o porte dos glifos.
2. **Modelos 110 a 121 (IA 110 a 121, 1 a 2 monstros cada):** máquinas de estados de contagem variável (próxima fase, contagem e
   espera por fase). Pedem a busca de casa em linha com o alvo (volta em frente) e a regra de mover-se para lançar com a
   distância mínima; usam também o invocador do lutador, que o IA 110 a 121 normal não tem: o jogo lê um valor nulo em vários passos
   (classe 2 fase 0, classe 5 fase 1), e o resultado aí não é regra. Pendente: decidir esse caso.
3. **Modelos 10 (1 monstro), 17 (1) e 22 (1):** o 10 está portado (abaixo); o 17 e o 22 ainda pedem peças próprias (o
   salto e o círculo em volta e as invocações longe do 17; a vulnerabilidade, o teletransporte e a invocação do 22).
   Nenhum dos três aparece nas casas de Incarnam nem nas quatro salas da masmorra (10360 a 10363).

   **Regra do jogo, modelo 10 (monstro da IA 10 gigante, contagem 4 por turno, uma IA nova a cada turno, fase inicial 0).** Cada
   passo roda a fase do estado e depois soma 1 à fase e tira 1 da contagem; a fase 0 e as acima de 4 não fazem nada. Nunca
   anda e não repete o último lançamento. Fase 1 (precisa de PA): a lista de buff do modelo 1 (alta prioridade, senão
   baixa); se agiu, volta à fase 0 com contagem 5. Fase 2 (precisa de PA): a invocação do modelo 2, mas sem os feitiços
   1107, 1108, 1109 e 1110 cujo monstro (424, 1092, 1091 e 1090, nesta ordem) já está vivo na luta; se invocou, tira o
   estado do primeiro desses monstros que está vivo (38 para o 1092, 37 para o 1091, 36 para o 1090, 35 para o 424, nesta
   ordem de busca) e volta à fase 1 com contagem 4. Fase 3 (precisa de PA): o ataque sem andar do modelo 2 (primeiro
   item); se agiu, volta à fase 2 com contagem 3. Fase 4 (precisa de PA): o buff da fase 1; se agiu, volta à fase 3 com
   contagem 2. Nossa: o estado vale só no turno. A busca de monstro vivo lê o número do monstro gravado no lutador invocado. O monstro 422 (o único do modelo) não tem os feitiços 1107 a 1110 na ficha: na prática ele
   só ataca e faz buff.
4. **Modelo 15, 16, 30 e 52 (1 a 2 monstros cada):** estão nos dados, mas o jogo não os tem na seleção de modelos; recebem
   o modelo vazio (o monstro não faz nada), como os desconhecidos já recebem (§80).
5. **Modelo 0 (84 monstros):** idem, sem modelo no jogo; fica com o modelo vazio.
6. **Alvo oculto na escolha** (§57, §79): pendente, não é desta rodada.

## 89. Alvo oculto na escolha de alvo (rodada m, volta 1)

**Revisão.** Os filtros de oculto das buscas de lutador (inimigo e aliado mais perto, inimigo de menor PDV, candidatos da IA
1, célula ao redor da §75, lança do Kraken) já entram desde a R10 e a rodada anterior, lidos como o buff de invisibilidade
(`is_fighter_hidden`). Conferido de novo: o monstro da IA 107 (IA 107) não olha o oculto no jogo, e por isso não
filtra aqui. Falta só o ponto em que o jogo **inclui** o oculto de propósito: a lista de ataque da IA 2 e da IA 3.

**Regra do jogo, ataque da IA 2 e IA 3 sobre oculto.**
1. A lista de alvos é a de todos os inimigos vivos, ocultos incluídos (não a da IA 1).
2. A ordem é pelo tamanho do caminho mais curto até a casa do alvo, somado ao PM do alvo quando ele está oculto; sem caminho,
   999. Empate: a ordem em que a lista é montada.
3. A casa do oculto não é a dele: o jogo sorteia uma casa em volta. Com o PM do alvo igual a 1, as quatro vizinhas (nas quatro
   direções de luta, sem checar nada); com outro PM, as vizinhas livres (sem lutador, andáveis, sem armadilha) mais as
   vizinhas dessas vizinhas, também livres. O sorteio escolhe um índice entre 0 e (tamanho da lista menos 2): a última casa
   da lista nunca sai. Lista vazia, ou casa de fora do mapa: vale a casa real do alvo.
4. O sorteio é feito de novo a cada vez que o jogo lê a casa do oculto: uma para o caminho da ordenação, outra para os
   lançamentos de prioridade alta.
5. O feitiço entra para o oculto se a checagem de lançamento aceita a casa **real** do alvo e a checagem de lançamento
   aceita a casa sorteada; o lançamento sai na casa sorteada (pode não acertar ninguém).

**Nosso.** O sorteio é semeado (id do monstro, casas e estado do monstro). Em vez da árvore de decisão do jogo, a lista tem um
item novo, `CastAt`, que leva a casa sorteada.

**Pendências.**
1. Lista com exatamente uma casa: o jogo tira o índice entre 0 e -1 e falha (valor indefinido); aqui esse alvo oculto sai da
   lista, sem inventar casa.
2. Para o oculto, os feitiços de linha (efeito 6), de teleporte (4) e de alcance 0 têm regras próprias no jogo; ficam de fora.
3. A prioridade baixa (andar até o oculto e lançar) também sorteia a casa; fica de fora (só os inimigos visíveis andam).
4. O PM usado na soma é o atual do alvo (o jogo lê o campo de PM do lutador; não conferido se é o base).

## 90. Discípulo (IA 18) e monstro da IA 20 (IA 20) portados (rodada m, volta 2)

Os dois usam o glifo do lutador (`glyphs`, já portado) e o lançamento com resultado (o lançamento "deu certo" ou "não
deu"). Um lançamento que a checagem recusa, ou de feitiço que o monstro não tem, conta como "não deu".

**Regra do jogo, IA 18 (contagem 4 por turno, uma IA nova a cada turno; as três marcas `par`, `ímpar` e `ok` e a parada
recomeçam a cada turno).** Cada passo:
1. Procura o monstro 1045: o primeiro lutador do time do monstro cujo monstro é o 1045 (ordem do mapa do time). Se ele tem o estado
   30, tira o estado dele, liga `par` e põe o estado 30 (1 turno) no discípulo; se tem o 29, o mesmo com `ímpar` e o 29.
   Os dois estados são lidos nesta ordem, e a busca roda de novo a cada passo (o estado já tirado não volta).
2. Se `ok` e o discípulo tem PM: anda até o monstro 1045 (sem monstro 1045, ou ao lado dele, não anda); se andou, o turno acaba.
3. Senão, com `par` lança o 1072 na própria casa; com `ímpar` (e sem `par`), o 1073. **O jogo liga `ok` quando o
   lançamento não deu certo** (o resultado do lançamento é zero quando dá certo). Ao ligar `ok`, para cada glifo na casa do
   discípulo, põe nele o buff 128 (valor 1, 1 turno, feitiço 1072) e manda o pacote de ação 78.
4. A contagem cai um.

**Regra do jogo, IA 20 (contagem 2 por turno, uma IA nova a cada turno; a marca `coop` recomeça em falso).** Cada passo:
1. Acha o inimigo mais perto de 0 a 10 casas; sem ele, de 0 a 60 (a busca do §87).
2. Anda até ele se puder (a regra de `move_near`).
3. Sem `coop`: se a casa do monstro é a de algum glifo dele, refaz a busca de 0 a 10 e tenta lançar o 445 na casa do
   inimigo. Sem inimigo conta como dado certo. Se não deu: anda até o inimigo, tenta o 445 de novo e `coop` vale o resultado
   dessa segunda tentativa. Se deu, `coop` liga.
4. Ataque com o 949: inimigo a até 1 casa: sorteia uma ordem das quatro vizinhas do inimigo (direções `f`, `d`, `b`, `h`) e
   fica com a primeira sem lutador e andável (nenhuma: casa 0); sem lutador na casa, lança o 949 nela. Sem inimigo, nada.
5. A contagem cai um.

**Nosso.** O estado 30 ou 29 posto no discípulo usa 1 turno, como o jogo. O sorteio é semeado.

**Pendências.**
1. IA 20, ataque com o inimigo a mais de 1 casa: o jogo usa uma busca de caminho própria (com limite de distância 3), a
   distância entre casas por passos de direção e a lista de casas em linha que repete a mesma vizinha; o resultado não é
   regra clara. Fica de fora: sem ataque nesse caso.
2. O pacote de ação 78 do passo 3 da IA 18: o formato (`id,,1`) não é o dos outros pacotes de PM; não portado (o buff entra).
3. O efeito do buff 128 posto assim não dá PM na hora (só marca); como no jogo.
4. O `par` e o `ímpar` do jogo ficam em estado da IA e só o estado 29/30 do monstro 1045 os liga; quem põe os estados no monstro 1045 não é
   desta área.

## 91. IA 110 a 121 (IA 110 a 121) portados (rodada m, volta 3)

**A máquina comum.** Os 12 modelos são a mesma máquina de fases, com contagem inicial própria (110 e 115: 5; os outros: 4;
uma IA nova a cada turno, fase 0, tempo 0). Cada passo, enquanto a IA não parou e a contagem é maior que zero:
1. Se o tempo guardado é 0 e o monstro está sem PA e sem PM, a IA para (mas o passo roda uma última vez).
2. Roda a fase atual (abaixo); ela pode pôr a próxima fase, a contagem e o tempo (`próxima(fase, contagem, tempo)`); a fase
   posta é a anterior à desejada, porque logo depois a fase sobe um.
3. A fase sobe um; a contagem cai um. Uma fase fora das listadas não faz nada. O tempo guardado NÃO é zerado a cada passo.
Nosso: sem espera (só o tempo igual a zero ou não importa), e uma guarda de 64 passos por turno (o jogo só para por PA e PM).

**Peças usadas (todas já existentes).** "Alvo" é o inimigo mais perto (invocações incluídas, o mesmo do IA 1). "Lançar em X"
é o lançamento com resultado (falta de feitiço, de alvo ou recusa pela checagem conta como não deu). "Andar até lançar" é a
regra da §17; "andar para longe" é a da §14; "andar perto" é a do monstro da IA 100. "Invocador" é o lutador que invocou o IA 110 a 121.
Quando o lançamento deu certo diz-se "ok".

**Regras por modelo** (fase: efeito).
- classe 12 (110): 0 anda até lançar o 1677 no invocador, se andou próxima(-1,6); senão lança nele (sem invocador, nada). 1: anda até
  lançar o 1678 no alvo. 2: lança o 1676 em si. 3: lança o 1678 no alvo. 4: lança o 687 no alvo; ok: próxima(3,2); senão anda
  para longe.
- classe 1 (111): 0: 4 no invocador (anda: próxima(-1,5)). 1: 16 no invocador. 2: 2 no alvo (anda: próxima(1,3)). 3: 3 no alvo; ok
  próxima(2,2); senão anda para longe.
- classe 11 (112): 0: 437 em si. 1: 434 no alvo; ok próxima(1,3); senão, o passo de ficar em frente não é portado. 2: 432 no
  alvo, ok próxima(1,3). 3: 442 no alvo: andar até lançar (próxima(2,2)), senão lançar (próxima(2,2)), senão anda para longe.
- classe 10 (113): 0: 199 em si. 1: se o 193 ou o 182 passam na checagem de limites (sem alvo), anda perto do alvo. 3: 183 no alvo:
  andar até lançar ou lançar, próxima(1,2); senão anda para longe. A fase 2 (invocação) não é portada.
- classe 2 (114): 1: 22 no invocador (andar: próxima(0,4); ok: próxima(1,3)). 2: 29 no invocador (andar: próxima(1,3); ok:
  próxima(2,2)). 3: 24 no alvo: andar ou lançar, próxima(2,2); senão anda para longe. A fase 0 não é portada.
- classe 3 (115): o tempo vira 200 a cada passo. 0: 55 no invocador (andar: próxima(-1,5)). 1: 52 em si. 2: 54 em si. 3 e 4: o
  alvo "de lista" é o inimigo mais perto a 0 a 666 casas fora da lista de já lançados (esvazia a lista e busca de novo se não
  há); se o alvo mais perto passa na checagem de limites e o 51 nele deu certo: próxima(2,2) e entra na lista; senão: andar até
  lançar o 51 no alvo de lista, próxima(2,2); ou lançar nele, próxima(2,2) e entra na lista; senão anda para longe. A lista
  vale pelo turno.
- classe 4 (116): 0: 62 em si. 1: anda perto do alvo. 2: se há inimigo numa das quatro vizinhas (oculto incluído), lança o 68 em
  si e, se ok, próxima(1,3); sem inimigo vizinho, sem PM o tempo vira 500, com PM próxima(0,4). 3: as casas livres em volta do
  alvo (a lista da §89, dois anéis), sem as quatro vizinhas do monstro; sorteia uma (todas com a mesma chance, a lista inteira)
  e lança o 65 nela; ok: próxima(2,2); senão, ou lista vazia: anda para longe. Sem alvo o jogo falha: fica de fora.
- classe 5 (117): 2: andar até lançar o 87 no alvo (próxima(1,3)), senão lançar (ok: tempo). 3: 83 no alvo, igual à classe 1 3
  com próxima(2,2). 0 (invocação) não portada; 1 (lê o invocador) só com invocador.
- classe 6 (118): 2: 101 em si. 3: 109 no alvo: andar ou lançar, próxima(2,2); senão anda para longe. 0 e 1 só com invocador.
- classe 7 (119): 1: 2021 em si. 2: 123 no alvo (andar: próxima(1,3)). 3: 122 no alvo (andar ou lançar: próxima(2,2); senão
  longe). 0 só com invocador.
- classe 8 (120): 0: 147 em si. 2: 148 em si. 3: se tem o 150, PA para ele e há alvo: lança nele, ok próxima(2,2); senão, se o alvo
  não está numa reta diagonal à distância do alcance máximo, anda até lançar (próxima(2,2)); o ramo em reta usa o passo de
  ficar em frente (não portado). Sem nada disso, anda para longe (o tempo vira o resultado). 1 só com invocador.
- classe 9 (121): 0: se o 172 passa na checagem de limites sobre a própria casa, anda perto do invocador (sem invocador: não anda),
  e se andou próxima(-1,5); senão lança o 172 em si. 2: se tem o 177, PA para ele e há alvo: lança nele (ok: próxima(1,3));
  senão andar até lançar (próxima(1,3)). 3: 173 no alvo: andar ou lançar, próxima(2,2); senão anda para longe. 1 só com
  invocador.
"Só com invocador": o jogo lê a casa do invocador sem checar; sem invocador falha (valor indefinido), então esses passos ficam
de fora para o IA 110 a 121 comum (que não tem invocador). Com invocador: a checagem de limites do feitiço sobre a casa dele e então
andar até lançar ou lançar nele, como nas fases acima.

**Pendências.**
1. Passos que o jogo falha sem invocador: classe 2 0, classe 5 1, classe 6 0 e 1, classe 7 0, classe 8 1, classe 9 1 (indefinido).
2. Invocação (classe 10 2, classe 5 0): a regra de invocar do jogo é outra que a da IA 2 (escolhe casa entre inimigos); não portada.
3. O passo de ficar em frente do alvo (classe 11 1 e classe 8 3 em reta): não portado (precisa da busca de casa em linha).
4. O andar até lançar não tem o passo de recuo (distância menor que o alcance mínimo) nem o ajuste de linha (§17).
5. classe 4 3 sem inimigo, e fases sem o feitiço no IA 110 a 121: o jogo falha; aqui o passo não faz nada.
6. classe 12 4 e outros "anda para longe": a regra simplificada da §14.

## 92. monstro da IA 22 (IA 22) portado e levantamento dos modelos do caminho jogável (T191)

**Levantamento (pacote `monstros.txt`, coluna da IA, cruzada com `grupos-mapas.txt` e `grupos-fixos.txt`).** Os monstros dos mapas de
Incarnam (10240 a 10370, incluindo as salas 10360 a 10364), das salas 2073 a 2083 e dos arredores de Astrub (7300 a 8000) usam só
as IA 2 (agressiva), 3 (distância) e 0 (em branco; os monstros 999 e 1003 de Incarnam). As três estão portadas. O pacote tem
30 números de IA nos monstros: 0, 1, 2, 3, 10, 11, 15, 16, 17, 18, 20, 22, 23, 30, 52, 100, 102, 107 e 110 a 121. O jogo só trata
1, 2, 3, 10, 11, 17, 18, 20, 22, 23, 100, 102, 107 e 110 a 121; os números 15, 16, 30 e 52 (um ou dois monstros cada) caem na IA
em branco do jogo, que não faz nada e encerra o turno, igual ao porte.

**Regra do jogo, IA 22 (monstro 1071, contagem 4, sem estado).** Cada passo: (1) a vulnerabilidade: se a PA base for menor que 14,
conta como feita; senão lança o 1039 em si e conta como feita se o lançamento valeu. (2) Feita: lança o 1041 (teletransporte) na
casa do inimigo mais perto; se lançou, anda para longe; se não lançou, anda até ele, tenta o 1041 de novo e, se lançou, anda para
longe; depois tenta invocar. (3) Não feita (PA 14 ou mais e o 1039 falhou): lança o melhor buff em si e anda até o inimigo. Sem
inimigo o 1041 não é lançado. Os graus do pacote têm 8 PA, então com os dados de hoje só vale o ramo (2).

**O que o porte faz.** `ia22_turn` (`crates/game-server/src/fight/ai/monstro da IA 22.rs`), escolhido por `monster_turn` para IA 22,
com os blocos já existentes (`try_cast_at`, `nearest_foe`, `move_near`, `far_from_foes`, `summon_step`, `get_buff_spell`). A PA
base é o `max_ap` do lutador. Nossa: sem atrasos de tempo e sem o pacote de ação extra que o jogo manda quando a vulnerabilidade
falha. Testes em `ai/ia22_tests.rs`: teletransporte e fuga, andar até o inimigo longe e depois o teletransporte, o ramo da
vulnerabilidade com 14 de PA base, o ramo do buff sem o 1039, e nenhum inimigo vivo.

**Falta.** IA 17 (monstro 1045): portada na volta seguinte (§93).

## 93. Monstro da IA 17 (monstro 1045) portado; todos os modelos do jogo estão portados (T193)

**Levantamento final.** Dos 30 números de IA dos monstros do pacote, o jogo trata 1, 2, 3, 10, 11, 17, 18, 20, 22, 23, 100, 102, 107 e 110 a
121; com a 17 todos estão portados. Os números 0, 15, 16, 30 e 52 caem na IA em branco (nada a portar). Só o monstro 1045 usa a IA 17.

**Regra do jogo, IA 17 (contagem 6, sem estado).** As listas saem dos feitiços do monstro, na ordem do jogo: invocações (efeito 181); corpo a
corpo (tipo 0, sem efeito 4 nem 6, alcance máximo menor que 3); longe (tipo 0, alcance máximo maior que 1, sem efeito 4 nem 6, salvo o
feitiço 805); salto (o último feitiço com efeito 4 ou 6). Cada passo, com `alvo` = o inimigo visível a 0 a 2 casas (a busca do §87, que agora
também deixa de fora as invocações estáticas na primeira passada):
1. com PA, tenta invocar, e de novo se não agiu. A busca de casa mais perto do inimigo do jogo só aceita casas de borda, que a função de vizinho do
   próprio jogo nunca devolve; logo ele só olha a casa em que está: o primeiro feitiço da lista que as regras aceitam ali é lançado ali. Um
   feitiço de alcance 4 a 4 (o do monstro 1045) nunca é lançado.
2. com PM e sem alvo, anda em volta do inimigo mais perto (`move_autour`, §76); se andou, o passo conta como feito e o alvo é lido de novo.
3. com PA e sem alvo, o salto no inimigo mais perto: na casa dele se o feitiço puxa (efeito 6); senão na primeira casa livre e andável ao lado
   dele na ordem `f`, `d`, `b`, `h` (nenhuma: casa 0).
4. ainda sem agir, com PA e sem alvo, o ataque longe; com alvo, o ataque corpo a corpo. O ataque lança na zona com mais inimigos (primeiro
   feitiço da lista com o máximo, `best_target_zone`, §87, casa de 15 a 463); sem zona, o melhor feitiço (`best_spell_for_target`, §50) no
   primeiro inimigo por vida, o mais fraco primeiro, para o qual há um.
5. ainda sem agir e com PM, anda em volta do inimigo mais perto. Sem PA e sem PM, o turno acaba.

**Peculiaridade mantida.** O lançamento do jogo devolve 0 quando valeu e outro código quando as regras recusam; salto e ataque devolvem a duração
do feitiço (300 no banco, nunca zero) nesse segundo caso. Logo um lançamento que valeu NÃO conta como "agiu" e o passo segue, e um que as
regras recusam conta. O porte mantém isso (`ia17_cast` devolve verdadeiro quando recusa). Nossa: sem atrasos de tempo; "estático" é a lista
de monstros que o jogo nunca carrega (§43 R12), pois o jogo lê um marcador do lutador que o porte não tem.

**Dados de hoje.** O monstro 1045 tem o feitiço 1071 (buff), 1074 (invocação, alcance 4), 1118 (salto, alcance 1 a 8, efeito 4) e 1115 (corpo a
corpo). Listas: invocações [1074], corpo a corpo [1115], longe vazia, salto 1118. Na prática: anda em volta, salta para o lado do inimigo, e
bate corpo a corpo; o buff 1071 e a invocação nunca são lançados pela IA 17.

**Testes** (`ai/ia17_tests.rs`, 9): listas por efeito e alcance; andar em volta do inimigo longe; salto na primeira casa livre ao lado do inimigo
sem PM; ataque corpo a corpo com alvo a menos de 2 casas e sem salto; ataque longe sem salto; invocação de alcance 4 nunca lançada;
invocação de alcance 0 lançada na própria casa; busca do inimigo (invocação só quando é tudo que resta); sem inimigo vivo nada acontece.

**Falta.** Nada dos 25 modelos. Seguem os pontos dos §88 a §91 (IA 110 a 121 com invocador nulo, ficar em frente do alvo, recuo por alcance
mínimo; IA 20 com inimigo longe).

## 94. IA 110 a 121: ficar em frente do alvo e recuo por alcance mínimo (T270)

- **Ficar em frente (`move_in_front`, fecha a pendência 3 do §91).** O monstro com PM e fora da casa vizinha ao alvo escolhe,
  nas quatro retas que passam pelo alvo, até o alcance do feitiço, a casa livre mais perto de si (a primeira ganha o empate;
  uma reta para na primeira casa não andável ou ocupada) e anda o caminho mais curto até ela, na conta dos PM, parando na
  primeira casa em reta com o alvo. Ours: não há a checagem de glifo do jogo nas casas.
- **Onde entra.** Classe 11, fase 1: o 434 não foi lançado, o alvo não está em reta dentro do alcance e o passo andou:
  `próxima(0,4,1500)`. Classe 8, fase 3: o 150 não foi lançado e o alvo já está em reta: se o passo andou, `próxima(2,2,2000)`.
- **Recuo (`retreat_for_min_range`, fecha a pendência 4 do §91, só nos IA 110 a 121).** O alvo mais perto que o alcance mínimo do
  feitiço (e não vizinho, e sem poder lançar da casa de agora): até 30 vezes o monstro procura um vizinho mais longe do alvo de
  onde o feitiço alcança, e anda até a casa achada (cabendo nos PM), sem seguir para o andar comum. Ours: o vizinho tem de ser
  andável e livre. O andar comum do §17 dos outros modelos (IA 102) segue sem recuo.
- **Falta (fechado na T290, §95):** passos que leem o invocador nulo, invocação das classes 10 e 5, IA 20 com inimigo longe e
  o passo que evita armadilha.
- **Testes** (`ai/ia110_121_tests.rs`): passo para a reta, sem passo ao lado do alvo ou sem PM, recuo até o alcance mínimo.

## 95. O que sobrava de S9 (T290, 18/12/2026)

- **Invocador nulo (IA 110 a 121).** O jogo trata o invocador de dois jeitos. As funções de ajuda (`moveToAttack`, `tryCastSpell`) aceitam alvo nulo e não fazem nada: esses passos seguem sem efeito e a máquina segue contando. Os passos que leem a célula do invocador antes de olhar o feitiço (`canLaunchSpell(..., invocador.getCell())`) falham: a máquina para ali e a vez fica para o relógio. No porte, `friend_phase` e a fase 1 da classe 5 param a máquina (`Machine::stop`) quando não há invocador; a fase 0 da classe 2 (feitiço 23) é a versão que não lê a célula e fica sem efeito. A fase 3 da classe 4 sem inimigo também falha (célula de nada) e para a máquina.
- **Invocação das classes 10 e 5.** A fase 2 da classe 10 (`(113, 2)`) e a fase 0 da classe 5 (`(117, 0)`) chamam `summon_step` (o `invocIfPossible` do jogo); a da classe 10 grava `(1, 3, 1500)` se invocou, a da classe 5 só o tempo 1500.
- **IA 20 com inimigo longe.** Quando o inimigo não está ao lado depois de andar, o ataque (feitiço 949) vai a uma célula do caminho até ele: das duas primeiras casas do caminho guloso (a de menor distância ao inimigo a cada passo), a última que não é a do inimigo nem uma glifo do monstro; sem nenhuma, a casa vizinha na direção do inimigo (nada se ocupada). **Nossa:** o caminho é o guloso de quatro direções, não o `getShortestPathBetween` do jogo.
- **Passo da armadilha (IA 2 e IA 3, fase 6).** Com feitiço de armadilha (tipo 5) e um inimigo, as casas que o jogo lista ao redor do inimigo (livres, andáveis, sem armadilha, e as vizinhas livres delas) menos as vizinhas do monstro e a do inimigo; sorteia-se uma e tenta-se cada armadilha nela; se lançou, grava `(2, 2)`. As casas com armadilha já ficam de fora da lista (`cells_around`). O buff de inimigo (132) segue de fora.
- Testes: `ai/ia110_121_tests.rs`, `ai/glyphs_tests.rs` e `ai/tests.rs`.

## 96. Buff de inimigo na fase 6 (T297, 18/12/2026)

- A IA do coletor (modelo 7) já estava feita em `fight/ai/ia7.rs`; o que faltava de S9 era só o buff de inimigo.
- **Fase 6 (IA 2 e IA 3), antes da armadilha.** Com feitiço de tipo 2 e um inimigo vivo: para cada inimigo (na ordem dos lutadores) e cada feitiço de tipo 2, o feitiço com o efeito 132 pula o inimigo que tem mais de 2 buffs postos pelo time do monstro ou no máximo 1 posto por outro. Senão anda até o alcance (`move_to_cast`; estado fase 2, contagem 3), ou, se já alcança, lança (fase 0, contagem 5) e a fase acaba. Sem nada, segue a armadilha e depois a caminhada (§95). `Fight::ia2_enemy_buff`.
- **Nosso.** O tempo de espera que o jogo guarda no estado (`pm * 200` e outros) não conta, como nas outras fases. Testes: `ai/tests.rs` (lança antes da armadilha; 132 pula com 1 buff e com mais de 2 do time do monstro).
