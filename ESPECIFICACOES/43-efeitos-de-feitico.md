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
- **Remoção de PM (127 direto)**: não lido nesta volta.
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

Fora: o buff de vitalidade (125) ainda não muda a vida (a referência soma à vida e à vida máxima); ganhos de PA/PM com
duração (111, 128, 120, 78) e perdas com duração (101, 127, 168, 169) continuam imediatos; veneno (dano com turnos)
continua imediato; retirada de buffs (`debuff`); chance do efeito (o campo é lido e guardado, não sorteado); o golpe
corpo a corpo do monstro não passa pela armadura.

## Grupo 5 — bloqueado

**Grupo 5 (invocações 180, 181)**: bloqueado. Precisa do modelo de invocação no servidor Rust (um lutador novo com ficha
própria, do dono, com turno e morte próprios). Hoje `Fight` só tem personagens e monstros de grupo, e o `Fighter` da
referência é uma classe com várias subclasses (`MobFighter`, `SummonFighter`, `CloneFighter`, ...). Não lido nesta
rodada além do `addBuff` acima.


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
