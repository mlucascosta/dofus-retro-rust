# 43 — Efeitos de feitiço (S7)

Fonte: o servidor de referência original (the reference, `fight/spells/ e `common/, no
`the notes`, ramo `original`, pasta `servidor-java/game/`), lido em 25/11/2026. Descrição com palavras próprias;
o código está em `crates/game-server/src/fight.rs` (`Fight::cast`, `apply_effect`), `spells.rs` e `formulas.rs`.
**Estado: lida do the reference, não provada contra o `the server` rodando.**

Os efeitos são aplicados na ordem em que estão no nível do feitiço (`feiticos.txt`), uma mensagem `GA` por mudança, como
na referência. Cada efeito usa os dois primeiros valores do pacote (mínimo e máximo do sorteio). Os números que são
nossos estão marcados "nosso".

## Grupo 1 — vida: roubo (91 a 95) e cura (108)

### Roubo de vida (91 a 95)

Cada efeito é o dano direto de mesmo lugar (91 com 96 água, 92 com 97 terra, 93 com 98 ar, 94 com 99 fogo, 95 com 100
neutro): o elemento e o sorteio são os mesmos.

1. O dano é calculado com as fórmulas do dano direto (`formulas::damage`, `spec 42` §2).
2. O dano é cortado na vida que o alvo tinha (a referência corta antes de mandar a mensagem).
3. O alvo perde esse dano. Como no dano direto, um personagem atingido também perde a décima parte do dano da vida
   máxima (erosão).
4. O lançador recupera a metade do dano cortado (divisão inteira), sem passar da vida máxima dele.
5. Mensagens, nesta ordem: `GA;100;<lançador>;<alvo>,-<dano>` e, depois, `GA;100;<alvo>;<lançador>,+<cura>` (o ator da
   cura é o alvo, como na referência). A cura é mandada mesmo quando é zero.

Só vale contra um inimigo vivo no alcance. Um feitiço que mistura roubo com cura é recusado (regra nossa, ver §4).

### Cura (108)

A cura é a fórmula da cura de feitiço da referência (`Formulas.calculFinalHealCac`, não a de item):

- `cura = sorteio × (100 + inteligência) / 100 + curas / 2`, com a inteligência negativa contando como 0, a metade das
  curas (178) tirada antes da soma (divisão inteira), e o total cortado para inteiro.

> **Correção da spec 42 §3.** A tabela da spec 42 dizia `sorteio × (100 + inteligência) / 100 + curas`. Essa é a fórmula
> `calculFinalHeal`, de item. A cura de feitiço usa `calculFinalHealCac`: as curas entram pela metade. O código
> (`formulas::heal`) segue a de feitiço desde esta volta.

- Alvo: um aliado vivo (o próprio personagem conta) no alcance; pode ser qualquer aliado, não um monstro.
- Não passa da vida máxima: o que falta é o teto. Abaixo de 1 não cura (a referência não aplica nada).
- Mensagem: `GA;108;<lançador>;<alvo>,<cura>`, sem sinal, mesmo quando é zero.

## Grupo 2 — PA e PM: roubo e remoção (84, 77, 101)

Pontos perdidos (`Formulas.getPointsLost`, a mesma regra para PA e PM): para cada ponto, um sorteio de 0 a 100 é comparado
com `arredondar(pontos que restam do alvo / pontos do turno × esquiva do lançador / esquiva do alvo × 0,5 × 100)`; perde o
ponto se a chance for maior ou igual ao sorteio (`formulas::points_lost`, `spec 42` §3). A esquiva é a de PA (160) para
PA e a de PM (161) para PM. Nunca se perde mais do que o alvo tem (regra nossa, cobre o caso de chance zero com sorteio
zero na referência).

- **Remoção de PA (101)**: o alvo perde os pontos. Mensagens: `GA;308;<lançador>;<alvo>,<não perdidos>`, se algum ponto
  foi esquivado, e `GA;101;<alvo>;<alvo>,-<perdidos>`. O ator da linha de perda é o próprio alvo, como na referência.
- **Roubo de PA (84)**: o alvo perde os pontos como na remoção, e o lançador ganha o mesmo total. Mensagens:
  `GA;308;<lançador>;<alvo>,<não perdidos>` se houve esquiva; `GA;101;<lançador>;<alvo>,-<perdidos>,<duração>` (ator é o
  lançador, como na referência); e, para o lançador, `GA;111;<lançador>;<lançador>,+<perdidos>` (nosso, ver Dúvidas).
- **Roubo de PM (77)**: igual ao de PA, com `GA;309` para a esquiva, `GA;127;<lançador>;<alvo>,-<perdidos>,<duração>` e o
  ganho `GA;128;<lançador>;<lançador>,+<perdidos>` (nosso). Custa só PA, como os outros feitiços.

A duração do `GA` (terceiro campo) vem do `turns` do pacote na referência; a tabela não traz a duração, então
mandamos `1` (o valor que a referência guarda quando a duração é zero; nosso). Efeito imediato: o alvo perde e o lançador
ganha agora, no turno em curso. Os buffs com duração (que continuariam nos turnos seguintes) ainda não são guardados.

### Ficou de fora neste grupo

- **Ganho de PA ou PM (111, 128, 78)**: a referência guarda um buff com duração (111 com o feitiço 115 se repete; no
  caso do lançador ele chama `setCurPa`). Como o efeito cai num alvo escolhido (o próprio lançador ou um aliado), e a
  mira de aliados serve só a cura, ficou para o grupo 4, junto com os buffs.
- **Remoção de PM (127)** (`applyEffect_127`): para cada alvo, o sorteio do efeito é dado a ele; os pontos perdidos vêm
  de `getPointsLost` com a esquiva de PM (161). O que sobrou do sorteio sai como `GA;309` do lançador. O que foi perdido
  vira um buff de 127 com o valor perdido e os turnos do efeito (`addBuff`, sem mensagem ao ser posto). A mensagem
  `GA;127;<alvo>;<alvo>,-<perdidos>` só sai quando os turnos são 0 ou 1 (condição da referência). A PM atual não muda
  na hora (a referência não chama `setCurPm` em 127): a perda vale a partir do início do próximo turno do alvo, lida do
  buff (volta 2). Dúvida: sem a mudança imediata, a PM mostrada no próprio turno pode diferir do cliente.
- **Efeitos 168 e 169** (PA/PM): não lidos nesta volta.
- Alvo com esquiva zero conta como 1 (o que a referência faz em `formulas::points_lost`; igual para as duas esquivas).
- Buffs 788 (com valor 101: a perda vira ganho do alvo) e 106 (redirecionamento para o lançador).

## Grupo 3 — teleporte e empurrão/puxão (4, 5, 6)

