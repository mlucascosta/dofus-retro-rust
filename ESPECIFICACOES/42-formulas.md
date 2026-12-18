# 42 — Fórmulas de luta (S6)

Regras descritas com palavras próprias; o código está em `crates/game-server/src/formulas.rs`. **Estado: regras não provadas contra o servidor real rodando** (a prova exige o servidor compilado, que ainda não está disponível).

## 1. Números do lutador

Cada lutador guarda seus números por id de efeito: características (força 118,
agilidade 119, sorte 123, inteligência 126), dano fixo (121), dano em porcentagem (138), dano físico (142), curas
(178), reduções física (184) e mágica (183), esquivas de PA (160) e de PM (161), resistências.

- **Personagem**: a soma dos efeitos de todos os objetos vestidos (`items::Bonus::stats`). As características de base
  do personagem ainda não são guardadas pelo servidor, então só os objetos contam.
- **Monstro**: as sete resistências do grau, na ordem da linha do grau: neutra, terra, fogo, água, ar
  (porcentagem), esquiva de PA, esquiva de PM. As características do monstro (força etc.) e o dano fixo do grau ainda
  não saem do gerador de tabelas; contam como 0.

## 2. Dano direto de feitiço

Efeitos 96 água, 97 terra, 98 ar, 99 fogo, 100 neutro. Em ordem, com números de 32 bits, como o jogo:

1. Característica do elemento do lançador (neutro e terra: força; água: sorte; fogo: inteligência; ar: agilidade);
   negativa conta como 0.
2. `valor = sorteio × (100 + característica + dano%) / 100 + dano fixo`; neutro e terra somam também o dano físico.
3. Resistência em porcentagem do alvo no elemento; se o alvo é personagem, no máximo 50. Se quem lança é personagem,
   somam-se as resistências "contra personagem" do alvo (as de JxJ).
4. `valor −= trunc(valor / 100 × resistência%)`, depois `valor −= resistência fixa + redução` (física para neutro e
   terra, mágica para os outros).
5. Abaixo de 1 vira 0.

Os ids das resistências fixas são o par do próprio jogo (neutra 241, terra 242, água 243, fogo 240, ar 244);
foram mantidos como estão, mesmo diferindo da numeração mais conhecida.

**Erosão**: personagem atingido perde da vida máxima um décimo do dano, arredondado para baixo, até o fim da luta.

Fora por enquanto (o golpe com arma, o multiplicador de golpe e a zona por tipo entraram em S6, spec 43 T290): multiplicador de dano (114), armaduras de
feitiço (265 e 105), reenvio de dano (220), feitiços com regra própria (66, 71, 164, 181, 196, 200, 219, 450),
armadilhas (225, 226). Entram com os efeitos de feitiço (S7).

## 3. Outras fórmulas

| Fórmula | Regra |
|---|---|
| Cura de feitiço (corrigida na volta de S7, spec 43 §Grupo 1) | `sorteio × (100 + inteligência) / 100 + curas / 2`; inteligência negativa conta 0. A cura de item é `sorteio × (100 + inteligência) / 100 + curas`, ainda sem uso |
| Chance de travar | `300 × (agilidade de quem trava + 25) / (soma das duas agilidades + 50) − 100` |
| PA/PM perdidos | um sorteio de 0 a 100 por ponto; perde se `arredondar(pontos restantes / pontos do turno × esquiva de quem lança / esquiva do alvo × 0,5 × 100)` ≥ sorteio; esquivas ≤ 0 contam 1 |
| Custo da vitalidade | `AB11` gasta 1 ponto de capital por 1 ponto de vitalidade base (`formulas::VITALITY_COST`); a vida máxima e a atual sobem 1 e a `As` nova mostra o capital menor. Fonte: regra do jogo, tabela de custo de característica por classe (spec 17 §1), a linha de todas as classes menos a classe 11; a classe 11 e as outras características (custo por faixa) ficam para outra volta, sem resposta. Código: `session::login::boost_stat` |
| Custo de subir feitiço | pontos de feitiço até o nível `n`: 1 + 2 + … + (n − 1) |
| Pontos ao subir de nível | cada nível ganho dá 5 pontos de característica (capital, grupo 2 da ficha `As`) e 1 ponto de feitiço (grupo 3). Fonte: spec 51, pendência do comando `LEVEL` (o jogo dá 5 pontos de capital e 1 ponto de feitiço) |

## 4. Diferença conhecida

O sorteio do feitiço continua uniforme entre o mínimo e o máximo (`spells::draw`). O jogo rola dados (`XdY+Z`), o
que dá a mesma faixa com outra distribuição. A tabela `feiticos.txt` ainda não traz a fórmula dos dados.

## 5. Testes

`formulas::tests` (17 casos sintéticos, um por regra acima). A luta usa as fórmulas em `Fight::hit` para o feitiço do
personagem e o do monstro; os testes de luta anteriores continuam iguais, porque os monstros deles têm resistência 0.

## R7-E1 — Pacote de buffs (GIE), montaria e marcas de duração (rodada 7, área e, volta 1)

Esta volta não tem código: fica registrado o que o jogo manda e o que falta para a próxima volta.

