# 43 — Efeitos de feitiço (S7)

Regras descritas com palavras próprias; o código está em `crates/game-server/src/fight/effects.rs` (`Fight::cast`, `apply_effect`), `spells.rs` e `formulas.rs`.
**Estado: regras não provadas contra o servidor real rodando.**

Os efeitos são aplicados na ordem em que estão no nível do feitiço (`feiticos.txt`), uma mensagem `GA` por mudança, como
o jogo. Cada efeito usa os dois primeiros valores do pacote (mínimo e máximo do sorteio). Os números que são
nossos estão marcados "nosso".

## Grupo 1 — vida: roubo (91 a 95) e cura (108)

### Roubo de vida (91 a 95)

Cada efeito é o dano direto de mesmo lugar (91 com 96 água, 92 com 97 terra, 93 com 98 ar, 94 com 99 fogo, 95 com 100
neutro): o elemento e o sorteio são os mesmos.

1. O dano é calculado com as fórmulas do dano direto (`formulas::damage`, `spec 42` §2).
2. O dano é cortado na vida que o alvo tinha (o jogo corta antes de mandar a mensagem).
3. O alvo perde esse dano. Como no dano direto, um personagem atingido também perde a décima parte do dano da vida
   máxima (erosão).
4. O lançador recupera a metade do dano cortado (divisão inteira), sem passar da vida máxima dele.
5. Mensagens, nesta ordem: `GA;100;<lançador>;<alvo>,-<dano>` e, depois, `GA;100;<alvo>;<lançador>,+<cura>` (o ator da
   cura é o alvo, como no jogo). A cura é mandada mesmo quando é zero.

Só vale contra um inimigo vivo no alcance. Um feitiço que mistura roubo com cura é recusado (regra nossa, ver §4).

### Cura (108)

A cura é a fórmula da cura de feitiço do jogo (não a de item):

- `cura = sorteio × (100 + inteligência) / 100 + curas / 2`, com a inteligência negativa contando como 0, a metade das
  curas (178) tirada antes da soma (divisão inteira), e o total cortado para inteiro.

> **Correção da spec 42 §3.** A tabela da spec 42 dizia `sorteio × (100 + inteligência) / 100 + curas`. Essa é a fórmula
> de item. A cura de feitiço usa as curas pela metade. O código (`formulas::heal`) segue a de feitiço desde esta volta.

- Alvo: um aliado vivo (o próprio personagem conta) no alcance; pode ser qualquer aliado, não um monstro.
- Não passa da vida máxima: o que falta é o teto. Abaixo de 1 não cura (o jogo não aplica nada).
- Mensagem: `GA;108;<lançador>;<alvo>,<cura>`, sem sinal, mesmo quando é zero.

## Grupo 2 — PA e PM: roubo e remoção (84, 77, 101)

Pontos perdidos (a mesma regra para PA e PM): para cada ponto, um sorteio de 0 a 100 é comparado
com `arredondar(pontos que restam do alvo / pontos do turno × esquiva do lançador / esquiva do alvo × 0,5 × 100)`; perde o
ponto se a chance for maior ou igual ao sorteio (`formulas::points_lost`, `spec 42` §3). A esquiva é a de PA (160) para
PA e a de PM (161) para PM. Nunca se perde mais do que o alvo tem (regra nossa, cobre o caso de chance zero com sorteio
zero no jogo).

- **Remoção de PA (101)**: o alvo perde os pontos. Mensagens: `GA;308;<lançador>;<alvo>,<não perdidos>`, se algum ponto
  foi esquivado, e `GA;101;<alvo>;<alvo>,-<perdidos>`. O ator da linha de perda é o próprio alvo, como no jogo.
- **Roubo de PA (84)**: o alvo perde os pontos como na remoção, e o lançador ganha o mesmo total. Mensagens:
  `GA;308;<lançador>;<alvo>,<não perdidos>` se houve esquiva; `GA;101;<lançador>;<alvo>,-<perdidos>,<duração>` (ator é o
  lançador, como no jogo); e, para o lançador, `GA;111;<lançador>;<lançador>,+<perdidos>` (nosso, ver Dúvidas).
- **Roubo de PM (77)**: igual ao de PA, com `GA;309` para a esquiva, `GA;127;<lançador>;<alvo>,-<perdidos>,<duração>` e o
  ganho `GA;128;<lançador>;<lançador>,+<perdidos>` (nosso). Custa só PA, como os outros feitiços.

A duração do `GA` (terceiro campo) vem do `turns` do pacote no jogo; a tabela não traz a duração, então
mandamos `1` (o valor que o jogo guarda quando a duração é zero; nosso). Efeito imediato: o alvo perde e o lançador
ganha agora, no turno em curso. Os buffs com duração (que continuariam nos turnos seguintes) ainda não são guardados.

### Ficou de fora neste grupo

- **Ganho de PA ou PM (111, 128, 78)**: o jogo guarda um buff com duração (111 com o feitiço 115 se repete; no
  caso do lançador, sobe a PA na hora). Como o efeito cai num alvo escolhido (o próprio lançador ou um aliado), e a
  mira de aliados serve só a cura, ficou para o grupo 4, junto com os buffs.
- **Remoção de PM (127)**: para cada alvo, o sorteio do efeito é dado a ele; os pontos perdidos vêm
  da conta de pontos com a esquiva de PM (161). O que sobrou do sorteio sai como `GA;309` do lançador. O que foi perdido
  vira um buff de 127 com o valor perdido e os turnos do efeito (pela função de buff, sem mensagem ao ser posto). A mensagem
  `GA;127;<alvo>;<alvo>,-<perdidos>` só sai quando os turnos são 0 ou 1 (condição do jogo). A PM atual não muda
  na hora (o jogo não chama a troca de PM em 127): a perda vale a partir do início do próximo turno do alvo, lida do
  buff (volta 2). Dúvida: sem a mudança imediata, a PM mostrada no próprio turno pode diferir do cliente.
- **Efeitos 168 e 169** (PA/PM): não lidos nesta volta.
- Alvo com esquiva zero conta como 1 (o que o jogo faz na conta de pontos perdidos; igual para as duas esquivas).
- Buffs 788 (com valor 101: a perda vira ganho do alvo) e 106 (redirecionamento para o lançador).

## Grupo 3 — teleporte e empurrão/puxão (4, 5, 6)

- **Teleporte (4)**: o lançador vai para a casa do feitiço, se ela é andável na luta e nenhum lutador vivo está lá. Se
  não for, nada acontece (o PA é gasto). Mensagem `GA;4;<lançador>;<lançador>,<casa>`. Nosso: a mira é uma casa livre no
  alcance, não um lutador; o feitiço de teleporte não se mistura com cura nem com dano (recusado).
- **Empurrão (5)**: o alvo, na casa do feitiço, anda `distância` casas na direção que vai da origem (a casa do lançador,
  porque o alvo está na casa do feitiço) para o alvo. Para antes de uma casa que não é andável na luta ou que um lutador
  vivo ocupa. Se não andou, nada é mandado. Mensagem `GA;5;<alvo>;<alvo>,<casa nova>`.
- **Puxão (6)**: o mesmo, na direção oposta (para a origem). Mensagem `GA;5;<lançador>;<alvo>,<casa nova>`: o jogo
  manda o tipo 5 também para o puxão, com o lançador como ator.
- **Distância**: o primeiro valor do efeito (`args[0]`, o mínimo do nosso pacote), fixo, como no jogo (o sorteio não
  é usado).
- Alvo: um inimigo vivo na casa (como no dano). O jogo empurra qualquer lutador da área; a nossa mira é uma casa.

### Ficou de fora neste grupo

- **Dano de empurrão contra obstáculo**: no jogo, quando o alvo bate numa parede ou num lutador com distância
  restante, sofre `(8 + 1d8 × nível / 50) × distância restante`, e quem está atrás também sofre metade. Não ficou feito:
  falta o nível do lançador na luta (o `Hero` não guarda nível) e o dado `1d8` (nosso; a tabela não traz).
- Armadilhas no caminho (o empurrão para em armadilha; a chamada de armadilha do jogo não existe na luta ainda).
- Alvo preso (estado 6, que o jogo trata como imune a empurrão) e o estado de "segurar".
- Condição de turno (`turns <= 1`) do teleporte: a tabela não traz a duração.

### Dúvidas

1. A direção entre duas casas do jogo não foi lida; usamos a diagonal que segue o vetor entre as
   casas (`diagonal_towards`, nosso). Para alvos fora de linha, pode diferir do jogo.
2. Quando o empurrão bate e o jogo faz o segundo empurrão a partir da casa do lançador com a distância andada,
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
| 6 | puxão | `GA;5;<lançador>;<alvo>,<casa>` (o jogo manda tipo 5) |
| 77 | roubo de PM | `GA;309`, `GA;127` perda (ator é o lançador), `GA;128` ganho do lançador (nosso) |

## O que ficou de fora (grupo 1)

- Caminho de ataque corpo a corpo: o servidor só lança feitiço; nenhum golpe de arma passa por aqui.
- Bônus de objeto por feitiço (ids 283 e 284) somados ao sorteio.
- Buffs do próprio lançador que mudam o dano ou a cura: a cura de 178 e 179 (que entram antes da fórmula no
  jogo), 781 e 782 (mínimo e máximo do sorteio), 106 (redirecionamento para o lançador), 87 com o feitiço 1009
  (absorção), 107, 114, 79, 9, 138 e reenvio no disparo ao receber dano. Os buffs ainda não são guardados (chegam no grupo 4).
- Dados `XdY+Z` do pacote: a tabela traz só mínimo e máximo, então o sorteio é uniforme entre os dois (igual ao dano,
  `spec 42` §4).
- Número de cor do `GA` de dano (o elemento, depois da vírgula): o jogo manda; nós mandamos sem, como o dano direto.
- Verificações de monstro (morte que encerra o turno) e a árvore de vida.
- Feitiço com duração (turnos maiores que zero): o jogo guarda um buff; a tabela não traz a duração, então
  todo efeito aqui é imediato.

## Dúvidas

0. Grupo 2: o jogo manda `GA` para o ganho do lançador em 84 e 77? Não há mensagem explícita no trecho lido
   (o ganho passa pela função de buff); mandamos `GA;111`/`GA;128` para o cliente acompanhar. A conferir.
   Os números de duração e o `+` no ganho também são nossos.
1. A cura do roubo (`GA;100` do alvo) sai com sinal `+` no nosso código; o jogo manda o número sem sinal. O
   cliente aceita `+` pelo que conhecemos, mas não foi provado contra o cliente original.
2. ~~A erosão usa o dano cortado ou o cheio?~~ Resolvida em 25/11: o cheio. O jogo calcula a erosão
   antes de cortar o dano na vida do alvo.
3. Um feitiço que mistura roubo com cura é recusado nosso: o jogo não foi lido para esse caso.
4. O alvo da cura é um aliado na célula; o jogo pode usar a área do feitiço (não lida nesta volta).

## Grupo 4 — efeitos com duração e armaduras (25/11, revisão do autor da sessão)

Regras lidas: a função de buff, a renovação de escudo e de buff no fim do turno, a leitura de efeitos de
característica, e os efeitos 122 a 126, 265 e 266 a 271.
A tabela de feitiços passa a trazer turnos, chance e dados de cada efeito (gerador de tabelas, formato
`efeito,min,max,turnos,chance,dados`); o leitor aceita o formato antigo.

- **Valor**: o sorteio dos dados do efeito (`XdY+Z`, como o jogo; `nd0+0` dá de 0 a n). Sem dados na linha, o
  sorteio uniforme entre mínimo e máximo de antes.
- **Quais efeitos viram buff**: características, perdas de característica, dano, dano %, resistências e suas perdas,
  esquivas, curas, e a armadura 265 (lista de buffs de característica); a redução 105; os roubos de característica
  266 a 271 (o alvo ganha a perda 152 a 157, o lançador ganha a característica 123, 125, 119, 126, 124, 118). Os ids
  122 a 126 e 265 a 271 foram lidos; os outros da lista foram assumidos com o mesmo molde (a conferir um a um).
- **Mensagem**: `GA;<efeito>;<lançador>;<portador>,<valor>,<turnos>`, com os turnos já contados como abaixo; a 105
  não manda mensagem. O pacote de exibição dos buffs (`GIE`) não é mandado ainda.
- **Contagem de turnos** (função de buff): feitiço-escudo (1, 4, 5, 6, 7, 14, 18, 20) lançado em outro ganha 1 turno;
  buff que o lançador põe em si ganha 1 turno (menos os efeitos 84 e 950, o feitiço 446, e os feitiços 114, 138 e 170,
  que não ganham); buff de monstro com 0 turnos vira -1 e dura a luta inteira.
- **Fim de turno** de um lutador: os buffs de feitiço-escudo que ele lançou, em qualquer lutador, perdem 1 turno; depois
  os buffs dele que não são de escudo perdem 1 turno; sai o que chega a 0 ou cujo lançador morreu. Chamado ao passar o
  turno do personagem e no fim do turno de cada monstro. O jogo faz isso no fim do turno do dono (a conferir na luta,
  que não foi lida).
- **Ficha com buffs**: a ficha base mais a soma dos buffs; cada número é lido como o jogo lê: força menos 157,
  inteligência menos 155, sorte menos 152, agilidade menos 154, vitalidade menos 153, sabedoria menos 156, dano menos 145,
  alcance menos 116, PA mais 120 menos 101 e 168, PM mais 78 menos 127 e 169, cada resistência menos a sua perda, e um
  quarto da sabedoria somado às duas esquivas; 112 é guardado como 121.
- **Armadura**: no dano, depois da resistência %, antes da fixa. Cada 265 conta pelo feitiço que a
  pôs: 1/452 só contra fogo, 6/453 contra terra e neutro, 14/454 contra ar, 18/451 contra água, com as características
  de quem lançou; qualquer outra conta contra tudo, com as do portador. Cada 105 conta contra tudo com as do portador.
  `valor × (100 + inteligência/2 + característica do elemento/2) / 100`. Quando passa de 0, sai `GA;105;<quem bate>;
  <alvo>,<armadura>` antes da mudança de vida.

Fora: ganhos de PA/PM com
duração (111, 120, 78) e perdas com duração (168, 169) continuam sem leitura (ver grupo 4b); veneno (dano com turnos)
continua imediato; retirada de buffs (`debuff`); o golpe
corpo a corpo do monstro não passa pela armadura.

## Grupo 4b — PA e PM com duração (volta 2 de 25/11)

Regras lidas: perda de PA (101), perda de PM (127) e ganho de PM (128).

- **Perda de PA (101)**: para cada alvo, sorteio, conta de pontos perdidos com a esquiva de PA (160). O que sobra sai como
  `GA;308` do lançador. O perdido vira buff 101 com os turnos do efeito; `GA;101;<alvo>;<alvo>,-<perdidos>` sai **sempre**
  (sem turnos na linha). A PA atual do alvo cai na hora só se ele é quem está jogando (o jogo tira a PA atual só para
  o lutador da vez). Para os outros, a perda vale no início do próximo turno.
- **Perda de PM (127)**: como a de PA, mas sem queda imediata da PM; mensagem só com turnos 0 ou 1 (ver grupo 2).
- **Ganho de PM (128)**: buff 128 com o sorteio do efeito e os turnos; `GA;128;<lançador>;<alvo>,<valor>,<turnos>` (a
  mensagem da função de buff, com os turnos já contados). Se o alvo é o próprio lançador e ele está jogando, a PM sobe na hora
  (o jogo faz isso; nosso: a mesma regra só para o lançador). O 115 (PM repetida entre alvos) não foi lido e segue como 128
  comum (nosso, a conferir).
- **Início do turno**: a PA e a PM do lutador são a ficha (`max_ap`, `max_mp`) mais o que os buffs de PA e de PM dão, lido
  como a leitura de efeitos sobre os buffs sozinhos: PA = 111 + 120 - 101 - 168; PM = 128 + 78 - 127 - 169. A ficha já
  inclui os objetos vestidos (o `Hero` os soma), por isso o delta vem só dos buffs, sem contar duas vezes.
- **Monstro**: a escolha do feitiço de dano confere a PA atual (`f.ap`), não a da ficha.

Ficou de fora: os ganhos 111 e 120 de PA e 78 de PM (sem feitiço lido), as perdas 168 e 169, o roubo de PA e de PM (84,
77) que ainda muda os pontos na hora sem buff (a conferir), e o 115.

Dúvida: a perda de PA com turnos 0 num monstro vira buff de -1 (dura a luta). É o que o jogo faz; não
provamos que a tabela real traz turnos 0 para 101.

## Grupo 4c — vitalidade (125 e 153), volta 3 de 25/11

Regras lidas: a vida máxima é a base máxima mais os buffs 125, menos a erosão; a vida lida é a vida crua mais os buffs
125; e a perda de vida máxima pela erosão.