Lidos no the reference: `applyEffect_4`, `_5` e `_6` () e `PathFinding.newCaseAfterPush` (`common/).

- **Teleporte (4)**: o lançador vai para a casa do feitiço, se ela é andável na luta e nenhum lutador vivo está lá. Se
  não for, nada acontece (o PA é gasto). Mensagem `GA;4;<lançador>;<lançador>,<casa>`. Nosso: a mira é uma casa livre no
  alcance, não um lutador; o feitiço de teleporte não se mistura com cura nem com dano (recusado).
- **Empurrão (5)**: o alvo, na casa do feitiço, anda `distância` casas na direção que vai da origem (a casa do lançador,
  porque o alvo está na casa do feitiço) para o alvo. Para antes de uma casa que não é andável na luta ou que um lutador
  vivo ocupa. Se não andou, nada é mandado. Mensagem `GA;5;<alvo>;<alvo>,<casa nova>`.
- **Puxão (6)**: o mesmo, na direção oposta (para a origem). Mensagem `GA;5;<lançador>;<alvo>,<casa nova>`: a referência
  manda o tipo 5 também para o puxão, com o lançador como ator.
- **Distância**: o primeiro valor do efeito (`args[0]`, o mínimo do nosso pacote), fixo, como na referência (o sorteio não
  é usado).
- Alvo: um inimigo vivo na casa (como no dano). A referência empurra qualquer lutador da área; a nossa mira é uma casa.

### Ficou de fora neste grupo

- **Dano de empurrão contra obstáculo**: na referência, quando o alvo bate numa parede ou num lutador com distância
  restante, sofre `(8 + 1d8 × nível / 50) × distância restante`, e quem está atrás também sofre metade. Não ficou feito:
  falta o nível do lançador na luta (o `Hero` não guarda nível) e o dado `1d8` (ours, a tabela não traz).
- Armadilhas no caminho (o empurrão para em armadilha e a chamada 'trap' da referência não existe na luta ainda).
- Alvo preso (`haveState(6)`, o que a referência chama de imune a empurrão) e o estado de "segurar" (`getIsHolding`).
- Condição de turno (`turns <= 1`) do teleporte: a tabela não traz a duração.

### Dúvidas

1. A direção entre duas casas (`getDirBetweenTwoCase`) não foi lida; usamos a diagonal que segue o vetor entre as
   casas (`diagonal_towards`, nosso). Para alvos fora de linha, pode diferir da referência.
2. Quando o empurrão bate e a referência faz o segundo empurrão a partir da casa do lançador com a distância andada,
   a nossa regra (andar o que dá, parar antes do obstáculo) dá o mesmo resultado para um alvo sozinho; não confirmado.

## Resumo dos ids deste grupo

| Id | Efeito | Mensagens |
|---|---|---|
| 91 a 95 | roubo de vida (água, terra, ar, fogo, neutro) | `GA;100` dano do lançador sobre o alvo, depois `GA;100` cura do alvo para o lançador |
| 108 | cura | `GA;108` lançador para o alvo |
| 101 | remoção de PA | `GA;308` esquiva, `GA;101` perda (ator é o alvo) |
| 84 | roubo de PA | `GA;308`, `GA;101` perda (ator é o lançador), `GA;111` ganho do lançador (nosso) |
| 4 | teleporte do lançador | `GA;4;<lançador>;<lançador>,<casa>` |
| 5 | empurrão | `GA;5;<alvo>;<alvo>,<casa>` |
| 6 | puxão | `GA;5;<lançador>;<alvo>,<casa>` (a referência manda tipo 5) |
| 77 | roubo de PM | `GA;309`, `GA;127` perda (ator é o lançador), `GA;128` ganho do lançador (nosso) |

## O que ficou de fora (grupo 1)

- Caminho de ataque corpo a corpo (`isCaC`): o servidor só lança feitiço; nenhum golpe de arma passa por aqui.
- Bônus de objeto por feitiço (`getValueOfClassObject`, ids 283 e 284) somados ao sorteio.
- Buffs do próprio lançador que mudam o dano ou a cura: a cura de 178 e 179 (que entram antes da fórmula na
  referência), 781 e 782 (mínimo e máximo do sorteio), 106 (redirecionamento para o lançador), 87 com o feitiço 1009
  (absorção), 107, 114, 79, 9, 138 e reenvio em `applyOnHitBuffs`. Os buffs ainda não são guardados (chegam no grupo 4).
- Dados `XdY+Z` do pacote: a tabela traz só mínimo e máximo, então o sorteio é uniforme entre os dois (igual ao dano,
  `spec 42` §4).
- Número de cor do `GA` de dano (o elemento, depois da vírgula): a referência manda; nós mandamos sem, como o dano direto.
- Verificações de monstro (`checkMonsters`, morte que encerra o turno) e a árvore de vida (`checkLifeTree`).
- Feitiço com duração (turnos maiores que zero): a referência guarda um buff; a tabela não traz a duração, então
  todo efeito aqui é imediato.

## Dúvidas

0. Grupo 2: a referência manda `GA` para o ganho do lançador em 84 e 77? Não há mensagem explícita no trecho lido
   (o ganho passa por `addBuff`); mandamos `GA;111`/`GA;128` para o cliente acompanhar. A conferir.
   Os números de duração e o `+` no ganho também são nossos.
1. A cura do roubo (`GA;100` do alvo) sai com sinal `+` no nosso código; a referência manda o número sem sinal. O
   cliente aceita `+` pelo que conhecemos, mas não foi provado contra o cliente original.
2. ~~A erosão usa o dano cortado ou o cheio?~~ Resolvida em 25/11: o cheio. A referência calcula a erosão dentro de
   `calculFinalDommagee`, antes de cortar o dano na vida do alvo (`applyEffect_91` e `_98` lidos).
3. Um feitiço que mistura roubo com cura é recusado nosso: a referência não foi lida para esse caso.
4. O alvo da cura é um aliado na célula; a referência pode usar a área do feitiço (não lida nesta volta).

## Grupo 4 — efeitos com duração e armaduras (25/11, revisão do autor da sessão)

Lidos no the reference: `Fighter.addBuff`, `refreshEndTurnShield`, `refreshEndTurnBuff`, `getFightBuffStats`,
`client/other/Stats.getEffect` e `addOneStat`, `SpellEffect.applyEffect_122` a `_126`, `_265`, `_266` a `_271`.
A tabela de feitiços passa a trazer turnos, chance e dados de cada efeito (gerador do `the data tools`,
commit `53ef4c1b`; formato `efeito,min,max,turnos,chance,dados`); o leitor aceita o formato antigo.

- **Valor**: o sorteio dos dados do efeito (`XdY+Z`, como a referência; `nd0+0` dá de 0 a n). Sem dados na linha, o
  sorteio uniforme entre mínimo e máximo de antes.
- **Quais efeitos viram buff**: características, perdas de característica, dano, dano %, resistências e suas perdas,
  esquivas, curas, e a armadura 265 (lista `STAT_BUFFS` do protocolo); a redução 105; os roubos de característica
  266 a 271 (o alvo ganha a perda 152 a 157, o lançador ganha a característica 123, 125, 119, 126, 124, 118). Os ids
  122 a 126 e 265 a 271 foram lidos; os outros da lista foram assumidos com o mesmo molde (a conferir um a um).
- **Mensagem**: `GA;<efeito>;<lançador>;<portador>,<valor>,<turnos>`, com os turnos já contados como abaixo; a 105
  não manda mensagem. O pacote de exibição dos buffs (`GIE`, `sendBuffPacket`) não é mandado ainda.
- **Contagem de turnos** (`addBuff`): feitiço-escudo (1, 4, 5, 6, 7, 14, 18, 20) lançado em outro ganha 1 turno;
  buff que o lançador põe em si ganha 1 turno (menos os efeitos 84 e 950, o feitiço 446, e os feitiços 114, 138 e 170,
  que não ganham); buff de monstro com 0 turnos vira -1 e dura a luta inteira.
- **Fim de turno** de um lutador: os buffs de feitiço-escudo que ele lançou, em qualquer lutador, perdem 1 turno; depois
  os buffs dele que não são de escudo perdem 1 turno; sai o que chega a 0 ou cujo lançador morreu. Chamado ao passar o
  turno do personagem e no fim do turno de cada monstro. A referência faz isso no fim do turno do dono (a conferir no
  `Fight`, que não foi lido).
- **Ficha com buffs**: a ficha base mais a soma dos buffs; cada número é lido como a referência lê
  (`Stats.getEffect`): força menos 157, inteligência menos 155, sorte menos 152, agilidade menos 154, vitalidade menos
  153, sabedoria menos 156, dano menos 145, alcance menos 116, PA mais 120 menos 101 e 168, PM mais 78 menos 127 e 169,
  cada resistência menos a sua perda, e um quarto da sabedoria somado às duas esquivas; 112 é guardado como 121.
- **Armadura** (`getArmorResist`): no dano, depois da resistência %, antes da fixa. Cada 265 conta pelo feitiço que a
  pôs: 1/452 só contra fogo, 6/453 contra terra e neutro, 14/454 contra ar, 18/451 contra água, com as características
  de quem lançou; qualquer outra conta contra tudo, com as do portador. Cada 105 conta contra tudo com as do portador.
  `valor × (100 + inteligência/2 + característica do elemento/2) / 100`. Quando passa de 0, sai `GA;105;<quem bate>;
  <alvo>,<armadura>` antes da mudança de vida.

Fora: ganhos de PA/PM com
duração (111, 120, 78) e perdas com duração (168, 169) continuam sem leitura (ver grupo 4b); veneno (dano com turnos)
continua imediato; retirada de buffs (`debuff`); o golpe
corpo a corpo do monstro não passa pela armadura.

## Grupo 4b — PA e PM com duração (volta 2 de 25/11)

Lidos no the reference: `applyEffect_101` (perda de PA), `_127` (perda de PM), `_128` (ganho de PM).

- **Perda de PA (101)**: para cada alvo, sorteio, `getPointsLost` com a esquiva de PA (160). O que sobra sai como
  `GA;308` do lançador. O perdido vira buff 101 com os turnos do efeito; `GA;101;<alvo>;<alvo>,-<perdidos>` sai **sempre**
  (sem turnos na linha). A PA atual do alvo cai na hora só se ele é quem está jogando (a referência faz
  `curFighterPa -= perdidos` só para o lutador da vez). Para os outros, a perda vale no início do próximo turno.
- **Perda de PM (127)**: como a de PA, mas sem queda imediata da PM; mensagem só com turnos 0 ou 1 (ver grupo 2).
- **Ganho de PM (128)**: buff 128 com o sorteio do efeito e os turnos; `GA;128;<lançador>;<alvo>,<valor>,<turnos>` (a
  mensagem do `addBuff`, com os turnos já contados). Se o alvo é o próprio lançador e ele está jogando, a PM sobe na hora
  (`setCurPm`; nosso: a mesma regra só para o lançador). O 115 (PM repetida entre alvos) não foi lido e segue como 128
  comum (ours, a conferir).
- **Início do turno**: a PA e a PM do lutador são a ficha (`max_ap`, `max_mp`) mais o que os buffs de PA e de PM dão, lido
  como `Stats.getEffect` sobre os buffs sozinhos: PA = 111 + 120 - 101 - 168; PM = 128 + 78 - 127 - 169. A ficha já
  inclui os objetos vestidos (o `Hero` os soma), por isso o delta vem só dos buffs, sem contar duas vezes.
- **Monstro**: a escolha do feitiço de dano confere a PA atual (`f.ap`), não a da ficha.

Ficou de fora: os ganhos 111 e 120 de PA e 78 de PM (sem feitiço lido), as perdas 168 e 169, o roubo de PA e de PM (84,
77) que ainda muda os pontos na hora sem buff (a conferir), e o 115.

Dúvida: a perda de PA com turnos 0 num monstro vira buff de -1 (dura a luta). É o que o código da referência faz; não
provamos que a tabela real traz turnos 0 para 101.

## Grupo 4c — vitalidade (125 e 153), volta 3 de 25/11

Lidos no the reference: `Fighter.getPdvMax` (base máxima + buffs 125 - erosão), `getPdv` (vida crua + buffs 125) e
`removePdvMax`.

- **Ao pôr o buff 125** com valor `v`: a vida e a vida máxima sobem `v` (na referência a vida lida é a crua mais o buff,
  e o máximo é a base mais o buff; pôr o buff muda os dois).
- **Ao acabar** (turnos zerados ou lançador morto, na contagem de fim de turno): a vida e a vida máxima descem `v`. A
  vida crua fica a mesma, então a vida lida volta a ser a crua.
- **Dano**: a referência tira o dano da vida crua; como a nossa vida já inclui o buff, o efeito é o mesmo.
- **Vida guardada depois da luta**: a vida crua, ou seja, a vida menos os buffs 125 ainda ativos (`hero_life`).
- **Perda 153**: não muda a vida nem o máximo em `getPdvMax`/`getPdv`; só baixa a característica de vitalidade (lida
  por `Stats.getEffect`). Ficou assim, sem efeito na vida.
- Mensagem: o buff 125 sai como os outros buffs de característica (`GA;125;<lançador>;<alvo>,<valor>,<turnos>`).

Dúvidas: (1) quando o buff acaba e a vida crua fica abaixo de zero, a referência não checa morte nesse momento; nós
também não (a conferir); (2) a cura não tem limite pelo máximo com buff: a referência usa `getPdvMax`, o que cobre.

## Grupo 4e — desfazer feitiço (132), volta 6 de 25/11

Lido em `SpellEffect.applyEffect_132` e `Fighter.debuff`.

- Para cada alvo: se está escondido, sai do esconderijo (não temos escondido: nosso, não tratado); depois `debuff`; por
  fim `GA;132;<lançador>;<alvo>`, depois de tudo.
- `debuff` percorre os buffs do alvo, nesta ordem de regra:
  - buff 293 fica;
  - buffs dos feitiços 52, 197 e 228 saem, sem mensagem;
  - buffs dos feitiços 431, 433, 437, 441, 443, 1104 e 1105 ficam;
  - os outros saem se são desfazíveis (`isDebuffabe`).
- Com o lançador igual ao alvo, cada buff desfeito de PA ou PM é desfeito também na pontuação atual, com mensagem:
  78 e 128 (ganho de PM): `GA;127` com `-valor` e a PM desce; 111 e 120 (ganho de PA): `GA;101` com `-valor` e a PA desce;
  168 (perda de PA): `GA;111` com `valor` e a PA sobe; 169 (perda de PM): `GA;128` com `valor` e a PM sobe.
- Desfazível: a referência põe `debuff = true` para os feitiços da sua lista (1, 4 a 7, 14, 18, 20, 45, 89, 99, 115, 126,
  127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701, 704) e para os efeitos 606 a 611,
  125 e 114. Os 101 e 127 postos por outro feitiço não saem. O 293 nunca sai. Nosso campo `Buff.debuffable` segue isso
  (a lista de feitiços está em `DEBUFF_SPELLS`); os outros efeitos com `debuff = false` na chamada não foram conferidos.
- Depois de tirar os buffs, a referência põe de volta os que ficaram (`TimerWaiter`, `addBuff` com envio desligado). Pela
  conta do próprio `addBuff`, os turnos ficam os mesmos; por isso não refazemos (nosso). Não mandamos o `GIE` de volta.

Dúvidas: (1) o escondido (`isHidden`) não existe no nosso servidor; (2) a referência usa a PM/PA atual sem o limite de
zero (nós cortamos em zero).

## Grupo 4d — chance do efeito (volta 5 de 25/11)

Lido em `SortStats.applySpellEffectToFight` (`fight/spells/).

- Um sorteio de 0 a 99 serve a lançamento inteiro (não um por efeito).
- Efeito com chance 0 ou 100: sempre aplica e não ocupa faixa.
- Os outros dividem o sorteio em faixas, na ordem da lista: aplica quando o sorteio é maior que o início da faixa e
  menor que o seu fim (`jet <= curMin || jet >= chance + curMin` pula). A faixa anda com a chance do efeito, aplicado
  ou não.
- Nosso: o sorteio vem de `roll(seed, 0)`; não é o sorteio da referência. Função `spells::chance_bands`.
- Dúvida: a referência usa outro sorteio para o feitiço 101 (ímpar de 1 a 75) e para o 574 (0 a 96), que não lemos com
  cuidado; ficaram com o sorteio comum (nosso). Também não lemos a cadeia de `applySpellEffectToFight` com a área (o
  índice `POnum` das células).

## Grupo 5 — bloqueado

**Grupo 5 (invocações 180, 181)**: bloqueado. Precisa do modelo de invocação no servidor Rust (um lutador novo com ficha
própria, do dono, com turno e morte próprios). Hoje `Fight` só tem personagens e monstros de grupo, e o `Fighter` da
referência é uma classe com várias subclasses (`MobFighter`, `SummonFighter`, `CloneFighter`, ...). Não lido nesta
rodada além do `addBuff` acima.


## Grupo 4f — veneno e cura ao longo do tempo (volta de 25/11, tarde)

- **Regra**: um dano (96 a 100), roubo de vida (91 a 95) ou cura (108) com turnos maiores que zero não age na
  lançada. Fica como buff do alvo, com o valor do sorteio da lançada e o efeito guardado para ser sorteado de novo.
  Confirmado em `SpellEffect.applyEffect_96` (linhas 2116 a 2150 e 2151 a 2230 do ramo `else`): sem ação de jogo, só
  `addBuff` com o efeito, 0 de valor e os turnos.
- **No início de cada turno do alvo** (depois de PA e PM, antes de `TurnStarted`): para cada efeito da lista
  `OVER_TIME_EFFECTS` (91 a 100 e 108, nessa ordem; a lista é a do the reference de código aberto, não achada no
   original: a conferir), cada buff desse efeito é aplicado de novo como efeito imediato do
  lançador, pelo mesmo caminho da lançada (`apply_effect` com 0 turnos). Sorteio com semente nova.
