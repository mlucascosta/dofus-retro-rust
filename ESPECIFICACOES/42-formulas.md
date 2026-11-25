# 42 — Fórmulas de luta (S6)

Fonte: o servidor de referência original (the reference, `common/ e `entity/monster/, no
`the notes`, ramo `original`, pasta `servidor-java/game/`), lido em 25/11/2026. Descrição com palavras próprias;
o código está em `crates/game-server/src/formulas.rs`. **Estado: lida do the reference, não provada contra o `the server`
rodando** (o rig da ferramentas externas precisa do servidor compilado, que só chega por tarefa do CI).

## 1. Números do lutador

Cada lutador guarda seus números por id de efeito, como a referência (`FightStats`): características (força 118,
agilidade 119, sorte 123, inteligência 126), dano fixo (121), dano em porcentagem (138), dano físico (142), curas
(178), reduções física (184) e mágica (183), esquivas de PA (160) e de PM (161), resistências.

- **Personagem**: a soma dos efeitos de todos os objetos vestidos (`items::Bonus::stats`). As características de base
  do personagem ainda não são guardadas pelo servidor, então só os objetos contam.
- **Monstro**: as sete resistências do grau, na ordem da linha do grau da referência: neutra, terra, fogo, água, ar
  (porcentagem), esquiva de PA, esquiva de PM. As características do monstro (força etc.) e o dano fixo do grau ainda
  não saem do gerador de tabelas; contam como 0.

## 2. Dano direto de feitiço

Efeitos 96 água, 97 terra, 98 ar, 99 fogo, 100 neutro. Em ordem, com números reais de 32 bits como a referência:

1. Característica do elemento do lançador (neutro e terra: força; água: sorte; fogo: inteligência; ar: agilidade);
   negativa conta como 0.
2. `valor = sorteio × (100 + característica + dano%) / 100 + dano fixo`; neutro e terra somam também o dano físico.
3. Resistência em porcentagem do alvo no elemento; se o alvo é personagem, no máximo 50. Se quem lança é personagem,
   somam-se as resistências "contra personagem" do alvo (as de JxJ da referência).
4. `valor −= trunc(valor / 100 × resistência%)`, depois `valor −= resistência fixa + redução` (física para neutro e
   terra, mágica para os outros).
5. Abaixo de 1 vira 0.

Os ids das resistências fixas são o par da própria referência (neutra 241, terra 242, água 243, fogo 240, ar 244);
foram mantidos como estão, mesmo diferindo da numeração mais conhecida.

**Erosão**: personagem atingido perde da vida máxima um décimo do dano, arredondado para baixo, até o fim da luta.

Fora por enquanto: golpe com arma (bônus por classe e domínio de arma), multiplicador de dano (114), armaduras de
feitiço (265 e 105), reenvio de dano (220), feitiços com regra própria (66, 71, 164, 181, 196, 200, 219, 450),
armadilhas (225, 226). Entram com os efeitos de feitiço (S7).

## 3. Outras fórmulas

| Fórmula | Regra |
|---|---|
| Cura de feitiço (`calculFinalHealCac`, corrigida na volta de S7, spec 43 §Grupo 1) | `sorteio × (100 + inteligência) / 100 + curas / 2`; inteligência negativa conta 0. A cura de item (`calculFinalHeal`) é `sorteio × (100 + inteligência) / 100 + curas`, ainda sem uso |
| Chance de travar | `300 × (agilidade de quem trava + 25) / (soma das duas agilidades + 50) − 100` |
| PA/PM perdidos | um sorteio de 0 a 100 por ponto; perde se `arredondar(pontos restantes / pontos do turno × esquiva de quem lança / esquiva do alvo × 0,5 × 100)` ≥ sorteio; esquivas ≤ 0 contam 1 |
| Custo de subir feitiço | pontos de feitiço até o nível `n`: 1 + 2 + … + (n − 1) |

## 4. Diferença conhecida

O sorteio do feitiço continua uniforme entre o mínimo e o máximo (`spells::draw`). A referência rola dados (`XdY+Z`), o
que dá a mesma faixa com outra distribuição. A tabela `feiticos.txt` ainda não traz a fórmula dos dados.

## 5. Testes

`formulas::tests` (17 casos sintéticos, um por regra acima). A luta usa as fórmulas em `Fight::hit` para o feitiço do
personagem e o do monstro; os testes de luta anteriores continuam iguais, porque os monstros deles têm resistência 0.

## R7-E1 — Pacote de buffs (GIE), montaria e marcas de duração (rodada 7, área e, volta 1)

Leitura da referência (`original`, só leitura). Nesta volta não há código: o que a referência manda e o que
falta ficam registrados para a próxima volta.

