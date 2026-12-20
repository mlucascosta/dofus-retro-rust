# 48. Itens: modelo, vestir, condições e conjuntos

Este documento descreve o que é um item para o servidor, as regras para vesti-lo, a linguagem das condições de
equipamento e os bônus dos conjuntos (panóplias). A lista do protocolo (`OM`, `Od`, `Ow`, `As`) está na spec 17 §3; aqui
estão as regras. Tudo é regra do jogo; o que o jogo decide por sorteio não aparece, porque vestir não sorteia nada.

## 1. O que é um item

**Modelo** (a ficha do item no jogo): número, tipo, nível, peso (pods), preço de venda do NPC, texto de efeitos base,
número do conjunto (ou nenhum), texto de condições (ou vazio) e, para armas, a informação de duas mãos. O nome não está
no servidor: pertence ao pacote de dados do cliente.

**Objeto** (a peça que um personagem carrega): número próprio, modelo, quantidade, posição (`-1` na bolsa, ou o número da
posição onde está vestido) e texto de efeitos com os valores já sorteados. Os valores sorteados ficam no objeto; o modelo
só guarda o intervalo. O servidor soma ao personagem o texto de efeitos do objeto, não o do modelo.

**Efeitos que dão característica** (id em hexadecimal no texto, em decimal aqui): vida 110, PA 111, crítico 115,
alcance 117, força 118, agilidade 119, sorte 123, sabedoria 124, vitalidade 125, inteligência 126, PM 128, iniciativa
174, prospecção 176. Cada entrada do texto é `id#a#b#c#dado`; o valor é o quarto campo quando não é zero, senão o
segundo. Outros efeitos (dano, armas, dados de arma, textos) não mudam a ficha.

**Posições**: 0 amuleto, 1 arma, 2 e 4 anéis, 3 cinto, 5 botas, 6 chapéu, 7 capa, 8 mascote, 9 a 14 dofus, 15 escudo,
16 montaria. As posições 35 a 48 são a barra de itens (consumíveis); o que está nelas não soma característica.
Cada tipo de item aceita certas posições (arma e ferramenta: 1; anel: 2 ou 4; dofus: 9 a 14; e assim por diante).

## 2. Regras de vestir (`OM<objeto>|<posição>`)

Ordem em que o jogo confere; a primeira que falha encerra:

1. O objeto precisa ser do personagem e o personagem não pode estar numa troca; em luta, só enquanto a luta não começou
   (a fase de posicionamento ainda permite).
2. A posição precisa ser uma das que o tipo aceita (ou `-1`, tirar). Se não, nada acontece.
3. **Condições**: o texto de condições do modelo precisa valer para o personagem (§3). Se não vale, o jogo avisa com a
   mensagem `Im119|44;<modelo>` e não muda nada. O jogo confere isto também ao tirar (posição `-1`); como o texto de
   condições de um item que o personagem já veste pode ter deixado de valer, tirar um item assim é recusado do mesmo
   modo. (Pendência 2.)
4. **Duas mãos**: com escudo vestido, não se veste arma de duas mãos; com arma de duas mãos vestida, não se veste escudo.
   Nos dois casos o jogo tira a peça já vestida que atrapalha, avisa com `Im119|44` e não veste a nova.
5. **Nível**: o nível do modelo não pode passar o do personagem; se passa, o jogo responde `OAEL`.
6. **Um de cada**: um item de conjunto, ou um dofus, não pode ser vestido se já há um objeto do mesmo modelo vestido
   (em qualquer posição). O jogo ignora o pedido em silêncio.
7. Se havia objeto na posição, ele volta à bolsa (o servidor manda o `OM` dele com posição vazia) e o novo é vestido.
   Depois, o servidor manda `As` e `Ow`.

Estado: as regras 1 a 7 estão no servidor. A regra 1: a colocação da luta ainda permite vestir e tirar; a luta já
começada e a troca aberta não mudam nada. Antes o servidor respondia com o `OM` da posição de antes quando recusava
(posição errada ou nível); o jogo não responde assim, então agora a posição errada não tem resposta e o nível responde
`OAEL`. O arquivo de regras fica ao lado da tabela de itens (`itens-regras.txt`), sem ele nenhum modelo tem conjunto,
duas mãos ou condição.

