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