**1. Onde o GIE nasce.** O pacote `GIE` não está em  (2225 linhas, lidas todas; a string `GIE`
não aparece). Quem o monta é `Fight.sendBuffPacket`, chamado de dentro de `Fighter.addBuff` (,
por volta das linhas 470 a 600) com a assinatura `addBuff(id, value, duration, debuff, spellId, args, caster, sendGA, sendGIE)`.
- Quando `sendGA` é verdadeiro, sai antes `GA;7` com `effect.getTurn()`, o valor guardado.
- Quando `sendGIE` é verdadeiro, sai `this.fight.sendBuffPacket(this, effect, this.fight.getFighters(7), null, duration)`,
  para todos os lutadores (time 7), com `duration` na variável local depois dos descontos do próprio método.
- Ou seja: o valor do GIE não é o valor guardado no buff. O guardado (`effect.setTurn(duration)`) é lido antes
  dos dois blocos de desconto locais; o GIE leva o valor depois deles. Para um buff que o lançador põe em si mesmo
  (fora dos efeitos 84 e 950 e do feitiço 446), o valor do GIE é um a menos que o guardado; para os feitiços 1, 4, 5,
  6, 7, 14, 18 e 20 lançados em outro lutador, idem. O buff em si conta pelo guardado.
- Caminho de reinício (, por volta das linhas 650 a 665): os buffs da lista são copiados, a lista é
  esvaziada e, 750 ms depois (`TimerWaiter.addNext`), cada um volta por `addBuff(..., false, false)` e sai
  `sendBuffPacket` com `duration = effect.getCaster() != this ? turn : turn - 1`. O `effect` ali é a variável do
  método de fora (uso que parece um erro da referência): não portamos esse ramo; fica na pendência.

**2. Montaria.** `Fighter.getMount()` devolve `Optional.empty()` na classe base (linha 150 de ); as
subclasses (`PlayerFighter`, não lida) sobrescrevem. A cor da montaria vem de `getMountColors()` (nula na base).
No nosso servidor não há dado de montaria: não há tabela de montarias nem estatísticas de montaria em `crates/`
(só o desenho da montaria em `retro-game/src/render2d.rs` e `retro-data/src/sheet.rs`). Não portado: a entrada já
montado depende do dado da montaria, que não existe aqui.

**3. Marcas de `fight.rs`.** As linhas 1503 e 1504 do arquivo antigo (citadas na §40) estão hoje em `steal_points`
(roubo de PA e de PM, efeitos 84 e 77). Esta volta não leu o código de roubo da referência; a marca segue aberta.

**Pendências (lista desta área):**
1. `Fight.sendBuffPacket`: o corpo não foi achado. Sondamos  (6267 linhas) nas janelas 3001-3150,
   5001-5150, 6100-6267; nenhuma tem a função. Falta ler o arquivo por janelas até achar, e só então escrever o
   formato (campos depois do lutador: valor, parâmetros, texto, turnos, feitiço; o teste de protocolo usa
   `GIE101;2;1;;;;1;249` como exemplo do cliente, não confirmado pela referência).
2. Regra do GIE: mandar o valor depois dos descontos locais (não o guardado), como acima. Nosso `add_buff`
   (`fight.rs`, perto da linha 1718) devolve só o valor guardado e não manda GIE.
3. Caminho de reinício (750 ms, `turn - 1`): não portado; a referência usa a variável de fora, a conferir.
4. Montaria: sem dado de montaria no servidor; depende de uma tabela de montarias (fora desta área).
5. Marca do roubo de PA e PM (`steal_points`): ler o código de roubo (efeitos 84 e 77) na referência.

## R7-G1 — Pacote GIE dos buffs (`Fight.sendBuffPacket`) e duração enviada (rodada 7, área g, volta 1)

Fonte: a partir desta volta a referência é o the reference no GitHub (clone local, commit 038dd96). Conferido ali: `sendBuffPacket`
fica em  linha 3617 (a numeração do `original` era outra); o corpo por efeito e a regra de duração
(`Fighter.addBuff`, descontos antes e depois de guardar) são iguais aos do `original`. Nenhuma diferença que
mudasse o port.

Leitura da referência (`original`, só leitura). `Fight.sendBuffPacket(target, effect, receivers, reconnectedPlayer,
clientDuration)` fica em  nas linhas 3962 a 4068 (achado depois de mapear a classe por janelas; a busca por
nome no CI não retornou nada). `Fighter.addBuff` (, linhas 466 a 645) é quem o chama com `sendGIE`.

**1. Formato.** `GIE<efeito>;<alvo>;<corpo>;<duração>;<feitiço>`. O corpo é uma lista de campos, cada um seguido de `;`.
- Efeito 79: `valor;máx;chance;;`.
- Efeitos 91 a 100, 107, 114, 165, 781, 782: se o máximo do argumento for `-1` ou o feitiço for 82 ou 94,
  `valor;;;;`; senão `valor;máx;;;`.
- Efeito 106: `-1;valor;10;;`.
- Efeitos 108, 606, 607, 608, 609, 611: `mín;máx;máx;;` (sorteio do jato no argumento 5).
- Efeito 788 com argumento `125`: além do pacote, sai à parte `GIE108;<alvo>;<arg1>;;;;<turnos-1>;<feitiço>` para os
  receptores; o pacote principal segue com `;<arg1>;<arg2>;;`.