## 3. Linguagem das condições

O texto é uma expressão, sem espaços que importem (quebras de linha no fim são ignoradas). O jogo troca `&` por "e",
`|` por "ou", `=` e `~` por "igual", `!` por "diferente", e deixa `<` e `>` como estão; parênteses agrupam. A precedência
é a comum: comparação, depois "e", depois "ou". O resultado precisa ser verdadeiro/falso; texto que não lê deixa a
condição como não satisfeita.

Atalhos que valem para o texto inteiro, conferidos nesta ordem pela presença das letras: `BI` (o item não é
equipável): nunca vale; `Sc` (o item só funciona por script): sempre vale; `Pg` (dons de alinhamento): nunca vale.

Variáveis que um item usa (as que esta rodada conhece):

| Letras | Valor |
|---|---|
| `PL` | nível do personagem |
| `PK` | kamas |
| `PG` | classe (1 a 12) |
| `PS` | sexo (0 ou 1) |
| `PZ` | assinatura (sempre 1) |
| `Ps`, `Pa`, `PP` | alinhamento, nível de alinhamento, grau (o servidor não guarda: 0) |
| `CS CV CW CC CA CI` | característica total (base + itens): força, vitalidade, sabedoria, sorte, agilidade, inteligência |
| `Cs Cv Cw Cc Ca Ci` | característica de base (o servidor não guarda a base: 0) |
| `PO` | `PO=<modelo>`: o personagem tem o modelo na bolsa ou vestido; `PO!<modelo>`: não tem |
| `Pj` | `Pj=<ofício>`: o personagem tem o ofício |
| `JL` | `JL<ofício>` comparado com `<` ou `>`: nível do ofício no personagem; 0 quando não conhece |
| `Qa`, `QE`, `QT` | `==<missão>` ou `!=<missão>`; estado da missão (nunca teve, em andamento, concluída), tabela exata na spec 41 §26 |

Uma variável que o servidor não conhece deixa a condição não satisfeita. Pendências: `PB` (subárea), `SI` (mapa), `PJ`,
`PN`, `JOB`, `RA`, `RO`, `PX`, `PR`, `PW`, `CM`, `MA`, `Mph`, `Ti`, `Ce` (precisam de estado que o
servidor ainda não tem). `PO` com `&` ou `|` seguem a mesma regra de comparação: tem = o número igual a si mesmo.

## 4. Conjuntos (panóplias)

Um conjunto tem número, lista de modelos e uma lista de bônus. O bônus é um texto `grupo;grupo;...` em que cada grupo é
`efeito:valor,efeito:valor` (efeito em decimal, o mesmo id da §1). O primeiro grupo vale para 2 peças vestidas, o segundo
para 3, e assim por diante; com 1 peça o bônus é vazio; mais peças que grupos dá bônus vazio. O jogo conta as peças do
conjunto vestidas e soma o bônus uma vez por conjunto, junto com as características dos objetos: entra na ficha (`As`),
nos pods (força) e nas lutas. Posições 35 a 48 não contam para a característica, mas contam na contagem de peças.
O servidor lê `conjuntos.txt` ao lado da tabela de itens; a conta é feita ao montar a ficha, então vale em todo lugar
que a ficha e as lutas usam. A informação `OS` (janela do conjunto) está na §7.

## 5. Dados

`itens-regras.txt` (uma linha por modelo que tenha conjunto, duas mãos ou condição): `modelo:conjunto:duasmaos:condições`,
conjunto `0` quando não há, duas mãos `0` ou `1`, condições como no jogo, sem quebras de linha (o último campo pode ter `:`).
`conjuntos.txt` (uma linha por conjunto): `conjunto:modelo,modelo:bônus`. O importador escreve os dois (`--only items`); o
repositório guarda só o formato.

## 6. Pendências

1. Condições que precisam de estado que ainda não existe (§3).
2. Se tirar item cuja condição deixou de valer deve ser recusado: o jogo faz, mas é efeito colateral; ficou como no jogo.
3. O texto do conjunto na lista de objetos (a janela `OS` está na §7).
4. Itens de classe (conjuntos 81 a 92: bônus em feitiço) e dos obvijevans, mascotes e montarias: fora desta rodada.
5. Forjamagia (rúnicas): na §8; pendências ao fim dela.
6. Divergência com a comunidade: não foi encontrada fonte para conferir a ordem das regras da §2.