**1. Onde o GIE nasce.** O pacote `GIE` é montado pela função de envio de buffs do combate, chamada de dentro da
função que aplica buff. Essa função recebe o id, o valor, a duração, se é debuff, o feitiço, os argumentos, quem
lançou, e dois sinais: um manda `GA` e outro manda `GIE`.
- Quando o sinal de `GA` está ligado, sai antes `GA;7` com o turno guardado do efeito.
- Quando o sinal de `GIE` está ligado, sai o pacote de buff para todos os lutadores (time 7), com a duração local,
  depois dos descontos do próprio método.
- Ou seja: o valor do GIE não é o valor guardado no buff. O guardado é o que vem antes dos dois blocos de desconto
  locais; o GIE leva o valor depois deles. Para um buff que o lançador põe em si mesmo (fora dos efeitos 84 e 950 e do
  feitiço 446), o valor do GIE é um a menos que o guardado; para os feitiços 1, 4, 5, 6, 7, 14, 18 e 20 lançados em
  outro lutador, idem. O buff em si conta pelo guardado.
- Caminho de reinício: os buffs da lista são copiados, a lista é esvaziada e, 750 ms depois (agendamento por timer),
  cada um volta sem os sinais de GA e de GIE, e sai o pacote de buff por chamada direta, com duração `turn` se quem
  lançou não é o próprio lutador, senão `turn - 1`. A conta usa a variável de fora do método (parece um erro do jogo):
  não portamos esse ramo; fica na pendência.

**2. Montaria.** Na classe base de lutador, a montaria é vazia; as subclasses de personagem a sobrescrevem. A cor da
montaria vem de uma função própria, nula na base.
No nosso servidor não há dado de montaria: não há tabela de montarias nem estatísticas de montaria em `crates/`
(só o desenho da montaria em `retro-game/src/render2d.rs` e `retro-data/src/sheet.rs`). Não portado: a entrada já
montado depende do dado da montaria, que não existe aqui.

**3. Marcas de `fight/`.** As linhas 1503 e 1504 do arquivo antigo (citadas na §40) estão hoje em `steal_points`
(roubo de PA e de PM, efeitos 84 e 77). Esta volta não tratou da regra de roubo de PA e PM; a marca segue aberta.

**Pendências (lista desta área):**
1. pendente: escrever o formato do pacote de buff (campos depois do lutador: valor, parâmetros, texto, turnos,
   feitiço). O teste de protocolo usa `GIE101;2;1;;;;1;249` como exemplo do cliente, não confirmado pelo jogo.
2. pendente: regra do GIE, mandar o valor depois dos descontos locais (não o guardado), como acima. Nosso `add_buff`
   (`fight/`, perto da linha 1718) devolve só o valor guardado e não manda GIE.
3. pendente: caminho de reinício (750 ms, `turn - 1`), não portado; o uso da variável de fora do método precisa de
   conferência.
4. pendente: montaria, sem dado de montaria no servidor; depende de uma tabela de montarias (fora desta área).
5. pendente: regra de roubo de PA e PM (`steal_points`, efeitos 84 e 77), a confirmar contra o jogo.

## R7-G1 — Pacote GIE dos buffs e duração enviada (rodada 7, área g, volta 1)

Conferido: nenhuma diferença que mudasse o port.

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
- A duração é a da chamada (`clientDuration`, passada pela função de buff), não a guardada; o valor -999, que manda usar
  o turno guardado, não é usado no nosso caminho.

**2. Duração que o GIE leva (regra da função de buff).** O buff guarda `S` (já com os acréscimos de quem lança em si,
do escudo em outro lutador e do bônus de monstro de 0 para -1). Depois de guardar, a função faz dois descontos locais,
e o GIE leva o resultado `G`:
- se o alvo não é quem lançou e o feitiço está na lista 1, 4, 5, 6, 7, 14, 18, 20: `G = S - 1`;
- se o efeito não é 950 e o feitiço não é 446: se o feitiço é 101, 114 ou 170, `G` desconta 1 quando `G` não é 0;
  senão, desconta 1 quando quem lança é o próprio alvo (ou o alvo está preso, ainda não portado).
Ou seja: o buff conta pelo `S`; o pacote mostra `G`. Para os efeitos 84 e 950 e o feitiço 446 os descontos são outros,
ver a regra acima.

**3. O que portamos nesta volta.** `Fight::add_buff` continua igual (sem mensagem). Passa a existir a função que monta a
duração do GIE a partir de `S` (`local_buff_turns`), e o pacote `GIE` com o corpo "valor;;;;" (efeito padrão) e, para
o efeito 106, "-1;valor;10;;". O `buff_effect` (o caminho dos buffs de atributo, que o jogo trata com os dois sinais
ligados) manda o GIE depois do `GA` do próprio buff, como o jogo.

**Pendências (área g, volta 1):**
1. Corpos que dependem dos argumentos do feitiço (79, 91 a 165, 108, 606 a 611, 788, 950): não portados; o nosso
   `Effect` não guarda a lista de argumentos. Ficam sem GIE até termos o dado.
2. Efeito 788 com argumento 125 (pacote à parte `GIE108`): não portado.
3. Ramo de reconexão (efeitos 149 e 150, `GA` ao jogador que volta): portado, ver §8 de 41.
4. Caminho de reinício (750 ms depois, com `turn - 1`): não portado; usa a variável de fora do método, provavelmente um
   erro do jogo. Não copiamos.