- Efeito 950: `valor;;valor;;`.
- Demais efeitos: `valor;;;;`.
- A duração é a variável local do método (`clientDuration`, que `addBuff` passa), não a guardada; o valor -999 do
  parâmetro, que manda usar o turno guardado, não é usado no nosso caminho.

**2. Duração que o GIE leva (regra de `addBuff`).** O buff guarda `S` (já com os acréscimos de quem lança em si, do
escudo em outro lutador e do bônus de monstro de 0 para -1). Depois de guardar, `addBuff` faz dois descontos locais,
e o GIE leva o resultado `G`:
- se o alvo não é quem lançou e o feitiço está na lista 1, 4, 5, 6, 7, 14, 18, 20: `G = S - 1`;
- se o efeito não é 950 e o feitiço não é 446: se o feitiço é 101, 114 ou 170, `G` desconta 1 quando `G` não é 0;
  senão, desconta 1 quando quem lança é o próprio alvo (ou o alvo está preso, ainda não portado).
Ou seja: o buff conta pelo `S`; o pacote mostra `G`. Para os efeitos 84 e 950 e o feitiço 446 o descontos são outros,
ver a regra acima.

**3. O que portamos nesta volta.** `Fight::add_buff` continua igual (sem mensagem). Passa a existir a função que monta a
duração do GIE a partir de `S` (`local_buff_turns`), e o pacote `GIE` com o corpo "valor;;;;" (efeito padrão) e, para
o efeito 106, "-1;valor;10;;". O `buff_effect` (o caminho dos buffs de atributo, que na referência é `addBuff(..., true,
true)`, ver  linha 3251 e 214 a 220) manda o GIE depois do `GA` do próprio buff, como a referência.

**Pendências (área g, volta 1):**
1. Corpos que dependem dos argumentos do feitiço (79, 91 a 165, 108, 606 a 611, 788, 950): não portados; o nosso
   `Effect` não guarda a lista de argumentos. Ficam sem GIE até termos o dado.
2. Efeito 788 com argumento 125 (pacote à parte `GIE108`): não portado.
3. Ramo de reconexão (efeitos 149 e 150, `GA` ao jogador que volta): não portado.
4. Caminho de reinício (750 ms depois, com `turn - 1`,  linhas 650 a 665): não portado; a referência usa
   a variável `effect` de fora do método, provavelmente um erro dela. Não copiamos.
5. Lutador preso (`isTrapped`) no desconto de `addBuff`: não temos o estado; o cálculo assume que não está preso.
6. Efeitos que a referência põe com `sendGIE` falso (por exemplo, o `addBuff` de  linha 2801,
   `(..., false, true)`, e os ramos 84 e 77 com `sendGA false`): tratados caso a caso nas próximas voltas.
7. Os pares de roubo de característica (`CHARACTERISTIC_STEALS`) ainda não foram lidos na referência; não mandamos GIE
   neles.

## R7-G2 — Roubo de PA (84) e de PM (77): duração e mensagens (rodada 7, área g, volta 2)

Fonte: the reference no GitHub (clone local, commit 038dd96), , `applyEffect_77` linha 1164 e `applyEffect_84`
linha 1291. Conferido: mesmas chamadas de `addBuff` (101/127 com `turns == 0 ? 1 : turns`, sem GA; 111 com 0 e 128 com
`turns` para quem lança) e mesmas mensagens GA 308/309, 101/127 (turno cru) e 111/128. As constantes ():
101, 111, 127, 128. Única diferença de forma: a referência checa `canPlay()` e nós usamos `is_active` (já na lista).

Leitura da referência (`original`, só leitura): `SpellEffect.applyEffect_84` (, linhas 1333 a 1364)
e `applyEffect_77` (linhas 1203 a 1229). São o mesmo desenho, com PA (84) ou PM (77) no lugar uns dos outros.

**1. Por alvo** (com `value` = sorteio do jato, `pointsLost` = `getPointsLost` sobre o valor):
- Se `pointsLost < value`: sai `GA;308` (84) ou `GA;309` (77) de quem lança, com `value - pointsLost`, para o alvo.
- Se `pointsLost >= 1`: o alvo recebe `addBuff(101 ou 127, pointsLost, turns == 0 ? 1 : turns, ..., sendGA = false,
  sendGIE = true)`. Ou seja: o buff de perda dura `turns`, ou 1 quando `turns` é 0; não sai `GA` do `addBuff`, sai só o
  pacote `GIE` (ver R7-G1). Depois sai `GA;101` (ou `GA;127`) de quem lança, com `-pointsLost` e o `turns` **cru** do
  feitiço (pode ser 0). O total soma `pointsLost`.
- A perda não mexe no PA/PM do alvo na hora: `addBuff` não chama `setCurPa` nem `setCurPm`. O ponto sai pelo buff.

