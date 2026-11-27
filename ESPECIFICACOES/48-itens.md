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

Estado: as regras 2 a 7 estão no servidor. Antes o servidor respondia com o `OM` da posição de antes quando recusava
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

Uma variável que o servidor não conhece deixa a condição não satisfeita. Pendências: `PB` (subárea), `SI` (mapa), `PJ`,
`PN`, `JOB`, `RA`, `RO`, `Qa`, `QE`, `QT`, `PX`, `PR`, `PW`, `CM`, `MA`, `Mph`, `Ti`, `Ce` (precisam de estado que o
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
5. Forjamagia (rúnicas): fora desta rodada.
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