## 7. Janela do conjunto (`OS`)

O jogo manda `OS` ao cliente para cada conjunto cujas peças mudam. Forma: `OS+<conjunto>|<modelos vestidos>|<bônus>`
quando há ao menos uma peça vestida, ou `OS-<conjunto>` quando não sobrou nenhuma. Os modelos vestidos são os do
conjunto, na ordem em que o conjunto os lista, separados por `;`, só os que o personagem tem vestidos (uma posição que
não seja a bolsa). O bônus é o do número de peças vestidas (§4), cada efeito escrito `efeito#valor#0#0` com efeito e
valor em hexadecimal, separados por vírgula; com uma só peça (ou mais peças que grupos) o bônus fica vazio (o pacote
termina em `|`). Valor negativo sai em complemento de dois de 32 bits (`fffffffd` para -3). Efeitos repetidos no mesmo
grupo se somam.

Quando é mandado:
- Ao pôr ou tirar um objeto de um conjunto (`OM`): depois do `OM` e da ficha, `OS` do conjunto do objeto movido. Se o
  objeto pôs outro para fora da posição, o `OS` do conjunto do que saiu vem logo depois do `OM` dele (antes do `OM` do
  novo). Objeto sem conjunto não gera `OS`.
- Ao entrar no jogo (mapa): um `OS+` para cada conjunto que tenha ao menos uma peça vestida, em ordem de número, depois
  da ficha e dos pods e antes das informações de ofício. Conjunto sem peça vestida não gera nada.

Pendências desta seção: a ordem dos efeitos dentro do bônus (o jogo usa um mapa sem ordem garantida; escrevemos em ordem
crescente de efeito).

## 8. Forjamagia (oficina mágica, runas)

**Dados.** `runas.txt` ao lado da tabela de itens (o importador escreve com `--only items`, a partir da tabela de runas):
uma linha por modelo de runa, `modelo:peso:bônus`. O peso é decimal (a runa mais leve de cada característica vale como
peso de uma unidade dessa característica); o bônus é quanto a runa soma. A característica da runa é o primeiro efeito do
texto de efeitos do modelo da runa (hexadecimal); a 112 vale como 121 (dano). "A runa base" de uma característica é a de
menor peso entre as que a têm.

**Oficinas mágicas** (pelo número da perícia): 1, 113, 115 a 120 e 163 a 169. O ofício aceita só tipos de objeto
próprios: oficio 62 tipos 10 e 11; 63 tipos 1 e 9; 64 tipos 16, 17 e 81 (mochila); 43 tipo 5; 44 tipo 6; 45 tipo 7; 46 tipo
8; 47 tipo 19; 48 tipo 2; 49 tipo 3; 50 tipo 4. Na janela o jogo procura um objeto do tipo do ofício, uma runa (tipo 78),
uma poção (tipo 26) e a runa de assinatura (modelo 7508); sem objeto, ou sem runa nem poção, a janela é fechada. Objeto
que traz qualquer característica negativa (ids 101, 116, 127, 145, 152 a 157, 159, 162, 163, 168, 169, 171, 175, 177,
179, 215 a 219, 245 a 249, 255 a 259) não pode ser forjado agora. A poção não faz nada.

**Contas** (valores em `f32`, os cortes em byte do jogo valem: um resultado de `ceil` vira inteiro e depois byte com
volta; negativo vira 0). Para a runa de peso `P` e bônus `B` (a runa "r" do jogo):
- Efeito original: a linha do modelo do objeto com a característica da runa (`id#a#b#c#XdY+Z`, mínimo `X+Z`, máximo `X*Y+Z`).
  Sem ela é o caso exótico (mínimo 0, máximo 1). Atual `j`: o valor do objeto nessa característica, 0 se não tem.
- `PWRrune = P/B`; `PWRatual = j*PWRrune`; `PWRmax = máx*PWRrune`.
- `PWRGmin`/`PWRGmax`: soma, sobre os efeitos originais que têm runa base, de peso-da-runa-base vezes o mínimo/máximo.
  `PWRGatual`: soma, sobre as características atuais do objeto (menos 985, 987 e 988) que têm runa base, de peso-base vezes
  o valor. `PWRexotico`: soma, sobre as atuais que não existem no original, do mesmo (peso 1 se não há runa base).