**2. Depois do laço** (uma vez, com o total de todos os alvos): se o total não é 0, quem lança recebe
`addBuff(111 ou 128, total, turnos, true, feitiço, ..., sendGA = true, sendGIE = true)`:
- para o roubo de PA (84) o turno guardado é `0` (a referência escreve 0); para o de PM (77) é o `this.turns` do feitiço;
- sai `GA;111` (ou `GA;128`) com o valor e o turno **guardado** (`caster,total,S`) e depois o `GIE`;
- e, só se quem lança pode jogar (`canPlay`), sobe o PA (`setCurPa`) ou PM (`setCurPm`) na hora.

**3. O que a nossa versão fazia e o que muda.** `Fight::steal_points` tirava o ponto do alvo na hora, mandava `GA;101`
ou `GA;127` com duração 1 (inventada: a tabela não tem a duração), não punha buff nenhum no alvo, e dava o ganho a quem
lança com `GA;111`/`GA;128` sem valor de turno. A volta troca isso pelo que a referência manda:
- alvo: buff 101/127 com `turns` (1 se 0), `GIE` no lugar de `GA`, mensagem `GA;101/127` com o `turns` cru do feitiço;
- o ponto não sai do alvo na hora (ele sai pelo buff, como na referência);
- quem lança: buff 111/128 com o turno guardado (84: `0` pela regra do `addBuff`, que dá 1 para quem lança em si; 77:
  `turns` mais o acréscimo de quem lança em si), mensagem `GA` com `valor,turno guardado`, e `GIE`; o PA/PM sobe na hora
  só quando o lutador é o da vez (`is_active`), como o `canPlay` da referência e como `gain_mp` já faz.

**Pendências (área g, volta 2):**
1. Vários alvos: a referência dá um ganho só, com o total. Nosso `apply_effect` chama `steal_points` uma vez por alvo,
   então cada alvo gera o seu `GA`/`GIE` de ganho. Não corrigido aqui (o laço é de quem chama, fora da área).
2. O `setCurPa`/`setCurPm` do alvo não entra: a referência não mexe no ponto do alvo na hora (ver 1).
3. `pointsLost` usa `getPointsLost('a', ...)` com o mesmo caractere para PA e PM na referência; portamos o cálculo que já
   existia (`formulas::points_lost`), sem trocar o critério. Se a referência usa outra letra para PM, fica para conferir.

## R8-N1 — Argumentos brutos do efeito (`Effect`): o terceiro valor (rodada 8, área n, volta 1)

Fonte: a referência é o código aberto no GitHub (clone local, commit 038dd96).  linhas 36 a 48: o construtor
lê `args` como `valor;v2;v3;turnos;chance;dado` (valor é `args[0]`, turnos `args[3]`, chance `args[4]`, dado `args[5]`).
`Fight.sendBuffPacket` ( linhas 3617 a 3700) lê ainda `args[1]` e `args[2]` por efeito.

**1. O que faltava.** Nosso `Effect` guardava `min` (`args[0]`), `max` (`args[1]`), `turns`, `chance` e `dice`, mas não
`args[2]` (o terceiro valor, aqui `v3`). A tabela que o gerador escreve (`effect,min,max,turns,chance,dice`, fora do
repositório) não traz `v3`, então ele se perde antes de chegar ao servidor.

**2. Decisão desta volta.** `Effect` ganha `third: i64` (o `v3`, `args[2]`, 0 quando a linha não o dá). O leitor aceita
uma terceira forma de linha, de 7 campos: `effect,min,max,v3,turns,chance,dice`. As formas de 3 e de 6 campos continuam
iguais, com `third = 0`. Nada muda de comportamento: nenhum efeito lê `third` ainda (vem na volta 2).

**3. Pendências desta volta.**
1. O gerador (`ferramentas/servidor/the table tool`, fora do repositório) precisa escrever o `v3` na forma de 7
   campos. Até lá, as tabelas atuais têm `third = 0` e os efeitos que leem `v3` (79, 788, 950) saem com esse zero.
2. Os argumentos `:` (efeito 181) continuam como estão: `min` e `max` guardam o primeiro valor de cada lista.
## R8-Q — Fórmulas de `formulas.rs` conferidas linha a linha com o GitHub (rodada 8, área q, volta 1 e 2)