5. Lutador preso (armadilha) no desconto da função de buff: não temos o estado; o cálculo assume que não está preso.
6. Efeitos que o jogo põe com o sinal de GIE desligado (por exemplo, um buff de efeito de feitiço com GA desligado e GIE
   ligado, e os ramos 84 e 77 com GA desligado): tratados caso a caso nas próximas voltas.
7. Os pares de roubo de característica ainda não foram confirmados contra o jogo; não mandamos GIE neles.

## R7-G2 — Roubo de PA (84) e de PM (77): duração e mensagens (rodada 7, área g, volta 2)

Conferido: mesmas chamadas de buff (101/127 com `turns == 0 ? 1 : turns`, sem GA; 111 com 0 e 128 com `turns` para
quem lança) e mesmas mensagens GA 308/309, 101/127 (turno cru) e 111/128. As constantes: 101, 111, 127, 128. Única
diferença de forma: o jogo checa se o lutador pode jogar; nós usamos `is_active` (já na lista).

O desenho é o mesmo para PA (84) e PM (77), trocando um pelo outro.

**1. Por alvo** (com `value` = sorteio do jato; `pointsLost` = a conta de pontos perdidos, `formulas::points_lost` sobre o valor):
- Se `pointsLost < value`: sai `GA;308` (84) ou `GA;309` (77) de quem lança, com `value - pointsLost`, para o alvo.
- Se `pointsLost >= 1`: o alvo recebe um buff 101 ou 127 com `pointsLost`, duração `turns == 0 ? 1 : turns`, sem GA e com
  GIE. Ou seja: o buff de perda dura `turns`, ou 1 quando `turns` é 0; não sai `GA` do buff, sai só o pacote `GIE`
  (ver R7-G1). Depois sai `GA;101` (ou `GA;127`) de quem lança, com `-pointsLost` e o `turns` **cru** do feitiço (pode
  ser 0). O total soma `pointsLost`.
- A perda não mexe no PA/PM do alvo na hora: o buff não chama a troca de PA nem de PM. O ponto sai pelo buff.

**2. Depois do laço** (uma vez, com o total de todos os alvos): se o total não é 0, quem lança recebe um buff 111 ou 128
com `total`, com `turnos`, com GA e GIE ligados:
- para o roubo de PA (84) o turno guardado é `0` (o jogo escreve 0); para o de PM (77) é o `this.turns` do feitiço;
- sai `GA;111` (ou `GA;128`) com o valor e o turno **guardado** (`caster,total,S`) e depois o `GIE`;
- e, só se quem lança pode jogar, sobe o PA ou PM na hora.

**3. O que a nossa versão fazia e o que muda.** `Fight::steal_points` tirava o ponto do alvo na hora, mandava `GA;101`
ou `GA;127` com duração 1 (inventada: a tabela não tem a duração), não punha buff nenhum no alvo, e dava o ganho a quem
lança com `GA;111`/`GA;128` sem valor de turno. A volta troca isso pelo que o jogo manda:
- alvo: buff 101/127 com `turns` (1 se 0), `GIE` no lugar de `GA`, mensagem `GA;101/127` com o `turns` cru do feitiço;
- o ponto não sai do alvo na hora (ele sai pelo buff);
- quem lança: buff 111/128 com o turno guardado (84: `0` pela regra da função de buff, que dá 1 para quem lança em si;
  77: `turns` mais o acréscimo de quem lança em si), mensagem `GA` com `valor,turno guardado`, e `GIE`; o PA/PM sobe na
  hora só quando o lutador é o da vez (`is_active`), como o jogo faz e como `gain_mp` já faz.

**Pendências (área g, volta 2):**
1. Vários alvos: o jogo dá um ganho só, com o total. Nosso `apply_effect` chama `steal_points` uma vez por alvo,
   então cada alvo gera o seu `GA`/`GIE` de ganho. Não corrigido aqui (o laço é de quem chama, fora da área).
2. O ajuste de PA/PM do alvo não entra: o jogo não mexe no ponto do alvo na hora (ver 1).
3. pendente: a conta de pontos perdidos usa a mesma letra para PA e PM no jogo; portamos o cálculo que já existia
   (`formulas::points_lost`), sem trocar o critério. Confirmar a letra usada para PM, se for outra.

## R8-N1 — Argumentos brutos do efeito (`Effect`): o terceiro valor (rodada 8, área n, volta 1)

O jogo lê `args` como `valor;v2;v3;turnos;chance;dado` (valor é `args[0]`, turnos `args[3]`, chance `args[4]`, dado
`args[5]`). O corpo do pacote de buff ainda lê `args[1]` e `args[2]` por efeito.

**1. O que faltava.** Nosso `Effect` guardava `min` (`args[0]`), `max` (`args[1]`), `turns`, `chance` e `dice`, mas não
`args[2]` (o terceiro valor, aqui `v3`). A tabela que o gerador escreve (`effect,min,max,turns,chance,dice`, fora do
repositório) não traz `v3`, então ele se perde antes de chegar ao servidor.