- **Ao pôr o buff 125** com valor `v`: a vida e a vida máxima sobem `v` (no jogo a vida lida é a crua mais o buff,
  e o máximo é a base mais o buff; pôr o buff muda os dois).
- **Ao acabar** (turnos zerados ou lançador morto, na contagem de fim de turno): a vida e a vida máxima descem `v`. A
  vida crua fica a mesma, então a vida lida volta a ser a crua.
- **Dano**: o jogo tira o dano da vida crua; como a nossa vida já inclui o buff, o efeito é o mesmo.
- **Vida guardada depois da luta**: a vida crua, ou seja, a vida menos os buffs 125 ainda ativos (`hero_life`).
- **Perda 153**: não muda a vida nem o máximo; só baixa a característica de vitalidade (lida
  pela leitura de efeitos). Ficou assim, sem efeito na vida.
- Mensagem: o buff 125 sai como os outros buffs de característica (`GA;125;<lançador>;<alvo>,<valor>,<turnos>`).

Dúvidas: (1) quando o buff acaba e a vida crua fica abaixo de zero, o jogo não checa morte nesse momento; nós
também não (a conferir); (2) a cura não tem limite pelo máximo com buff: o jogo usa a vida máxima com buff, o que cobre.

## Grupo 4e — desfazer feitiço (132), volta 6 de 25/11

Regra lida no efeito 132 e na função de desfazer.

- Para cada alvo: se está escondido, sai do esconderijo (não temos escondido: nosso, não tratado); depois `debuff`; por
  fim `GA;132;<lançador>;<alvo>`, depois de tudo.
- `debuff` percorre os buffs do alvo, nesta ordem de regra:
  - buff 293 fica;
  - buffs dos feitiços 52, 197 e 228 saem, sem mensagem;
  - buffs dos feitiços 431, 433, 437, 441, 443, 1104 e 1105 ficam;
  - os outros saem se são desfazíveis.
- Com o lançador igual ao alvo, cada buff desfeito de PA ou PM é desfeito também na pontuação atual, com mensagem:
  78 e 128 (ganho de PM): `GA;127` com `-valor` e a PM desce; 111 e 120 (ganho de PA): `GA;101` com `-valor` e a PA desce;
  168 (perda de PA): `GA;111` com `valor` e a PA sobe; 169 (perda de PM): `GA;128` com `valor` e a PM sobe.
- Desfazível: o jogo põe `debuff = true` para os feitiços da sua lista (1, 4 a 7, 14, 18, 20, 45, 89, 99, 115, 126,
  127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701, 704) e para os efeitos 606 a 611,
  125 e 114. Os 101 e 127 postos por outro feitiço não saem. O 293 nunca sai. Nosso campo `Buff.debuffable` segue isso
  (a lista de feitiços está em `DEBUFF_SPELLS`); os outros efeitos com `debuff = false` na chamada não foram conferidos.
- Depois de tirar os buffs, o jogo põe de volta os que ficaram (por timer, com envio desligado). Pela conta da
  função de buff, os turnos ficam os mesmos; por isso não refazemos (nosso). Não mandamos o `GIE` de volta.

Dúvidas: (1) o escondido não existe no nosso servidor; (2) o jogo usa a PM/PA atual sem o limite de
zero (nós cortamos em zero).

## Grupo 4d — chance do efeito (volta 5 de 25/11)

Regra lida na aplicação de efeitos do feitiço.

- Um sorteio de 0 a 99 serve a lançamento inteiro (não um por efeito).
- Efeito com chance 0 ou 100: sempre aplica e não ocupa faixa.
- Os outros dividem o sorteio em faixas, na ordem da lista: aplica quando o sorteio é maior que o início da faixa e
  menor que o seu fim (`jet <= curMin || jet >= chance + curMin` pula). A faixa anda com a chance do efeito, aplicado
  ou não.
- Nosso: o sorteio vem de `roll(seed, 0)`; não é o sorteio do jogo. Função `spells::chance_bands`.
- Dúvida: o jogo usa outro sorteio para o feitiço 101 (ímpar de 1 a 75) e para o 574 (0 a 96), que não lemos com
  cuidado; ficaram com o sorteio comum (nosso). Também não lemos a cadeia de aplicação com a área (o
  índice das células).

## Grupo 5 — bloqueado

**Grupo 5 (invocações 180, 181)**: bloqueado. Precisa do modelo de invocação no servidor Rust (um lutador novo com ficha
própria, do dono, com turno e morte próprios). Hoje `Fight` só tem personagens e monstros de grupo, e o lutador do
jogo é uma classe com várias subclasses (monstro, invocação, clone). Não lido nesta
rodada além da função de buff acima.


## Grupo 4f — veneno e cura ao longo do tempo (volta de 25/11, tarde)

- **Regra**: um dano (96 a 100), roubo de vida (91 a 95) ou cura (108) com turnos maiores que zero não age na
  lançada. Fica como buff do alvo, com o valor do sorteio da lançada e o efeito guardado para ser sorteado de novo.
  Confirmado no jogo: na lançada não há ação, só a função de buff com o efeito, valor 0 e os turnos.
- **No início de cada turno do alvo** (depois de PA e PM, antes do início de turno do lutador): para cada efeito da lista
  de efeitos de tempo (91 a 100 e 108, nessa ordem; a conferir), cada buff desse efeito é aplicado de novo como efeito imediato do
  lançador, pelo mesmo caminho da lançada (`apply_effect` com 0 turnos). Sorteio com semente nova.
- **Morte**: se o alvo morre, o turno dele não acontece (sem início de turno nem jogada de monstro) e a luta segue
  com o próximo lutador vivo. Se a luta acaba, para.
- **Fim do turno**: o buff conta os turnos com os outros (`end_turn_buffs`).
- **Mensagens**: a lançada não manda nada; no turno, as mesmas mensagens do dano ou da cura direta.
- **Nosso**: a ordem dentro do início de turno; não mandar `TurnFinished` para quem morreu antes de jogar; a
  remoção pelo desfazer feitiço (132) tira o veneno, porque ele é desfazível (dúvida).
- **Dúvidas**: se o jogo manda um pacote de buff na lançada (o nono argumento da função de buff), não confirmado;
  a ordem exata do início de turno em relação ao pacote de estado (`states`).
- **Testes**: `a_poison_does_nothing_at_the_cast_and_takes_life_at_each_turn_of_the_holder`,
  `a_poison_that_kills_the_holder_ends_its_turn_before_it_plays`, `a_heal_over_time_heals_at_each_turn_of_the_character_and_not_at_the_cast`.

## Grupo 4g — invocações (partes a e b), volta de 25/11, tarde