Fonte: a referência no GitHub (clone local, commit 038dd96), `common/ e `client/other/,
`kernel/, `fight/. Pelo que o autor decidiu em 25/11 16:21, o GitHub vale mais que o
original: onde o que portamos antes divergia, corrigimos pelo GitHub e anotamos aqui. Citação: :linha`.

**1. Conferência, função por função.** "Igual" quer dizer: mesma ordem de contas e mesmas constantes.

| Nossa função (`formulas.rs`) | Método da referência | Resultado |
|---|---|---|
| `Element::characteristic`, `resistances`, `player_resistances`, `is_physical` | `calculFinalDommagee`,  a `:420` (cada elemento) | Igual: força 118 (neutro e terra), chance 123 (água), inteligência 126 (fogo), agilidade 119 (ar); resistências 210 a 214 e 240 a 244; PvP 250 a 264; físico 184, mágico 183. |
| `FightStats::effect` | `Stats.getEffect`,  em diante | Igual nos ids que ela trata, **exceto** o 124 (sabedoria): a referência não tem caso para 124, então `getEffect(124)` é o cru. Nosso mapeamento tinha `124 => perde 156`. Corrigido (volta 1). |
| `FightStats::get` | `Stats.getEffect` sem caso | Igual (cru). |
| `damage` / `damage_with_armour` (caminho do feitiço) | `calculFinalDommagee`,  a `:558` | Ver item 2. Igual na ordem: fator de (100 + característica + dano em %), dano fixo (121, mais 142 no físico), redução em % (truncada), depois a armadura (265/105), depois a resistência fixa; tetos de 50% só para personagem; não abaixo de 0. |
| `armour_owner` | `getArmorResist`,  a `:677` | Igual: 1/452 fogo, 6/453 terra e neutro, 14/454 ar, 18/451 água contam só para o seu elemento e com os números de quem lançou; as outras armaduras valem para todo elemento com os números de quem usa. |
| `armour` | `getArmorResist`, mesmo trecho | Igual: `valor × (100 + inteligência / 2 + característica / 2) / 100`, divisões truncadas. |
| `erosion` |  (`removePdvMax(floor(num / 10))`) | Igual: um décimo, truncado, só para personagem (quem chama decide). |
| `heal` | `calculFinalHealCac`,  a `:171` | **Diferente**: a referência lê a inteligência com `getEffect(126)` (com a perda 155 tirada), e nós líamos o cru. Corrigido (volta 1). O divisor 105 (`isCac`) não entra: todas as chamadas de feitiço passam `false` (, `applyEffect_108`). |
| `tackle_chance` | `getTacleChance`,  a `:152` | Igual: `300 × (agi tacleador + 25) / (agi + agi + 50) - 100`, divisor 0 vira 1. |
| `points_lost` | `getPointsLost`,  a `:1309` | **Diferente** em dois pontos (ver item 3). |
| `spell_cost` | `spellCost`,  a `:805` | Igual: soma de 1 até nível menos 1. |
| `critical_rate` |  a `:772` (`critStrikeCheck`), não está em  | A conta é igual (`truncado(taxa × 2,9901 / ln(agi + 12))`, agi negativo como 0, mínimo 2). Mas a ordem na referência é: se a taxa for menor que 2, não há crítico **antes** de tirar a bônus de crítico (115); nosso chamador tira antes e testa 0. Anotado, fora da área (ver pendências). |

**2. Dano do feitiço: o que a referência soma e nós não somávamos.** Antes, o fator era `100 + característica + dano em %`.
A referência faz `(100 + força + dano em % - perda do alvo + multiplicador × 100) / 100`, com:
- o multiplicador é o efeito 114 do lançador (`STATS_MULTIPLY_DOMMAGE`), e entra como `× 100`;
- a perda do alvo é o efeito 186 (`STATS_REM_PERDOM`), que sai do fator.
Corrigido na volta 2, com dois testes que falham na versão anterior.

**3. `points_lost`: duas diferenças.**
- Arredondamento: a referência faz `Math.round` (metade para cima, com `floor(x + 0,5)`) sobre `pts / max × esquiva
  de quem lança / esquiva do alvo × 0,5 × 100`. Nós usávamos `f32::round` (metade para longe de zero). Só muda quando
  o valor é negativo, e isso acontece: com mais pontos tirados do que o alvo tinha, `pts` fica negativo. Corrigido.
- Divisor 0: a referência divide direto (`pts / 0` vira infinito, e `Math.round` de infinito é o maior inteiro; zero
  dividido por zero vira 0). Nós trocávamos o máximo 0 por 1. Corrigido para o mesmo que a referência faz.

**4. O que não portamos (pendências desta rodada, não corrigidas aqui).**
1. Efeito 450 (Folia sanguínea): a referência não tira dano, só resistências. Precisa do id do feitiço, que a
   assinatura de `damage` não recebe (e os chamadores estão fora da área).
2. Poções de veneno (feitiços 66, 164, 71, 196, 219, 181, 200): a referência faz outra conta (só a característica do
   tipo do veneno, sem armadura nem resistência fixa, e o buff 184 do alvo). Precisa do id do feitiço.
3. Mudança do dano pelo buff 114 (`mulT`, valor do buff): nosso `FightStats` não guarda o valor do buff como dano, só o
   efeito. Pendente.
4. Armadilha do alvo (efeitos 225 e 226 do lançador, `isTrapped`): precisa do estado da armadilha. Pendente.
5. Devolução (efeito 220, `STATS_RETDOM`): a referência tira dano de quem lança. Muta o lançador: fica para o chamador.
6. Ataque corpo a corpo (`isCaC`): a referência põe a bônus da classe e a maestria da arma. Não portado.
7. Dano fixo (elemento -1): a referência não aplica resistência nem característica. Nenhum chamador passa esse
   elemento hoje; sem caminho de dados.
8. Esquiva da `points_lost`: a referência lê `getTotalStatsLessBuff` (lançador) e `getTotalStats` (alvo) com
   `getEffect`, que soma sabedoria e tira o `REM_AFLEE`. Nosso chamador passa `stats.get(dodge)` cru. Dado do chamador,
   fora da área (`fight.rs`). Também o máximo de PA/PM de monstro (`getMob().getPa()`) é do chamador.
9. Tackle e erosão: quem chama deve passar a agilidade com `effect` e decidir se o alvo é personagem.

**5. Influência da cura (spec 44 §42), o que o dado gerado precisaria. Só leitura, sem código de IA.**
- Referência: `calculInfluenceHeal` ( a `:1468`) soma `100 × getMiddleJet(SE.getJet())` por efeito
  e dá 0 se algum efeito não for 108. `getMiddleJet` ( a `:141`) é `(1 + faces) / 2 × des + add`,
  e dá 0 quando o texto não lê (inclusive `0d0+0`, que dá 0).
- A cura de verdade usa o mesmo jet: `applyEffect_108` () faz `heal = 1` quando o `args` tem menos
  de 6 campos, e `getRandomJet(caster, null, jet[5])` quando tem. Ou seja: o jet é o sexto campo (`args[5]`), e sem
  ele a cura é **1**, não o primeiro valor.
- Nosso dado: `feiticos.txt` já aceita o sexto campo (`effect,min,max,turns,chance,dice`, `spells.rs:488` a `:515`) e
  `Dice::parse` lê `<n>d<faces>+<add>`. Para a cura (108) carregar dado, o gerador (fora do repositório,
  `ferramentas/servidor/the table tool`, que não está nesta máquina, então não pudemos ler o arquivo gerado)
  precisa escrever, em cada linha de efeito 108, o sexto campo do `args` da referência, no formato `<n>d<faces>+<add>`
  (`0d0+0` quando não há jet, que vira "sem dado" em `Dice::is_none`). Nada mais muda no formato.
- Nossa `heal_influence` hoje usa `100 × (min + max) / 2`. Trocar para `100 × middle_jet(e)` (que já existe em
  `fight.rs`) só faz sentido com esse dado. Sem ele, todas as curas dariam influência 0 e `best_heal` (que exige
  influência acima de 0) deixaria de curar. Por isso não trocamos aqui, e não tocamos a IA.
- Diferenças do jet para anotar quando o dado vier: (a) `getMiddleJet` com sinal negativo (`1d5-2`) dá 0 na referência
  (o `split` por `+` falha), e nosso `Dice::parse` recusa a linha inteira; (b) a referência não trata `jet` ausente (`null`)
  como 0 (o `split` lança exceção fora do `catch`); (c) a cura de verdade sem jet dá 1, não o `min` que nosso
  `effect_value` usa para efeito sem dado. (c) é fora da área (`spells.rs` e `fight.rs`), anotado para quem for dono.
- Outra diferença da cura, fora da área: `applyEffect_108` não cura quando `isCaC` nem quando o feitiço é 441, e só age
  com `turns <= 0`. Nosso `HEAL_EFFECT` não tem essas regras.

**Testes desta rodada (`formulas.rs`):** ver a lista no commit. Cada teste novo falha na versão anterior: o 124 (efeito
do cru), a inteligência da cura com perda, o multiplicador 114 e a perda 186 no dano, o arredondamento negativo da
`points_lost` e o divisor 0.

## R8-N2 — Corpo do pacote GIE por família de efeito (rodada 8, área n, volta 2)

Fonte: a referência no GitHub (clone local, commit 038dd96). `Fight.sendBuffPacket` em `fight/ linhas 3617 a 3700
(o corpo por efeito é o do `switch`); `Formulas.getMinJet` e `getMaxJet` em `common/ linhas 69 a 97;
`Fighter.addBuff` em `fight/ linhas 494 a 560, que põe `effect.setTurn(duration)` depois dos acréscimos (o
turno guardado `S` é o que o pacote de 788 subtrai 1). O corpo que a volta 1 pôs em `Effect.third` vem daqui.