- `EstadoJet = 0` se máx-mín <= 0, senão `(((j+B)-mín)*100)/(máx-mín)` em divisão inteira; mínimo 60.
  `EstadoObjeto = 0` se `PWRGmax-PWRGmin <= 0`, senão `ceil((PWRGatual-PWRGmin)*100/(PWRGmax-PWRGmin))`; mínimo 15.
  Fator do jogo para `j/máx` é divisão inteira de `short` (só vale 1 quando `j >= máx`). Quando o efeito
  original da característica da runa tem máximo 0, essa divisão estoura e a forja para: o objeto não muda.
- Três casos: exótico (sem efeito original), "acima do máximo" (`PWRatual+P > PWRmax` e `< 101`) e normal. Cada um tem
  fatores (jet/objeto 47/50, 40/54 se `P<50` no exótico, 60/54 no acima do máximo; nível 5), ajustes de `EstadoJet`
  (150, 300, 200 conforme `j/máx` e `P<=3`) e cortes (sucesso crítico mínimo 15 no normal; 25/25/50 e 1/22/77 no acima
  do máximo; 1/0/99 para `P>50` no exótico; 0/0/100 se `PWRexotico >= 101`). Em todos, `PWRatual+P > PWRmax` e `>= 101`
  dá 0/0/100. Os números exatos estão no código `forgemagic::chances`, com um teste para cada ramo.
- Sorteio: uma lista com `crítico` vezes 0, `neutro` vezes 1 e `falha` vezes 2, um elemento ao acaso.

**Resultados.** Sucesso crítico (0): sai da janela 1 runa; o objeto ganha `B` na característica (cria-a se não tinha); XP
`xpfm(nível do objeto, floor(P))` vezes a taxa de ofício; o poço não muda; o objeto novo tem número novo. Neutro (1):
XP igual; se o objeto só tem essa característica (ou nenhuma) "cancela" (nada perde nem ganha), senão perde pontos de
outras características (laço abaixo) e ganha `B`; mensagem `Im0194`. Falha (2): perde pontos pelo mesmo laço, sem ganhar
nem XP; mensagem `Im0117`.
- Poço: `puit` do objeto; `perda = P`; se `puit > 0`: `puit = round(puit - perda)`; se `puit < 0`: `perda = -puit`, `puit = 0`;
  se `puit > 0` ainda: `puit = round(puit - perda)` de novo (o jogo subtrai duas vezes). Atenção: quando o poço cobre
  o peso, `perda` continua sendo `P` (o poço não a reduz). Nos resultados 1 (sem cancelar) e 2 o poço do objeto novo é
  `-ceil(perda que sobrou do laço)` cortado em 0, o que apaga o valor calculado acima; só no neutro cancelado e no crítico
  o poço novo é o calculado (crítico: o antigo). O jogo guarda o poço no objeto. O servidor grava o mesmo número no
  registro do item, versão 2, como i32 depois dos efeitos (spec 49). Um registro da versão 1 entra com poço 0. Poço 0
  ou menor não fica na lista.
- Laço de perda: enquanto `perda > 0` e a lista não vazia, escolhe ao acaso uma característica da lista (a "alta" se
  houver: não existem no original ou passam do máximo; senão a "baixa"; só as que têm runa, sem a da própria runa no
  neutro) e, com a runa base dela (`PWRJet = peso*bônus`): no neutro sorteia 1 a 100 contra `quebra = round(10 + P*k/PWRJet)`
  (k = 20 se `P>50`, 50 se `10<=P<=50`, 100 abaixo), e se passar a característica sai da lista até o fim; na falha (e
  no neutro, quando não passou) perde `sorteio(1, ceil(perda/PWRJet))`, `perda -= (PWRGjet - peso*novoValor)`, e se o
  valor foi abaixo de 0 `perda += -velho*peso`. Valor <= 0 some do objeto.
- O objeto trabalhado sai. O resultado (texto novo, quantidade 1) volta à janela com a runa que sobrou. Se a bolsa já tem
  um objeto não vestido do mesmo modelo e do mesmo texto de efeitos, a quantidade soma nele, o número é o desse objeto
  e o poço dele não muda. Sem esse objeto, entra um novo, com número novo, e o poço calculado fica nele.