**2. Decisão desta volta.** `Effect` ganha `third: i64` (o `v3`, `args[2]`, 0 quando a linha não o dá). O leitor aceita
uma terceira forma de linha, de 7 campos: `effect,min,max,v3,turns,chance,dice`. As formas de 3 e de 6 campos continuam
iguais, com `third = 0`. Nada muda de comportamento: nenhum efeito lê `third` ainda (vem na volta 2).

**3. Pendências desta volta.**
1. pendente: o gerador de tabelas (fora do repositório) precisa escrever o `v3` na forma de 7 campos. Até lá, as tabelas
   atuais têm `third = 0` e os efeitos que leem `v3` (79, 788, 950) saem com esse zero.
2. Os argumentos `:` (efeito 181) continuam como estão: `min` e `max` guardam o primeiro valor de cada lista.

## R8-Q — Fórmulas de `formulas.rs` conferidas linha a linha com a regra do jogo (rodada 8, área q, volta 1 e 2)

**1. Conferência, função por função.** "Igual" quer dizer: mesma ordem de contas e mesmas constantes.

| Nossa função (`formulas.rs`) | Regra do jogo | Resultado |
|---|---|---|
| `Element::characteristic`, `resistances`, `player_resistances`, `is_physical` | cálculo do dano final, por elemento | Igual: força 118 (neutro e terra), chance 123 (água), inteligência 126 (fogo), agilidade 119 (ar); resistências 210 a 214 e 240 a 244; PvP 250 a 264; físico 184, mágico 183. |
| `FightStats::effect` | leitura de efeitos de característica | Igual nos ids que ela trata, **exceto** o 124 (sabedoria): o jogo não tem caso para 124, então a leitura do 124 é a crua. Nosso mapeamento tinha `124 => perde 156`. Corrigido (volta 1). |
| `FightStats::get` | leitura sem caso especial | Igual (cru). |
| `damage` / `damage_with_armour` (caminho do feitiço) | cálculo do dano final | Ver item 2. Igual na ordem: fator de (100 + característica + dano em %), dano fixo (121, mais 142 no físico), redução em % (truncada), depois a armadura (265/105), depois a resistência fixa; tetos de 50% só para personagem; não abaixo de 0. |
| `armour_owner` | armaduras por elemento | Igual: 1/452 fogo, 6/453 terra e neutro, 14/454 ar, 18/451 água contam só para o seu elemento e com os números de quem lançou; as outras armaduras valem para todo elemento com os números de quem usa. |
| `armour` | armadura, mesmo trecho | Igual: `valor × (100 + inteligência / 2 + característica / 2) / 100`, divisões truncadas. |
| `erosion` | erosão (`removePdvMax(floor(num / 10))`) | Igual: um décimo, truncado, só para personagem (quem chama decide). |
| `heal` | cura de feitiço | **Diferente**: o jogo lê a inteligência pelo efeito 126 (com a perda 155 tirada), e nós líamos o cru. Corrigido (volta 1). O divisor 105 (corpo a corpo) não entra: todas as chamadas de feitiço passam falso na aplicação de cura (efeito 108). |
| `tackle_chance` | chance de travar | Igual: `300 × (agi tacleador + 25) / (agi + agi + 50) - 100`, divisor 0 vira 1. |
| `points_lost` | PA/PM perdidos | **Diferente** em dois pontos (ver item 3). |
| `spell_cost` | custo de subir feitiço | Igual: soma de 1 até nível menos 1. |
| `critical_rate` | taxa de crítico (caminho da arma, `critStrikeCheck`) | A conta é igual (`truncado(taxa × 2,9901 / ln(agi + 12))`, agi negativo como 0, mínimo 2). Mas a ordem no jogo é: se a taxa for menor que 2, não há crítico **antes** de tirar a bônus de crítico (115); nosso chamador tira antes e testa 0. Anotado, fora da área (ver pendências). |

**2. Dano do feitiço: o que o jogo soma e nós não somávamos.** Antes, o fator era `100 + característica + dano em %`.
O jogo faz `(100 + força + dano em % - perda do alvo + multiplicador × 100) / 100`, com:
- o multiplicador é o efeito 114 do lançador (`STATS_MULTIPLY_DOMMAGE`), e entra como `× 100`;
- a perda do alvo é o efeito 186 (`STATS_REM_PERDOM`), que sai do fator.
Corrigido na volta 2, com dois testes que falham na versão anterior.

**3. `points_lost`: duas diferenças.**
- Arredondamento: o jogo arredonda para o inteiro mais próximo, metade para cima (com `floor(x + 0,5)`), sobre
  `pts / max × esquiva de quem lança / esquiva do alvo × 0,5 × 100`. Nós usávamos `f32::round` (metade para longe de
  zero). Só muda quando o valor é negativo, e isso acontece: com mais pontos tirados do que o alvo tinha, `pts` fica
  negativo. Corrigido.
- Divisor 0: o jogo divide direto (`pts / 0` vira infinito, e arredondar infinito dá o maior inteiro; zero dividido por
  zero vira 0). Nós trocávamos o máximo 0 por 1. Corrigido para o mesmo que o jogo faz.