**1. Corpo por família** (os campos depois do alvo; cada um seguido de `;`, o turno e o feitiço vêm depois):
- 106: `-1;valor;10;;` com o valor sorteado do buff (já portado).
- 79: `min;máx;terceiro;;`, com os três valores **brutos** da linha do efeito (`args[0..2]`), não o sorteio.
- 91 a 100, 107, 114, 165, 781, 782: `min;;;;` se o máximo da linha é `-1` ou o feitiço é 82 ou 94; senão `min;máx;;;`
  (brutos da linha).
- 108, 606, 607, 608, 609, 611: `mín;máx;máx;;`, com `mín = quantidade + acréscimo` e
  `máx = quantidade × faces + acréscimo` do dado da linha (`Formulas.getMinJet`/`getMaxJet`, não o intervalo do sorteio:
  para `3d0+0` o pacote leva `3;0;0`). Sem dado: `0;0;0`.
- 788: `;máx;terceiro;;` (o corpo começa com um `;` a mais, como na referência: `GIE788;alvo;;máx;terceiro;;turno;feitiço`).
  Quando o primeiro valor da linha é 125, sai antes, para os jogadores, um pacote à parte `GIE108;alvo;máx;;;;(S-1);feitiço`.
- 950: `terceiro;;terceiro;;` (brutos).
- os demais: `valor;;;;` com o valor sorteado do buff (a volta anterior já fazia).