**Mensagens** (conferidas no jogo): sucesso `EmKO+<novo>|1|<modelo>|<efeitos>`, `IO<personagem>|+<modelo>`, `EcK;<modelo>`,
`EMKO+<novo>|1`, e `EMKO+<runa>|<resto>` se sobrou; neutro e falha: `Im0194`/`Im0117`, `EmKO+...`, `IO...|-<modelo>`,
`EMKO-<velho>|1`, `EMKO+<novo>|1`, `EMKO+<runa>|<resto>` ou `EMKO-<runa>`.
O resultado neutro ganha o mesmo XP do crítico e não manda pacote de ofício (`JX`, `JN`, `JS`, `JO`); o crítico manda.

**Oficinas na lista do ofício** (`JS`): perícia 1 do ofício 43; 113 do 44; 116 do 45; 117 do 46; 115 do 47; 118 do 48;
119 do 49; 120 do 50; 163 e 164 do 62; 169 e 168 do 63; 165, 166 e 167 do 64; cada uma com 3 lugares e o nível do
ofício como chance (`3;0;0;nível`). O servidor abre a janela da oficina mágica com a perícia e o ofício conhecido, e o
`EK` (com a espera de meio segundo da §18 do spec 45) faz a conta desta seção.

**Pendências da §8:** no crítico o jogo não manda `EMKO-` do objeto velho; assinatura (7508) e poção; as contas de `getEffect` com esquiva e sabedoria; a ordem dos efeitos no texto novo; o texto de aviso de "fraqueza".

Divergência com a comunidade (§8): as descrições públicas da forjamagia falam de chance por peso total e estado do objeto em
tabelas próprias; não achei fonte que reproduza as contas acima. Seguimos o jogo de referência; conferir em jogo depois.

## 9. Objeto novo: sorteio dos valores (jet)

Quando o jogo cria um objeto a partir do modelo (queda de combate, ofício, compra em loja de NPC, entrega de missão ou
de NPC, comando de administração), ele não copia o texto de efeitos do modelo: cada entrada do texto do modelo
(`id#mín#máx#c#dado`, separadas por vírgula, id, mín e máx em hexadecimal) é lida e vira valor no objeto novo. Uma
criação faz um sorteio só; a pilha inteira (quantidade) divide os mesmos valores.

**O que sorteia.** Toda entrada cujo id não seja efeito de arma. Efeitos de arma (ids 91 a 101 e 108: dano, roubo de
vida, cura) não sorteiam como característica: ficam no objeto como efeito, com mín, máx e dado do modelo, no formato
`id#mín#máx#0#dado`. Os ids 110, 139, 605 e 614 fazem as duas coisas: ficam como
efeito (do mesmo jeito) e também sorteiam um valor. Dentro do sorteio, o id 112 conta como 121 (dano).

**O sorteio.** O quinto campo é o dado `NdF+S`: soma `N` sorteios uniformes de 1 a `F`, mais `S`. Caso especial: `F = 0` e
`S = 0` sorteia uniforme de 0 a `N`; `0d0+S` dá exatamente `S`. Se o campo falta ou não tem a forma `NdF+S`, o valor é 1
quando o texto é curto demais (campo ausente) e -1 quando um número não lê (e então o valor é descartado).
**Opção perfeito** (comando de administração com `MAX`): em vez de sortear, o valor é o máximo da
entrada (terceiro campo); se o máximo é 0, é o mínimo (segundo campo); se não lê, volta ao sorteio. O sorteio é sempre
sobre as mesmas escolhas, com os mesmos pesos do dado; a semente é do servidor.

**Juntar valores.** O valor entra no mapa de características do objeto somando com o que já houver do mesmo id. Valor
que fica menor ou igual a 0 não entra (se o id ainda não existia) ou apaga o id (se a soma dá 0 ou menos). Por isso
características negativas sorteadas num id novo somem.

**Texto do objeto novo** (como o jogo grava): primeiro os efeitos (de arma, e 110/139/605/614) como
`id#mín#máx#0#dado`; depois cada característica sorteada como `id#valor#0#0#0d0+valor` (id e valor em hexadecimal, valor
decimal no dado; para o id 615 é `id#0#0#valor`), na ordem em que o mapa do jogo as percorre (por balde: id módulo o
tamanho da tabela, 16 e dobra quando passa de 75% cheia, empate na ordem de entrada). Armas (tipos 1 a 8) com a entrada
812 guardam também o texto `32c#valor#0#0#0#valor` do valor mínimo (resistência).
Um modelo sem efeitos dá texto vazio.