**4. O que não portamos (pendências desta rodada, não corrigidas aqui).**
1. Efeito 450 (Folia sanguínea): o jogo não tira dano, só resistências. Precisa do id do feitiço, que a
   assinatura de `damage` não recebe (e os chamadores estão fora da área).
2. Poções de veneno (feitiços 66, 164, 71, 196, 219, 181, 200): o jogo faz outra conta (só a característica do
   tipo do veneno, sem armadura nem resistência fixa, e o buff 184 do alvo). Precisa do id do feitiço.
3. Mudança do dano pelo buff 114 (valor do buff): nosso `FightStats` não guarda o valor do buff como dano, só o
   efeito. Pendente.
4. Armadilha do alvo (efeitos 225 e 226 do lançador, alvo preso): precisa do estado da armadilha. Pendente.
5. Devolução (efeito 220): o jogo tira dano de quem lança. Muta o lançador: fica para o chamador.
6. Ataque corpo a corpo: o jogo põe a bônus da classe e a maestria da arma. Não portado.
7. Dano fixo (elemento -1): o jogo não aplica resistência nem característica. Nenhum chamador passa esse
   elemento hoje; sem caminho de dados.
8. Esquiva da `points_lost`: o jogo lê a esquiva do lançador só com a base, e a do alvo com base mais buffs, somando
   sabedoria e tirando a perda de esquiva. Nosso chamador passa `stats.get(dodge)` cru. Dado do chamador, fora da área
   (`fight/`). Também o PA/PM máximo de monstro é do chamador.
9. Tackle e erosão: quem chama deve passar a agilidade com `effect` e decidir se o alvo é personagem.

**5. Influência da cura (spec 44 §42), o que o dado gerado precisaria. Só leitura, sem código de IA.**
- O jogo soma `100 × jet médio` por efeito e dá 0 se algum efeito não for 108. A conta do jet médio é
  `(1 + faces) / 2 × des + add`, e dá 0 quando o texto não lê (inclusive `0d0+0`, que dá 0).
- A cura de verdade usa o mesmo jet: a aplicação do efeito 108 faz `heal = 1` quando o `args` tem menos de 6 campos,
  e sorteia o dado do sexto campo quando tem. Ou seja: o jet é o sexto campo (`args[5]`), e sem ele a cura é **1**,
  não o primeiro valor.
- Nosso dado: `feiticos.txt` já aceita o sexto campo (`effect,min,max,turns,chance,dice`, `spells.rs`) e
  `Dice::parse` lê `<n>d<faces>+<add>`. Para a cura (108) carregar dado, o gerador de tabelas (fora do repositório,
  que não está nesta máquina, então não pudemos ler o arquivo gerado) precisa escrever, em cada linha de efeito 108, o
  sexto campo do `args` do jogo, no formato `<n>d<faces>+<add>` (`0d0+0` quando não há jet, que vira "sem dado" em
  `Dice::is_none`). Nada mais muda no formato.
- Nossa `heal_influence` hoje usa `100 × (min + max) / 2`. Trocar para `100 × middle_jet(e)` (que já existe em
  `fight/`) só faz sentido com esse dado. Sem ele, todas as curas dariam influência 0 e `best_heal` (que exige
  influência acima de 0) deixaria de curar. Por isso não trocamos aqui, e não tocamos a IA.
- Diferenças do jet para anotar quando o dado vier: (a) a conta do jet médio com sinal negativo (`1d5-2`) dá 0 no jogo
  (a leitura separa por `+` e falha), e nosso `Dice::parse` recusa a linha inteira; (b) o jogo não trata jet ausente
  (`null`) como 0 (a leitura falha fora do tratamento de erro); (c) a cura de verdade sem jet dá 1, não o `min` que nosso
  `effect_value` usa para efeito sem dado. (c) é fora da área (`spells.rs` e `fight/`), anotado para quem for dono.
- Outra diferença da cura, fora da área: a cura (efeito 108) não age quando o ataque é corpo a corpo nem quando o
  feitiço é 441, e só age com `turns <= 0`. Nosso `HEAL_EFFECT` não tem essas regras.

**Testes desta rodada (`formulas.rs`):** ver a lista no commit. Cada teste novo falha na versão anterior: o 124 (efeito
da leitura crua), a inteligência da cura com perda, o multiplicador 114 e a perda 186 no dano, o arredondamento negativo da
`points_lost` e o divisor 0.

## R8-N2 — Corpo do pacote GIE por família de efeito (rodada 8, área n, volta 2)

O corpo por efeito está no ramo de seleção por id dentro da função de pacote de buff. O mínimo e o máximo do dado
vêm da conta do dado da linha; o turno guardado `S` é gravado depois dos acréscimos, e é dele que o pacote de 788
subtrai 1. O corpo que a volta 1 pôs em `Effect.third` vem daqui.

**1. Corpo por família** (os campos depois do alvo; cada um seguido de `;`, o turno e o feitiço vêm depois):
- 106: `-1;valor;10;;` com o valor sorteado do buff (já portado).
- 79: `min;máx;terceiro;;`, com os três valores **brutos** da linha do efeito (`args[0..2]`), não o sorteio.
- 91 a 100, 107, 114, 165, 781, 782: `min;;;;` se o máximo da linha é `-1` ou o feitiço é 82 ou 94; senão `min;máx;;;`
  (brutos da linha).