A duração do pacote é a mesma de R7-G1 (`local_buff_turns`); a do pacote à parte de 788 é `S - 1`, com `S` o turno guardado.

**2. Onde sai.** O pacote só sai quando há buff. Hoje, no nosso despacho:
- os buffs de tempo (91 a 100 e 108 com turnos, `put_over_time`) mandam o `GIE` agora, sem `GA`, como o `addBuff(...,
  sendGA = false, sendGIE = true)` da referência (conferido no 91,  linha 1739, e no 108; os demais
  91 a 100 são cópias dele, não conferidos um a um);
- os buffs de atributo e de roubo de característica seguem como estavam (valor sorteado).
As perdas e ganhos de PA e PM (101, 127, 111, 128) continuam no corpo padrão.

**3. Pendências (área n, volta 2).**
1. Efeitos 79, 606 a 611, 788 e 950: o pacote está montado e testado, mas o nosso despacho ainda não põe buff para eles
   (`apply_effect` não tem ramo; a referência põe em `applyEffect_79`, `_788` e `_950`). Ficam sem `GIE` em jogo até o
   buff ser portado (fora desta área).
2. O terceiro valor só chega com o gerador ligado (R8-N1, pendência 1): até lá, `terceiro` é 0 e os pacotes de 79, 788 e
   950 saem com zero.
3. Pacote de 788 com 125 (à parte): sai só quando o buff de 788 existir (ponto 1).
4. O `GIE` de 91 a 100 com turnos usa o dado da linha (`min`, `máx`), não o sorteio: confere com a referência, mas não
   há teste contra o cliente.

## R8-S — Quem chama as fórmulas em `fight.rs`: crítico, `points_lost` e cura (rodada 8, área s)