- **Morte**: se o alvo morre, o turno dele não acontece (sem `TurnStarted` nem jogada de monstro) e a luta segue
  com o próximo lutador vivo. Se a luta acaba, para.
- **Fim do turno**: o buff conta os turnos com os outros (`end_turn_buffs`).
- **Mensagens**: a lançada não manda nada; no turno, as mesmas mensagens do dano ou da cura direta.
- **Nosso**: a ordem dentro do início de turno; não mandar `TurnFinished` para quem morreu antes de jogar; a
  remoção pelo desfazer feitiço (132) tira o veneno, porque ele é desfazível (dúvida).
- **Dúvidas**: se o the reference manda um pacote de buff na lançada (o nono argumento de `addBuff`), não confirmado;
  a ordem exata do início de turno em relação ao pacote de estado (`states`).
- **Testes**: `a_poison_does_nothing_at_the_cast_and_takes_life_at_each_turn_of_the_holder`,
  `a_poison_that_kills_the_holder_ends_its_turn_before_it_plays`, `a_heal_over_time_heals_at_each_turn_of_the_character_and_not_at_the_cast`.

## Grupo 4g — invocações (partes a e b), volta de 25/11, tarde

- **O que é**: um lutador criado no meio da luta por um lutador (`SummonFighter`, lido de `fight/:
  guarda o invocador, tem a ficha de um monstro e, se o invocador é personagem, sobe as características 118, 119,
  123, 124, 125 e 126 pelo nível dele sobre 100). Ainda não ligamos o bônus de nível (ver dúvidas).
- **Regras nossas que hoje valem**:
  - `Fight::summon(owner, sheet, cell)` põe o lutador na mesma equipe do invocador, com id abaixo dos ids de monstro
    (menor id da luta menos 1), na ordem de turnos logo depois do invocador, e devolve o id. Célula ocupada por
    lutador vivo: recusa (None).
  - Ele joga como um monstro (`monster_turn`), contra o primeiro lutador vivo da outra equipe (`foe_of`). Um monstro
    do grupo continua jogando contra o primeiro personagem vivo.
  - Não conta para o fim da luta: `outcome` só olha os lutadores sem invocador. Por isso um personagem morto perde a
    luta mesmo com a invocação viva.
  - Morte: quando o lutador morre (dano, roubo de vida), as invocações dele morrem na hora, sem turno próprio
    (`kill_summons`). Sem XP nem drop (ficam fora de `foes`).
  - Dano e erosão: a invocação não é personagem, então não perde vida máxima pela erosão.
- **Não feito (volta seguinte)**: a mensagem para o cliente (`GM|+` da invocação e a nova ordem de turnos) — `summon`
  ainda não manda nada; quem chamar precisa mandar essas mensagens. A invocação 181 (grau do monstro) e 180 (clone do
  lançador) pedem essa mensagem.
- **Dúvidas**: o bônus de nível da ficha (`getBaseStats`, invocador personagem) não está ligado; se o the reference manda o
  lutador novo no `GM|+` com a ficha já boa, a ordem exata das mensagens; se os monstros do grupo atacam as invocações
  (aqui não: só atacam personagens, por ser a regra atual de `target`).
- **Testes**: `a_summon_takes_the_turn_after_its_summoner_on_a_free_cell_and_a_taken_cell_is_refused`,
  `a_summon_plays_like_a_monster_against_the_other_team`, `a_summon_dies_with_its_summoner`.

## Grupo 4h — mensagens da invocação (volta de 25/11, noite)

- **O que é**: quando `Fight::summon` põe a invocação na luta, o cliente precisa saber dela: as duas mensagens que
  o servidor manda para a luta, na ordem.
- **Regras e mensagens**:
  1. `GA;181;<lançador>;<corpo>`: o corpo é a linha de ator de um lutador-monstro, sem o prefixo `GM|`. Lido de
     `MobFighter.getGMPacketParts` e `Fighter.getGmPacket`: `+<célula>;1;0;<id>;<monstro>;-2;<figura>^<tamanho>;<grau>;`
     `<cor1>;<cor2>;<cor3>;0,0,0,0;<vida máxima>;<PA>;<PM>;<equipe>`. Ou seja, o corpo sai do `Look` do grau (o monstro,
     o grau, figura, tamanho e cores de `monstros.txt`) e das características do lutador já criado.
  2. `GA;999;<lançador>;GTL|<ordem de turnos>`: a nova ordem, com a invocação logo depois do lançador.
- **Nosso**: o formato é o que o the reference monta (ver acima), mas não foi conferido com o cliente do jogo; a ordem das
  duas mensagens também é a que a dúvida abaixo põe em aberto. Não há uma linha de ator de lutador já escrita no
  servidor (`GIC` só manda a célula), então esta é a primeira.
- **Feito**: `Sheet` ganhou `look` (`monsters::Look`, lido do modelo do grau em `with_sheets`); `Fight::summon_messages`
  monta as duas mensagens; teste `a_summon_sends_its_actor_line_and_the_new_turn_order` (escreve as duas com `write`).
- **Não feito**: ainda ninguém chama `summon_messages` (a volta seguinte, efeito 181, chama); o bônus de nível
  (`getBaseStats`) não entra nas características da linha.
- **Dúvidas**: se a linha de ator de invocação do the reference leva a equipe no fim (aqui leva); se o cliente aceita `GA;181`
  sem a mensagem `GM|` antes.

## Grupo 4i — efeito 181 (invocação de monstro), volta de 25/11, noite

- **O que é**: o efeito 181 do feitiço põe uma invocação do lançador (`SpellEffect.applyEffect_181`, lido antes).
- **Regras (lidas)**: age só se a célula alvo não tem lutador e se as invocações vivas do lançador são menos que o
  limite (efeito 182; personagem: base 1).
- **Argumentos**: o primeiro é o id do monstro, ou vários separados por `:` (sorteia um); o segundo é o grau, ou vários
  (sorteia um). Grau que o monstro não tem: um grau qualquer do monstro sorteado. Sem monstro: nada.
- **Nosso**:
  - `feiticos.txt` agora aceita lista com `:` nos dois primeiros argumentos (`Effect::min_list`/`max_list`; `min`/`max`
    continuam o primeiro valor). A linha é dividida só nos seis primeiros `:`, porque o último campo (efeitos) pode ter
    listas. `Effect` deixou de ser `Copy` (tem vetores); sem mudança de regra.
  - O alvo de feitiço de invocação é o próprio lançador (a célula é o que importa); não se mistura com cura, dano nem
    teleporte (regra nossa).
  - O limite: 1 + soma dos valores dos buffs de efeito 182; nada dá esses buffs ainda. Ou seja, sem 182 o limite é 1.
  - `Fight::with_summon_sheets` recebe as fichas de todos os graus do `monstros.txt` (`Monsters::sheets`, cópia por luta;
    custo nosso). Luta sem fichas: o efeito 181 não faz nada.
  - Sorteio com a semente do feitiço (`spells::pick`), como o dano.
- **Feito**: `Fight::summon_effect` (efeito 181 em `apply_effect`), `Fight::summon_limit`, `Fight::summon_messages`
  (grupo 4h), `spells::pick`, `SUMMON_EFFECT`. Mensagens `GA;181` e `GA;999` saem por `summon_messages`.
- **Testes**: `an_effect_argument_may_be_a_colon_list...` (leitura), `a_summon_spell_adds_one_summon_on_a_free_cell_up_to_the_limit`
  (pela `Fight::cast`: uma invocação, o limite, célula ocupada, sem fichas), `a_summon_sends_its_actor_line_and_the_new_turn_order`.
- **Dúvidas**: se a Java põe o alvo na célula e não no lançador (aqui é o lançador, a célula vai à parte); se o
  limite de personagem é 1 mesmo sem o 182 (é nosso); a semente do sorteio de grau não é a do the reference.

## Pendências desta rodada (25/11, voltas 4 a 9 da fila)

- **Veneno (volta 4), feito na volta de 25/11 tarde (grupo 4f)**; o texto abaixo é o histórico da busca:: o `applyBeginingBuff` (buffs que agem no início do turno, `Fighter.applyBeginningTurnBuff`)
  e a lista `Constant.BEGIN_TURN_BUFF` (`kernel/, 4744 linhas) não foram encontrados nas faixas lidas de
   (linhas 20 a 350, 1040 a 1100, 2580 a 2880, 3050 a 3490, 4100 a 4390, 4560 a 4808). Sabemos: o veneno
  é o efeito 96 a 100 com turnos maiores que zero (`applyEffect_100`, ramo `else` que põe o buff com valor 0);
  `isPoison` vale para os feitiços 66, 164, 71, 196, 219, 181 e 200. Falta ler o método e a lista.
  - **Localizado (volta 4, 25/11 tarde)**: o disparo do início de turno está em , linhas 801 a 810
    (`applyBeginningTurnBuff(Fight)`): percorre a lista `Constant.BEGIN_TURN_BUFF` na ordem da lista e, para cada
    buff com esse id, chama `applyBeginingBuff(fight, this)`. A ordem é a da lista, não a dos buffs.
  - **Localizado**: `SpellEffect.applyBeginingBuff(Fight, Fighter)` em , linhas 450 a 457. Guarda os
    turnos, põe os turnos em -1 (assim o efeito age como direto, não como buff), chama
    `applyToFight(fight, caster, [fighter], false)` e devolve os turnos. Ou seja, o veneno sai pelo caminho de dano
    direto do próprio efeito (`applyEffect_100`), com o lançador original como causador.
  - **Não achado ainda**: `Constant.BEGIN_TURN_BUFF`. Lidas e sem a lista:  linhas 1 a 420 (constantes
    e `HUNTING_QUESTS`), 1000 a 1025, 2000 a 2025, 3000 a 3025, 4690 a 4744 (fim). Próximo passo: ler em janelas de 120
    linhas as faixas 420 a 1000, 1025 a 2000, 2025 a 3000 e 3025 a 4690; ou procurar um `int[]` com ids de efeito perto
    de funções `isPoison`/`isTypeWeapon`. Não copiar a lista; só os ids, e dizer no código que é lida do the reference.
  - Também não lidos:  linhas 120 a 800 e 920 a 1049 (o `Fighter` tem `fightBuffs`, `getTotalStats`,
    `critStrikeCheck` e `getPa`/`getPm` nas linhas 801 a 920, já vistas). Nosso lado: `fight.rs` precisa de um ponto
    onde o início de turno aplique os buffs da lista (depois de PA e PM definidos, perto de `next_turn`).
- **GIE (volta 7), não feito**: `Fight.sendBuffPacket` não foi achado nas faixas lidas de  (6267 linhas).
- **Invocações 180 e 181 (volta 8), parte a e b feitas (grupo 4g); mensagem e 180/181 não feitas**: o lutador criado no meio da luta é trabalho grande (um tipo novo na
  luta, turno e morte próprios, saída com o invocador); não começado nesta rodada.