- 108, 606, 607, 608, 609, 611: `mín;máx;máx;;`, com `mín = quantidade + acréscimo` e
  `máx = quantidade × faces + acréscimo` do dado da linha (mínimo e máximo do dado, não o intervalo do sorteio:
  para `3d0+0` o pacote leva `3;0;0`). Sem dado: `0;0;0`.
- 788: `;máx;terceiro;;` (o corpo começa com um `;` a mais, como o jogo: `GIE788;alvo;;máx;terceiro;;turno;feitiço`).
  Quando o primeiro valor da linha é 125, sai antes, para os jogadores, um pacote à parte `GIE108;alvo;máx;;;;(S-1);feitiço`.
- 950: `terceiro;;terceiro;;` (brutos).
- os demais: `valor;;;;` com o valor sorteado do buff (a volta anterior já fazia).

A duração do pacote é a mesma de R7-G1 (`local_buff_turns`); a do pacote à parte de 788 é `S - 1`, com `S` o turno guardado.

**2. Onde sai.** O pacote só sai quando há buff. Hoje, no nosso despacho:
- os buffs de tempo (91 a 100 e 108 com turnos, `put_over_time`) mandam o `GIE` agora, sem `GA`, como o buff com
  GA desligado e GIE ligado do jogo (conferido no 91 e no 108; os demais 91 a 100 são cópias dele, não conferidos um a um);
- os buffs de atributo e de roubo de característica seguem como estavam (valor sorteado).
As perdas e ganhos de PA e PM (101, 127, 111, 128) continuam no corpo padrão.

**3. Pendências (área n, volta 2).**
1. Efeitos 79, 606 a 611, 788 e 950: o pacote está montado e testado, mas o nosso despacho ainda não põe buff para eles
   (`apply_effect` não tem ramo; o jogo põe buff nesses efeitos). Ficam sem `GIE` em jogo até o buff ser portado
   (fora desta área).
2. O terceiro valor só chega com o gerador ligado (R8-N1, pendência 1): até lá, `terceiro` é 0 e os pacotes de 79, 788 e
   950 saem com zero.
3. Pacote de 788 com 125 (à parte): sai só quando o buff de 788 existir (ponto 1).
4. O `GIE` de 91 a 100 com turnos usa o dado da linha (`min`, `máx`), não o sorteio: confere com o jogo, mas não
   há teste contra o cliente.

## R8-S — Quem chama as fórmulas em `fight/`: crítico, `points_lost` e cura (rodada 8, área s)

Esta seção só trata dos chamadores que estão na área `fight/` (sorteio de crítico e falha no lançamento, chamada de
`points_lost`, aplicação da cura e `effect_value` da cura). Não tocamos nos limites de `may_cast_at`, em `gie_packet`,
no `Hero` nem na IA.

**1. Taxa de crítico: a ordem não muda no caminho do feitiço.** A fila pedia para portar a ordem "taxa menor que 2 antes
de tirar a bônus de crítico (efeito 115)". Conferido: essa checagem existe só no caminho da arma. O caminho do feitiço
não tem checagem de "menor que 2": só testa taxa 0, depois aplica o modificador de crítico. Para personagem, o
modificador tira a bônus 115, tira o modificador da classe (efeito 287 do feitiço), divide por `ln(agilidade + 12)` com
o fator 2,9901 e devolve no mínimo 2. Para monstro, o modificador é o padrão: a taxa é a do feitiço.
- Nosso `critical_hit` já faz essa ordem: testa 0 na taxa crua, tira a 115, divide pela agilidade e põe mínimo 2. Igual.
  Nenhuma mudança de código. Teste novo: taxa 1 vira 2 (o jogo dá 1 de 2 chances, o mínimo 2 vale).
- pendente: o modificador 287 da classe, que depende de dado de item por classe.
- A pedido da fila, a checagem "menor que 2 antes" fica para quando houver caminho de arma; hoje não há ataque corpo a
  corpo no `fight/` (ver item 3).

**2. `points_lost`: a esquiva e o máximo.** O jogo lê:
- a esquiva de quem lança só com a base, com a sabedoria e as perdas que a leitura de efeito aplica;
- a esquiva do alvo com base mais buffs.
Nossa chamada passava `stats.get(dodge)` cru, sem sabedoria nem perdas. Corrigido: `effect(dodge)` nas duas, com o
base do lançador e o total (base mais buffs) do alvo, como o jogo.
- O PA/PM máximo de monstro é o PA/PM da ficha: nosso `max_ap` / `max_mp` do monstro é o mesmo número (a ficha).
  Sem mudança para monstro.
- pendente: para personagem o jogo lê o PA base pelo efeito 111; nós usamos `max_ap`, que vem da sessão (`hero.ap`).
  Não verificamos que os dois números são sempre iguais. Não há campo de "é monstro" no `Fighter`; criar um só para
  isso fica para quem for dono da estrutura.
- pendente, divergência que não portamos nesta volta: o jogo usa o PA total do alvo como os pontos atuais dele
  (base mais buffs), e não o PA que sobrou no turno. O PA que sobra fica guardado no estado do combate (`curFighterPa`).
  Nosso `points_taken` usa o PA que sobrou. Mudar isso muda a chance de todo recuo de PA; fica para decisão do coordenador.