Fonte: a referência no GitHub (clone local, commit 038dd96). Citação: :linha`. Esta seção só trata dos
chamadores que estão na área `fight.rs` (sorteio de crítico e falha no lançamento, chamada de `points_lost`, aplicação
da cura e `effect_value` da cura). Não tocamos nos limites de `may_cast_at`, em `gie_packet`, no `Hero` nem na IA.

**1. Taxa de crítico: a ordem não muda no caminho do feitiço.** A fila pedia para portar a ordem "taxa menor que 2 antes
de tirar a bônus de crítico (efeito 115)". Conferido: essa checagem existe só em `critStrikeCheck(int tauxCC)`
( a `:772`), que é o caminho da arma (). O caminho do feitiço usa
`critStrikeCheck(porcCC, sSort, fighter)` ( a `:786`), chamado em  e `:2732`, e não
tem checagem de "menor que 2": só testa `porcCC == 0`, depois aplica `criticalStrikeModifier`. Para personagem, o
modificador ( a `:87`) tira a bônus 115, tira o modificador da classe (efeito 287 do feitiço),
divide por `ln(agilidade + 12)` com o fator 2,9901 e devolve no mínimo 2. Para monstro, o modificador é o padrão
(): a taxa é a do feitiço.
- Nosso `critical_hit` já faz essa ordem: testa 0 na taxa crua, tira a 115, divide pela agilidade e põe mínimo 2. Igual.
  Nenhuma mudança de código. Teste novo: taxa 1 vira 2 (a referência dá 1 de 2 chances, o mínimo 2 vale).
- Não portado (pendente): o modificador 287 da classe (`getValueOfClassObject`), que depende de dado de item por classe.
- A pedido da fila, a checagem "menor que 2 antes" fica para quando houver caminho de arma; hoje não há ataque corpo a
  corpo no `fight.rs` (ver item 3).

**2. `points_lost`: a esquiva e o máximo.** A referência ( a `:1309`) lê:
- a esquiva de quem lança com `getTotalStatsLessBuff().getEffect(...)`: só o base ( a `:485`), com a
  sabedoria e as perdas que o `getEffect` aplica;
- a esquiva do alvo com `getTotalStats().getEffect(...)`: base mais buffs.
Nossa chamada passava `stats.get(dodge)` cru, sem sabedoria nem perdas. Corrigido: `effect(dodge)` nas duas, com o
base do lançador e o total (base mais buffs) do alvo, como a referência.
- O máximo de PA/PM de monstro é `getMob().getPa()`: nosso `max_ap` / `max_mp` do monstro é o mesmo número (a ficha).
  Sem mudança para monstro.
- Pendente: para personagem a referência lê `getTotalStatsLessBuff().getEffect(111)` (o PA base com o `getEffect`);
  nós usamos `max_ap`, que vem da sessão (`hero.ap`). Não verificamos que os dois números são sempre iguais. Não há
  campo de "é monstro" no `Fighter`; criar um só para isso fica para quem for dono da estrutura.
- Pendente, divergência que não portamos nesta volta: a referência usa `target.getPa()` como os pontos atuais do alvo
  (, com  a `:794`), que é o PA **total** (base mais buffs), não o PA que sobrou
  no turno. O PA que sobra fica em `curFighterPa` do combate ( a `:794`). Nosso `points_taken` usa o
  PA que sobrou. Mudar isso muda a chance de todo recuo de PA; fica para decisão do coordenador.

**3. Cura sem dado e corpo a corpo.**
- A referência ( em diante): se o `args` tem menos de 6 campos, a cura base é **1**; com o sexto
  campo, é o sorteio desse campo. Nosso `HEAL_EFFECT` usa `effect.min` quando a linha não tem dado (`spells::draw`).
  **Não portado nesta volta.** Testamos a regra: ela quebra pelo menos sete testes de cura que usam linhas `108,min,max` sem o sexto
  campo. O dado de produção (o gerador `the table tool`, fora do repositório) não pudemos ler. Se a linha
  de cura de produção não tiver o sexto campo, toda cura real cairia para 1. A ordem certa é: o gerador escreve o sexto
  campo em cada linha 108 (o que a R8-Q já pede), e só então a regra entra. Pendente, bloqueado pelo dado.
- Corpo a corpo: a referência não cura quando o ataque é corpo a corpo (`isCaC`, ). Nosso
  `fight.rs` não tem caminho de ataque corpo a corpo: todo lançamento, inclusive o feitiço 7 de monstro, passa pelo
  caminho do feitiço (`false` na referência). A regra não tem como disparar; não criamos o parâmetro.
- Pendente (fora da fila): o feitiço 441 não cura (). A aplicação da cura não o conhece hoje;
  fica para a volta que tratar dos ids de feitiço na cura.

## R8-Y — Chance de perder PA/PM: o total do alvo, não o que sobrou no turno (rodada 8, área y, volta 1)

Fonte: a referência no GitHub (clone local, commit 038dd96). Citação: :linha`. Esta volta fecha o ponto
que a R8-S deixou pendente no item 2 (divergência do `points_lost`).

**1. Confirmação.** A referência ( a `:1309`, `getPointsLost`) calcula, a cada ponto, o valor
`pts = target.getPa() - perdidos` (no caso de PM, `target.getPm()`, ). `getPa()` é
`getTotalStats().getEffect(STATS_ADD_PA)` ( a `:794`), ou seja, base mais buffs. `getPm()` faz o
mesmo com o efeito de PM ( a `:798`). O número não cai com o gasto de PA do turno: o total continua
o mesmo. Nosso `points_taken` passava o que sobrava no turno (`t.ap` ou `t.mp`), e esse número cai a cada gasto.
Divergência confirmada, para PA e para PM.

**2. O que mudou.** Só o valor `pts` da conta. O total do alvo passa a ser:
- PA: a ficha (`max_ap`, com os objetos) mais os buffs de PA, `buff_points(alvo, false)`;
- PM: a ficha (`max_mp`) mais os buffs de PM, `buff_points(alvo, true)`.
Esse é o mesmo número com que o turno começa, e acompanha buffs criados depois no turno.

Não mudou:
- o máximo (`ptsMax`), que continua sendo `max_ap` / `max_mp`;
- o teto final do resultado, que continua sendo o que o alvo tem agora (`t.ap` / `t.mp`). Esse teto é nosso, não da
  referência: ele só impede de tirar mais pontos do que o alvo tem no momento, o que `take_points` já faz com zero.

**3. Testes.**
- Novo: alvo com 1 PA no turno e 6 de total. A chance por ponto é a de alvo cheio (50 por cento, com as duas
  esquivas em 1), e o código antigo dava cerca de 8 por cento, porque lia o 1 PA que sobrou. Este teste falha no código antigo.
- Os testes existentes usam o alvo com o PA cheio, em que o total e o que sobra são iguais; por isso não mudam.
  O que os testes afirmam sobre a esquiva com sabedoria continua valendo.

**4. Pendente.**
- A doc da função `formulas::points_lost` (em `formulas.rs`, fora da área desta volta) ainda diz que `left` é "os
  pontos do alvo agora". O parâmetro agora recebe o total. Corrigir a doc fica para quem for dono de `formulas.rs`.
- Continua pendente o `ptsMax` de personagem, que a R8-S deixou para o chamador: a referência lê
  `getTotalStatsLessBuff().getEffect(111)`, e nós usamos `max_ap`. Não muda nesta volta.