**Empilhar.** O objeto novo entra na bolsa e se junta a um objeto da bolsa (não vestido) com o mesmo modelo e o mesmo
texto de efeitos; senão fica como objeto novo. O jogo compara as características sorteadas, o que dá o mesmo resultado.

**Fora desta rodada (pendências).** Os tipos que o jogo trata à parte ficam com o texto base do modelo, sem sorteio:
mascote (18), certificado de montaria (97), certificado de chanil (77), pedra da alma (83 e 85), objeto de criação (93),
objeto vivo (113), armas de encarnação, certificados IA 110 a 121 e itens de quest do tipo 24; o "mimibiote". Os feitiços
dos itens de classe (conjuntos 81 a 92) também ficam com o texto do modelo, sem sorteio, inclusive na opção perfeito.
Mascotes e montarias serão criados por outra função. Armas de encarnação, certificados IA 110 a 121 e o mimibiote não têm
número nesta spec.
Divergência com a comunidade: as páginas públicas falam em "jet entre mín e máx" para cada característica; o jogo faz o
sorteio do dado, que quase sempre dá o mesmo intervalo, mas com a soma de dados quando `N > 1`. Seguimos o jogo.

## 10. A função única de criação e quem a chama

Existe uma função só (`items::roll_effects`, pura, e `Inventories::create`, que guarda o objeto) e todo caminho de criação a usa: queda de combate, resultado do ofício, compra em NPC, entrega por diálogo
(NPC/missão) e o comando `ITEM`. Os valores `jp`/`MAX` do comando viram a opção perfeito. As outras criações (colheita
de recursos, que vêm sem efeitos) continuam sem sorteio porque o modelo não tem entradas. A semente de cada criação é o
relógio do servidor misturado com o próximo número de objeto.
- Mudou em relação à §1: o objeto agora nasce com os valores sorteados, não mais com o texto do modelo; a soma ao
  personagem continua lendo o texto do objeto.
- Mudou no empilhar: o objeto com efeitos também se junta ao igual (antes cada unidade era um objeto).

## 11. Pendências da criação

1. Os tipos especiais da §9 ainda sem número: armas de encarnação, certificados IA 110 a 121 e o mimibiote. Os conjuntos 81 a 92 ficam com o texto do modelo.
2. O texto de resistência (812) só vale para armas. A luta perdida gasta um e, em zero, a arma some (spec 41 §15).
3. Ordem exata do mapa do jogo para muitos efeitos com ids altos: seguimos a regra de baldes da §9.
4. Valores sorteados negativos viram nada (como o jogo); aviso de erro em dado mal formado não existe aqui.

## 12. Certificado datado e arma de encarnação (T270)

- **Certificado de duplo de classe (modelos 10289 a 10300 e 6653, tipo 24).** O objeto novo não tem característica nenhuma, só o texto
  de data da criação: `325#<ano>#<mês*100+dia>#<hora*100+minuto>`, tudo em hexadecimal, com o mês contado de 0, no relógio do
  servidor em UTC (`item_roll::new_effects`). O resto do tipo 24 segue com o texto do modelo.
- **Arma de encarnação (modelos 9544 a 9548, 10125 a 10127 e 10133).** É sorteada como uma arma comum, e o texto do nível
  da encarnação, `3c2#3c2#0#1` (nível 1), entra depois dos efeitos que ficam (arma e a resistência) e antes das
  características sorteadas. A referência também guarda um segundo contador (1000, sem texto): não tem texto, não entra.
- **Quem chama:** `Inventories::create`, a função única de criação (§10), passa o modelo e o relógio.
- **Segue de fora:** pedra da alma. O certificado de montaria ganho na luta ganhou a montaria própria na T294 (spec 52 §5.2); a tabela de ações de objeto roda em `OU` desde a T286 (spec 46 §33).
- **Testes:** data do certificado (ano, mês de 0, dia, hora), só o tipo 24, e a ordem do texto da arma de encarnação.