- **O que é**: um lutador criado no meio da luta por um lutador (lutador de invocação: guarda o invocador, tem a ficha
  de um monstro e, se o invocador é personagem, sobe as características 118, 119,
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
- **Dúvidas**: o bônus de nível da ficha (invocador personagem) não está ligado; se o jogo manda
  o lutador novo no `GM|+` com a ficha já boa, a ordem exata das mensagens; se os monstros do grupo atacam as invocações
  (aqui não: só atacam personagens, por ser a regra atual de `target`).
- **Testes**: `a_summon_takes_the_turn_after_its_summoner_on_a_free_cell_and_a_taken_cell_is_refused`,
  `a_summon_plays_like_a_monster_against_the_other_team`, `a_summon_dies_with_its_summoner`.

## Grupo 4h — mensagens da invocação (volta de 25/11, noite)

- **O que é**: quando `Fight::summon` põe a invocação na luta, o cliente precisa saber dela: as duas mensagens que
  o servidor manda para a luta, na ordem.
- **Regras e mensagens**:
  1. `GA;181;<lançador>;<corpo>`: o corpo é a linha de ator de um lutador-monstro, sem o prefixo `GM|`. Formato:
     `+<célula>;1;0;<id>;<monstro>;-2;<figura>^<tamanho>;<grau>;`
     `<cor1>;<cor2>;<cor3>;0,0,0,0;<vida máxima>;<PA>;<PM>;<equipe>`. Ou seja, o corpo sai do `Look` do grau (o monstro,
     o grau, figura, tamanho e cores de `monstros.txt`) e das características do lutador já criado.
  2. `GA;999;<lançador>;GTL|<ordem de turnos>`: a nova ordem, com a invocação logo depois do lançador.
- **Nosso**: o formato é o que o jogo monta (ver acima), mas não foi conferido com o cliente do jogo; a ordem das
  duas mensagens também é a que a dúvida abaixo põe em aberto. Não há uma linha de ator de lutador já escrita no
  servidor (`GIC` só manda a célula), então esta é a primeira.
- **Feito**: `Sheet` ganhou `look` (`monsters::Look`, lido do modelo do grau em `with_sheets`); `Fight::summon_messages`
  monta as duas mensagens; teste `a_summon_sends_its_actor_line_and_the_new_turn_order` (escreve as duas com `write`).
- **Não feito**: ainda ninguém chama `summon_messages` (a volta seguinte, efeito 181, chama); o bônus de nível
  (`getBaseStats`) não entra nas características da linha.
- **Dúvidas**: se a linha de ator de invocação do jogo leva a equipe no fim (aqui leva); se o cliente aceita `GA;181`
  sem a mensagem `GM|` antes.

## Grupo 4i — efeito 181 (invocação de monstro), volta de 25/11, noite

- **O que é**: o efeito 181 do feitiço põe uma invocação do lançador (lido antes).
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
- **Dúvidas**: se o jogo põe o alvo na célula e não no lançador (aqui é o lançador, a célula vai à parte); se o
  limite de personagem é 1 mesmo sem o 182 (é nosso); a semente do sorteio de grau não é a do jogo.

## Pendências desta rodada (25/11, voltas 4 a 9 da fila)

- **Veneno (volta 4)**: feito na volta de 25/11 tarde (grupo 4f). Regras registradas: o veneno é o efeito 96 a 100
  com turnos maiores que zero (a lançada põe o buff com valor 0); os feitiços de veneno são 66, 164, 71, 196, 219, 181 e 200.
  O disparo do início de turno percorre a lista de ids de início de turno na ordem da lista e, para cada buff com esse
  id, aplica o efeito como direto (turnos em -1), com o lançador original como causador, pelo caminho de dano direto.
  - pendente: a lista de ids de início de turno ainda não foi localizada; só os ids, sem copiar a lista.
  - pendente: `fight/` precisa de um ponto onde o início de turno aplique os buffs da lista (depois de PA e PM definidos, perto de `next_turn`).
- **GIE (volta 7), não feito**: pendente: o pacote GIE dos buffs de feitiço, a ser escrito.
- **Invocações 180 e 181 (volta 8), parte a e b feitas (grupo 4g); mensagem e 180/181 não feitas**: o lutador criado no meio da luta é trabalho grande (um tipo novo na
  luta, turno e morte próprios, saída com o invocador); não começado nesta rodada.
- **Para a próxima rodada (25/11, fim da tarde)**: (1) mensagem `GM|+` da invocação e nova ordem de turnos, ligada a
  `Fight::summon` (ver `session/` e `retro-protocol/src/map.rs`, `ActorChange`); (2) efeitos 181 e 180 (a leitura
  do 181 foi feita depois, no grupo 4i; o 180 segue em R7-B2); (3) a morte
  das invocações foi feita como regra nossa, sem ler a morte de lutador do jogo: conferir.
- **IA dos monstros (volta 9), não feita**: pendente: depende de ler a IA dos monstros inteira; não começado.

## Para a próxima rodada (25/11, noite)

- **Feito nesta noite**: mensagens da invocação (grupo 4h, `Fight::summon_messages`) e efeito 181 (grupo 4i,
  `Fight::summon_effect`, pela `Fight::cast`, com `Fight::with_summon_sheets` e leitura de listas `:`).
- **Não feito**: (a) efeito 180 (clone do lançador): exige a linha de ator de um personagem, que não existe no servidor
  (a de monstro existe, em `summon_messages`); começar pelo caso de monstro, depois o de personagem com a ficha dele;
  (b) efeito 182 (limite de invocações) ainda não dá buff, então o limite é 1 sempre; (c) IA dos monstros (S9), não
  começada: ler a IA do jogo em janelas de 80 linhas, portar só a ia 1 (aleatória) ou 2 (agressiva);
  o `monster_turn` atual já tem o alcance e o feitiço de dano do grau.
- **Pontos a conferir**: o formato da linha de ator de invocação (ver grupo 4h) contra o cliente; se a `GA;181`
  precisa de `GM|` antes; a cópia de `monsters.sheets()` por luta (custo) deve virar `Arc` se pesar.
- **Ponto de partida**: `Fight::summon_effect` e `Fight::summon_messages` em `crates/game-server/src/fight/summons.rs`.

## Testes

- `formulas::tests`: cura pela fórmula de feitiço (`heal_rides_on_intelligence_and_adds_half_the_heals`) e elemento
  do roubo igual ao do dano na mesma ordem (`steal_effects_keep_the_element_of_the_damage_in_the_same_order`).
- `retro-protocol` (`fight.rs`): `GA;108`, `GA;101`/`111`/`127`/`128` e `GA;308`/`309` ida e volta (`life_heal_and_ap_actions_round_trip...`); `GA;108` sem sinal.
- Grupo 2 (`fight/`): `an_ap_steal_moves...`, `a_target_with_no_ap_loses_none...`, `an_mp_steal_moves...`, `an_ap_removal_takes_points...`; as provas de conservação (o que o alvo perde é o que o lançador ganha) não dependem do sorteio.
- Grupo 3 (`fight/`): `a_push_moves_the_target_one_cell_away_from_the_caster`, `a_push_into_a_fighter_or_a_wall...`, `a_pull_moves_the_target_one_cell_towards_the_caster`, `a_teleport_moves_the_caster...`; protocolo `GA;4` e `GA;5` ida e volta.
- `game-server` (`fight/effects.rs`), pela `Fight::cast`:
  - `a_life_steal_takes_the_damage_and_gives_the_caster_half_of_it`;
  - `a_life_steal_is_cut_at_the_life_the_target_had_and_heals_no_more_than_the_missing_life`;
  - `a_heal_gives_an_ally_or_the_character_life_up_to_its_maximum`;
  - `a_spell_that_mixes_a_heal_with_a_hit_is_refused`.

## Volta 1 de 25/11, tarde — características e números da ficha de monstro

A ficha de monstro (`monstros-fichas.txt`) pode trazer dois campos a mais depois
das magias: `c1,...,c5` e `i1,...,i4`. A ficha de 9 campos continua válida (sem características). A linha com 11 campos
tem de ter exatamente 5 características e 4 números; senão é recusada com o número da linha.

Ligação às estatísticas do grau (`FightStats::of_monster_grade`):

- c1→118 (força), c2→124 (sabedoria), c3→126 (inteligência), c4→123 (sorte), c5→119 (agilidade);
- i1→121 (dano), i2→138 (dano em percentagem), i3→178 (curas), i4→182 (invocações);
- depois, como o jogo faz para um grau com mais de cinco resistências (as nossas têm sete), a sabedoria 124 é
  substituída por (sexta resistência, a esquiva de PA) × 3. Lemos isso como regra do grau, valendo também para a ficha de
  9 campos (sem características); é a leitura adotada aqui e fica registrada.

O limite de invocações de monstro (182) passa a vir do quarto número `i4`. Testes em `monsters.rs`: a ficha com os dois
campos, a ficha sem eles e as linhas ruins.

## Volta 2 de 25/11, tarde — alvos por área (`feiticos-alvos.txt`)

Cada nível de feitiço pode ter uma linha em `feiticos-alvos.txt`: `feitico:nivel:area:alvos`.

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

Regra do jogo. Para o efeito de número `num` (na ordem do nível):

- as células são a área do efeito em volta da célula escolhida (`sight::zone`, a forma e o tamanho de `num*2`), com o
  lançador como origem da direção; o bit 5 do número de alvo (`TE`) põe a célula do lançador entre as células;
- atinge o lutador vivo que está numa dessas células e passa em todos os bits ligados de `TE`: 1 não aliado; 2 não o
  lançador; 4 aliado; 8 invocação; 16 não invocação; 32 o lançador; 64 aliado e não o lançador; 1024 ninguém. `TE` 0
  atinge todos da área, aliados e o lançador incluídos;
- a lista de cada efeito é aplicada na ordem dos lutadores da luta; lista vazia, nada. Cada alvo recebe a semente do
  lançamento, e os seguintes uma semente deslocada pelo seu número (o primeiro fica igual ao de antes).

Mudanças no código (`fight/`):

- `Fight::cast`: a célula precisa existir no mapa e estar no alcance; não precisa haver lutador nela. Saíram as recusas
  "a magia de dano só vai num inimigo", "a cura só vai num aliado", "magia de benefício só num vivo", "cura com dano", "teletransporte
  misturado" e "invocação misturada" (o jogo não tem essas recusas). Os checks de PA e de alcance ficam.
- `Fight::apply_spell` (novo): sorteio de chance uma vez, depois o laço dos efeitos com `effect_targets`.
- `Fight::effect_targets` e a função `passes` (os bits de `TE`).
- o teletransporte e a invocação (181) continuam atuando uma vez, sobre o lançador e a célula, como antes: a regra de
  célula deles não foi conferida contra o jogo e fica nas pendências.
- a IA do monstro (`cast_without_moving`) escolhe a mesma magia e a mesma célula de antes (o inimigo mais perto) e
  aplica a magia pela mesma regra; a escolha da IA continua nossa até o jogo ser conferido.

Testes em `fight/`:
- `a_damage_and_a_heal_in_one_cast_hit_the_enemy_and_heal_the_caster` (dano com alvo 1 e cura com alvo 32 num lançamento);
- `an_area_effect_hits_every_enemy_of_its_zone` (duas vítimas na área);
- `target_zero_hits_an_ally_standing_in_the_area` (alvo 0 atinge a invocação aliada e o inimigo na área);
- os testes com regra inventada foram adaptados (dizem isso no nome): uma célula vazia no alcance já é alvo válido;
  a cura num monstro com alvo 4 não o cura; a mistura de teletransporte com dano não é recusada.

## Regras de lançamento — volta 1 de 25/11, noite (leitor dos campos novos)

Regras de lançamento vindas do jogo, e o gerador de tabelas, que passa a escrever a linha de `feiticos-alvos.txt` com dez campos:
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

Cada lançamento bem-sucedido de um lutador (personagem ou monstro) vira um registro com: o feitiço, o alvo (o lutador vivo na célula alvo, ou nenhum)
e a espera do nível (`cooldown`).

Regras desta volta:

- `Fight::cast` grava o registro depois de pagar o PA e antes de aplicar os efeitos; a espera do registro é a do nível;
- a contagem regressiva é feita uma vez por turno do lutador, no fim do turno, junto com `end_turn_buffs`: cada registro
  do lutador perde 1, e os que chegam a 0 ou menos saem da lista. Assim um registro com espera 2 bloqueia o próximo turno
  do lançador e some no fim dele; com espera 0 some no fim do próprio turno;
- consultas (usadas pela checagem da volta 3 e pela IA da volta 4): quantos registros de um feitiço tem o lançador
  (`per_turn`), quantos desses são no mesmo alvo (`per_target`), e se algum ainda tem espera acima de 0 (`cooldown`).

Mudanças no código (`fight/effects.rs`): campo `launched` em `Fighter` (lista de `Launch`), gravação em `Fight::cast`, contagem
em `end_turn_buffs`, consultas `Fight::launches`, `Fight::on_cooldown`.

Testes: um lançamento grava o alvo e a espera; a espera 2 bloqueia o próximo turno e sai no fim dele; espera 0 sai no fim
do turno do lançador e não bloqueia; o alvo vazio grava nenhum; a contagem não mexe nos registros de outro lutador.

## Regras de lançamento — volta 3 de 25/11, noite (checagem do personagem)

Ordem das checagens do jogo. Ficam de fora os itens 2 (armadilhas) e 3 (estados), que não
existem aqui. A ordem e o que cada recusa manda ao cliente:

1. não é o turno do personagem: recusa sem mensagem;
4. PA do turno menor que o custo: `Im1170;<PA do turno>~<custo>`;
5. a célula alvo não existe no mapa: `Im1172`;
6. feitiço com `line` 1 e alvo fora de uma das quatro diagonais a partir da célula do lançador (qualquer distância):
   `Im1173`;
7. feitiço 67: sem visão da célula vizinha do lançador, na direção do alvo, até o alvo: `Im1174`;
8. feitiço que pede visão: a visão da célula do lançador até o alvo tem de passar, e nenhum lutador vivo pode estar numa
   célula do meio (a checagem de visão do jogo; o lançador e o alvo não contam): `Im1174`;
9. alcance: a distância da célula do lançador tem de ficar entre o mínimo e o máximo do nível. Máximo: o do nível; se
   `modifiable_range` é 1, soma-se o efeito 117 do lançador (com os buffs) e, se ficar abaixo do mínimo, vira mínimo + 1;
   por fim, abaixo do mínimo vira o mínimo. Fora do alcance: `Im1171;<mínimo>~<máximo>~<distância>`;
10. o lançador tem um registro do feitiço com espera acima de 0: recusa sem mensagem;
11. `per_turn` > 0 e o lançador já tem `per_turn` registros do feitiço: recusa sem mensagem;
12. `per_target` > 0, há um lutador vivo na célula alvo e o lançador já tem `per_target` registros do feitiço nele:
    recusa sem mensagem.

Decisão desta volta: a recusa com `Im` manda a mensagem e, logo depois, a recusa de ação (`ActionRefused`) que as outras
recusas já mandam, para o cliente destravar a ação; isso não foi conferido contra o jogo e fica nas pendências.

Pendência: o feitiço 67 usa a direção "do alvo" a partir do lançador. Só há direção quando o alvo está numa diagonal
(`sight::straight_direction`); sem linha reta, esta volta não faz a checagem de 67 e a regra da direção fica pendente
(não conferida contra o jogo).

Mudanças (`fight/effects.rs`): `Fight::cast` passa a fazer estas checagens e a gravar o registro (volta 2) depois do PA. Antes,
as recusas eram todas silenciosas e a de alcance não tinha a regra do máximo com o efeito 117. Recusas que o jogo
não tem saem (a regra de "um feitiço de dano só num inimigo" já tinha saído na volta 3 de 25/11).

Testes: uma recusa por caso (turno, PA, célula, linha, 67, visão, alcance, espera, por turno, por alvo) e a mensagem de
cada uma das quatro com `Im` (1170, 1171, 1172, 1173, 1174); um lançamento que passa grava o registro.

## Regras de lançamento — volta 4 de 25/11, noite (checagem dos monstros)

Checagem curta do jogo para monstros: PA, espera, limite por turno e limite por alvo (no lutador da célula
alvo). Ao escolher de onde lançar, vale também o alcance e a visão da volta 3 (com `modifiable_range` e o efeito 117 do
lançador; visão de `line_of_sight` a partir da célula escolhida, com lutadores no meio bloqueando).

Mudanças:

- `Fight::monster_may_launch` (PA, espera, por turno, por alvo) e `Fight::reach_ok` (alcance e visão a partir de uma
  célula) são usados por **todas** as escolhas de feitiço da IA: a do dano (`monster_spell` e a `monster_turn`), a
  de curas (`monster_heal`, `best_heal`), a de buffs (`monster_buff`), a de invocações (`summon_step`), a de
  `cast_without_moving` e a do monstro da IA 102 (`ia102_buff`, `reaches_from`). Um feitiço que falha sai da escolha; a IA segue
  com o próximo.
- Todo lançamento de monstro grava o registro (volta 2): dano, cura, buff e invocação. O alvo do registro é o lutador
  vivo na célula do lançamento, e a espera é a do nível do próprio monstro.
- Pendência: a checagem de linha das diagonais (`line`, `Im1173`) não entra na IA, porque o `canLaunchSpell` que temos
  para ler não a lista; um monstro pode escolher um feitiço de linha fora da diagonal. Ver se o jogo a aplica
  na escolha da célula.
- Pendência: a invocação usa a própria célula do monstro como alvo do limite por alvo (a célula da invocação não está
  na escolha); fica sem limite por alvo.

Testes: uma escolha que falha pela espera não é lançada e a IA escolhe outro feitiço; o limite por turno de um monstro;
o alcance de feitiço com `modifiable_range` na IA; um lançamento de monstro grava o registro.

## Regras de lançamento — resumo (25/11, noite, voltas 1 a 5)

O que a `Fight` faz hoje, para cada feitiço, seguindo a regra do jogo (ordem de checagem do personagem e checagem dos monstros):

- **Campos novos** (volta 1): `feiticos-alvos.txt` aceita a linha de 4 campos ou a de 10 (`line`, `empty`, `per_turn`,
  `per_target`, `cooldown`, `modifiable_range`). `empty` é guardado e não é checado.
- **Registro** (volta 2): cada lançamento de personagem ou monstro grava `(feitiço, alvo ou nenhum, espera)`. A espera
  cai 1 no fim do turno do lançador; o que chega a 0 some.
- **Checagem do personagem** (volta 3), na ordem do jogo: turno; PA (`Im1170`); célula (`Im1172`); linha (`Im1173`);
  feitiço 67 (`Im1174`); visão com lutadores no meio (`Im1174`); alcance com o efeito 117 quando `modifiable_range`
  (`Im1171`); espera; limite por turno; limite por alvo. As recusas sem mensagem mandam só a recusa de ação.
- **IA dos monstros** (volta 4): a checagem curta (PA, espera, por turno, por alvo) e o alcance e a visão da célula
  escolhida, em todas as escolhas de feitiço (dano, cura, buff, invocação, monstro da IA 102, `move_to_cast`).

Pendências desta rodada (não conferidas contra o jogo, por isso não inventadas):

1. o feitiço 67 só confere a visão quando o alvo está numa diagonal (`sight::straight_direction`); sem linha reta,
   a direção "do alvo" não está definida para nós;
2. a checagem de linha (`line`) não entra na escolha da IA: um monstro pode escolher um feitiço de linha fora da
   diagonal; o jogo talvez a aplique na escolha da célula;
3. a invocação (181) não tem célula alvo para o limite por alvo, então só tem o limite por turno e a espera;
4. a recusa com `Im` manda também `ActionRefused` (ver a decisão da volta 3);
5. o formato de dez campos foi provado só pelos testes de leitura; um arquivo `feiticos-alvos.txt` real, escrito pelo
   gerador de tabelas, ainda não foi lido.

## Críticos e falha — volta 1 de 25/11, tarde (leitor de `feiticos-criticos.txt`)

Tabela nova que o gerador de tabelas escreve, ao lado de `feiticos.txt` (opcional). Uma linha por feitiço e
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

Regra do jogo, depois da checagem e de tirar os PA:

- sorteio de falha só quando a taxa de falha não é 0: sai a falha quando o sorteio de 1 a taxa dá a própria taxa;
- na falha: manda `GA;302;<lançador>;<feitiço>` no lugar de `GA;300`; nenhum efeito é aplicado; não grava o lançamento
  (nem a espera nem o limite contam); depois vem a mensagem de PA (`GA;102`);
- se a flag `failure_ends_turn` é 1, o turno do lançador termina (a passagem de turno normal, `Fight::pass`).

Nossa implementação: o sorteio usa a semente do lançamento com outro sal (o caminho dos sorteios é detalhe nosso); a
recusa com `Im` não muda aqui (volta 4). Os monstros ficam para depois: a IA deles chama outros caminhos de lançamento
(`cast_heal`, `cast_without_moving`, invocação), e cada um recebe a falha em sua própria volta.

## Golpe crítico — volta 3 de 25/11, tarde (`GA;300`, `GA;301`, efeitos críticos)

Regra do jogo, depois da falha e antes dos efeitos:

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

Regra do jogo: quando a checagem recusa o lançamento e há mensagem `Im` (PA, célula, linha, visão, alcance), o jogo manda a mensagem e depois `GA;102;<lançador>;<lançador>,-0` (sem nada mais). Isso troca o `GA;0`
(`ActionRefused`) que mandávamos depois da mensagem. As recusas sem mensagem (turno, espera, limite, feitiço que não
se conhece) continuam como antes, com `GA;0`: o jogo não dá a linha `GA;102` para elas, e a regra não manda mudar.

Nossa implementação: `refusal(caster, info)` manda `Im` e a linha `GA;102 … -0` (sem número de ação, como na recusa).
Os testes que esperavam `ActionRefused` depois de um `Im` passam a esperar a linha nova (dizemos isso no commit).

## Críticos, falha e recusa — resumo (25/11, tarde, voltas 1 a 4)

O que a `Fight::cast` do personagem faz agora, depois da checagem e de tirar os PA (regra do jogo):

- **Falha** (volta 2): sorteio de 1 a `failure_rate` que dá a própria taxa (0: não falha). Manda `GA;302;<lançador>;<feitiço>`,
  nenhum efeito, nenhum lançamento gravado; depois `GA;102` do PA; com `failure_ends_turn` = 1, o turno termina.
- **Crítico** (volta 3): taxa `critical_rate` − efeito 115, depois `trunc(taxa × 2,9901 / ln(agilidade + 12))` com
  agilidade = efeito 119 (negativa como 0), mínimo 2; sorteio de 1 a essa taxa. Manda `GA;300` (com sprite e informações) e
  `GA;301` com o mesmo texto; aplica os efeitos críticos com as máscaras de alvo críticas e a área `(normais + num) × 2`.
- **Recusa com `Im`** (volta 4): `Im` e depois `GA;102;<lançador>;<lançador>,-0`, no lugar de `GA;0`. As recusas sem
  mensagem seguem com `GA;0`.
- **Leitor** (volta 1): `feiticos-criticos.txt`, nove campos, `splitn(9)`, opcional.

Pendências (não conferidas contra o jogo, por isso não inventadas):

1. a falha e o crítico dos monstros estão em todos os caminhos de lançamento que temos (dano, volta 5; cura, volta 6;
   buff, volta 7; invocação, volta 8), mas só a conferência com o jogo fecha o caso (ver as voltas 5 a 8);
2. o bônus 115 com buffs está testado na luta (volta 9); falta conferir a conta com o jogo em partida real;
3. o formato real de `feiticos-criticos.txt` (o gerador de tabelas) ainda não foi lido de um arquivo real;
4. a semente dos sorteios (sal da falha e do crítico) é detalhe nosso, não a ordem de sorteio do jogo.

## Falha e crítico do monstro, no feitiço de dano — volta 5 de 25/11, tarde

Pendência 1 do resumo, em parte: o feitiço de dano que a IA (`monster_turn`) escolhe passa pela mesma regra do jogo.

- **Falha**: o sorteio de 1 a `failure_rate` vale também para o monstro. Na falha manda `GA;302;<monstro>;<feitiço>` e
  não aplica o dano nem grava o lançamento. Os PA do monstro saem como antes (`GA;102`). Não há fim de turno extra: a
  ação do monstro já acaba ali.
- **Crítico**: a taxa do monstro é `critical_rate` sem as contas do personagem (o jogo não as aplica a ele). Sorteio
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
(pendência: o jogo não foi conferido nesse caso). Com isso, os caminhos de lançamento de monstro que temos (dano, cura, buff e invocação) passam pela falha e pelo
crítico; o que falta é a conferência com o jogo dos casos citados acima.

## Bônus crítico do lançador — volta 9 de 25/11, tarde (teste da efeito 115)

Pendência 2 do resumo, fechada com teste: o efeito 115 do lançador (com buffs) tira da taxa de crítico do feitiço antes da
conta com a agilidade. Com a taxa 10 e agilidade 0, a taxa do personagem é 12 sem bônus (cerca de 1 em 12), e com bônus 8
a taxa vira 2 (metade dos lançamentos). O teste confere que o bônus aumenta os críticos em 200 lançamentos seguidos.

## Armadilhas e glifos — leitura da rodada 5, volta 2 (sem código)

Regras de armadilha e glifo lidas do jogo. Nosso servidor
ainda não tem armadilha nem glifo na luta (o tipo 5 de feitiço existe só como número em `spells.rs`).

**Colocação.** Armadilha: guarda o lançador, a casa, o tamanho (quantas expansões a zona faz), o feitiço da armadilha
e a cor. A cor vem de tabela própria do jogo, que o nosso dado não traz: pendente.

**Exibição.** Aparecer, sumir e atualizar mandam o pacote de ação `999` com `GDZ+`/`GDZ-` (cor e tamanho) e
`GDC` (apagar), para o time do lançador. Armadilha escondida mostra só ao time que a revelou.
Quem entra na luta recebe a armadilha com `GDZ+` e `GDC ... Haaaaaaaaz3005`. Os textos exatos dos pacotes
ficam na implementação (são pacote, não regra).

**Disparo (quando o alvo pisa).** Só se o alvo está vivo: a armadilha sai da lista da luta e some;
manda a ação `307` com `"<spell>,<cell>,0,1,1,<caster id>"` para o alvo (time 7). A zona cresce `size` vezes: a partir
das casas já na lista, soma os vizinhos nas direções `b`, `d`, `f`, `h` (as direções que o jogo usa; a
correspondência com as nossas direções de célula é geometria, pendente junto com a dúvida de direção desta spec). Os lutadores nas
casas da zona ficam marcados como presos a armadilha (não disparam de novo) enquanto o feitiço da armadilha é aplicado
tendo como lançador um clone do lançador posto na casa da armadilha, e a casa-alvo é a da
armadilha. No fim, checa se algum time morreu.

**Glifo.** Mesma forma, com `duration` (diminui a cada turno) e cor de tabela própria.
O disparo do glifo é diferente quando o feitiço é 1072 ou 1073 (não lido).

**Pendente:** o ponto do movimento do lutador que dispara a armadilha (depois do passo), a regra de quem pode colocar
(tipo 5 e casa livre), e o restante do glifo.

## R7-B1 — desfazer feitiço (132): o que o jogo tira e o que já está portado (volta de 25/11, 15h40)

Regras lidas na função de buff e no efeito de desfazer (seção 4e). Não relido nesta volta: a função de desfazer completa.

- Já portado na seção 4e: a ordem de tirada (293 fica; 52, 197 e 228 saem sem mensagem; 431, 433, 437, 441, 443, 1104 e
  1105 ficam; os outros saem se desfazíveis), a mensagem de PA e PM quando o lançador é o alvo, e `GA;132;lançador;alvo`.
- Confirmado nesta volta, na função de buff: o `debuff` de um buff vale `true` se o feitiço está na lista 1, 4 a 7, 14, 18, 20,
  45, 89, 99, 115, 126, 127, 159, 167, 168, 171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701 e 704, ou se o
  efeito é 606, 607, 608, 609, 611, 125 ou 114; vale `false` para o efeito 293. Fora disso vale o que o chamador passou.
- Diferença do nosso lado (pendente): `Buff.debuffable` vale `true` para todo efeito que não seja 293, 101 ou 127; para
  101 e 127 exige a lista de feitiços. O jogo usa o argumento do chamador para os demais. Os chamadores que passam
  `false` não foram conferidos (os de 177 a 179 passam `true`). Ficou pendente, sem mudar o código.
- Pendente, não tocado: a volta que põe de volta os buffs que ficaram (por timer) e o estado de escondido.

## R7-B2 — invocação 180 (clone do lançador personagem): o que falta (volta de 25/11, 15h45)

Regra do jogo para o efeito 180 (lida no efeito). Só age se a célula
está livre e o lançador é personagem. Cria um clone com id interno negativo (`-id - 10000`), põe a vida no máximo,
a equipe do lançador, a célula, a ordem de turnos logo depois do lançador, manda `GA;180` com a linha de ator do
personagem sem o prefixo `GM|`, depois `GA;999` com a `GTL`, e chama a checagem de armadilhas.

- Não portado. Falta no nosso servidor: a linha de ator de um personagem (`GM|+`) e a criação de um lutador clone com a
  ficha do personagem (atributos, vida, PA e PM). A invocação de monstro já existe (`Fight::summon`, `summon_messages`).
- Pendência: o clone não conta no limite de invocações do lançador (o jogo não conta o 180 no limite de invocações);
  conferir a morte e a saída do clone junto com o lançador antes de portar.

## R7-B3 — invocação crítica (181): o caminho já é o mesmo (volta de 25/11, 15h50)

Regra lida no efeito 181. O jogo não tem ramo de crítico dentro do efeito: o crítico muda só a lista de efeitos do nível
(`feiticos-criticos.txt`), e a mesma invocação é feita.

- Nosso lado: a `Fight::cast` de personagem já troca o nível pelo nível crítico (`critical_level`) e passa pela
  `apply_spell` e por `summon_effect`. Falta só um teste que prove que o 181 crítico invoca e o normal não invoca,
  e que a invocação crítica aparece depois do `GA;300`/`GA;301`.
- Teste a acrescentar (`fight/`): `a_critical_summon_spell_summons_only_on_a_critical_through_effect_181`.

## Pendências desta rodada (R7-B)

- Desfazível pelo argumento do chamador (R7-B1), sem conferir os chamadores que passam `false`.
- Invocação 180 para personagem (R7-B2): falta a linha de ator e o clone do personagem.
- Morte e saída do clone (R7-B2): não lidas.

## R7-F1 — marca de desfazível na função de buff (volta de 25/11, 15h55)

Lidos: a função de buff e uma amostra de chamadores dos efeitos (o resto não foi lido).

- Regra do jogo, na ordem: a lista de feitiços (1, 4 a 7, 14, 18, 20, 45, 89, 99, 115, 126, 127, 159, 167, 168,
  171, 192, 197, 284, 431, 433, 437, 441, 443, 511, 513, 686, 701, 704) põe `debuff = true`; depois, os efeitos 606,
  607, 608, 609, 611, 125 e 114 põem `true`; depois, o efeito 293 põe `false` (ganha sempre). Fora disso, vale o argumento
  do chamador.
- Chamadores que passam `false` e foram lidos: efeito 101 (perda de PA) e efeito 127 (perda de PM). Os demais lidos
  passam `true` (efeitos 98, 100, 106, 107, 112 a 115, 121 a 128, 130, 131,
  138, 140, 142 a 144, 149 a 156, 160 a 163, 165, 168, 171, 176 a 179, 214 a 219). O 176 passa `true` no argumento de
  desfazível (o `false` que aparece é o de envio da mensagem).
- Nosso lado: `Buff.debuffable` já dá o mesmo resultado para todo chamador lido: `false` para o 293; `false` para o 101 e o
  127 sem feitiço da lista; `true` no resto. A mudança desta volta é deixar a regra com a forma do jogo (lista de
  feitiços, efeitos 606 a 611, 125 e 114, e o `true` por padrão, exceto 101 e 127) e pôr testes que fixam cada caso.
- Pendente: os chamadores de efeitos que não foram lidos (cerca de 60% do arquivo de efeitos). Se algum passar `false`
  que não seja 101 ou 127, nosso campo está errado para ele.
- Pendente, outra diferença de função de buff (fora desta volta, que muda só a marca): o jogo não põe o buff quando o
  efeito é 1099 e o monstro é o modelo 423 (sai antes de adicionar). Não portado.
- Pendente, outra diferença de função de buff (contagem de turnos): o jogo soma o turno do lançador só quando o lançador
  não está preso; o nosso soma sempre. Não portado.

## R7-F2 — invocação 180 para personagem (clone): sem linha de ator em luta (volta de 25/11, 16h00)

Conferido no nosso lado, sem porte:
- `crates/retro-protocol/src/fight.rs` tem só os pacotes de entrada na luta (`FightJoin`, `FightPlaces`) e de fim
  (`FightEnd`). Não há escritor de linha de ator de personagem em luta.
- `crates/retro-protocol/src/server.rs` tem `ActorChange::write` (`GM|+`, `GM|-`) para o mapa, em `presence.rs`. Esse
  formato é o do mapa, não o da linha de um lutador personagem do jogo, e não serve de atalho.
- `Fight::summon_messages` (`fight/summons.rs`, perto da linha 688) escreve a linha `+` só para monstro.
- Logo, a invocação 180 de personagem depende antes de uma linha de ator de personagem em luta, ainda não existe. Não
  portado nesta rodada: a regra de criar o clone com a ficha do personagem não pode ser testada sem ela.

Pendências (não lidas nesta volta):
- Linha de ator de personagem em luta: formato e campos.
- Criação do clone com a ficha (id interno negativo, vida no máximo, PA e PM).
- Morte e saída do clone: não lidas.
- Contagem no limite de invocações: o jogo não conta o 180 no limite (lido em R7-B2); nosso `summon_limit` é
  o mesmo para qualquer invocação, então o clone não deve entrar nele quando for portado. A conferir com o teste.

## R7-J1 — linha de ator de personagem em luta (volta de 25/11, 16h40)

Regra do jogo para a linha de ator de personagem (só leitura):
- A linha de ator de lutador monta `[GM|]<c><célula>;1;0;<id>;<nome>;<partes>;<equipe>[;<cor da montaria>]`. `c` é `+` (entrada) ou `~` (atualização);
  `withGm` põe o prefixo `GM|`. A célula é a casa atual; o nome é o nome de exibição.
- As partes do personagem são 19, nesta ordem:
  1. classe; 2. `gfx^tamanho`; 3. sexo; 4. nível;
  5. fação: `alinhamento,0,<grau se mostra asas senão 0>,<nível + id>`, e uma quinta parte `1` só se mostra asas e há
     desonra (desonra maior que 0);
  6 a 8. três cores, cada uma em hexadecimal minúsculo, ou `-1` quando a cor é `-1`;
  9. texto de equipamento (formato ainda não lido);
  10. vida atual;
  11 a 19. características por efeito, nesta ordem: 111, 128, 214, 210, 213, 211, 212, 160, 161 (do total de características,
  com o bônus de equipamento).
- A equipe vem depois; se o personagem tem montaria, a cor da montaria vem por último.
- Lista de lutadores por casa do mapa: `GM` seguido de `|` e a linha `+` (sem `GM|`) de cada
  lutador da luta, por casa do mapa. O envio dessa lista a quem está numa luta é feito pelo servidor; a atualização de um
  lutador só sai como `GM|~`.
- O clone do personagem (efeito 180) usa as mesmas partes do personagem, delegadas ao invocador, com o tipo 10.

Nosso lado (conferido, sem porte):
- `crates/game-server/src/fight/`: a entrada de um personagem manda só `GJK` (`Fight::join`) e `GP`
  (`Fight::places`); nenhuma linha de ator de personagem é enviada em luta. Só a invocação de monstro tem a linha `+`
  (`summon_messages`, `GA;181`).
- `Hero` (`fight/`, perto da linha 42) tem vida, PA, PM, prospecção e características; não tem classe, aparência,
  sexo, nível, alinhamento, grau, asas, desonra, cores nem o texto de equipamento. Sem isso a linha não sai completa.

Feito nesta volta (só o codificador do pacote, em `crates/retro-protocol/src/fight.rs`):
- `HeroLine` com os campos acima e `write_hero_line` / `read_hero_line` (ida e volta), com testes. A ligação com
  `Hero` e com a entrada na luta fica para a volta seguinte, quando `Hero` carregar os dados.

Pendências desta seção:
- Texto de equipamento (campo 9): formato não lido. Enquanto não for lido, o codificador aceita o texto como veio e o
  leitor separa por `;`, então um texto com `;` falharia; hoje ninguém o monta.
- Cor da montaria: não lida; o campo `mount` fica como texto pronto.
- Onde o jogo manda a linha de luta na entrada de um personagem (envio da lista de lutadores à luta): corpo não lido.
  Não mudamos o envio da entrada nesta volta.
- Regra "nível + id" na quinta parte: copiada como está do jogo (a soma é literal, não é erro nosso).

## R7-J1 (conferência, 25/11, 16h45)

Depois da volta de R7-J1 a conferência foi feita contra a regra do jogo. A linha de ator de personagem bate com a já portada:
mesma ordem das 19 partes, mesmas constantes (PA 111, PM 128, neutro 214, terra 210, fogo 213, água 211, ar 212,
esquiva de PA 160, esquiva de PM 161), mesmo formato. Nada a corrigir no código da volta anterior.

O que faltava na conferência anterior:
- Na entrada numa luta, o jogo manda a todos os lutadores a lista `GM` com a linha `+` de cada um. Quem chama são os
  construtores de luta e a entrada de um personagem numa luta já existente (ver R8-O2). Nosso servidor não
  manda essa lista; fica como pendência (depende dos dados do personagem em `Hero`, ver R7-J1).

## R7-J2 — efeito 180 (clone do lançador personagem) (volta de 25/11, 16h50)

Regra do jogo para o efeito 180 (só leitura):
- Efeito 180. Ordem: (1) sai se a casa tem lutador;
  (2) sai se o lançador não é personagem; (3) pega o próximo id abaixo do menor id da luta; (4) cria o clone com id interno
  `-id - 10000`; (5) vida cheia (`fullPdv`); (6) equipe do lançador; (7) põe na casa; (8) ordem
  de turnos logo depois do lançador (`indexOf(caster) + 1`); (9) entra na equipe; (10) `GA;180` com o id do lançador e
  o corpo: a linha `+` do clone sem `GM|`; (11) `GA;999` com a `GTL`; (12)
  checagem de armadilhas. **Não conta no limite de invocações e não confere o limite** (confirmado de novo).
- O clone é um lutador do tipo clone: tipo 10, nível, vida máxima, características, gráfico, nome, equipe e
  montaria vêm do lançador (invocador); não lança feitiço; é invocação e o invocador é o lançador.
- Morte do lançador: cada lutador vivo cujo invocador é o morto morre junto, na equipe
  dele (time 0 ou 1); sem personagem (o caso do clone) sai da ordem de turnos e dos mapas de
  equipe; manda `GA;999`. Vale para o clone do mesmo jeito que para as invocações.
- IA do clone: o clone joga pela IA controlada pelo servidor. A seleção de IA dá ao clone a IA de bloqueio, com 4 passos,
  sem monstro. A IA de bloqueio anda até o inimigo mais perto (fase 0); se não chega, pode andar em volta (com 4 passos);
  as fases 1 a 3 só lançam com monstro, então o clone para.

Conferido contra o que já estava no nosso lado: nenhuma diferença no efeito 180 nem no clone. O que é novo é a IA de
bloqueio do clone, que não estava registrada.

Nosso lado:
- `Fight::summon` (`crates/game-server/src/fight/summons.rs`) é o caminho das invocações de monstro (181, lutador de invocação), com
  o limite do `summon_limit`. O clone do personagem usa outro caminho: `Fight::clone_hero`, que não confere o limite e não
  entra na contagem do 181 (o campo `clone` marca o lutador; a contagem de `summon_effect` o deixa de fora).
- O clone tem a vida máxima do lançador, o PA e o PM máximos do lançador, as características do lançador (cópia) e nenhum
  feitiço. O id segue o nosso esquema de invocações (um a menos que o menor id), não o id interno do jogo.
- Morte: `kill_summons` (já existente) mata o clone junto com o lançador, pela mesma regra de invocação.

Pendências desta seção:
- `GA;180` (a mensagem com a linha de ator do clone): não é enviada. Precisa da linha de ator de personagem com os dados
  de `Hero` (classe, aparência, sexo, nível, alinhamento, grau, asas, desonra, cores, texto de equipamento), ver R7-J1.
- IA de bloqueio do clone (movimento até o inimigo mais perto, 4 passos, sem lançar): não portada. Até lá o clone entra na
  ordem de turnos e cai no turno em branco da nossa IA (`monster_turn`, IA 0); isso é uma lacuna, não uma regra do
  jogo. Pendente de porte.
- Montaria do clone: não portada (o `Hero` não tem montaria).

## R8-O1 — `Hero` com os dados da linha de ator do personagem (volta de 25/11, 16h50 de Brasília)

Regra do jogo, só leitura: as 19 partes do personagem (ver R7-J1). O que a linha pede de cada personagem e de onde sai no nosso lado:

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
- texto de equipamento (parte 9): formato ainda não lido no jogo; sai vazio;
- base de características (ver acima);
- montaria: não guardada; sem montaria.

Decisão desta volta: o `Hero` guarda a linha de ator do personagem já montada como `HeroLine` (sem célula, id nem
equipe, que dependem da luta). `hero_of` a preenche a partir do registro do personagem. Os valores de alinhamento,
grau, asas, desonra e equipamento são os padrões acima e não são uma regra do jogo: ficam como pendência.

Pendências desta seção:
- alinhamento, grau, asas e desonra do personagem (o registro não os guarda);
- texto de equipamento (formato não lido);
- base de características do personagem (só o bônus dos objetos chega à linha);
- montaria (cor da montaria não lida).

## R8-O2 — lista de lutadores (`GM`) na entrada e no início de uma luta (volta de 25/11, 16h58)

Regra do jogo, só leitura:
- A lista de lutadores é montada uma vez e mandada a cada lutador da luta que é personagem, online e não saiu.
- A lista sai com `GM` seguido, para cada casa do mapa em ordem, de `|` e da linha `+` (sem `GM|`) de cada lutador da
  luta que está naquela casa. Por isso a lista sai em ordem de casa, e cada item não leva `GM|` (o `GM` é um só, no começo).
- Quem chama: os construtores de luta (início) e a entrada de um personagem numa luta já existente (ver R7-J1).
  Ou seja: a lista sai no início da luta e em cada entrada.

Nosso lado:
- O início (`session/combat.rs`, `start_fight`, com `Fight::new`) manda `GJK`, `GP` e `GIC`; a entrada (`join_fight`) manda o
  mesmo. Nenhuma das duas manda a lista de linhas `+`. Só a invocação (`GA;181`) manda a linha de um lutador.

Decisão desta volta (porte):
- `Fight` guarda a linha do personagem de cada herói (`hero_lines`, vinda de `Hero.line`, R8-O1) e o aspecto
  (`Look`) de cada monstro do grupo (`monster_looks`, tirado da `Sheet` em `Fight::new`).
- `Fight::gm_packet` monta a mensagem `GM|+...|+...` com a linha de cada lutador vivo, na ordem da casa. A linha de
  personagem tem a célula, a equipe e a vida atual do lutador. A linha de monstro é a mesma da invocação (`GA;181`),
  com a vida máxima como já faz a invocação (o jogo usa a vida atual; no início da luta são iguais).
- O início manda `GM` ao personagem que começou a luta; a entrada manda ao que entrou e, pelo canal de cada um, aos
  outros personagens da luta. A ordem das mensagens (`GJK`, `GP`, `GM`, `GIC`) é nossa: o jogo não foi lido aqui
  quanto à ordem de envio dentro do construtor.

Pendências desta seção:
- Ordem exata do `GM` em relação a `GJK`, `GP` e `GIC` no construtor e na entrada (não lida em detalhe).
- Lutador que sai da casa (morte, saída da luta) deixa de entrar na lista: o jogo tira a casa; nosso `gm_packet`
  filtra pela vida. A atualização (`GM|~`) de um lutador já na luta não é portada aqui.
- Monstro de invocação nunca entra na lista do início: a invocação já manda a própria linha (`GA;181`).

## R8-O3 — `GA;180` com a linha de ator do clone (volta de 25/11, 17h10)

Regra do jogo para o efeito 180 (passos 10 e 11, já lidos em R7-J2): o clone manda `GA;180` com o id do lançador e o corpo
a linha `+` do clone sem `GM|`; depois manda `GA;999` com a `GTL`. A linha do clone é a do lançador (o clone usa as partes
do invocador, R7-J2), com a célula, o id e a equipe do clone, e a vida cheia (`fullPdv`).

Nosso lado:
- `Fight::clone_hero` (`crates/game-server/src/fight/summons.rs`) cria o clone sem mensagem. Agora guarda a linha do lançador
  também para o clone (`hero_lines`), para que a lista de lutadores (R8-O2) e a mensagem usem a mesma linha.
- `Fight::clone_messages(caster, id)` monta `GA;180;<lançador>;<linha +>` e `GA;999;<lançador>;GTL|...` com a ordem de
  turnos nova, como `summon_messages` faz para a invocação. Vazio quando `id` não é um clone da luta.
- O efeito 180 em si (`spells.rs`) não chama isto: esse arquivo fica fora desta volta. Até ser ligado, o clone
  continua sem mensagem na prática, como já estava. Pendência de ligação.

Pendências desta seção:
- Ligação do efeito 180 a `clone_messages` (em `spells.rs`, fora desta volta).
- Montaria do clone: não portada (o `Hero` não tem montaria; a linha sai sem ela).
- Ordem da `GA;180` em relação ao `GA;999` do turno, e a chamada de checagem de armadilhas (não lida aqui).

## R8-V1 — Efeitos 79, 606 a 611, 788 e 950: pendências de buff (área v, volta 1)

Conferido nesta volta: o ramo de aplicação de cada efeito (79, 788 e 950) e o bloco de disparo sobre buff.
Nada foi portado: nenhum ramo novo entrou em `apply_effect`.

**Regra do jogo, por efeito:**
- 606, 607, 608, 609 e 611: não têm ramo de aplicação (ficam de fora do ramo de aplicação). O efeito de verdade é
  um disparo: quando o alvo que carrega o buff é atingido, o jogo soma uma característica ao alvo, com o
  sorteio do dado guardado no buff e um pacote GA de tipo 7. Hoje o servidor em Rust não tem disparo de buff
  ao receber dano; `apply_effect` e `add_buff` só aplicam. Pendente.
- 79: a aplicação só põe o buff com os turnos da linha. O efeito (chance sobre o dano recebido) vem do bloco
  de disparo. Pendente pelo mesmo motivo: precisa do disparo ao receber dano.
- 788: a aplicação põe o buff com o valor e os turnos. O jogo trata o efeito como punição (nome do feitiço:
  "Chatiment"); a regra exata do disparo não foi conferida nesta volta. Pendente.
- 950: a aplicação lê o identificador do estado no terceiro argumento da linha e põe o estado. O servidor
  em Rust não tem estados. Pendente, com a razão exata: falta o sistema de estados.

**O que fica no pacote GIE (R8-N2):** os pacotes de 79, 606 a 611, 788 e 950 já estão montados e testados. Eles só
saem em jogo quando o buff for portado.

**Pendências desta área (volta 1):**
1. Disparo de buff ao receber dano (para 79, 606 a 611 e 788): sistema ausente; fora desta área.
2. Estados (para 950): sistema ausente.
3. Nenhum código foi alterado nesta volta; por isso não há testes novos.

## R8-W1 — efeito 180 ligado ao lançamento (volta de 25/11, 17h25 de Brasília)

Regra do jogo para o efeito 180 (passos 3 a 11, já descritos em R7-J2 e R8-O3). A ordem é: cria o clone; põe na casa;
põe na ordem de turnos logo depois do lançador; manda `GA;180` com a linha do clone; manda `GA;999` com a `GTL`.

Nosso lado, antes desta volta: `Fight::clone_hero` e `Fight::clone_messages` existiam e estavam testados, mas o despacho
de efeitos (`Fight::apply_effect`) não chamava nenhum dos dois. Um feitiço com efeito 180 não criava clone na prática.

Decisão desta volta: o despacho ganha o braço `180`, ao lado do `181`. Ele chama `clone_hero` no lançador e na casa
alvo e, se o clone nasce, manda `clone_messages` (as duas mensagens). Se a casa está ocupada ou o lançador não é
personagem, não sai nada. O braço é pequeno de propósito: outros braços entram no mesmo despacho.
O efeito 180 não recebe alvos de zona: como o 181, age uma vez, a partir do lançador e na casa do lançamento. O jogo
chama o efeito 180 sem alvos, e o nosso caminho de alvos passa a tratar 180 igual a 181.

Teste: `casting_effect_180_on_a_character_makes_its_clone_and_sends_both_messages`, pelo caminho real de `Fight::cast`
(feitiço 7 de nível 1 com o efeito `180,1,1`), conferindo o clone na casa, o `GA;180` e o `GA;999` na resposta.

Pendências desta seção:
- Montaria do clone (o `Hero` não tem montaria).
- IA de bloqueio do clone (R7-J2).
- Chamada de checagem de armadilhas depois do clone (não portada).

## R8-W2 — ordem das mensagens de início e de entrada numa luta (volta de 25/11, 17h30 de Brasília)

Pendente nesta rodada: a volta não foi iniciada por falta de tempo no limite de horário. A ordem de `GJK`, `GP`, `GM`
e `GIC` no construtor do jogo ainda não foi conferida; nosso `start_fight` e `join_fight` (em
`session/`) seguem a ordem atual até a próxima volta.

## R8-X1 — Efeitos 606 a 611: colocação do buff e disparo ao receber dano (área x, volta 1)

O jogo aplica a regra de disparo em cada ponto de dano, logo depois de calcular o dano final e antes de tirar a vida,
sem teste sobre o valor do dano. Os ramos de 606 a 611 ficam de fora da aplicação comum (ramos comentados).
O sorteio do dado segue a regra de sorteio de dado do jogo: com o lançador sob o efeito 781 o resultado é o mínimo
do dado; com o alvo sob o efeito 782, o máximo; sem eles, sorteia.

**Colocação (ao lançar).** Cada um dos efeitos 606, 607, 608, 609 e 611 da linha põe um buff no alvo com:
- valor = primeiro valor da linha (o número da característica que será somada no disparo);
- turnos = os turnos da linha;
- o dado da linha (sexto campo) guardado no buff, para o disparo ler depois;
- conjurador = o lançador do feitiço;
- só o pacote GIE, sem GA: o jogo põe o buff com a flag de envio GIE e sem GA.

**Disparo (ao receber dano).** Para cada buff de 606, 607, 608, 609 ou 611 que o alvo carrega, na ordem em que estão:
1. sorteia um valor com o dado guardado no buff (regra de sorteio de dado acima);
2. soma ao alvo a característica guardada no buff, com o valor sorteado, com turnos -1 (sem fim por contagem), tendo
   como conjurador o atacante que causou o dano e como feitiço o do buff;
3. envia o pacote GA de tipo 7: característica, id do atacante, e `alvo,valor sorteado,-1`.
O disparo acontece mesmo quando o dano é zero, porque o jogo não testa o valor antes de chamar.
O jogo faz o disparo antes de tirar a vida; o servidor em Rust segue a mesma ordem.

**Flag de desfazível.** A flag `debuff` que o jogo passa ao somar a característica é falsa, mas a própria
função de buff põe o sinal verdadeiro para os feitiços da lista de desfazíveis e para os efeitos 606 a 609, 611,
125 e 114, e falso para o 293 (regra de desfazível, linhas de sinalização da função de buff). O buff somado segue essa regra, não o argumento.

**Como o servidor em Rust fica.** O dano passa por `Fight::hit`, que é o ponto em que o alvo perde vida. O disparo
é uma chamada separada, feita antes de `hit` nos ramos de dano de `apply_effect`, porque `hit` já calcula o dano
final e a armadura. O buff guarda a linha do efeito num campo opcional (`on_hit`), que traz o dado.

**Pendências desta seção:**
1. A ordem entre o pacote GA de armadura (105) e o pacote GA 7 do disparo não foi conferida no envio do jogo;
   o servidor em Rust envia o disparo antes da mensagem de armadura.
2. Só os ramos de dano 91 a 100 chamam `hit` hoje. Os outros pontos de dano do jogo entram quando forem portados.

**Testes desta volta:** duas de luta (`a_chatiment_put_on_a_fighter_adds_its_characteristic_when_the_fighter_takes_damage`:
o 606 e o dano de 10 no mesmo lançamento, com a característica somada a 6, turnos -1, e o GA 7 antes da perda de vida;
`the_roll_of_a_chatiment_is_the_maximum_with_782_on_the_target_and_the_minimum_with_781_on_the_caster`: o sorteio
do dado com 782 no alvo e com 781 no lançador). Nenhum teste antigo foi alterado; só os literais de `Buff` ganharam o
campo `on_hit`.

## R9-79 — Efeito 79: cura por chance ou dano multiplicado (área e, volta de 26/11)

**Regra do jogo.** O efeito 79 tem três números na linha: o fator de dano (1º), o fator de cura (2º) e a chance,
em porcentagem, de o dano recebido virar cura (3º).

- **Aplicação (ao lançar).** Com turnos menores que 1, nada acontece. Com turnos de 1 ou mais, o alvo recebe um
  buff do efeito 79, com valor -1 e os turnos da linha. O pacote é só o `GIE`, sem `GA`.
- **Disparo (ao receber dano).** O disparo acontece no mesmo ponto de dano do efeito 606 (depois do cálculo do dano
  final, antes de tirar a vida), para cada buff de 79 que o alvo carrega, na ordem em que estão. O jogo sorteia um
  número de 0 a 99:
  - se o sorteio for menor que a chance, o dano vira cura: a cura é o dano vezes o fator de cura, trocado de sinal,
    e nunca passa da vida que falta ao alvo;
  - se não, o dano vira o dano vezes o fator de dano.
- **Ordem.** Os buffs de 79 atuam antes dos de 788 e dos de 606/607/608/609/611. Cada buff de 79 trabalha sobre o
  valor que o anterior deixou, e um dano de zero também dispara (o jogo não testa o valor antes).
- **Sorteio.** Um sorteio uniforme de 0 a 99, tirado da semente da luta. Não há dado nesta linha.

**Como o servidor em Rust fica.** O dano é calculado por `Fight::damage_before_hit` (resistências e armadura, como
antes). Em seguida, `Fight::on_hit_buffs` roda os disparos na ordem acima e devolve o dano já alterado. Depois
`Fight::take_life` aplica erosão, corte pela vida e teto pela vida máxima. Uma cura negativa segue o mesmo caminho:
a vida sobe e fica no máximo. A linha do buff fica no campo `on_hit`, que passa a guardar também a linha do 79
e a do 788. Só os ramos de dano 91 a 100 chamam o disparo (como no 606).

**Pendências desta seção:**
1. Ramos de dano que não são 91 a 100 (por exemplo os de água e de terra da aplicação comum) não chamam o disparo.
   Entram quando forem portados.
2. Roubo de vida (91 a 95) com cura vinda do 79: o ganho do conjurador fica zero nesta volta. A regra exata do jogo
   para o roubo com cura não foi conferida.
3. Consulta à comunidade (pesquisa desta volta): a busca devolveu só listas de guias, e a página de referência
   de feitiços não pôde ser lida (bloqueio do arquivo de robôs). A regra acima é a do código de referência, sem
   confirmação de fonte externa. Quem tiver a descrição do efeito em guia de Dofus Retro pode confirmar a
   chance e a ordem entre os buffs.
4. A flag de desfazível do buff de 79 segue a regra da função de buff, já em uso (R8-X1), e não foi reconferida.

**Testes desta volta:** de luta, com o disparo chamado direto: chance 0 (dano multiplicado), chance 100 (cura
com teto na vida que falta), fator de dano com o teto da vida atual, e a distribuição do sorteio em muitas
sementes (perto da chance). De aplicação: turnos 0 não põe buff; turnos 3 põe buff de valor -1.

## R9-788 — Efeito 788: chatimento que dá característica pelo dano recebido (área e, volta de 26/11)

**Regra do jogo.** A linha tem a característica (1º número, por exemplo 125 para vida), o teto por característica
e por luta (2º número) e o terceiro número (usado só pelo pacote de mensagem).

- **Aplicação (ao lançar).** O alvo recebe um buff do efeito 788 com valor = característica e com os turnos da
  linha, só com o pacote `GIE`. O conjurador desse buff é o próprio alvo.
- **Disparo (ao receber dano).** Depois do 79 e antes dos 606 a 611, para cada buff de 788 que o alvo carrega.
  Não dispara quando o feitiço que causou o dano é um destes: 66, 71, 196, 213, 181 ou 200.
- **Ganho.** O dano final é dividido por 2 quando o atacante é um personagem ou uma invocação de personagem, e por
  1 quando é monstro. A divisão corta a parte fracionária.
- **Teto.** Soma-se o que o alvo já ganhou dessa característica nesta luta; o ganho é cortado até o teto. Se o
  ganho chegar a zero, nada acontece.
- **Vida (característica 125).** O ganho é somado à vida do alvo, sem buff. O pacote é `GA;110`, com o atacante como
  origem e `alvo,ganho`.
- **Outras características.** Põe-se um buff com valor = ganho e 5 turnos, com o atacante como conjurador, e envia-se
  `GA;7` com a característica, o atacante, `alvo,ganho,5`.
- **Acúmulo.** O total ganho por característica fica no lutador, até o fim da luta (não zera com os turnos).

**Como o servidor em Rust fica.** `Fighter` ganha `punishments`, a lista de (característica, total) do lutador.
O disparo é `Fight::on_hit_buffs`, depois do 79 e antes dos 606. A aplicação é o mesmo caminho do 79 (`put_reacting`),
com o conjurador que o jogo usa.

**Pendências desta seção:**
1. Vida acima do máximo: o jogo, como o código de referência o descreve, somaria o ganho sem teto. Pelo critério da
   vida limitada ao máximo, o servidor corta no máximo. Quando não falta vida, o servidor não manda o pacote
   `GA;110` (o acúmulo ainda sobe). Confirmar com o jogo.
2. Ganho negativo (um 79 que virou cura antes do 788): o código de referência deixaria o ganho negativo e tiraria
   o valor do acúmulo. A regra não está clara; o servidor não faz nada nesse caso.
3. O pacote de 125 sai como `GA;110` com sinal `+` (o tipo de ação de ponto); o código de referência escreve o número
   sem sinal. Confirmar no cliente, ou ajustar o pacote.
4. Ramos de dano fora de 91 a 100 não chamam o disparo (como no 606).
5. Consulta à comunidade (pesquisa desta volta): sem fonte legível; o teto por luta e a lista de feitiços que não
   disparam vêm só do código de referência.
6. A ordem entre o `GA;105` (armadura) e os pacotes dos disparos segue como antes (R8-X1, pendência 1).

**Testes desta volta:** de luta: o ganho com a divisão (personagem = metade), o teto em duas batidas (o segundo
ganho é cortado), o acúmulo guardado no lutador, a vida com teto no máximo, e os feitiços 213 e 66 que não
disparam. Testes de 79 e 788 que não mudam o comportamento de 606 continuam verdes.

## R11 — Invisibilidade (efeito 150): buff, oculto e quando o lutador aparece (rodada inv, volta 1)

Esta volta porta o efeito 150 e o que o jogo faz com um lutador oculto. As cargas (efeitos 50 e 51) ficam para a volta 2,
e a recusa de invisibilidade por carga entra junto com elas.

**O que o jogo faz com o efeito 150 (lançamento).**

1. Com turnos 0 na linha, nada acontece. Com turnos acima de 0, o efeito põe no alvo o buff 150 (valor 0) pelos turnos
   da linha. O pacote é `GA;150;<lançador>;<alvo>,<turnos-1>`, mandado a todos da luta.
2. Um alvo que já está oculto é pulado, sem pacote. Um alvo segurado (carregado por outro lutador) também é pulado,
   sem pacote e sem buff (spec 44 R10).
3. Os feitiços 525, 546, 547 e 548 não miram alvo: põem o buff no próprio lançador por 3 turnos, com o pacote
   `GA;150;<lançador>;<lançador>,2`.
4. Oculto é o lutador que tem o buff 150. O buff é o próprio estado: o efeito 951 (spec 47) não o tira.

**O que o jogo faz quando o lutador oculto age.** A volta confirma as regras abaixo no código de referência:

- *Lançamento comum (feitiço diferente de 0, o golpe corpo a corpo).* O lançamento sai como sempre (`GA;300`). Depois
  do lançamento, o jogo mostra a célula do lançador a todos com `Gf<lançador>|<célula>`, e o lutador continua oculto.
  Nenhum outro efeito de revelação roda aqui.
- *Golpe corpo a corpo (feitiço 0).* O lutador aparece: o jogo tira o buff e manda `GA;150;<lutador>;<lutador>,0` e a
  posição real dele (`GIC`). Esse é o único caso em que o próprio lançamento tira o oculto.
- *Efeitos de dano instantâneo (91 a 100).* Quando um efeito desses, com turnos 0, é aplicado pelo lançador oculto, o
  jogo tira o buff antes de tratar os alvos, uma vez por efeito aplicado (mesmo sem alvo). Os feitiços 66, 71, 181, 196,
  200 e 219 não revelam: a rotina de revelação sai logo para eles. Os efeitos com turnos acima de 0 (dano em dobro de
  tempo) não revelam, porque não são lançados na hora.
- *Desfazer (132) num alvo oculto.* O alvo é revelado antes do desfazer, com o mesmo pacote de quem aparece por si.
- *Dano sofrido não revela.* Quem é atingido continua oculto.

**O que o jogo faz quando o buff acaba.** No fim do turno do dono do buff, a contagem normal de buffs corre. Quando o
buff chega a 0, ou quando quem o pôs morreu, o jogo tira o buff e manda `GA;150;<lançador do buff>;<lutador>,0` com a
posição real do lutador (`GIC`). Note que aqui o ator do pacote é o lançador do buff, e na revelação do golpe corpo a
corpo o ator é o próprio lutador.

**O que os outros lutadores veem.**

- A lista de estado da luta (`GTM`) manda célula `-1` para o lutador oculto. O `GM` da entrada não esconde (o jogo
  também não esconde ali).
- Caminhada de um lutador oculto: o jogo manda o caminho só para quem anda. Quando é um monstro oculto, nenhum caminho
  sai (o ganho de MP sai normalmente). Nosso servidor manda o caminho do personagem só na resposta a quem anda; a
  entrega aos outros jogadores da luta não distingue destinatário e fica como pendência.

**Como fica no servidor.** `Fight::put_invisibility` põe o buff com o `add_buff` que já existe (a conta de turnos é a
mesma dos outros buffs). Quem está segurado (`carried_by`) não recebe o buff nem o pacote. `Fight::reveal` tira o buff 150, manda o `GA;150` (ator = o próprio lutador) e o `GIC`. Na
volta, a revelação entra em quatro pontos: o lançamento (`cast`), o efeito de dano instantâneo (`apply_spell`), o
desfazer (`unbewitch`) e o fim do buff (`end_turn_buffs`). A lista de estado (`states`) põe célula `None` para o oculto.
Os alvos dos feitiços 525, 546, 547 e 548 são o próprio lançador (como os 180 e 181).

**Pendências desta volta (seção 43 R11):**

1. Efeito 202 (feitiços 113 e 64, que revelam o alvo oculto): o efeito 202 não está portado. Sem ele, esses feitiços não
   tiram o oculto.
2. Feitiço 686 (tira o oculto de um alvo): fica para depois, como na spec 47 §4.
3. Entrada de espectador numa luta: o jogo manda `GA;150;<lutador>;<lutador>,4` para cada oculto. Não temos espectadores
   nesta luta; não portado.
4. Caminho do oculto para os outros jogadores da luta (ver acima): o roteamento da luta não separa destinatários.
5. Cliente real: o formato `GA;150;<lançador>;...,0` na expiração (o ator é o lançador do buff) e o `GIC` com a célula
   real no ato de aparecer não foram vistos num cliente de Dofus Retro. As regras são do código de referência.
6. Pesquisa da comunidade: a busca de descrições de invisibilidade em combate Retro não trouxe a regra (as páginas
   achadas são de outros jogos ou de estados novos). Seguimos só o código de referência.

**Testes desta volta (luta, em `crates/game-server/src/fight/`):** ver a seção 20 da spec 47 e os testes listados lá.

## R12 — Efeitos 50 (carregar) e 51 (jogar): alvo e pacotes (volta CA1)

O efeito 50 põe um lutador sobre o lançador (o lançador carrega o alvo). O efeito 51 solta o carregado numa célula livre.
Os dois são efeitos de célula: o jogo não usa a lista de alvos da zona do feitiço, só a célula do lançamento. As regras
de estado, de vínculo e dos ganchos de andar, morte e teleporte estão na spec 47 §24 e §25.

**Efeito 50.**

1. O alvo é o primeiro lutador vivo que está na célula do lançamento e não é o lançador. Sem alvo, nada sai.
2. O alvo com o estado 6 (enraizado) não é carregado. O alvo que é invocação estática não é carregado: os modelos de
   invocação estática do jogo são 282, 556, 2750 e 7000. Nos dois casos nada sai.
3. Se passa, o alvo vai para a célula do lançador. O lançador ganha o estado 3 e o alvo ganha o estado 8, e os dois
   ficam ligados (spec 47 §24).
4. Pacotes, nesta ordem: `GA;950;<lançador>;<lançador>,3,1`, `GA;950;<alvo>;<alvo>,8,1` e `GA;50;<lançador>;<alvo>`.
5. Os estados de carga não viram buff: não têm turnos e não expiram sozinhos.

**Efeito 51.**

1. A célula do lançamento tem que ser andável na luta e não ter lutador vivo que esteja no chão (o carregado não conta,
   o lançador conta se está nela). Sem isso, nada sai.
2. Sem carregado, nada sai, e a checagem da célula vem antes.
3. Se passa, o carregado vai para a célula, perde os estados 3 e 8 e o vínculo. Pacotes, nesta ordem:
   `GA;950;<lançador>;<lançador>,3,0`, `GA;950;<alvo>;<alvo>,8,0` e `GA;51;<lançador>;<célula>` (a célula em número).
4. O efeito 51 não confere o estado 6 do carregado: essa checagem está desligada no código de referência. A
   comunidade diz que o estado "pesado" impede ser carregado; o código confere o estado 6 só no efeito 50. Fica a nota
   (spec 47 §26).

**O que o servidor faz nesta volta.** `Fight::apply_spell` manda o efeito 50 para o primeiro lutador da célula (sem a
zona) e o efeito 51 para o próprio lançador, e a célula do lançamento vale nos dois. `Fight::carry` e `Fight::throw`
fazem as regras acima. Lutador ligado não aparece nas buscas por célula (alvo de feitiço, zona e a checagem de célula
livre do 51); a regra vem da spec 47 §24.

**Pendências desta seção (R12):**

1. Armadilhas ao cair: o jogo confere armadilhas no lugar onde o carregado cai. O efeito 51 já conferia (R14). O
   empurrão e o puxão de um carregador, que soltam o carregado na célula antiga (spec 47 §27), conferem do mesmo
   jeito: depois do `GA;51`, as armadilhas da célula da queda disparam no carregado.
2. Lançador que já carrega: o código de referência não confere se o lançador já está ligado ao lançar o 50. Porte
   literal: o novo vínculo troca o antigo, e o carregado antigo fica com o estado 8 e com o vínculo para o lançador. Fica
   como pendência a conferir.
3. Lançador como primeiro lutador da própria célula: o código de referência liga o lançador a si mesmo. Não portado:
   o servidor deixa o lançamento sem efeito nesse caso, e fica como pendência.
4. Carregado morto: o código de referência não desfaz o vínculo quando o carregado morre (só a morte do carregador
   libera). Fica como pendência na spec 47 §25.

**Pendências da volta CA2 (R12):** os pontos de andar, morte e teleporte do vínculo estão na spec 47 §25; a nota sobre o
estado "pesado" está na spec 47 §26.

## R12 (volta CA3) — empurrão, puxão, troca e buscas da IA com o carregado

Esta volta cobre o que a R12 deixou para a volta seguinte. As regras estão na spec 47 §27.

**Efeitos 5 (empurrão) e 6 (puxão) num carregador.** Se o alvo se move, o carregado cai na célula antiga do carregador,
e os pacotes saem depois do movimento: `GA;950` do carregador com 0 (estado 3), `GA;950` do carregado com 0 (estado 8) e
`GA;51` do carregador com a célula antiga. Se o alvo não se move (enraizado, sem direção ou célula ocupada), nada sai.
O emissor do `GA;5` segue como já estava: o alvo no empurrão e o lançador no puxão.

**Efeito 8 (troca).** Recusa quando o alvo tem o estado 3 ou o 8, ou quando o lançador ou o alvo está ligado a outro
lutador (carregando ou carregado). A checagem pelo vínculo vale mesmo depois de um 951 que tirou o estado.

**Efeito 50 e 51 pela busca da IA.** As buscas por célula da IA pulam o carregado, como a lista de lutadores da célula
do jogo (spec 47 §27, regra 3).

**Pendências desta rodada (R12, volta CA3):**

1. Escolha de inimigo e de alvo pela distância da IA: não muda; não está claro se o carregado entra nessa lista do jogo
   (spec 47 §27, pendência 1).
2. Lançador que já carrega (R12, pendência 2), lançador como primeiro da própria célula (R12, pendência 3) e carregado
   morto (R12, pendência 4): seguem pendentes, porque a regra do código não é clara o bastante para portar.

## R13 — Oculto como alvo, efeito 202 e feitiço 686 (resolve as pendências 1 e 2 da R11; volta efx-1 de 27/11)

**Oculto como alvo.** O jogo não tira o oculto da lista de alvos de um efeito: a zona e o número de alvo escolhem os
lutadores como sempre, e um oculto atingido continua oculto (dano não revela, ver R11). O que o jogo faz de diferente com
o oculto é só isto: (a) ele não bloqueia a linha de visão de um lançamento (uma célula com lutador só bloqueia se algum
lutador nela não está oculto); (b) a IA não o mira nas buscas de alvo comuns; (c) a lista de estado mostra célula `-1`
(já feito na R11). Nosso servidor portou (a) agora; (b) é da IA (ver pendência 2).

**Efeito 202 (percepção).** Só age nos feitiços 113 e 64. Cada alvo que está oculto e não é o próprio lançador é revelado:
sai o buff 150 e vão `GA;150;<alvo>;<alvo>,0` e a célula real (`GIC`), os mesmos pacotes de quem aparece por si. Alvo não
oculto não gera pacote. Outros feitiços com o efeito 202 não fazem nada. O mesmo efeito também revela as armadilhas ao
time do lançador (ver R14).

**Feitiço 686.** É um efeito 950 (estado). O estado é posto como na spec 47 §4 e, para cada alvo, o jogo chama a
revelação com o número 686 sem olhar se o alvo está oculto: o buff 150 sai se existir e os pacotes `GA;150;<alvo>;<alvo>,0`
e `GIC` vão sempre. Se a linha não nomeia estado (valor -1), o efeito sai antes e nada é revelado. O 686 não está entre
os feitiços que não revelam.

**Como fica no servidor.** `Fight::is_fighter_hidden(id)` (somente leitura; é o teste que a IA pode usar) diz se o lutador
carrega o buff 150. `sight_clear_from` deixa de contar lutadores ocultos como bloqueio. `reveal` passa a usar
`reveal_always` (que manda os pacotes sem checar). O efeito 202 e o 686 entram em `apply_effect`.

**Pendências desta volta (R13):**

1. Armadilhas reveladas pelo 202: ver R14.
2. `enemy_fighter_around` (usado pelo agarre ao sair da célula e pela IA, em `fight/ai.rs`) ainda conta ocultos como
   inimigos; o jogo os ignora. Fica para quem trabalha na IA. A IA também deve filtrar ocultos nas buscas de alvo
   comuns, com `is_fighter_hidden`.
3. Pesquisa da comunidade: a busca não trouxe descrição de como o jogo trata o oculto como alvo nem do efeito 202 (as
   páginas achadas são guias de classe). Seguimos só o código de referência.

## R14 — Armadilhas e glifos: colocação, disparo, duração e remoção (volta efx-2 de 27/11)

Esta volta porta o que a seção "Armadilhas e glifos" (rodada 5) só descreveu, com o código lido de novo. O dado do feitiço
de armadilha ou glifo (o feitiço dentro da linha) é guardado na colocação, como o jogo faz.

**Colocação (efeitos 400, 401 e 402).** A linha traz o feitiço de dentro (primeiro valor), o nível dele (segundo valor) e,
para glifo, a duração (os turnos da linha). O tamanho é a medida da primeira zona do próprio feitiço que coloca (sempre a
primeira, qualquer que seja o número do efeito). Os efeitos agem uma vez, sobre a célula do lançamento, e não por alvo.
- 400 (armadilha): sai sem fazer nada se a célula não é andável e tem um lutador que não está oculto, ou se já existe
  armadilha naquela célula. Põe a armadilha e manda ao time do lançador `GA;999;<lançador>;GDZ+<célula>;<tamanho>;<cor>`
  e `GA;999;<lançador>;GDC<célula>;Haaaaaaaaz3005;`. O outro time não vê nada.
- 401 (glifo): sai sem nada se a célula não é andável e tem lutador. Põe o glifo e manda a todos os mesmos dois pacotes, com
  o texto `Haaaaaaaaa3005;` no segundo.
- 402 (glifo do efeito 402): sai sem nada se a célula não é andável (com ou sem lutador). Do resto igual ao 401.
- Um lançamento de feitiço com efeito 400 na célula que já tem armadilha é recusado com a mensagem `Im1229`.
- Cor da armadilha: 65 -> 7, 69 -> 10, 71 e 2068 -> 9, 73 -> 12, 77 e 2071 -> 11, 79 e 2072 -> 8, 80 -> 13, outro -> 7.
  Cor do glifo: 10 e 2033 -> 4; 12 e 2034 -> 3; 13 e 2035 -> 6; 15 e 2036 -> 5; 17 e 2037 -> 2; 1072, 1073, 949 e 476 -> 0;
  outro -> 4.

**Quando a armadilha dispara.** Dispara em quem está a uma distância da célula dela menor ou igual ao tamanho (não só em
quem pisa na célula). O jogo olha as armadilhas depois de: o fim de uma caminhada (do personagem e do monstro, na célula
final), um empurrão, puxão, troca, teleporte, arremesso (efeito 51), invocação (180 e 181) e o efeito 783 (ver
pendências). Antes de olhar, a ordem das armadilhas põe as de número de feitiço 73 por último. Uma caminhada do
personagem também para cedo: no começo de cada trecho do caminho (menos o primeiro), se o lutador já está na zona de
alguma armadilha, o caminho acaba ali (só se gasta MP até ali). Um lutador morto não dispara a armadilha.

**Efeito do disparo.** A armadilha sai da lista; mostra o fim ao time do lançador (`GDZ-` e `GDC`) e ao time que a revelou
(se houve); manda a todos `GA;307;<alvo>;<feitiço>,<célula>,0,1,1,<lançador>`. A zona é a célula da armadilha mais, `tamanho`
vezes, os vizinhos nas quatro direções de luta (`b`, `d`, `f`, `h`), na ordem em que entram. Cada efeito do feitiço de dentro
(com o sorteio de chance como num lançamento) age, de um clone do lançador posto na célula da armadilha, sobre o primeiro
lutador de cada célula da zona (sem olhar a bandeira de alvo), tendo como célula alvo a do lutador que disparou.
No nosso servidor o clone é o próprio lançador com a célula trocada só durante o disparo.

**Glifo.** Dura os turnos da linha; a conta desce no começo de cada turno do lançador e, ao chegar a 0, o glifo some
(pacotes `GDZ-` e `GDC` a todos). No começo do turno de cada lutador, depois de avisar o início do turno, o jogo passa por cada glifo: se o
lançador do glifo é o próprio lutador, a duração desce e, ao chegar a 0, o glifo some (sem disparar); em seguida, o glifo
que ficou dispara no lutador se este está a distância menor ou igual ao tamanho, menos o 476, que dispara no fim do turno. O glifo não dispara em quem é o lançador quando algum alvo do feitiço que o
colocou é exatamente 2 ("menos o lançador"). Disparo: `GA;307;<alvo>;<feitiço>,<célula>, 0, 1, 1,<lançador>` (o jogo escreve
espaços depois das vírgulas neste pacote) e o feitiço de dentro é lançado de verdade pelo lançador sobre a célula do alvo.
Os feitiços 1072 e 1073 (glifo par e ímpar) têm regra própria que fica pendente.

**Remoção.** Quando o lançador morre, seus glifos e armadilhas somem (`GDZ-` e `GDC` a todos para o glifo; ao time do
lançador para a armadilha). Entrar na luta depois do início (espectador, volta de quem saiu) não é tratado.

**Como fica no servidor.** `fight/traps.rs` guarda as listas na luta (`Fight::traps` e `Fight::glyphs`). O feitiço de dentro vem do
`SpellTable` e é guardado pelo lançamento (`remember_zone_levels`, chamado em `cast`). Só o time 0 recebe mensagens, então os
pacotes de armadilha de um monstro não saem.

**Pendências desta volta (R14):**

1. Lançamento da IA: `fight/ai.rs` precisa chamar `remember_zone_levels(table, nivel)` antes de `apply_spell`, senão um
   monstro que lança 400 a 402 não coloca nada.
2. Efeitos 4 (teletransporte), 783 e 1002 mandam olhar armadilhas; dos efeitos de movimento, nossos 4/5/6/8/51 estão
   ligados. O 1002 está na R17. O 783 empurra e olha as armadilhas (lote C).
3. A caminhada do monstro não para cedo por armadilha (o jogo corta o caminho do personagem; o do monstro não foi lido).
4. O disparo em quem é carregado e o glifo 1072/1073 (par e ímpar) não foram portados.
5. A revelação de armadilha ao time do lançador do efeito 202 (R13): o jogo guarda o time que a revelou e manda a ele os
   pacotes de aparecer. Portado: guarda o time e manda o aparecer; não há entrega por time (só o time 0 recebe).
6. O sumiço do glifo por fim de duração usa o pacote simples `GDZ-` e `GDC` no jogo; aqui sai na forma da ação 999, porque
   o protocolo não tem pacote solto.
7. Efeitos de dano num disparo de armadilha não revelam o lançador oculto (o clone tem os próprios buffs no jogo; não lido).
8. Cliente real: nenhum pacote desta seção foi visto num cliente de Dofus Retro.
9. Pesquisa da comunidade: a busca trouxe só descrições gerais de armadilha (zona de tamanho, dispara ao pisar); a regra
   de disparo por distância até o tamanho e a parada do caminho vêm do código de referência.

## R15 — Outros ramos de dano que disparam os buffs de dano recebido (resolve a pendência 1 da R9-79; volta efx-3 de 27/11)

O jogo chama o disparo dos buffs de dano recebido (79, 788 e 606 a 611, nesta ordem) em todo ramo que tira vida de um
alvo por dano, não só nos efeitos 91 a 100. Os outros ramos são os efeitos 82, 85 a 90, 109, 671 e 672. Esta volta porta os que
ainda não existiam no servidor, já com o disparo, para os turnos 0 (efeito direto):

- **82 (roubo de vida neutro).** Igual ao 95: o dano neutro passa pelo disparo, a vida sai do alvo (no máximo a que ele
  tem), vai `GA;100` e o lançador ganha metade (com teto na vida máxima).
- **85 a 89 (dano em % da vida do lançador: 85 água, 86 terra, 87 ar, 88 fogo, 89 neutro) e 671 (neutro).** O sorteio da linha
  é o dano em porcentagem (o jogo usa o máximo se o alvo tem o 782, o mínimo se o lançador tem o 781). O valor é a vida atual
  do lançador dividida por 100, em inteiro, vezes esse sorteio. Tira a resistência fixa do elemento (e a de personagem, se o
  alvo é um personagem), depois tira a resistência percentual, calculada sobre o valor dividido por 100 em inteiro e multiplicada
  pela resistência; abaixo de 0 vale 0. Daí o disparo e a vida sai (no máximo a que o alvo tem), com `GA;100;<lançador>;<alvo>,-<dano>`;
  o 671 manda um campo a mais, o número do elemento neutro (0). Sem armadura. Os números de resistência por elemento: percentual
  terra 210, água 211, ar 212, fogo 213, neutro 214; fixa fogo 240, neutro 241, terra 242, água 243, ar 244; as de personagem
  são 40 a mais (percentual) e 20 a mais (fixa).
- **90 (doa vida).** Age uma vez, mesmo sem alvo. O valor é o sorteio vezes a vida atual do lançador dividida por 100.
  O lançador recebe esse dano como alvo do disparo (`GA;100;<lançador>;<lançador>,-<dano>,0`), e depois cada alvo recebe o valor
  inteiro (não o dano depois do disparo), cortado pela vida que lhe falta (`GA;100;<lançador>;<alvo>,+<valor>`); o corte de
  um alvo vale também para os seguintes. Se o lançador morre, morre por si mesmo.
- **109 (dano fixo no lançador).** O sorteio vira dano neutro com os números do lançador sobre ele mesmo, passa pelo disparo,
  a vida sai e vai `GA;100;<lançador>;<lançador>,-<dano>,0`.

**Fora desta volta (pendências):**

1. Os mesmos efeitos com turnos acima de 0 (o jogo põe buff, e o buff age no começo do turno): não portado.
2. Efeito 672 (punição): o valor usa a vida máxima de base do lançador e uma curva de cosseno, e passa por armadura e resistência
   percentual depois do disparo; o jogo lê "vida máxima de base" de um jeito que o nosso dado não tem. Não portado.
3. O 671 limita o sorteio por uma função do feitiço que não foi lida; fica sem o limite. O 671 com turnos acima de 0 põe o buff
   no lançador.
4. O desvio por sacrifício (765) e o retorno de feitiço (106) que o jogo checa nestes ramos já não existem nos ramos 91 a 100; ficam
   pendentes juntos. A erosão da vida máxima do personagem atingido segue a mesma conta dos ramos 91 a 100.
5. A cura (108) não chama o disparo, e o jogo também não o chama nela.
6. Pesquisa da comunidade: a busca não trouxe a descrição dos efeitos 85 a 90 e 109 (só listas de feitiços). Seguimos só o código.

**Como fica no servidor.** `fight/life.rs` tem `percent_life_damage` (85 a 89 e 671), `donate_life` (90) e `self_damage` (109); o 82
entra no ramo dos roubos de vida. Todos chamam `on_hit_buffs`.

## R16 — Armadilhas vistas pelos dois times, caminho do monstro e empurrão perto de armadilha (resolve as pendências 2 e 3 da R14; volta efx2-1 de 27/11)

**Quem recebe os pacotes.** O jogo manda os pacotes de armadilha só a jogadores. A armadilha aparece (`GDZ+`/`GDC...z3005`) ao
time do lançador quando é posta; ao time de quem a revela pelo efeito 202 (o time guardado) quando é revelada; e some (`GDZ-`/`GDC`)
ao time do lançador e, se houve revelação, ao time que a revelou. O disparo (`GA;307`) e o glifo vão a todos. Nesta versão só o
time 0 tem jogadores (o time 1 é de monstros e não recebe nada), então a regra do jogo se reduz ao que já saía: o time 0 recebe
quando é o do lançador ou o que revelou. A volta só deixa essa regra escrita como uma função de time (`Trap::visible_to`), em vez
de um teste fixo no time 0, com teste para os dois times. Quem entra na luta depois da colocação não existe aqui (só se entra
na fase de posicionamento, quando ainda não há armadilha); o jogo reenvia as armadilhas do time de quem entra, e isso fica
pendente se um dia houver entrada tardia.

**Caminho que para na zona de uma armadilha.** O jogo valida todo caminho de luta (o do personagem e o do monstro) com a mesma
busca: em cada trecho reto do caminho, menos o primeiro, se a célula onde o trecho começa (o fim do anterior) está a distância
menor ou igual ao tamanho de alguma armadilha (de qualquer time), o caminho acaba ali e só se gasta MP até ali. O monstro usa a mesma
regra: o personagem já tinha (R14); agora a caminhada do monstro (`walk_steps`, usada por toda a IA) corta o caminho do mesmo
jeito. O corte vem depois do golpe de saída (agarre) e antes de gastar MP. Os trechos são os do caminho comprimido, como o jogo
escreve o caminho do monstro (um trecho por direção). A mesma validação também acaba o caminho na primeira célula do meio de um
trecho reto (uma célula do trecho que não é o fim dele) que está a essa distância de alguma armadilha. O caminho anunciado acaba
nessa célula e o MP desce pelo número de células andadas. O fim do trecho continua sendo pisado: a armadilha dispara depois do
movimento. Um trecho de uma célula não tem célula do meio. O custo com sinal negativo que o jogo devolve, e que faria o MP subir,
fica de fora.

**Empurrão e puxão perto de armadilha.** Em cada passo de um empurrão (5) ou puxão (6), depois de entrar numa célula livre e andável,
se essa célula está na zona de alguma armadilha (distância menor ou igual ao tamanho), o deslocamento termina ali, mesmo faltando
passos (a armadilha dispara depois, como já ocorria). Se a célula da armadilha e a célula do passo não estão numa mesma linha das quatro
direções de luta (até 15 passos), o jogo anda mais uma célula na direção do empurrão. Esta volta porta a parada. Sobre a célula a mais:
o jogo a usa sem checar se é andável ou se tem lutador, e o que acontece quando ela não existe depende de quem chamou; por isso só
andamos a célula a mais quando ela é livre e andável, e senão ficamos na célula da zona (pendência).
A conta da zona usa as mesmas armadilhas da lista da luta.

**Diferença com a leitura antiga.** O comentário de `slide` dizia que o jogo desliza "sem armadilhas"; na versão do jogo agora usada como
referência há a parada acima, então vale a nova.

**Pendências desta volta (R16):**

1. A parada na primeira célula do meio de um trecho que está na zona de uma armadilha está portada (29/11): o caminho anunciado
   acaba nela e o MP desce pelas células andadas. O jogo devolve esse custo com sinal negativo e o chamador subtrai, o que faria o
   MP subir; esse sinal fica de fora. A parada ao lado de um inimigo no meio do trecho também fica de fora.
2. A busca de caminho da IA (escolha dos passos, em `fight/ai.rs`) também evita células com armadilha e olha os glifos; isso é do agente
   da IA: o que mudou aqui é só o corte do caminho já escolhido.
3. A célula a mais do empurrão (célula não checada pelo jogo) só é usada quando livre e andável; o jogo anda no máximo uma célula
   a mais, qualquer que seja o número de armadilhas na zona.
4. O `Trap` do jogo marca "preso" (`trapped`) cada lutador da zona durante o disparo, o que soma os danos de armadilha ao dano e
   muda o fim de turno de quem morre; não portado aqui.
5. Pesquisa da comunidade: a busca não trouxe a regra de parada do caminho nem a de empurrão perto de armadilha (só dizem que
   a armadilha dispara quando se entra na zona). Seguimos só o código.

## R17 — Glifos 1072 e 1073 (efeitos 1000 e 1001) e efeito 672 (resolve as pendências 4 da R14 e 2 da R15; volta efx2-2 de 27/11)

**Colocação (efeitos 1000 e 1001).** São os efeitos dos feitiços 1072 (glifo par, efeito 1000) e 1073 (glifo ímpar, efeito 1001). A linha traz,
como a das armadilhas, o feitiço de dentro e o nível dele (o dado do feitiço de dentro só serve ao glifo comum; para estes dois não é
usado). Agem uma vez por lançamento, não por alvo. Cada um põe um glifo de tamanho 0 e duração 1 turno em cada célula andável na luta de
um grupo de células, e manda a todos, por célula, `GA;999;<lançador>;GDZ+<célula>;0;<cor>` e `GA;999;<lançador>;GDC<célula>;Haaaaaaaaa3005;`
(a cor dos dois feitiços é 0). O grupo é escolhido contando as células do mapa na ordem do número, com um contador `n` e uma marca
`curto` que começam em 0 e falso: a cada célula `n` sobe 1; se `n` vale 14 e `curto` está ligada, `curto` desliga e `n` volta a 0; se `n`
vale 15, `curto` liga e `n` volta a 0. O glifo par (1000) usa as células em que `curto` está desligada ao fim dessa conta e, além disso,
pula as células 28, 57, 86, 115, 144, 173, 202, 231, 260, 289, 318, 347, 376, 405, 434 e 463. O glifo ímpar (1001) usa as células em que
`curto` está ligada (sem a lista de exceções). As duas listas se completam. Nenhum dos dois checa lutador na célula; basta ser andável na luta.
O glifo é o mesmo da R14 (duração que desce no começo do turno do lançador, some ao chegar a 0, some com o lançador morto).

**Disparo (feitiços 1072 e 1073).** Começa como o do glifo comum (no começo do turno do lutador, se este está a distância menor ou igual ao
tamanho 0, isto é, na célula do glifo), mas sem o `GA;307` e sem lançar feitiço de dentro. (a) Se o alvo é o monstro de número 1045: no 1072
ele recebe os buffs 217 e 218, no 1073 os buffs 215 e 216, todos de valor 400, 2 turnos, do feitiço 1077, postos por ele mesmo
(a contagem de turnos de quem se auto-põe vale, como em `add_buff`); cada buff vai com o seu `GIE`; depois vão `GA;1077;<lançador>;<alvo>,,1`
e, de cada buff, `GA;<efeito>;-100;<alvo>,400,1` (na ordem 217, 218 para o par; 216, 215 para o ímpar). (b) Qualquer outro alvo (personagem,
outro monstro, invocação) morre na hora, por si mesmo, sem pacote de dano. Quem o lançador seja não muda nada (o 2 de "menos o lançador"
da R14 não vale aqui: o glifo mata também o lançador que fique numa célula do grupo no turno de outro lutador; no turno do próprio lançador o
glifo de duração 1 já acabou antes de disparar).

**Efeito 672 (punição).** Age uma vez por alvo, sem olhar `turnos` (não vira buff). A conta, uma vez por lançamento: `val` é o sorteio da
linha dividido por 100 (como `f64`; o mínimo se o lançador tem 781; o 782 do alvo não vale porque o jogo não passa alvo); `base` é a vida
máxima de base do lançador (a vida máxima sem os buffs de vitalidade e somando de volta o que a erosão já tirou; para o clone, a do
lançador dele); `p` é a vida atual dividida pela vida máxima atual do lançador; `taxa = ((cos(2π(p - 0,5)) + 1)^2) / 4`; o dano é
`(taxa * val * base)` cortado para inteiro. Por alvo: passa pelos buffs de dano recebido (R9-79, R9-788, 606 a 611, como nos ramos
85 a 89), depois sai a resistência percentual neutra do alvo (só o 214, sem a de personagem e sem resistência fixa): se for maior
que 2, o dano perde `dano*res/100` (inteiro); se for menor que -2, ganha `dano*(-res)/100`. Se o alvo tem o buff 105 e o feitiço não é
66, 71, 196, 213, 181 nem 200: vai `GA;105;<lançador>;<alvo>,<valor do 105>` e o dano perde o valor do primeiro buff 105 (mínimo 0). Corta
na vida do alvo, tira a vida (com a erosão do personagem, como em 91 a 100) e vai `GA;100;<lançador>;<alvo>,-<dano>,0`. Sem armadura
(os buffs 265 não entram). O desvio por sacrifício (765) e o retorno (106) que o jogo checa no 672 ficam para a volta efx2-3, com os outros ramos.
Para a conta da vida máxima de base, a luta guarda a erosão já sofrida por lutador (`Fight::eroded`).

**Efeito 1002 (glifo do monstro da IA 20).** Age uma vez por lançamento, na célula do lançamento. Célula que não é andável na luta: não faz nada.
Célula andável: teleporta o lançador com `GA;4` no número de ação do lançamento e, se a célula dele mudou, olha as armadilhas. Célula com
lutador vivo: o teletransporte não sai e as armadilhas não são olhadas; o glifo ainda é posto. Quem carrega ou é carregado também não
teleporta (spec 47 §25); o glifo ainda é posto. Se o lançador segue vivo, põe um glifo de tamanho 0 e duração 100 (fixa, não os turnos da
linha), do feitiço lançado, cor de `glyph_color` (949, 1072, 1073 e 476 valem 0), com `GDZ+<célula>;0;<cor>` e
`GDC<célula>;Haaaaaaaaa3005;`. O feitiço de dentro é vazio: um disparo depois manda `GA;307` e não aplica efeito. Lançador morto pelas
armadilhas: nenhum glifo.

**Pendências desta volta (R17):**

1. Os feitiços 1072 e 1073 vêm de um chefe com IA própria no jogo; a IA deste chefe e os feitiços de dentro (1077) não existem aqui. Só portado
   o que o glifo faz.
2. O efeito 1002 (glifo do monstro da IA 20) foi portado: ver a seção acima.
3. O número 1045 é o do monstro cujo nome não consta na nossa tabela de monstros; usamos só o número (`Fighter::template`).
4. O 672 com o lançador sem vida máxima (divisão por 0) dá dano 0, como a conversão do jogo.
5. Pesquisa da comunidade: a busca não trouxe a descrição do glifo par e ímpar nem a conta do 672 (só guias de classe). Seguimos só o
   código. Nota da conta: o cosseno de 2π(p - 0,5) vale 1 com metade da vida e -1 nos extremos, então a taxa é 1 com metade da vida
   do lançador e 0 com a vida cheia ou perto de 0.

## R18 — Ramos de dano com turnos acima de 0, sacrifício (765) e retorno de feitiço (106) (resolve as pendências 1, 3 e 4 da R15; volta efx2-3 de 27/11)

**Turnos acima de 0.** Nos efeitos 82, 85 a 88, 89, 90, 109 e 671, uma linha com turnos acima de 0 não faz o dano agora: põe um buff do mesmo
efeito (valor 0, os turnos da linha; só o 89 guarda o primeiro valor da linha), com `GIE` e sem `GA`. O buff do 82, 85 a 88 e 90 fica
em cada alvo; o do 109 e o do 671 ficam no próprio lançador, uma vez por lançamento (o 109 e o 671 agem uma vez, não por alvo; o 90 age
sobre os alvos que houver). A lista de efeitos que agem no começo do turno de quem tem o buff é, em ordem: 91 a 99, 89, 100, 108. Logo só o
buff do 89 dispara no começo do turno (como um efeito direto do lançador sobre o dono do buff, com os turnos em 0 e os mesmos
desvios de 765 e 106); os de 82, 85 a 88, 90, 109 e 671 ficam como buff parado que só some pela duração. A conta de turnos é a de
`add_buff` (quem põe em si mesmo ganha mais um turno). O efeito 672 não olha turnos (R17).

**Sacrifício (765).** Antes de qualquer dano dos ramos 82, 85 a 89, 91 a 100, 671 e 672, e para cada alvo: se o alvo tem um buff 765 com turnos
acima de 0 e o lutador que o pôs (o sacrificado) não está morto, os dois trocam de célula (`GA;4;<alvo>;<alvo>,<célula do sacrificado>` e depois
`GA;4;<sacrificado>;<sacrificado>,<célula do alvo>`), e o alvo passa a ser o sacrificado. A troca não ocorre (mas o alvo passa a ser o sacrificado)
se algum dos dois carrega ou é carregado. Nenhuma armadilha é olhada pela troca.

**Retorno de feitiço (106).** Depois do 765, e só nos ramos de feitiço (não na arma) de 82, 85 a 89, 91 a 100, 671 e 672: se o alvo tem um buff 106 com
turnos acima de 0, a soma dos valores dos seus buffs 106 é maior ou igual ao nível do feitiço que está sendo lançado, e o feitiço
não é um dos 66, 71, 164, 181, 196, 200 e 219 (os de veneno), vai `GA;106;<alvo>;<alvo>,1` e o alvo passa a ser o lançador. O resto do ramo
(resistências, armadura, vida) usa o alvo final. O nível do feitiço de uma armadilha ou de um glifo é o do feitiço de dentro.

**Como fica no servidor.** `apply_effect` passa a mandar o alvo por `redirect_target` (765, depois 106) quando o efeito é um destes ramos com turnos até
0; `Fight::cast_level` guarda o nível do feitiço que está sendo lançado (o `cast` do personagem o põe; os disparos de armadilha e de glifo o
tiram do feitiço de dentro). O buff que age no começo do turno guarda esse nível (`Buff::spell_level`) e o disparo o repõe em `cast_level`
antes de aplicar o efeito, para o retorno (106) comparar com o nível do feitiço que pôs o buff. Sem nível guardado (0), a conta segue
tratando como 1. `OVER_TIME_EFFECTS` segue como a lista dos que viram buff com dado; a ordem do começo do turno ganha o 89.
`Fight::dormant_buff` põe os buffs de turnos acima de 0 dos efeitos acima. O efeito 82 sorteia depois do 765 e antes do 106
(`roll_of_82`: o 782 do alvo daquele momento pede o máximo, o 781 do lançador pede o mínimo); os ramos 85 a 89 sorteiam
depois dos dois desvios, no alvo final.

**Pendências desta volta (R18):**

1. A IA (`fight/ai.rs`) precisa pôr `cast_level` antes de `apply_spell`, como já faz com `remember_zone_levels`; sem isso o nível fica
   0, tratado como 1 (um buff 106 de qualquer valor devolve o feitiço do monstro).
2. Feito: o buff que dispara no começo do turno guarda o nível do feitiço (`Buff::spell_level`) e o disparo o usa na conta do retorno (106). Um buff sem nível guardado (0) segue tratado como 1.
3. Feito: o 82 sorteia com o alvo de antes do 106 (depois do 765) e os ramos 85 a 89 sorteiam com o alvo de depois. A diferença
   só aparece com os buffs 781 (mínimo, no lançador) e 782 (máximo, no alvo do sorteio).
4. O limite de sorteio do 671 por uma função do feitiço (R15, pendência 3) segue sem leitura.
5. No 82, 91 a 95 o lançador ganha metade do dano; com o desvio de 106 o lançador é o alvo e também quem se cura, como o jogo.
6. Pesquisa da comunidade: a busca trouxe só guias de classe, sem descrição dos turnos acima de 0 desses efeitos nem da conta do sacrifício e
   do retorno. Seguimos só o código.

## Lote A — efeitos 9, 81, 107, 115, 116, 117, 122, 130, 131, 140, 141, 143, 144 e 145

Cada número tem um braço no despacho e um teste.

- 115, 116, 117, 122 e 145 são buffs de característica (o 145 baixa o dano 121 de quem o carrega; o 116 baixa o alcance 117; o 115 entra na taxa de crítico). O 117 não soma outra vez fora do buff.
- 144 grava dois buffs 145 no alvo: o primeiro com o valor ajustado pelos buffs 782 e 781 do alvo, o segundo com um novo sorteio. O segundo acontece mesmo se o primeiro sorteio for inválido.
- 81 e 143 curam na hora (conta da cura de feitiço sobre as características totais do lançador, teto na vida que falta, `GA;108` sem cor). Com turnos acima de 0 ficam buff parado (valor 0), fora da lista do começo do turno. O 521 (no 81) e o 470 (no 143) só curam o mesmo time; o 470 cura na hora mesmo com turnos. O 450 (no 143) usa o valor cru. O 143, se o alvo tem o buff 87 do feitiço 1009, faz o dano percentual desse buff em vez de curar.
- 9 guarda um buff. Ao receber dano em corpo a corpo, se a chance passa, empurra o alvo para longe e o dano desse golpe vira 0. Veneno e golpe em si mesmo não empurram. Sem grelha (dano percentual, dano em si, punição, dom) não empurra. A colisão que rola 28 a 33 e o pacote para a célula 0 não está feita: se o empurrão não anda, o dano fica.
- 107 guarda um buff com a linha. No golpe, devolve dano ao atacante (teto no dano que entrou), com resistências, armadura plana 265, morfo 149 do feitiço 197 e redução 105. O dono perde um décimo do devolvido na vida máxima. Os feitiços 66, 71, 196, 181 e 200 e o golpe em si mesmo mandam os pacotes com total 0. O sacrifício 765 no atacante desvia a devolução.
- 130 tira kamas de um personagem (piso 0) e o lançador recebe o valor rolado inteiro. Contra monstro o valor vai a 0. Com turnos, buff parado.
- 131 no fim do turno: dano = valor da linha × (PA gastos no turno / passo). Os PA gastos são os do começo do turno menos os que restam. As reduções 184 e 105 saem antes; o feitiço 200 sobe o dano com inteligência e dano percentual, divisão inteira primeiro.
- 140 pula a vez (sem pacote de início) se os turnos do buff são acima de 0. O morfo 149 do feitiço 197 também pula a abertura da vez.
- 141 mata com a vida que resta, menos o monstro de ficha 1088. O buff 765 desvia o alvo.

Pendências (fechadas na T290, ver o fim deste documento): colisão do 9 (28 a 33 e célula 0); o 9 e a resistência do 107 nos golpes sem grelha usam o caminho neutro ou não empurram; os PA do 131 não contam um ganho de PA no meio do turno; o 144 sorteia de novo por alvo.

## Lote B — efeitos 164, 165, 171, 179, 183, 184, 185, 186, 220, 232, 233, 320 e 423

- 164: buff no alvo com o primeiro valor da linha (sem sorteio; -1 não faz nada). O dano que entra desce essa percentagem, divisão inteira, depois da fórmula, nunca abaixo de 0. Vale no dano direto e no dano percentual de vida. Turnos -1 também contam.
- 165: buff só no lançador, uma vez, valor é o segundo campo, feitiço é o feitiço lançado. O golpe com arma soma os buffs cujo feitiço é o da maestria do tipo.
- 171: buff no alvo com o sorteio. A taxa de crítico lê 115 menos 171 (feitiço e arma).
- 179: buff no alvo com o sorteio ajustado por 781 e 782. A cura de feitiço (81, 108, 143) tira esse valor do sorteio antes da fórmula, piso 0. A metade da cura do roubo de vida não entra.
- 183 e 184: buff com o sorteio. A fórmula já tira 183 do dano mágico e 184 do físico.
- 185: invocação parada. Não olha o limite nem a célula ocupada, não entra na ordem dos turnos, não conta no limite do 181, fica no estado 6 por 9999 turnos. Mensagem GA 185, sem GA 999.
- 186: buff no alvo com o sorteio ajustado por 781 e 782. A fórmula já tira esse valor do fator de dano de quem recebe. Cada alvo ajusta o seu sorteio.
- 220: com turnos abaixo de 1 não faz nada. Com turnos, o buff guarda o primeiro valor (não lê o equipamento). No dano direto e no roubo, depois do 107 e depois da fórmula, esse valor sai do dano já calculado, teto no dano, e o lançador perde essa vida (GA 107 com origem -1 e GA 100). Não vale no dano percentual de vida. A vida perdida pelo lançador também leva o décimo, como qualquer perda.
- 320: o primeiro valor vira buff 116 em cada alvo e um buff 117 no lançador com a soma (uma vez por linha, não por alvo).
- 232, 233 e 423 não são linhas de feitiço. São reações de um lutador cuja ficha é esse número, depois de 91 a 100, 101 (sem turnos e com perda), 127 (com perda), 168 e 169. A ficha 1045 fica de fora. A 1071 está no lote C.
  - 232: se já tem buff 112, ganha outro 112 de 5 por -1 turno (só GA).
  - 233: 168 ou 101 dão 1 PM no próprio lutador (buff 128, 2 turnos, lançador é quem lançou o feitiço) já neste turno; 169 ou 127 dão 1 PA; 100 ou 97 tiram vida do lançador (até 200, teto na vida que falta; 0 se estiver cheio) e o pacote é GA 108 no lutador da ficha. O pacote é de cura; a conta tira vida, sem erosão.
  - 423: o elemento do golpe põe um estado e tira os outros três: 99 ou 94 põem 37, 98 ou 93 põem 35, 97 ou 92 põem 38, 96 ou 91 põem 36. GA 950 só nos que estavam ligados e no novo. Os estados são escritos direto.
- Um personagem no time 1 (sem ficha de monstro, sem invocador, não é cópia) conta como personagem: erosão, teto de resistência e buff de 0 turnos que não vira permanente. Um monstro no time 1 segue monstro. Uma invocação e uma cópia continuam a não ser personagem.

Lote C (17/12):

- 666: braço vazio. Não muda vida nem guarda buff.
- 776: um sorteio para todos os alvos, guardado como buff. Não é gasto no golpe.
- 780: o último morto do mesmo time (um personagem ganha de um monstro) volta na célula do lançamento. A vida é o máximo menos a percentagem que falta até 100 no primeiro campo. O invocador passa a ser o lançador. Entra na ordem logo a seguir ao lançador. Sem pacote de ficha. A linha de monstro mostra a vida máxima.
- 783: empurra o lutador vivo da próxima diagonal (`GA;5`, autor é o lançador). Salta o estado 6 e as invocações paradas 282, 556, 2750 e 7000. Célula ocupada (corpo morto conta) ou não andável pára na anterior. Armadilha pára na célula da armadilha. O movimento assenta logo a seguir.
- 784: volta às células do início da luta, em várias passagens, `GA;4`. Um corpo morto ocupa a célula. As células são as do começo da luta.
- 786: só `GIE`. No dano 96 a 100, no roubo e no dano percentual 85 a 89 e 671, quem bate recupera a vida tirada (teto na que falta), com `GA;100` antes do pacote de dano.
- 787: só `GIE`. No fim do turno, se o nível de dentro estava na tabela no lançamento, o efeito 89 desse nível acerta as quatro diagonais de luta (o dono do buff é o lançador) e o nível inteiro é lançado por quem joga agora, na célula do dono.
- 1002: o despacho continua na R17 (`place_ia20`). Célula não andável não faz nada. O feitiço de dentro fica vazio.
- 1071: a reação do elemento só com o buff 214 (não vale 100 nem 95): quatro buffs de 50 por 4 turnos (5 guardados, feitiço 1039, não se tiram) e um `GA;1039`. O 101 sem turnos vira buff 111 do primeiro campo por 1 turno. Com turnos, buff 111 do sorteio e o PA não é dado na hora.
- A ficha 1045 entrou na T290 (abaixo).

## Volta T290 (18/12/2026): o que sobrava de S6 e S7

Cada regra com um teste de unidade em `fight/effects/tests.rs`, `fight/strike/tests.rs` e `fight/ai/*_tests.rs` (sem socket).

- **Colisão do 9.** Se o empurrão não anda nem uma casa (outro lutador ou parede logo atrás, e o alvo não está enraizado), o golpe deixa de ser 0 e passa a tirar de 28 a 33 de vida, e o pacote do deslocamento (`GA;5`) vai para a célula 0. Se anda uma ou mais casas, o dano é 0 como antes; o empurrão que sobra depois de bater anda só até onde dá.
- **Dano percentual e punição passam pela grelha.** Os efeitos 85 a 89 e 671 sem turnos e o 672 chamavam o gancho de reação sem grelha nem elemento. Passam a chamá-lo com a grelha e com o elemento do efeito (neutro no 672): o 9 empurra de verdade e o 107 devolve com a resistência do elemento do golpe. Dom de vida, dano em si e `heal_as_percent` seguem sem grelha (quem bate é quem recebe, ou o buff 87 já vem de dentro).
- **Cor do 81.** A cura imediata do 81 manda o `GA;108` com o terceiro campo de cor 2 (`alvo,cura,2`); o 143 e o 108 seguem sem cor.
- **131 e os PA gastos.** O fim do turno conta os PA que o turno gastou (`Fighter::ap_used`: custo de cada feitiço e de cada golpe com arma, zerado ao abrir a vez), não a diferença para os PA da abertura. Ganhar PA no meio do turno não reduz mais o dano.
- **144.** Os dois sorteios (o do primeiro buff e o do segundo) são tirados uma vez por efeito e valem para todos os alvos da zona, como no jogo; antes cada alvo recebia uma semente própria.
- **Ficha 1045.** Depois de um dano ou roubo, a linha par (93, 94, 98, 99) liga o estado 30 e desliga o 29; a ímpar (91, 92, 96, 97) liga o 29 e desliga o 30. O estado novo vai primeiro (`GA;950`), depois o que sai.
- **Golpe com arma (spec 50 T228).** O multiplicador (domínio do tipo e fator da classe) já valia; entram a zona por tipo de arma e as sobras: tipo 4 atinge também o primeiro lutador ao lado do lançador (ou da célula antes do alvo, se longe) nas duas direções vizinhas; tipo 7, o lutador a duas casas, as duas vizinhas e o alvo; os tipos 2, 3, 5, 6, 8 e 19 a 22 só o primeiro lutador da célula; fora de linha reta, só o primeiro lutador da célula; um lutador que cai duas vezes apanha duas vezes. O tipo 83 sempre falha (`GA;305` e a vez acaba, sem gastar PA). As armas que curam (modelos da lista do jogo, de 1355 a 8118) curam cada alvo atingido de 1 até a cura máxima do modelo, pela inteligência e pelas curas de quem bate, mais o bônus de crítico, com `GA;100` positivo. O reenvio (107) e as demais reações vêm pelo mesmo caminho do feitiço.
- **Iniciativa por classe na luta.** `hero_of` põe no `Hero` a estatística 174 (a função `breeds::initiative`: vida agora e máxima, objetos e características). Quem entra na luta (`join_hero_in`) toma a vez antes dos personagens que têm menos; empate fica depois dos que já estavam. **Nossa:** os personagens continuam antes dos monstros (a abertura da luta supõe um personagem na primeira vez); a ordem mista com monstros fica para a fase de jogar.