**3. Cura sem dado e corpo a corpo.**
- O jogo: se o `args` tem menos de 6 campos, a cura base é **1**; com o sexto campo, é o sorteio desse campo. Nosso
  `HEAL_EFFECT` usa `effect.min` quando a linha não tem dado (`spells::draw`).
  **Não portado nesta volta.** Testamos a regra: ela quebra pelo menos sete testes de cura que usam linhas `108,min,max`
  sem o sexto campo. O dado de produção (o gerador de tabelas, fora do repositório) não pudemos ler. Se a linha de cura
  de produção não tiver o sexto campo, toda cura real cairia para 1. A ordem certa é: o gerador escreve o sexto campo
  em cada linha 108 (o que a R8-Q já pede), e só então a regra entra. Pendente, bloqueado pelo dado.
- Corpo a corpo: o jogo não cura quando o ataque é corpo a corpo. Nosso `fight/` não tem caminho de ataque corpo a
  corpo: todo lançamento, inclusive o feitiço 7 de monstro, passa pelo caminho do feitiço (`false` no jogo). A regra não
  tem como disparar; não criamos o parâmetro.
- pendente (fora da fila): o feitiço 441 não cura no jogo. A aplicação da cura não o conhece hoje; fica para a volta
  que tratar dos ids de feitiço na cura.

## R8-Y — Chance de perder PA/PM: o total do alvo, não o que sobrou no turno (rodada 8, área y, volta 1)

Esta volta fecha o ponto que a R8-S deixou pendente no item 2 (divergência do `points_lost`).

**1. Confirmação.** O jogo calcula, a cada ponto, `pts = PA do alvo − perdidos` (no caso de PM, o PM do alvo). O PA do
alvo é o total: base mais buffs, pelo efeito de PA; o PM faz o mesmo com o efeito de PM. O número não cai com o gasto
de PA do turno: o total continua o mesmo. Nosso `points_taken` passava o que sobrava no turno (`t.ap` ou `t.mp`), e esse
número cai a cada gasto. Divergência confirmada, para PA e para PM.

**2. O que mudou.** Só o valor `pts` da conta. O total do alvo passa a ser:
- PA: a ficha (`max_ap`, com os objetos) mais os buffs de PA, `buff_points(alvo, false)`;
- PM: a ficha (`max_mp`) mais os buffs de PM, `buff_points(alvo, true)`.
Esse é o mesmo número com que o turno começa, e acompanha buffs criados depois no turno.

Não mudou:
- o máximo (`ptsMax`), que continua sendo `max_ap` / `max_mp`;
- o teto final do resultado, que continua sendo o que o alvo tem agora (`t.ap` / `t.mp`). Esse teto é nosso, não do
  jogo: ele só impede de tirar mais pontos do que o alvo tem no momento, o que `take_points` já faz com zero.

**3. Testes.**
- Novo: alvo com 1 PA no turno e 6 de total. A chance por ponto é a de alvo cheio (50 por cento, com as duas
  esquivas em 1), e o código antigo dava cerca de 8 por cento, porque lia o 1 PA que sobrou. Este teste falha no código antigo.
- Os testes existentes usam o alvo com o PA cheio, em que o total e o que sobra são iguais; por isso não mudam.
  O que os testes afirmam sobre a esquiva com sabedoria continua valendo.

**4. Pendente.**
- A doc da função `formulas::points_lost` (em `formulas.rs`, fora da área desta volta) ainda diz que `left` é "os
  pontos do alvo agora". O parâmetro agora recebe o total. Corrigir a doc fica para quem for dono de `formulas.rs`.
- Continua pendente o `ptsMax` de personagem, que a R8-S deixou para o chamador: o jogo lê o PA base pelo efeito 111,
  e nós usamos `max_ap`. Não muda nesta volta.

## R9-OURS — Teto de PA/PM perdidos: sai nosso corte pelo que o alvo tem agora (rodada 9, volta 1)

Esta volta tira do código uma regra nossa, inventada na rodada 8 (R8-Y, item 2). Trata-se de um item da lista de regras
inventadas: o que cai aqui é o corte, não a chance.

**1. O que o jogo faz.** Para cada ponto da remoção, o jogo sorteia se o alvo perde um ponto. A chance usa o total de PA
(ou de PM) do alvo, com os buffs (a mesma conta de R8-Y), e as esquivas dos dois lados. O jogo conta os pontos perdidos
ao final do laço e não compara esse número com o PA ou PM que o alvo tem naquele momento. O número inteiro vai para o
buff de remoção (pelos turnos do efeito) e para a mensagem de perda.

**2. O que era nosso.** `points_taken` cortava o resultado em `t.ap` / `t.mp`, o que sobra no turno. O jogo não faz esse
corte. Assim, um alvo com 1 PA de um total de 6 perdia no máximo 1 ponto, mesmo quando o sorteio dava 2 ou 3.

**3. Como fica.**
- `points_taken` devolve o resultado do sorteio, sem corte; a mensagem de perda (101 ou 127), o buff e o valor da
  esquiva parcial usam esse número.
