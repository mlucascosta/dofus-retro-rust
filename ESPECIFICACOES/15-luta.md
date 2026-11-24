# 15 — Luta (C19)

Especificação própria, escrita a partir do comportamento do servidor de referência (the reference, só lido) e dos formatos
medidos nele. Implementação: `retro_protocol::fight` (mensagens), `retro_game::fight` (estado e conferências do lado do
cliente), `retro_game::state` (ligação com o jogo), `retro_game::ui` (painel de reserva), `headless_client::fake_server`
(luta inventada para os testes).

## 1. Mensagens do servidor

| Mensagem | Forma | Tipo no código |
|---|---|---|
| entrou na luta | `GJK<estado>\|<cancelar>\|<duelo>\|<espectador>\|<tempo ms>\|<tipo>` | `FightJoined(FightJoin)` |
| células de posicionamento | `GP<células do time 0>\|<células do time 1>\|<meu time>` (duas letras por célula, o alfabeto do caminho) | `FightPlaces` |
| troca de célula no posicionamento | `GIC\|<id>;<célula>;1\|...` | `FightCells` |
| pronto | `GR<0\|1><id>` | `FighterReady` |
| começo | `GS` | `FightStarted` |
| ordem dos turnos | `GTL\|<id>\|...` | `TurnOrder` |
| começo de turno | `GTS<id>\|<tempo ms>[\|<turno>]` | `TurnStarted` |
| fim de turno, pronto para o próximo | `GTF<id>`, `GTR<id>` | `TurnFinished`, `TurnReady` |
| estado dos lutadores | `GTM\|<id>;1` (morto) ou `\|<id>;0;<vida>;<PA>;<PM>;<célula ou -1>;;<vida máxima>` | `FighterStates` |
| sequência de ações | `GAS<id>`, `GAF<n>\|<id>` | `ActionStarted`, `ActionFinishedBy` |
| fim | `GE<duração ms>\|<personagem>\|<tipo>\|` e uma entrada `2;<id>;<nome>;<nível>;<figura>;<morto>;<xp mín>;<xp>;<xp máx>;<xp ganho>;;;;<kamas>\|` por personagem (spec 41 §4o); `retro_protocol::fight::read_fight_end` lê | `FightEnded`, `FightEnd` |

Ações de luta dentro de `GA;<tipo>;<origem>;<dados>` (`FightAction`): `300`/`301` feitiço lançado (`<feitiço>,<célula>,
<figura>,<nível>,...`; 301 = golpe crítico), `100` vida (`<alvo>,<±n>`), `102` PA e `129` PM (`<lutador>,<±n>`). O
andar na luta é o mesmo `GA<ação>;1;<id>;<caminho>` de fora dela. A morte chega pelo `GTM` (`;1`) e pela vida em zero;
um número de ação próprio para morte não foi achado no servidor de referência e não é usado.

Do cliente (já existiam): `Gp<célula>` posicionar, `GR1`/`GR0` pronto, `GA001<caminho>` andar, `GA300<feitiço>;<célula>`
lançar, `Gt` passar o turno, `GKK<ação>` fim do andar.

## 2. Estado no cliente

`FightState`: fase (posicionamento, turnos, fim), células de posicionamento dos dois times e o meu, lutadores (time,
célula, vida, PA, PM, morto, pronto), ordem, quem joga e quando o turno acaba, feitiço escolhido na barra, feitiços
lançados. O time de um lutador é o da primeira célula de posicionamento em que aparece. A luta começa no `GJK` e é
esquecida no carregamento de mapa depois do `GE`.

## 3. Conferências antes de mandar (o servidor decide)

- Posicionar: só na fase de posicionamento, numa célula do meu time, livre.
- Andar: no meu turno; caminho nas quatro direções de luta, desviando dos outros lutadores, com no máximo os PM que
  restam (`reachable` dá as células alcançáveis).
- Lançar: no meu turno; PA suficientes; distância entre o alcance mínimo e o máximo do nível (aumento de alcance não é
  contado); "só em linha" exige a mesma coluna ou linha da grade; "célula livre" exige célula sem lutador; "linha de
  visão" exige a linha do mapa (`12`) **e** nenhum lutador nas células do meio (esta segunda parte **a conferir** contra
  o servidor; a do mapa já foi conferida em C12). `castable` dá as células válidas.
- Recusa: um motivo (`FightRefusal`) e um texto para o jogador em `retro_game::texts::fight_refusal`.

## 4. Na tela

A cena lógica (`13` §6) destaca: no posicionamento, as células do meu time; no meu turno, as células alcançáveis, ou o
alcance do feitiço escolhido. Clique numa célula: posiciona, anda ou lança (com feitiço escolhido); clique na barra
escolhe o feitiço; Enter com o chat vazio: pronto (posicionamento) ou passar o turno.

O painel de luta de hoje é a **reserva própria** (texto simples no painel de baixo: fase ou turno, tempo, PA/PM, vida
de cada lutador). Pela regra do autor (19/11/2026), a tela de luta tem de usar os gráficos e o leiaute do pacote
(famílias `interface` e `leiaute-1`), com a ligação componente → papel como em `14`; isso **ainda não foi feito**: os
nomes dos moldes de luta no pacote real não foram identificados aqui (não há pacote real nesta máquina).

## 5. Como se testa

- Mensagens: ida e volta com amostras sintéticas no formato do servidor (`retro-protocol/tests/fight.rs`).
- Estado e conferências: mapa sintético, sem pacote (`retro-game/tests/fight.rs`).
- Luta inteira sem janela contra o servidor falso (`client/tests/headless_fight.rs`): chegar perto do grupo, posicionar,
  ficar pronto, ver alcançáveis, andar, escolher feitiço, ver alcance, lançar até o monstro cair, voltar ao mapa. As
  regras da luta do servidor falso são inventadas (todo feitiço custa 3 PA, alcance 1 a 6, tira 10 de vida).
- Quadros sem servidor: `client --shot <pasta> --map <n> --fight` grava o posicionamento e um turno com o alcance
  (`retro-game/tests/shot.rs` com o pacote sintético). **Contra o the reference real: não rodado.**