- **Para a próxima rodada (25/11, fim da tarde)**: (1) mensagem `GM|+` da invocação e nova ordem de turnos, ligada a
  `Fight::summon` (ver `session.rs` e `retro-protocol/src/map.rs`, `ActorChange`); (2) efeito 181 (ler
  `SpellEffect.applyEffect_181`, entre as linhas 3700 e 3900 de `fight/spells/) e 180; (3) a morte
  das invocações foi feita como regra nossa, sem ler `Fight.onFighterDie` no the reference: conferir.
- **IA dos monstros (volta 9), não feita**: depende de ler `fight/ia/` inteiro; não começado.

## Para a próxima rodada (25/11, noite)

- **Feito nesta noite**: mensagens da invocação (grupo 4h, `Fight::summon_messages`) e efeito 181 (grupo 4i,
  `Fight::summon_effect`, pela `Fight::cast`, com `Fight::with_summon_sheets` e leitura de listas `:`).
- **Não feito**: (a) efeito 180 (clone do lançador): exige a linha de ator de um personagem, que não existe no servidor
  (a de monstro existe, em `summon_messages`); começar pelo caso de monstro, depois o de personagem com a ficha dele;
  (b) efeito 182 (limite de invocações) ainda não dá buff, então o limite é 1 sempre; (c) IA dos monstros (S9), não
  começada: ler `fight/ia/ em janelas de 80 linhas, portar só a ia 1 (aleatória) ou 2 (agressiva);
  o `monster_turn` atual já tem o alcance e o feitiço de dano do grau.
- **Pontos a conferir**: o formato da linha de ator de invocação (ver grupo 4h) contra o cliente; se a `GA;181`
  precisa de `GM|` antes; a cópia de `monsters.sheets()` por luta (custo) deve virar `Arc` se pesar.
- **Ponto de partida**: `Fight::summon_effect` e `Fight::summon_messages` em `crates/game-server/src/fight.rs`.

## Testes

- `formulas::tests`: cura pela fórmula de feitiço (`heal_rides_on_intelligence_and_adds_half_the_heals`) e elemento
  do roubo igual ao do dano na mesma ordem (`steal_effects_keep_the_element_of_the_damage_in_the_same_order`).
- `retro-protocol` (`fight.rs`): `GA;108`, `GA;101`/`111`/`127`/`128` e `GA;308`/`309` ida e volta (`life_heal_and_ap_actions_round_trip...`); `GA;108` sem sinal.
- Grupo 2 (`fight.rs`): `an_ap_steal_moves...`, `a_target_with_no_ap_loses_none...`, `an_mp_steal_moves...`, `an_ap_removal_takes_points...`; as provas de conservação (o que o alvo perde é o que o lançador ganha) não dependem do sorteio.
- Grupo 3 (`fight.rs`): `a_push_moves_the_target_one_cell_away_from_the_caster`, `a_push_into_a_fighter_or_a_wall...`, `a_pull_moves_the_target_one_cell_towards_the_caster`, `a_teleport_moves_the_caster...`; protocolo `GA;4` e `GA;5` ida e volta.
- `game-server` (`fight.rs`), pela `Fight::cast`:
  - `a_life_steal_takes_the_damage_and_gives_the_caster_half_of_it`;
  - `a_life_steal_is_cut_at_the_life_the_target_had_and_heals_no_more_than_the_missing_life`;
  - `a_heal_gives_an_ally_or_the_character_life_up_to_its_maximum`;
  - `a_spell_that_mixes_a_heal_with_a_hit_is_refused`.

## Volta 1 de 25/11, tarde — características e números da ficha de monstro

Fonte: a referência (`MonsterGrade`). A ficha de monstro (`monstros-fichas.txt`) pode trazer dois campos a mais depois
das magias: `c1,...,c5` e `i1,...,i4`. A ficha de 9 campos continua válida (sem características). A linha com 11 campos
tem de ter exatamente 5 características e 4 números; senão é recusada com o número da linha.

Ligação às estatísticas do grau (`FightStats::of_monster_grade`):

- c1→118 (força), c2→124 (sabedoria), c3→126 (inteligência), c4→123 (sorte), c5→119 (agilidade);
- i1→121 (dano), i2→138 (dano em percentagem), i3→178 (curas), i4→182 (invocações);
- depois, como a referência faz para um grau com mais de cinco resistências (as nossas têm sete), a sabedoria 124 é
  substituída por (sexta resistência, a esquiva de PA) × 3. Lemos isso como regra do grau, valendo também para a ficha de
  9 campos (sem características); é a leitura adotada aqui e fica registrada.

O limite de invocações de monstro (182) passa a vir do quarto número `i4`. Testes em `monsters.rs`: a ficha com os dois
campos, a ficha sem eles e as linhas ruins.

## Volta 2 de 25/11, tarde — alvos por área (`feiticos-alvos.txt`)

Fonte: `Spell.SortStats.applySpellEffectToFight` da referência. Cada nível de feitiço pode ter uma linha em
`feiticos-alvos.txt`: `feitico:nivel:area:alvos`.

- `area`: duas letras por efeito, na ordem dos efeitos (a forma e o tamanho da zona, lidos por `sight::read_zone`);
  `-` quando não há área. Um efeito sem área, ou sem a linha do nível, atinge só a célula alvo (forma `P`).
- `alvos`: um número por efeito, separado por `,` (o número de alvo do efeito, `TE`); `-` quando não há. Um número que
  falta vale 0.

Recusados com o número da linha: nível que não está em `feiticos.txt`, área com tamanho diferente de duas letras por
efeito, mais alvos do que efeitos, número que não é número. O arquivo é opcional: sem ele, cada efeito tem a área de uma
célula e `TE` 0. O carregador (`spells::load`) lê o arquivo só quando ele existe.

Ainda não ligado à lançada: `SpellLevel::zone(num)` e `SpellLevel::target(num)` são a leitura; a escolha dos alvos em
`Fight::cast` vem na volta 3. Testes em `spells.rs`: leitura com área e alvos, nível sem área, linhas ruins e o carregador
com e sem o arquivo.

## Volta 3 de 25/11, tarde — o lançamento escolhe alvos pela área e pelo número de alvo

Fonte: `Spell.SortStats.applySpellEffectToFight` da referência. Para o efeito de número `num` (na ordem do nível):

- as células são a área do efeito em volta da célula escolhida (`sight::zone`, a forma e o tamanho de `num*2`), com o
  lançador como origem da direção; o bit 5 do número de alvo (`TE`) põe a célula do lançador entre as células;
- atinge o lutador vivo que está numa dessas células e passa em todos os bits ligados de `TE`: 1 não aliado; 2 não o
  lançador; 4 aliado; 8 invocação; 16 não invocação; 32 o lançador; 64 aliado e não o lançador; 1024 ninguém. `TE` 0
  atinge todos da área, aliados e o lançador incluídos;
- a lista de cada efeito é aplicada na ordem dos lutadores da luta; lista vazia, nada. Cada alvo recebe a semente do
  lançamento, e os seguintes uma semente deslocada pelo seu número (o primeiro fica igual ao de antes).

Mudanças no código (`fight.rs`):

- `Fight::cast`: a célula precisa existir no mapa e estar no alcance; não precisa haver lutador nela. Saíram as recusas
  "a magia de dano só vai num inimigo", "a cura só vai num aliado", "magia de benefício só num vivo", "cura com dano", "teletransporte
  misturado" e "invocação misturada" (não estão na referência). Os checks de PA e de alcance ficam.
- `Fight::apply_spell` (novo): sorteio de chance uma vez, depois o laço dos efeitos com `effect_targets`.
- `Fight::effect_targets` e a função `passes` (os bits de `TE`).
- o teletransporte e a invocação (181) continuam atuando uma vez, sobre o lançador e a célula, como antes: a regra de
  célula deles não foi conferida na referência e fica nas pendências.
- a IA do monstro (`cast_without_moving`) escolhe a mesma magia e a mesma célula de antes (o inimigo mais perto) e
  aplica a magia pela mesma regra; a escolha da IA continua nossa até a referência ser conferida.

Testes em `fight.rs`:
- `a_damage_and_a_heal_in_one_cast_hit_the_enemy_and_heal_the_caster` (dano com alvo 1 e cura com alvo 32 num lançamento);
- `an_area_effect_hits_every_enemy_of_its_zone` (duas vítimas na área);
- `target_zero_hits_an_ally_standing_in_the_area` (alvo 0 atinge a invocação aliada e o inimigo na área);
- os testes com regra inventada foram adaptados (dizem isso no nome): uma célula vazia no alcance já é alvo válido;
  a cura num monstro com alvo 4 não o cura; a mistura de teletransporte com dano não é recusada.

## Regras de lançamento — volta 1 de 25/11, noite (leitor dos campos novos)

Fonte: a referência (`Fight.canCastSpell1`, `Fight.canLaunchSpell`, `Fighter.refreshLaunchedSort`) e o gerador da sala
suja, que passa a escrever a linha de `feiticos-alvos.txt` com dez campos:
`spell:level:area:targets:line:empty:per_turn:per_target:cooldown:modifiable_range`.

Campos novos de cada nível (`SpellLevel`):

- `line_only` (`line`): 1 = o feitiço só lança em linha reta;
- `needs_empty` (`empty`): 1 = pede célula vazia; o valor é guardado, mas a checagem de lançamento não o usa;
- `per_turn`: vezes por turno que o lançador pode lançar o feitiço (0 = sem limite);
- `per_target`: vezes por turno sobre o mesmo alvo (0 = sem limite);
- `cooldown`: turnos até poder lançar de novo (0 = sem espera);
- `modifiable_range` (`modifiable_range`): 1 = o alcance do lançador (efeito 117) soma ao alcance máximo.

Regras de leitura:

- uma linha tem 4 campos (formato antigo: `spell:level:area:targets`, os seis novos ficam 0/falso) ou 10 campos;
  qualquer outro número é recusado com o número da linha;
- os campos novos são números: `line`, `empty` e `modifiable_range` só aceitam 0 ou 1; `per_turn`, `per_target` e
  `cooldown` aceitam inteiros não negativos;
- um nível que não está em `feiticos.txt` continua recusado.

Fora desta volta: a checagem de lançamento (volta 3) e a registro de lançamentos (volta 2).

Testes (em `spells.rs`): um nível de 10 campos lê os seis valores; um de 4 campos fica com eles zerados; campo binário
com outro valor, campo de 10 campos com número errado e número negativo são recusados com a linha.

## Regras de lançamento — volta 2 de 25/11, noite (registro de lançamentos)

Fonte: `Fighter.refreshLaunchedSort` e a lista de lançamentos de cada lutador da referência. Cada lançamento bem-sucedido
de um lutador (personagem ou monstro) vira um registro com: o feitiço, o alvo (o lutador vivo na célula alvo, ou nenhum)
e a espera do nível (`cooldown`).

Regras deste volta:

- `Fight::cast` grava o registro depois de pagar o PA e antes de aplicar os efeitos; a espera do registro é a do nível;
- a contagem regressiva é feita uma vez por turno do lutador, no fim do turno, junto com `end_turn_buffs`: cada registro
  do lutador perde 1, e os que chegam a 0 ou menos saem da lista. Assim um registro com espera 2 bloqueia o próximo turno
  do lançador e some no fim dele; com espera 0 some no fim do próprio turno;
- consultas (usadas pela checagem da volta 3 e pela IA da volta 4): quantos registros de um feitiço tem o lançador
  (`per_turn`), quantos desses são no mesmo alvo (`per_target`), e se algum ainda tem espera acima de 0 (`cooldown`).

Mudanças no código (`fight.rs`): campo `launched` em `Fighter` (lista de `Launch`), gravação em `Fight::cast`, contagem
em `end_turn_buffs`, consultas `Fight::launches`, `Fight::on_cooldown`.

Testes: um lançamento grava o alvo e a espera; a espera 2 bloqueia o próximo turno e sai no fim dele; espera 0 sai no fim
do turno do lançador e não bloqueia; o alvo vazio grava nenhum; a contagem não mexe nos registros de outro lutador.

## Regras de lançamento — volta 3 de 25/11, noite (checagem do personagem)

Fonte: `Fight.canCastSpell1`, na ordem da referência. Ficam de fora os itens 2 (armadilhas) e 3 (estados), que não
existem aqui. A ordem e o que cada recusa manda ao cliente:

1. não é o turno do personagem: recusa sem mensagem;
4. PA do turno menor que o custo: `Im1170;<PA do turno>~<custo>`;
5. a célula alvo não existe no mapa: `Im1172`;
6. feitiço com `line` 1 e alvo fora de uma das quatro diagonais a partir da célula do lançador (qualquer distância):
   `Im1173`;
7. feitiço 67: sem visão da célula vizinha do lançador, na direção do alvo, até o alvo: `Im1174`;
8. feitiço que pede visão: a visão da célula do lançador até o alvo tem de passar, e nenhum lutador vivo pode estar numa
   célula do meio (o de `Formulas.checkLos`; o lançador e o alvo não contam): `Im1174`;
9. alcance: a distância da célula do lançador tem de ficar entre o mínimo e o máximo do nível. Máximo: o do nível; se
   `modifiable_range` é 1, soma-se o efeito 117 do lançador (com os buffs) e, se ficar abaixo do mínimo, vira mínimo + 1;
   por fim, abaixo do mínimo vira o mínimo. Fora do alcance: `Im1171;<mínimo>~<máximo>~<distância>`;
10. o lançador tem um registro do feitiço com espera acima de 0: recusa sem mensagem;
11. `per_turn` > 0 e o lançador já tem `per_turn` registros do feitiço: recusa sem mensagem;
12. `per_target` > 0, há um lutador vivo na célula alvo e o lançador já tem `per_target` registros do feitiço nele:
    recusa sem mensagem.

Decisão desta volta: a recusa com `Im` manda a mensagem e, logo depois, a recusa de ação (`ActionRefused`) que as outras
recusas já mandam, para o cliente destravar a ação; isso não foi conferido na referência e fica nas pendências.

Pendência: o feitiço 67 usa a direção "do alvo" a partir do lançador. Só há direção quando o alvo está numa diagonal
(`sight::straight_direction`); sem linha reta, esta volta não faz a checagem de 67 e a regra da direção fica pendente
(não conferida na referência).

Mudanças (`fight.rs`): `Fight::cast` passa a fazer estas checagens e a gravar o registro (volta 2) depois do PA. Antes,
as recusas eram todas silenciosas e a de alcance não tinha a regra do máximo com o efeito 117. Recusas que a referência
não tem saem (a regra de "um feitiço de dano só num inimigo" já tinha saído na volta 3 de 25/11).

Testes: uma recusa por caso (turno, PA, célula, linha, 67, visão, alcance, espera, por turno, por alvo) e a mensagem de
cada uma das quatro com `Im` (1170, 1171, 1172, 1173, 1174); um lançamento que passa grava o registro.

## Regras de lançamento — volta 4 de 25/11, noite (checagem dos monstros)

Fonte: `Fight.canLaunchSpell`, a versão curta: PA, espera, limite por turno e limite por alvo (no lutador da célula
alvo). Ao escolher de onde lançar, vale também o alcance e a visão da volta 3 (com `modifiable_range` e o efeito 117 do
lançador; visão de `line_of_sight` a partir da célula escolhida, com lutadores no meio bloqueando).

Mudanças:

- `Fight::monster_may_launch` (PA, espera, por turno, por alvo) e `Fight::reach_ok` (alcance e visão a partir de uma
  célula) são usados por **todas** as escolhas de feitiço da IA: a do dano (`monster_spell` e a `monster_turn`), a
  de curas (`monster_heal`, `best_heal`), a de buffs (`monster_buff`), a de invocações (`summon_step`), a de
  `cast_without_moving` e a do Lapino (`lapino_buff`, `reaches_from`). Um feitiço que falha sai da escolha; a IA segue
  com o próximo.
- Todo lançamento de monstro grava o registro (volta 2): dano, cura, buff e invocação. O alvo do registro é o lutador
  vivo na célula do lançamento, e a espera é a do nível do próprio monstro.
- Pendência: a checagem de linha das diagonais (`line`, `Im1173`) não entra na IA, porque o `canLaunchSpell` que temos
  para ler não a lista; um monstro pode escolher um feitiço de linha fora da diagonal. Ver se a referência a aplica
  na escolha da célula.
- Pendência: a invocação usa a própria célula do monstro como alvo do limite por alvo (a célula da invocação não está
  na escolha); fica sem limite por alvo.

Testes: uma escolha que falha pela espera não é lançada e a IA escolhe outro feitiço; o limite por turno de um monstro;
o alcance de feitiço com `modifiable_range` na IA; um lançamento de monstro grava o registro.

## Regras de lançamento — resumo (25/11, noite, voltas 1 a 5)

O que a `Fight` faz hoje, para cada feitiço, com a referência como fonte (`Fight.canCastSpell1`, `Fight.canLaunchSpell`,
`Fighter.refreshLaunchedSort`):

- **Campos novos** (volta 1): `feiticos-alvos.txt` aceita a linha de 4 campos ou a de 10 (`line`, `empty`, `per_turn`,
  `per_target`, `cooldown`, `modifiable_range`). `empty` é guardado e não é checado.
- **Registro** (volta 2): cada lançamento de personagem ou monstro grava `(feitiço, alvo ou nenhum, espera)`. A espera
  cai 1 no fim do turno do lançador; o que chega a 0 some.
- **Checagem do personagem** (volta 3), na ordem da referência: turno; PA (`Im1170`); célula (`Im1172`); linha (`Im1173`);
  feitiço 67 (`Im1174`); visão com lutadores no meio (`Im1174`); alcance com o efeito 117 quando `modifiable_range`
  (`Im1171`); espera; limite por turno; limite por alvo. As recusas sem mensagem mandam só a recusa de ação.
- **IA dos monstros** (volta 4): a checagem curta (PA, espera, por turno, por alvo) e o alcance e a visão da célula
  escolhida, em todas as escolhas de feitiço (dano, cura, buff, invocação, Lapino, `move_to_cast`).

Pendências desta rodada (não conferidas na referência, por isso não inventadas):

1. o feitiço 67 só confere a visão quando o alvo está numa diagonal (`sight::straight_direction`); sem linha reta,
   a direção "do alvo" não está definida para nós;
2. a checagem de linha (`line`) não entra na escolha da IA: um monstro pode escolher um feitiço de linha fora da
   diagonal; a referência talvez a aplique na escolha da célula;
3. a invocação (181) não tem célula alvo para o limite por alvo, então só tem o limite por turno e a espera;
4. a recusa com `Im` manda também `ActionRefused` (ver a decisão da volta 3);
5. o formato de dez campos foi provado só pelos testes de leitura; um arquivo `feiticos-alvos.txt` real, escrito pelo
   gerador da ferramentas externas, ainda não foi lido.

## Críticos e falha — volta 1 de 25/11, tarde (leitor de `feiticos-criticos.txt`)

Fonte: a tabela nova que o gerador da ferramentas externas escreve, ao lado de `feiticos.txt` (opcional). Uma linha por feitiço e
nível, com nove campos separados por `:`: `spell:level:critical_rate:failure_rate:failure_ends_turn:sprite:sprite_infos:critical_targets:critical_effects`.

- Divide-se só nos oito primeiros `:` (`splitn(9, ':')`), porque os efeitos críticos, no fim, podem ter `:` (listas do efeito 181).
- `critical_rate` e `failure_rate`: números; 0 quer dizer que não há sorteio.
- `failure_ends_turn`: 1 ou 0.
- `sprite`: número; `sprite_infos`: texto (`-` quando não há).
- `critical_targets`: uma máscara de alvo por efeito crítico, separadas por `,` (`-` quando não há).
- `critical_effects`: o formato de efeitos de `feiticos.txt` (`-` quando não há).
- Sem o arquivo: taxas 0, nenhum efeito crítico, sprite 0 e informações vazias. Um nível sem linha no arquivo tem esses valores.
- A área de `feiticos-alvos.txt` passa a ter dois caracteres por efeito normal e mais dois por efeito crítico (o crítico `num`
  na posição `(normais + num) × 2`). O arquivo de críticos é lido antes do de alvos, para essa conta.

Ainda não ligado ao lançamento (voltas 2 a 4): a falha, o crítico e a mensagem de recusa.

## Falha do feitiço — volta 2 de 25/11, tarde (`GA;302`)

Regra da referência (`Fight.tryCastSpell`), depois da checagem e de tirar os PA:

- sorteio de falha só quando a taxa de falha não é 0: sai a falha quando o sorteio de 1 a taxa dá a própria taxa;
- na falha: manda `GA;302;<lançador>;<feitiço>` no lugar de `GA;300`; nenhum efeito é aplicado; não grava o lançamento
  (nem a espera nem o limite contam); depois vem a mensagem de PA (`GA;102`);
- se a flag `failure_ends_turn` é 1, o turno do lançador termina (a passagem de turno normal, `Fight::pass`).

Nossa implementação: o sorteio usa a semente do lançamento com outro sal (o caminho dos sorteios é detalhe nosso); a
recusa com `Im` não muda aqui (volta 4). Os monstros ficam para depois: a IA deles chama outros caminhos de lançamento
(`cast_heal`, `cast_without_moving`, invocação), e cada um recebe a falha em sua própria volta.

## Golpe crítico — volta 3 de 25/11, tarde (`GA;300`, `GA;301`, efeitos críticos)

Regra da referência, depois da falha e antes dos efeitos:

- **Taxa do personagem**: `rate' = critical_rate − efeito 115` (bônus crítico, com os buffs); depois
  `rate' = trunc(rate' × 2,9901 / ln(agilidade + 12))`, com a agilidade = efeito 119 (negativa conta como 0); por fim
  `rate' ≥ 2`. Sorteio de 1 a `rate'`: crítico quando dá `rate'`.
- **Taxa do monstro**: `rate' = critical_rate`, sem as contas acima (a volta não liga o monstro; fica para depois).
- **Mensagens**: `GA;300;<lançador>;<feitiço>,<célula>,<sprite>,<nível>,<informações>` e, no crítico, logo depois,
  `GA;301` com o mesmo texto. O sprite e as informações vêm de `feiticos-criticos.txt` (0 e vazio quando não há).
- **Efeitos**: no crítico, os efeitos críticos com as máscaras de alvo críticas; sem crítico, os normais. A área do
  efeito crítico `num` está na posição `(normais + num) × 2` (`SpellLevel::critical_level`).
- O lançamento (espera, limite) grava-se como antes; só a falha não grava.

Nossa implementação: o sorteio do crítico tem outra semente que o da falha. O bônus 115 e a agilidade vêm de
`total_stats` (com buffs). A conta é `formulas::critical_rate`. Os monstros continuam sem crítico.

## Recusa com mensagem — volta 4 de 25/11, tarde (`Im` e `GA;102 … -0`)

Regra da referência: quando a checagem recusa o lançamento e há mensagem `Im` (PA, célula, linha, visão, alcance), a
referência manda a mensagem e depois `GA;102;<lançador>;<lançador>,-0` (sem nada mais). Isso troca o `GA;0`
(`ActionRefused`) que mandávamos depois da mensagem. As recusas sem mensagem (turno, espera, limite, feitiço que não
se conhece) continuam como antes, com `GA;0`: a referência não dá a linha `GA;102` para elas, e a regra não manda mudar.

Nossa implementação: `refusal(caster, info)` manda `Im` e a linha `GA;102 … -0` (sem número de ação, como na recusa).
Os testes que esperavam `ActionRefused` depois de um `Im` passam a esperar a linha nova (dizemos isso no commit).

## Críticos, falha e recusa — resumo (25/11, tarde, voltas 1 a 4)

O que a `Fight::cast` do personagem faz agora, depois da checagem e de tirar os PA (referência: `Fight.tryCastSpell`):

- **Falha** (volta 2): sorteio de 1 a `failure_rate` que dá a própria taxa (0: não falha). Manda `GA;302;<lançador>;<feitiço>`,
  nenhum efeito, nenhum lançamento gravado; depois `GA;102` do PA; com `failure_ends_turn` = 1, o turno termina.
- **Crítico** (volta 3): taxa `critical_rate` − efeito 115, depois `trunc(taxa × 2,9901 / ln(agilidade + 12))` com
  agilidade = efeito 119 (negativa como 0), mínimo 2; sorteio de 1 a essa taxa. Manda `GA;300` (com sprite e informações) e
  `GA;301` com o mesmo texto; aplica os efeitos críticos com as máscaras de alvo críticas e a área `(normais + num) × 2`.
- **Recusa com `Im`** (volta 4): `Im` e depois `GA;102;<lançador>;<lançador>,-0`, no lugar de `GA;0`. As recusas sem
  mensagem seguem com `GA;0`.
- **Leitor** (volta 1): `feiticos-criticos.txt`, nove campos, `splitn(9)`, opcional.

Pendências (não conferidas na referência, por isso não inventadas):

1. a falha e o crítico dos monstros estão em todos os caminhos de lançamento que temos (dano, volta 5; cura, volta 6;
   buff, volta 7; invocação, volta 8), mas só a conferência com a referência fecha o caso (ver as voltas 5 a 8);
2. o bônus 115 com buffs está testado na luta (volta 9); falta conferir a conta com a referência em partida real;
3. o formato real de `feiticos-criticos.txt` (o gerador da ferramentas externas) ainda não foi lido de um arquivo real;
4. a semente dos sorteios (sal da falha e do crítico) é detalhe nosso, não a ordem de sorteio da referência.

## Falha e crítico do monstro, no feitiço de dano — volta 5 de 25/11, tarde

Pendência 1 do resumo, em parte: o feitiço de dano que a IA (`monster_turn`) escolhe passa pela mesma regra da referência.

- **Falha**: o sorteio de 1 a `failure_rate` vale também para o monstro. Na falha manda `GA;302;<monstro>;<feitiço>` e
  não aplica o dano nem grava o lançamento. Os PA do monstro saem como antes (`GA;102`). Não há fim de turno extra: a
  ação do monstro já acaba ali.
- **Crítico**: a taxa do monstro é `critical_rate` sem as contas do personagem (a referência não as aplica a ele). Sorteio
  de 1 a essa taxa. No crítico manda `GA;300` e `GA;301` com o sprite e as informações do nível. Nos dois caminhos de
  dano do monstro (`cast_without_moving`, que aplica o nível inteiro com `apply_spell`, e o golpe de `monster_turn`, que
  só tira o dano), o crítico usa os efeitos críticos; no golpe, sem efeito crítico de dano, o crítico só manda as
  mensagens e não tira vida (`SpellLevel::critical_level().damage()`).
- Os outros caminhos do monstro (cura, buff, invocação, `cast_heal`) continuam sem sorteio: pendência.

## Falha e crítico do monstro na cura — volta 6 de 25/11, tarde

Pendência 1 do resumo, em parte: o caminho de cura do monstro (`cast_heal`, usado por `monster_heal` e pela cura da
IA 1 e 2) passa pela mesma regra do lançamento do monstro (volta 5): a falha manda `GA;302` e não cura, sem gravar o
lançamento; o crítico manda `GA;300` e `GA;301` e aplica os efeitos críticos. Ainda sem sorteio: buff (`monster_buff`) e
invocação (`summon_step`).

## Falha e crítico do monstro no buff — volta 7 de 25/11, tarde

`monster_buff` (o buff de um aliado ou de si, IA 1 e 2) passa pela mesma regra: a falha manda `GA;302`, não aplica o buff
e não grava o lançamento; o crítico manda `GA;300` e `GA;301` e aplica os efeitos críticos. Fica sem sorteio só a
invocação (`summon_step`, efeito 181 pela IA 2 e 3), pendência do resumo.

## Falha e crítico do monstro na invocação — volta 8 de 25/11, tarde

`summon_step` (invocação do efeito 181 pela IA 2 e 3) passa pela mesma regra. A falha vem antes de a criatura ser
invocada: manda `GA;302`, gasta os PA, não invoca e não grava o lançamento. No crítico, a invocação usa o efeito 181
dos efeitos críticos quando o nível o tem; sem ele, o crítico manda as mensagens (`GA;300` e `GA;301`) e não invoca
(pendência: a referência não foi conferida nesse caso). Com isso, os caminhos de lançamento de monstro que temos (dano, cura, buff e invocação) passam pela falha e pelo
crítico; o que falta é a conferência com a referência dos casos citados acima.

## Bônus crítico do lançador — volta 9 de 25/11, tarde (teste da efeito 115)

Pendência 2 do resumo, fechada com teste: o efeito 115 do lançador (com buffs) tira da taxa de crítico do feitiço antes da
conta com a agilidade. Com a taxa 10 e agilidade 0, a taxa do personagem é 12 sem bônus (cerca de 1 em 12), e com bônus 8
a taxa vira 2 (metade dos lançamentos). O teste confere que o bônus aumenta os críticos em 200 lançamentos seguidos.

## Armadilhas e glifos — leitura da rodada 5, volta 2 (sem código)

Fonte: `fight/traps/ (136 linhas, lidas inteiras) e `fight/traps/ (até a linha 60). Nosso servidor
ainda não tem armadilha nem glifo na luta (o tipo 5 de feitiço existe só como número em `spells.rs`).

**Colocação.** `Trap(fight, caster, cell, size, spell, spellId)`: guarda o lançador, a casa, o `size` (quantas expansões
a zona faz), o feitiço da armadilha (`SortStats`) e a cor, que vem de `Constant.getTrapsColor(spellId)`. A cor é tabela
do servidor, não do jogo: fica pendente (nosso dado não a traz).

**Exibição.** `refresh`/`appear`/`disappear` mandam o pacote de ação de luta `999` com `GDZ+`/`GDZ-` (cor e tamanho) e
`GDC` (apagar), para o time do lançador. Armadilha escondida (`isUnHide`, `teamUnHide`) mostra só ao time que a revelou.
`refresh(f)` manda ao jogador que entra na luta, com `GDZ+` e `GDC ... Haaaaaaaaz3005`. Os textos exatos dos pacotes
ficam na implementação (são pacote, não regra).

**Disparo (`onTrapped(target)`).** Só se o alvo está vivo: a armadilha sai da lista da luta e some (`disappear`);
manda a ação `307` com `"<spell>,<cell>,0,1,1,<caster id>"` para o alvo (time 7). A zona cresce `size` vezes: a partir
das casas já na lista, soma os vizinhos nas direções `b`, `d`, `f`, `h` (as direções que a referência usa; a
correspondência com as nossas direções de célula é geometria, pendente junto com a dúvida de direção desta spec). Os lutadores nas
casas da zona ficam marcados `trapped` (não disparam de novo) enquanto o feitiço da armadilha é aplicado com
`applySpellEffectToFight` tendo como lançador um clone do lançador posto na casa da armadilha, e a casa-alvo é a da
armadilha. No fim, `verifIfTeamAllDead`.

**Glifo ().** Mesma forma, com `duration` (diminui com `decrementDuration`) e cor de `Constant.getGlyphColor`.
`onTrapped` do glifo é diferente quando o feitiço é 1072 ou 1073 (não lido: o corpo da regra está depois da linha 60).

**Não lido, pendente:** o ponto de  que chama `onTrapped` (na movimentação do lutador, depois do passo),
a regra de quem pode colocar (tipo 5 e casa livre), e o restante de  (linhas 60-104).

## R7-B1 — desfazer feitiço (132): o que a referência tira e o que já está portado (volta de 25/11, 15h40)

Lido em `Fighter.addBuff` (linhas 380 a 540 de `fight/, 1049 linhas) e no ramo de `applyEffect_132`
citado na seção 4e. Não relido nesta volta: `Fighter.debuff` completo.

- Já portado na seção 4e: a ordem de tirada (293 fica; 52, 197 e 228 saem sem mensagem; 431, 433, 437, 441, 443, 1104 e
  1105 ficam; os outros saem se desfazíveis), a mensagem de PA e PM quando o lançador é o alvo, e `GA;132;lançador;alvo`.
- Confirmado nesta volta, em `addBuff`: o `debuff` de um buff vale `true` se o feitiço está na lista 1, 4 a 7, 14, 18, 20,
  45, 89, 99, 115, 126, 127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701 e 704, ou se o
  efeito é 606, 607, 608, 609, 611, 125 ou 114; vale `false` para o efeito 293. Fora disso vale o que o chamador passou.
- Diferença do nosso lado (pendente): `Buff.debuffable` vale `true` para todo efeito que não seja 293, 101 ou 127; para
  101 e 127 exige a lista de feitiços. A referência usa o argumento do chamador para os demais. Os chamadores que passam
  `false` não foram conferidos (os de 177 a 179 passam `true`). Ficou pendente, sem mudar o código.
- Pendente, não tocado: a volta que põe de volta os buffs que ficaram (`TimerWaiter`) e o escondido (`isHidden`).

## R7-B2 — invocação 180 (clone do lançador personagem): o que falta (volta de 25/11, 15h45)

Lido em `SpellEffect.applyEffect_180(Fight)` (perto das linhas 3680 a 3720 de `fight/spells/). Só age se a célula
está livre e o lançador é um `PlayerFighter`. Cria um clone com `Fighter.NewClone(-id - 10000, fight, lançador)`, põe a
vida no máximo (`fullPdv`), a equipe do lançador, a célula, a ordem de turnos logo depois do lançador, manda `GA;180`
com a linha de ator `getGmPacket('+')` sem o prefixo, depois `GA;999` com a `GTL`, e chama `checkTraps`.

- Não portado. Falta no nosso servidor: a linha de ator de um personagem (`GM|+`) e a criação de um lutador clone com a
  ficha do personagem (atributos, vida, PA e PM). A invocação de monstro já existe (`Fight::summon`, `summon_messages`).
- Pendência: o clone não conta no limite de invocações do lançador (a referência não chama `modNbrInvoc` no 180);
  conferir a morte e a saída do clone junto com o lançador antes de portar.

## R7-B3 — invocação crítica (181): o caminho já é o mesmo (volta de 25/11, 15h50)

Lido em `SpellEffect.applyEffect_181` (linhas 3701 a 3760). A referência não tem ramo de crítico dentro do efeito: o
crítico muda só a lista de efeitos do nível (`feiticos-criticos.txt`), e a mesma invocação é feita.

- Nosso lado: a `Fight::cast` de personagem já troca o nível pelo nível crítico (`critical_level`) e passa pela
  `apply_spell` e por `summon_effect`. Falta só um teste que prove que o 181 crítico invoca e o normal não invoca,
  e que a invocação crítica aparece depois do `GA;300`/`GA;301`.
- Teste a acrescentar (`fight.rs`): `a_critical_summon_spell_summons_only_on_a_critical_through_effect_181`.

## Pendências desta rodada (R7-B)

- Desfazível pelo argumento do chamador (R7-B1), sem conferir os chamadores que passam `false`.
- Invocação 180 para personagem (R7-B2): falta a linha de ator e o clone do personagem.
- Morte e saída do clone (R7-B2): não lidas.

## R7-F1 — marca de desfazível no `addBuff` (volta de 25/11, 15h55)

Lido em `Fighter.addBuff` (linhas 380 a 500 de `fight/) e nos chamadores de `addBuff` em
`SpellEffect` (janelas por deslocamento de 60 linhas em `fight/spells/, 4808 linhas: 1500, 2100, 2400, 2600, 2750,
2810, 2930, 3050, 3110, 3170, 3230, 3290, 3350, 3410, 3470, 3530, 3590, 3620, 3900; o resto não foi lido).

- Regra da referência, na ordem: a lista de feitiços (1, 4 a 7, 14, 18, 20, 45, 89, 99, 115, 126, 127, 159, 167, 168,
  171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701, 704) põe `debuff = true`; depois, os efeitos 606,
  607, 608, 609, 611, 125 e 114 põem `true`; depois, o efeito 293 põe `false` (ganha sempre). Fora disso, vale o argumento
  do chamador.
- Chamadores que passam `false` que lemos: efeito 101 (perda de PA, `applyEffect_101`) e efeito 127 (perda de PM,
  `applyEffect_127`). Os demais chamados lidos passam `true` (efeitos 98, 100, 106, 107, 112 a 115, 121 a 128, 130, 131,
  138, 140, 142 a 144, 149 a 156, 160 a 163, 165, 168, 171, 176 a 179, 214 a 219). O 176 passa `true` no argumento de
  desfazível (o `false` que aparece é o de envio da mensagem).
- Nosso lado: `Buff.debuffable` já dá o mesmo resultado para todo chamador lido: `false` para o 293; `false` para o 101 e o
  127 sem feitiço da lista; `true` no resto. A mudança desta volta é deixar a regra com a forma da referência (lista de
  feitiços, efeitos 606 a 611, 125 e 114, e o `true` por padrão, exceto 101 e 127) e pôr testes que fixam cada caso.
- Pendente: os chamadores de `SpellEffect` que não lemos (cerca de 60% do arquivo, sobretudo 1 a 97 e 181 a 4808 fora das
  janelas acima). Se algum passar `false` que não seja 101 ou 127, nosso campo está errado para ele.
- Pendente, outra diferença de `addBuff` (fora desta volta, que muda só a marca): a referência não põe o buff quando o
  efeito é 1099 e o monstro é o modelo 423 (`return effect` antes do `add`). Não portado.
- Pendente, outra diferença de `addBuff` (contagem de turnos): a referência soma o turno do lançador só quando o lançador
  não está preso (`!this.isTrapped()`); o nosso soma sempre. Não portado.

## R7-F2 — invocação 180 para personagem (clone): sem linha de ator em luta (volta de 25/11, 16h00)

Conferido no nosso lado, sem porte:
- `crates/retro-protocol/src/fight.rs` tem só os pacotes de entrada na luta (`FightJoin`, `FightPlaces`) e de fim
  (`FightEnd`). Não há escritor de linha de ator de personagem em luta.
- `crates/retro-protocol/src/server.rs` tem `ActorChange::write` (`GM|+`, `GM|-`) para o mapa, em `presence.rs`. Esse
  formato é o do mapa, não o `getGmPacket('+')` de um lutador personagem da referência, e não serve de atalho.
- `Fight::summon_messages` (`fight.rs`, perto da linha 688) escreve a linha `+` só para monstro (`MobFighter`).
- Logo, a invocação 180 de personagem depende antes de uma linha de ator de personagem em luta, ainda não existe. Não
  portado nesta rodada: a regra de criar o clone com a ficha do personagem não pode ser testada sem ela.

Pendências (não lidas nesta volta):
- Linha de ator de personagem em luta (`PlayerFighter.getGmPacket`): formato e campos.
- Criação do clone com a ficha (`Fighter.NewClone(-id - 10000, ...)`, vida no máximo, PA e PM).
- Morte e saída do clone (`onFighterDie`, `endTurn`): não lidas.
- Contagem no limite de invocações: a referência não chama `modNbrInvoc` no 180 (lido em R7-B2); nosso `summon_limit` é
  o mesmo para qualquer invocação, então o clone não deve entrar nele quando for portado. A conferir com o teste.

## R7-J1 — linha de ator de personagem em luta (volta de 25/11, 16h40)

Lido na referência (`original`), só leitura:
- `Fighter.getGmPacket(char c, boolean withGm)` (`fight/, perto das linhas 961 a 985): monta
  `[GM|]<c><célula>;1;0;<id>;<nome>;<partes>;<equipe>[;<cor da montaria>]`. `c` é `+` (entrada) ou `~` (atualização);
  `withGm` põe o prefixo `GM|`. A célula é a casa atual; o nome é `getPacketsName()`.
- `PlayerFighter.getGMPacketParts` (`fight/): 19 partes, nesta ordem:
  1. classe; 2. `gfx^tamanho`; 3. sexo; 4. nível;
  5. fação: `alinhamento,0,<grau se mostra asas senão 0>,<nível + id>`, e uma quinta parte `1` só se mostra asas e há
     desonra (`getDeshonor() > 0`);
  6 a 8. três cores, cada uma em hexadecimal minúsculo, ou `-1` quando a cor é `-1`;
  9. texto de equipamento (`getGMStuffString`, ainda não lido);
  10. vida atual (`getPdv`);
  11 a 19. características por efeito, nesta ordem: 111, 128, 214, 210, 213, 211, 212, 160, 161 (do total de características,
  com o bônus de equipamento).
- A equipe vem depois (`this.team`); se o personagem tem montaria, a cor da montaria vem por último.
- `Fighter.getFightersGMsPackets(fight)` (`area/map/): `GM` seguido de `|` e a linha `+` (sem `GM|`) de cada
  lutador da luta, por casa do mapa. `GAME_SEND_MAP_GMS_PACKETS` manda isso a quem está numa luta. `getFighterGMPacket`
  manda uma linha `GM|~` só de um lutador.
- `CloneFighter` (clone do personagem, efeito 180) usa as mesmas partes do personagem (`getGMPacketParts` e
  `getMount` delegados ao `summoner`), com o tipo 10.

Nosso lado (conferido, sem porte):
- `crates/game-server/src/fight.rs`: a entrada de um personagem manda só `GJK` (`Fight::join`) e `GP`
  (`Fight::places`); nenhuma linha de ator de personagem é enviada em luta. Só a invocação de monstro tem a linha `+`
  (`summon_messages`, `GA;181`).
- `Hero` (`fight.rs`, perto da linha 42) tem vida, PA, PM, prospecção e características; não tem classe, aparência,
  sexo, nível, alinhamento, grau, asas, desonra, cores nem o texto de equipamento. Sem isso a linha não sai completa.

Feito nesta volta (só o codificador do pacote, em `crates/retro-protocol/src/fight.rs`):
- `HeroLine` com os campos acima e `write_hero_line` / `read_hero_line` (ida e volta), com testes. A ligação com
  `Hero` e com a entrada na luta fica para a volta seguinte, quando `Hero` carregar os dados.

Pendências desta seção:
- `getGMStuffString` (campo 9): formato não lido. Enquanto não for lido, o codificador aceita o texto como veio e o
  leitor separa por `;`, então um texto com `;` falharia; hoje ninguém o monta.
- Cor da montaria (`Mount.getStringColor`): não lida; o campo `mount` fica como texto pronto.
- Onde a referência manda a linha de luta na entrada de um personagem (`GAME_SEND_MAP_FIGHT_GMS_PACKETS_TO_FIGHT`,
  chamada em  perto da linha 781): corpo não lido. Não mudamos o envio da entrada nesta volta.
- Regra "nível + id" na quinta parte: copiada como está da referência (a soma é literal, não é erro nosso).

## R7-J1 (conferência pelo GitHub, 25/11, 16h45)

Depois da volta de R7-J1 a referência passou a ser o the reference aberto (GitHub, commit `038dd96`, lido em
``). A linha de ator de personagem bate com a do original: mesma ordem das 19 partes,
mesmas constantes (`STATS_ADD_PA` 111, `STATS_ADD_PM` 128, `STATS_ADD_RP_NEU` 214, `_TER` 210, `_FEU` 213, `_EAU` 211,
`_AIR` 212, `_ADODGE` 160, `_MDODGE` 161), mesmo `getGmPacket`. Nada a corrigir no código da volta anterior.

O que o GitHub acrescenta, e que o original não mostrava com clareza:
- Na entrada numa luta, a referência manda a todos os lutadores o `GM` com a linha `+` de cada um
  (`SocketManager.GAME_SEND_MAP_FIGHT_GMS_PACKETS_TO_FIGHT`, linha 879, com `GameMap.getFightersGMsPackets`). Quem chama
  é  nas linhas 183, 259, 331, 404, 497, 593, 694 e 3504 (entrada, troca e início). Nosso servidor não
  manda essa lista; fica como pendência (depende dos dados do personagem em `Hero`, ver R7-J1).

## R7-J2 — efeito 180 (clone do lançador personagem) (volta de 25/11, 16h50)

Lido no GitHub (`038dd96`):
- `SpellEffect.applyEffect_180` (`fight/spells/, linha 3631). Ordem: (1) sai se a casa tem lutador;
  (2) sai se o lançador não é `PlayerFighter`; (3) `id = fight.getNextLowerFighterGuid()`; (4) cria
  `Fighter.NewClone(-id - 10000, fight, lançador)`; (5) `fullPdv()`; (6) equipe do lançador; (7) põe na casa; (8) ordem
  de turnos logo depois do lançador (`indexOf(caster) + 1`); (9) `addFighterInTeam`; (10) `GA;180` com o id do lançador e
  o corpo `getGmPacket('+', true).substring(3)`, isto é, a linha `+` sem `GM|`; (11) `GA;999` com a `GTL`; (12)
  `checkTraps`. **Não chama `modNbrInvoc` e não confere o limite de invocações** (confirmado de novo).
- `Fighter.NewClone` cria um `CloneFighter`: tipo 10, nível, vida máxima, características, gráfico, nome, equipe e
  montaria vêm do lançador (`summoner`); `spellRankForID` é vazio (o clone não lança feitiço); `isInvocation` é verdade e
  o invocador é o lançador.
- Morte do lançador (`Fight.onFighterDie`, linha 3130): cada lutador vivo cujo invocador é o morto morre junto, na equipe
  dele (`team0` ou `team1`); sem personagem (`getPlayer() == null`, o caso do clone) sai da ordem de turnos e dos mapas de
  equipe; manda `GA;999`. Vale para o clone do mesmo jeito que para as invocações.
- IA do clone: `Fighter.aiControlled()` é verdade e `CloneFighter` não muda isso, então o clone joga pela IA
  ( linha 1918). `IAHandler.select` (linhas 22-24) dá ao clone a `Blocker(fight, clone, 4)`, sem monstro.
  `Blocker` (`fight/ia/type/invocations/): anda até o inimigo mais perto (fase 0); se não chega, pode andar
  em volta (`moveautourIfPossible`, com 4 passos); as fases 1 a 3 só lançam com `getMob() != null`, então o clone para.

Diferenças do GitHub contra o que já estava no nosso lado: nenhuma no `applyEffect_180` nem no `CloneFighter`
(a leitura do original batia). O que é novo é a IA `Blocker` do clone, que o original não mostrava com este nome.

Nosso lado:
- `Fight::summon` (`crates/game-server/src/fight.rs`) é o caminho das invocações de monstro (181, `SummonFighter`), com
  o limite do `summon_limit`. O clone do personagem usa outro caminho: `Fight::clone_hero`, que não confere o limite e não
  entra na contagem do 181 (o campo `clone` marca o lutador; a contagem de `summon_effect` o deixa de fora).
- O clone tem a vida máxima do lançador, o PA e o PM máximos do lançador, as características do lançador (cópia) e nenhum
  feitiço. O id segue o nosso esquema de invocações (um a menos que o menor id), não `-id - 10000` da referência, que é
  um id interno.
- Morte: `kill_summons` (já existente) mata o clone junto com o lançador, pela mesma regra de invocação.

Pendências desta seção:
- `GA;180` (a mensagem com a linha de ator do clone): não é enviada. Precisa da linha de ator de personagem com os dados
  de `Hero` (classe, aparência, sexo, nível, alinhamento, grau, asas, desonra, cores, texto de equipamento), ver R7-J1.
- IA `Blocker` do clone (movimento até o inimigo mais perto, 4 passos, sem lançar): não portada. Até lá o clone entra na
  ordem de turnos e cai no turno em branco da nossa IA (`monster_turn`, IA 0); isso é uma lacuna, não uma regra do
  jogo. Pendente de porte.
- Montaria do clone: não portada (o `Hero` não tem montaria).

## R8-O1 — `Hero` com os dados da linha de ator do personagem (volta de 25/11, 16h50 de Brasília)

Lido na referência (GitHub, `038dd96`, só leitura): `PlayerFighter.getGMPacketParts` (as 19 partes, ver R7-J1 e a
conferência pelo GitHub). O que a linha pede de cada personagem e de onde sai no nosso lado:

- classe (parte 1): `Character.breed`;
- aparência `gfx^tamanho` (parte 2): `session::figure(c)` (a figura de sprite do personagem na tela) e tamanho `100`,
  o mesmo tamanho que a linha de ator do mapa já manda;
- sexo (parte 3): `Character.gender`;
- nível (parte 4): `Character.level`;
- cores (partes 6 a 8): `Character.colors` (`Color(Option<u32>)`, `-1` quando não há cor);
- características (partes 11 a 19): as nove por efeito. Hoje o `Hero` só tem o que os objetos vestidos dão (`worn`);
  a base de características do personagem não é guardada pelo nosso servidor. Fica como estava (só o bônus dos objetos)
  e o que falta fica na pendência abaixo;
- vida atual (parte 10): `Hero.life`.

O que o registro do personagem não tem, e portanto não sai nesta volta:
- alinhamento e grau (partes 5): não guardados; saem como `0` (alinhamento e grau), sem asas;
- asas e desonra (parte 5, quinta parte): não guardadas; sem asas e sem desonra, então a quinta parte não sai;
- texto de equipamento (parte 9, `getGMStuffString`): formato ainda não lido na referência; sai vazio;
- base de características (ver acima);
- montaria: não guardada; sem montaria.

Decisão desta volta: o `Hero` guarda a linha de ator do personagem já montada como `HeroLine` (sem célula, id nem
equipe, que dependem da luta). `hero_of` a preenche a partir do registro do personagem. Os valores de alinhamento,
grau, asas, desonra e equipamento são os padrões acima e não são uma regra do jogo: ficam como pendência.

Pendências desta seção:
- alinhamento, grau, asas e desonra do personagem (o registro não os guarda);
- texto de equipamento (`getGMStuffString`, não lido);
- base de características do personagem (só o bônus dos objetos chega à linha);
- montaria (`Mount.getStringColor`, não lida).

## R8-O2 — lista de lutadores (`GM`) na entrada e no início de uma luta (volta de 25/11, 16h58)

Lido na referência (GitHub, `038dd96`, só leitura):
- `SocketManager.GAME_SEND_MAP_FIGHT_GMS_PACKETS_TO_FIGHT` (`common/, linha 879): monta uma vez o
  pacote de `GameMap.getFightersGMsPackets(fight)` e manda a cada lutador da luta que é personagem, online e não saiu.
- `GameMap.getFightersGMsPackets` (`area/map/, linha 862): `GM` seguido, para cada casa do mapa em ordem,
  de `|` e da linha `+` (`getGmPacket('+', false)`) de cada lutador da luta que está naquela casa. Por isso a lista sai
  em ordem de casa, e cada item não leva `GM|` (o `GM` é um só, no começo).
- Quem chama: os construtores de  (linhas 183, 259, 331, 404, 497, 593, 694) e a entrada de um personagem
  numa luta já existente (linha 3504, ver R7-J1). Ou seja: a lista sai no início da luta e em cada entrada.

Nosso lado:
- O início (`session.rs`, `start_fight`, com `Fight::new`) manda `GJK`, `GP` e `GIC`; a entrada (`join_fight`) manda o
  mesmo. Nenhuma das duas manda a lista de linhas `+`. Só a invocação (`GA;181`) manda a linha de um lutador.

Decisão desta volta (porte):
- `Fight` guarda a linha do personagem de cada herói (`hero_lines`, vinda de `Hero.line`, R8-O1) e o aspecto
  (`Look`) de cada monstro do grupo (`monster_looks`, tirado da `Sheet` em `Fight::new`).
- `Fight::gm_packet` monta a mensagem `GM|+...|+...` com a linha de cada lutador vivo, na ordem da casa. A linha de
  personagem tem a célula, a equipe e a vida atual do lutador. A linha de monstro é a mesma da invocação (`GA;181`),
  com a vida máxima como já faz a invocação (a referência usa a vida atual; no início da luta são iguais).
- O início manda `GM` ao personagem que começou a luta; a entrada manda ao que entrou e, pelo canal de cada um, aos
  outros personagens da luta. A ordem das mensagens (`GJK`, `GP`, `GM`, `GIC`) é nossa: a referência não é lida aqui
  quanto à ordem de envio dentro do construtor.

Pendências desta seção:
- Ordem exata do `GM` em relação a `GJK`, `GP` e `GIC` no construtor e na entrada (não lida em detalhe).
- Lutador que sai da casa (morte, saída da luta) deixa de entrar na lista: a referência tira a casa; nosso `gm_packet`
  filtra pela vida. A atualização (`GM|~`) de um lutador já na luta não é portada aqui.
- Monstro de invocação nunca entra na lista do início: a invocação já manda a própria linha (`GA;181`).

## R8-O3 — `GA;180` com a linha de ator do clone (volta de 25/11, 17h10)

Lido na referência (GitHub, `038dd96`, `SpellEffect.applyEffect_180`, linha 3631, passos 10 e 11, já lidos em R7-J2):
o clone manda `GA;180` com o id do lançador e o corpo `getGmPacket('+', true).substring(3)`, isto é, a linha `+` do
clone sem `GM|`; depois manda `GA;999` com a `GTL`. A linha do clone é a do lançador (`CloneFighter` usa as partes do
`summoner`, R7-J2), com a célula, o id e a equipe do clone, e a vida cheia (`fullPdv`).

Nosso lado:
- `Fight::clone_hero` (`crates/game-server/src/fight.rs`) cria o clone sem mensagem. Agora guarda a linha do lançador
  também para o clone (`hero_lines`), para que a lista de lutadores (R8-O2) e a mensagem usem a mesma linha.
- `Fight::clone_messages(caster, id)` monta `GA;180;<lançador>;<linha +>` e `GA;999;<lançador>;GTL|...` com a ordem de
  turnos nova, como `summon_messages` faz para a invocação. Vazio quando `id` não é um clone da luta.
- O efeito 180 em si (`spells.rs`) não chama isto: esse arquivo é de outro agente nesta rodada. Até ser ligado, o clone
  continua sem mensagem na prática, como já estava. Pendência de ligação.

Pendências desta seção:
- Ligação do efeito 180 a `clone_messages` (em `spells.rs`, de outro agente).
- Montaria do clone: não portada (o `Hero` não tem montaria; a linha sai sem ela).
- Ordem da `GA;180` em relação ao `GA;999` do turno, e a chamada de `checkTraps` (não lida aqui).

## R8-V1 — Efeitos 79, 606 a 611, 788 e 950: pendências de buff (área v, volta 1)

Fonte: a referência no GitHub, commit 038dd96, `fight/spells/. Conferido nesta volta: o ramo de
aplicação de cada efeito (`applyEffect_79` na linha 1197, `applyEffect_788` na 4386, `applyEffect_950` na 4392) e o
bloco de disparo sobre buff (linhas 231 e 250 a 280). Nada foi portado: nenhum ramo novo entrou em `apply_effect`.

**Regra que a referência segue, por efeito:**
- 606, 607, 608, 609 e 611: no `switch` de aplicação estão comentados (linhas 779 a 784). O efeito de verdade é
  um disparo: quando o alvo que carrega o buff é atingido, a referência soma uma característica ao alvo, com o
  sorteio do dado guardado no buff e um pacote GA de tipo 7. Hoje o servidor em Rust não tem disparo de buff
  ao receber dano; `apply_effect` e `add_buff` só aplicam. Pendente.
- 79: `applyEffect_79` só põe o buff com os turnos da linha. O efeito (chance sobre o dano recebido) vem do bloco
  de disparo (linha 231). Pendente pelo mesmo motivo: precisa do disparo ao receber dano.
- 788: `applyEffect_788` põe o buff com o valor e os turnos. A referência trata o efeito como punição no
  `switch` (linha 821, "Chatiment"); a regra exata do disparo não foi conferida nesta volta. Pendente.
- 950: `applyEffect_950` lê o identificador do estado no terceiro argumento da linha e põe o estado. O servidor
  em Rust não tem estados. Pendente, com a razão exata: falta o sistema de estados.

**O que fica no pacote GIE (R8-N2):** os pacotes de 79, 606 a 611, 788 e 950 já estão montados e testados. Eles só
saem em jogo quando o buff for portado.

**Pendências desta área (volta 1):**
1. Disparo de buff ao receber dano (para 79, 606 a 611 e 788): sistema ausente; fora desta área.
2. Estados (para 950): sistema ausente.
3. Nenhum código foi alterado nesta volta; por isso não há testes novos.
## R8-W1 — efeito 180 ligado ao lançamento (volta de 25/11, 17h25 de Brasília)

Lido na referência (GitHub, `038dd96`, só leitura): `SpellEffect.applyEffect_180` (linha 3631), passos 3 a 11, já
descritos em R7-J2 e R8-O3. A ordem é: cria o clone; põe na casa; põe na ordem de turnos logo depois do lançador; manda
`GA;180` com a linha do clone; manda `GA;999` com a `GTL`.

Nosso lado, antes desta volta: `Fight::clone_hero` e `Fight::clone_messages` existiam e estavam testados, mas o despacho
de efeitos (`Fight::apply_effect`) não chamava nenhum dos dois. Um feitiço com efeito 180 não criava clone na prática.

Decisão desta volta: o despacho ganha o braço `180`, ao lado do `181`. Ele chama `clone_hero` no lançador e na casa
alvo e, se o clone nasce, manda `clone_messages` (as duas mensagens). Se a casa está ocupada ou o lançador não é
personagem, não sai nada. O braço é pequeno de propósito: outro agente acrescenta braços no mesmo despacho.
O efeito 180 não recebe alvos de zona: como o 181, age uma vez, a partir do lançador e na casa do lançamento. A
referência chama `applyEffect_180(fight)` sem alvos (, linha 686), e o nosso caminho de alvos passa
a tratar 180 igual a 181.

Teste: `casting_effect_180_on_a_character_makes_its_clone_and_sends_both_messages`, pelo caminho real de `Fight::cast`
(feitiço 7 de nível 1 com o efeito `180,1,1`), conferindo o clone na casa, o `GA;180` e o `GA;999` na resposta.

Pendências desta seção:
- Montaria do clone (o `Hero` não tem montaria).
- IA `Blocker` do clone (R7-J2).
- Chamada de `checkTraps` depois do clone (não portada).

## R8-W2 — ordem das mensagens de início e de entrada numa luta (volta de 25/11, 17h30 de Brasília)

Pendente nesta rodada: a volta não foi iniciada por falta de tempo no limite de horário. A ordem de `GJK`, `GP`, `GM`
e `GIC` no construtor (referência, ) ainda não foi conferida; nosso `start_fight` e `join_fight` (em
`session.rs`) seguem a ordem atual até a próxima volta.

## R8-X1 — Efeitos 606 a 611: colocação do buff e disparo ao receber dano (área x, volta 1)

Fonte: a referência no GitHub, commit 038dd96. `fight/spells/, método `applyOnHitBuffs` (linha 79),
que a referência chama em cada ponto de dano logo depois de calcular o dano final e antes de tirar a vida
(linha 1262, sem teste sobre o valor do dano). Os ramos de 606 a 611 estão nas linhas 250 a 277; o `switch` de
aplicação deixa esses efeitos de fora (linhas 779 a 784, comentados). O sorteio do dado segue `Formulas.getRandomJet`:
com o lançador sob o efeito 781 o resultado é o mínimo do dado; com o alvo sob o efeito 782, o máximo; sem eles, sorteia.

**Colocação (ao lançar).** Cada um dos efeitos 606, 607, 608, 609 e 611 da linha põe um buff no alvo com:
- valor = primeiro valor da linha (o número da característica que será somada no disparo);
- turnos = os turnos da linha;
- o dado da linha (sexto campo) guardado no buff, para o disparo ler depois;
- conjurador = o lançador do feitiço;
- só o pacote GIE, sem GA: a referência põe o buff com a flag de envio GIE e sem GA.

**Disparo (ao receber dano).** Para cada buff de 606, 607, 608, 609 ou 611 que o alvo carrega, na ordem em que estão:
1. sorteia um valor com o dado guardado no buff (regra de `getRandomJet` acima);
2. soma ao alvo a característica guardada no buff, com o valor sorteado, com turnos -1 (sem fim por contagem), tendo
   como conjurador o atacante que causou o dano e como feitiço o do buff;
3. envia o pacote GA de tipo 7: característica, id do atacante, e `alvo,valor sorteado,-1`.
O disparo acontece mesmo quando o dano é zero, porque a referência não testa o valor antes de chamar o método.
A referência faz o disparo antes de tirar a vida; o servidor em Rust segue a mesma ordem.

**Flag de desfazível.** A flag `debuff` que a referência passa ao somar a característica é falsa, mas o próprio
`Fighter.addBuff` põe o sinal verdadeiro para os feitiços da lista de desfazíveis e para os efeitos 606 a 609, 611,
125 e 114, e falso para o 293 (, linhas 504 a 521). O buff somado segue essa regra, não o argumento.

**Como o servidor em Rust fica.** O dano passa por `Fight::hit`, que é o ponto em que o alvo perde vida. O disparo
é uma chamada separada, feita antes de `hit` nos ramos de dano de `apply_effect`, porque `hit` já calcula o dano
final e a armadura. O buff guarda a linha do efeito num campo opcional (`on_hit`), que traz o dado.

**Pendências desta seção:**
1. A ordem entre o pacote GA de armadura (105) e o pacote GA 7 do disparo não foi conferida no envio da referência;
   o servidor em Rust envia o disparo antes da mensagem de armadura.
2. Só os ramos de dano 91 a 100 chamam `hit` hoje. Os outros pontos de dano da referência (linhas 1351, 1410 e 1469)
   entram quando forem portados.

**Testes desta volta:** duas de luta (`a_chatiment_put_on_a_fighter_adds_its_characteristic_when_the_fighter_takes_damage`:
o 606 e o dano de 10 no mesmo lançamento, com a característica somada a 6, turnos -1, e o GA 7 antes da perda de vida;
`the_roll_of_a_chatiment_is_the_maximum_with_782_on_the_target_and_the_minimum_with_781_on_the_caster`: o sorteio
do dado com 782 no alvo e com 781 no lançador). Nenhum teste antigo foi alterado; só os literais de `Buff` ganharam o
campo `on_hit`.