- O PA ou PM atual continua não baixando de zero (`take_points`). Isto é implementação do contador do turno, não regra
  de remoção: o número perdido vai inteiro para o buff, e o contador só para em zero.

**4. Pesquisa em fontes da comunidade.** Um guia de combate da comunidade (artigo "Les bases du combat") fala da
sabedoria, que aumenta a chance de esquivar perdas de PA e de PM, e diz que o PA pode variar com os feitiços. Ele não diz
se a perda é limitada ao PA do turno. Por isso vale a regra do jogo (o código de referência), sem divergência anotada.

**5. Testes.**
- Novo: alvo com 1 PA no turno e total de 6, remoção de 3 pontos, esquivas iguais. Com alguma semente o sorteio dá 2 ou
  mais pontos perdidos. O código antigo cortava em 1, por isso este teste falha no código antigo.
- Os testes existentes continuam valendo; nenhum afirmava o corte.

**6. Pendente.**
- O jogo tira do PA do turno, na hora, o que a remoção de PA tira? Não conferido nesta volta. Nosso `take_points` tira
  na hora; o trecho de referência que aplica a remoção de PA ao contador do turno não foi achado com segurança. Fica como
  pendência, fora desta volta: não é o teto.
- A doc de `formulas::points_lost` ainda cita o "PA agora" (pendência de R8-Y, dona: `formulas.rs`).

## R9-OURS (volta 4) — Efeito 788 com vida e ganho negativo: o jogo como está no código de referência

Pedido do coordenador, sobre a seção R9-788 da §43 (pendências 1 e 2; a §43 não é desta área, então a regra fica aqui).

**1. Vida acima do máximo (pendência 1).** O código de referência escreve a vida com `setPdv(pdv + ganho)`, e esse
método corta em `min(vida máxima, pdv)`. O corte pela vida máxima é, portanto, do jogo, e fica como está: o servidor
continua limitando a vida ao máximo. O que era nosso e saía do jogo: o pacote de vida (`GA;110`) só era mandado quando
faltava vida, e mandava o valor cortado. O jogo manda `GA;110` com o ganho inteiro, mesmo quando a vida já está cheia,
e o acúmulo da característica sobe pelo ganho inteiro (como antes). Passa a ser assim.

**2. Ganho negativo (pendência 2).** Um ganho negativo (dano virado em cura pelo 79 antes do 788) não é cortado no teto
(a condição do jogo é só `ganho > teto`), e se é diferente de zero entra no fluxo normal. Então o jogo:
- soma o ganho negativo ao acúmulo da característica (o total cai);
- na vida (125): tira esse valor da vida e manda `GA;110` com o número negativo;
- nas outras características: põe o buff de 5 turnos com o valor negativo e manda `GA;7` com ele.
Só um ganho exatamente zero não faz nada. Nosso código deixava o ganho negativo de fora; passa a seguir o jogo.

**3. Pesquisa em fontes da comunidade.** Não encontrei texto que descreva o efeito 788 (chatimento) com esses casos.
Vale o código de referência, sem divergência anotada.

**4. Testes.**
- Novo: ganho negativo de vida (um 79 transformou o dano em cura antes do 788): a vida cai pelo valor e o acúmulo cai
  da mesma forma. O código antigo deixava tudo como estava; este teste falha nele.
- Mudado: `the_788_gives_life_with_the_game_packet_and_the_life_stops_at_the_maximum`. Afirmava que o pacote de vida
  levava o valor cortado (2, a vida que faltava). O jogo leva o ganho (5). A vida continua em 50 (o teto de `setPdv`),
  e o acúmulo continua 5. Mudei o número do pacote porque o teste afirmava a nossa escolha de cortar o pacote.
- Novo: vida cheia com ganho: o pacote de `GA;110` sai com o ganho inteiro (teste de regra, falha no código antigo, que
  não mandava pacote).

**5. Pendente.**
- O jogo verifica a morte depois de um ganho negativo que leva a vida a zero? O código de referência, nesse trecho,
  só soma; não confirmei quem trata a morte depois. Nosso código também não trata nesse ponto.

## TK1 — Taclagem na caminhada: chance, sorteio e perda (volta TK1)

A chance é a de `formulas::tackle_chance`, sem mudança: `300 × (agilidade do que tacla + 25) / (agilidade do que tacla +
agilidade do alvo + 50) − 100`, com divisor 0 trocado por 1, e as duas agilidades são as totais. O jogo confere a chance
uma vez por vizinho inimigo da casa de saída, na ordem `b`, `d`, `f`, `h`.

O sorteio é de 0 a 99 (uniforme). A taclagem acontece quando o sorteio é maior que a chance. O sorteio do jogo não tem
semente; o nosso tira o número de uma semente da luta, do número da ação e de uma constante da taclagem. A perda, quando
a taclagem acontece, é `PA × chance / 100` (divisão inteira que corta para zero, tomada sem sinal), e o PM vai a zero.

Detalhes e pendências na spec 47, §16 a §18. Diferença com a comunidade: ela descreve uma perda fixa sem sorteio; o código
sorteia; seguimos o código (pendência 1 de 47 §18).

Testes desta volta: em `crates/game-server/src/fight/` (caminhada), ver 47 §19.
