# 54 — Casas e baús

Escopo: as casas do mundo (porta, mapa de dentro, preço), comprar e vender, o código da porta, entrar e sair, a casa de
guilda e seus direitos, e os baús que ficam dentro das casas (abrir com código, pôr e tirar itens e kamas). Este arquivo
cresce por voltas; cada volta tem a sua seção. Regras do jogo; onde algo não está claro, fica fora e entra na lista de
pendências da seção.

**Estado: regras não provadas contra o servidor real rodando.**

## 1. Casas: tabela, dono, comprar, vender, código, entrar

### 1.1 O que a comunidade descreve

Guias da comunidade dizem que uma casa à venda tem uma placa na porta, que cada conta pode ter uma casa só, que quem
compra paga o preço da placa ao vendedor, que o dono põe um código de oito dígitos na porta e que quem não sabe o código
não entra. Dizem também que o dono pode pôr a casa à venda por qualquer preço e tirá-la da venda. Isso bate com o jogo.
Divergências, que ficam como pendência: a comunidade fala em imposto sobre a venda e em casa que volta à venda quando o
dono some por muito tempo; o jogo daqui não tem nenhum dos dois.

### 1.2 A tabela das casas

Cada casa tem número, mapa e célula da porta (por fora), mapa e célula de dentro, e o preço de partida. O importador
escreve `casas.txt`, uma linha por casa: `número:mapa da porta:célula da porta:mapa de dentro:célula de dentro:preço`.
A tabela do despejo tem as colunas `id`, `map_id`, `cell_id`, `mapid`, `caseid` e, quando existe, `saleBase` (o preço); sem
a coluna o preço é 0 e a casa não está à venda. Linha que não lê fica de fora e é avisada; número repetido: vale o primeiro.
Sem o arquivo não há casas.

O que muda no jogo é guardado por casa: dono (a conta, ou ninguém), preço de venda (0: não está à venda), código (texto;
`-` quando não há), guilda (0: nenhuma) e direitos da guilda (um número, ver 1.9). Uma casa que ainda não mudou tem
ninguém como dono, preço de partida, código `-`, guilda 0 e direitos 0. O estado vai para o armazenamento (formato 10,
tabela `houses`).

### 1.3 Objetos e habilidades

A porta de uma casa é um objeto interativo de um dos gráficos de 6700 a 6776 na célula da porta. As habilidades são:
81 trancar (pôr código), 84 entrar, 97 comprar, 98 e 108 vender (ou mudar o preço). A casa de uma porta é a que tem esse mapa
e essa célula de porta; sem casa, nada acontece. As mesmas habilidades 81, 97 e 98/108 chegam também de dentro da casa
pelo painel (`GA507<habilidade>`) e valem para a casa em que o personagem está (ver 1.4).

### 1.4 Entrar

Habilidade 84. Se o mapa de dentro não existe, ou a célula de dentro não anda, a casa está quebrada e nada acontece (o
jogo manda um texto; o texto não está claro, ver pendências). Montado: `Im1118` e nada mais. Depois disso o personagem
passa a "estar na casa" desta porta (o jogo guarda a casa, mesmo quando a entrada não deu certo), e a casa tenta recebê-lo:

1. Em luta ou ocupado (diálogo, loja, banco, troca, oficina, estábulo, lista de zaaps, janela de código): nada mais.
2. O dono (mesma conta), ou membro da guilda da casa quando a casa dá o direito "entrar sem código" (ver 1.9): entra sem
   código.
3. Casa com dono: o servidor pede o código, `KCK0|8` (o 8 é a quantidade de dígitos).
4. Casa sem dono: entra sem código.

Entrar é: o personagem vai para o mapa e a célula de dentro (uma troca de mapa; o cliente pede o conteúdo de novo) e a
janela de código fecha (`KV`). O personagem deixa de "estar na casa" quando chega ao mapa da porta (por fora).

`KK0|<código>`: o servidor tenta entrar com o código, para a casa em que o personagem está. Entra quando o código é igual
ao guardado e a casa não tem o direito "entrada proibida aos de fora da guilda" (ver 1.9; o jogo não olha se quem digita é
da guilda). Senão responde `KKE` e `KV`. `KV` do cliente fecha a janela.

### 1.5 Trancar (pôr o código)

Habilidade 81: o personagem fica "pondo código" e recebe `KCK1|8`. `KK1|<código>` troca o código: só vale se o personagem
é o dono; o código novo é o texto todo depois do `|` (o jogo não confere tamanho nem conteúdo); em qualquer caso a
janela fecha (`KV`). Sem estar "pondo código", o `KK1` não faz nada.

### 1.6 Comprar

Habilidade 97 na porta: o personagem passa a estar na casa e recebe `hCK<casa>|<preço>`. O cliente responde `hB`:

- se o personagem (conta) já é dono de alguma casa: `Im132;1` e nada mais;
- se não tem kamas para o preço: nada acontece (a janela fica aberta);
- senão: paga o preço; os itens dos baús da casa vão para o banco do dono antigo (quando há), os kamas dos baús (mais o
  preço) vão para o banco do dono antigo (quando há; sem dono antigo os kamas dos baús somem); os baús voltam a ter zero
  kamas, código `-` e o comprador como dono; a casa passa a ter o comprador como dono, preço 0, guilda 0, direitos 0 e
  código `-`. O comprador recebe a ficha (`As`) e `hV`; quem está no mapa da porta recebe de novo os avisos das casas do
  mapa (1.8). O dono antigo, se estiver no jogo, recebe um aviso: "Uma casa que lhe pertencia foi vendida por N kamas".

O jogo não confere se a casa está à venda (preço 0) antes de vender; aqui a compra de casa com preço 0 é recusada (uma
casa que não está à venda não pode ser tomada de graça; ver pendências).

### 1.7 Vender

Habilidade 98 ou 108: se o personagem é o dono, recebe `hCK<casa>|<preço atual>`. O cliente responde `hS<preço>`: só vale
para o dono; o servidor manda `hV` e `hSK<casa>|<preço>`, guarda o preço e reenvia os avisos das casas do mapa a quem está
nele. Preço 0 tira a casa da venda. Preço que não lê como número sem sinal não faz nada (o jogo aceitaria preço
negativo, que também significa "não está à venda"). `hV` do cliente fecha a janela.

### 1.8 Avisos das casas de um mapa

Quando o personagem entra num mapa (pedido do conteúdo, `GI`), recebe um aviso por casa cuja porta está no mapa:
`hP<casa>|<dono>;<à venda: 1 ou 0>` e, se a casa tem guilda, `;<nome da guilda>;<brasão>` quando o brasão aparece para ele
(1.9). O dono mostrado é o nome da conta (ver pendências); sem dono, vazio. Quem é dono da casa recebe ainda
`hL+|<casa>;0;<à venda>;<preço>` (o `0` é o campo de acesso, que o jogo nunca muda). Uma guilda com menos de 10 membros
(e número maior que 2) perde a casa nesse momento.

### 1.9 Direitos da casa de guilda

Os direitos são bits: 2 mostrar o brasão aos membros da guilda, 4 mostrar o brasão aos outros, 8 membros da guilda entram
sem código, 16 ninguém entra pelo código (entrada proibida aos de fora), 32 membros da guilda abrem os baús sem código,
64 baús proibidos aos de fora, 128 membros da guilda se teleportam para a casa, 256 repouso (o jogo não usa este bit em
nada; pendência). O valor 1 e os bits acima de 256 não são direitos da casa (o jogo cai num erro com eles; aqui são
descartados). Quem muda esses direitos e como a casa entra e sai da guilda está na seção 3.

### 1.10 Expulsar

`hQ<id>`: o dono manda para fora um personagem que está no mesmo mapa (dentro da casa), no jogo e fora de luta: ele vai
para o mapa e a célula da porta, e recebe `Im018;<nome do dono>`. O que não é dono não faz nada.

### 1.11 Pendências desta seção

1. O texto que o jogo manda quando a casa está quebrada (mapa de dentro faltando ou célula que não anda) não está claro: nada
   é mandado.
2. O nome do dono no aviso é o apelido da conta; o servidor de jogo daqui só conhece o nome da conta e usa esse.
3. O jogo não confere preço 0 na compra; aqui recusamos (ver 1.6). O autor decide.
4. Teleportes para a própria casa por item (ações de item "ir para casa") ficam com a volta dos itens.
5. Divergências da comunidade (1.1): imposto sobre venda e casa abandonada.

## 2. Baús: tabela, abrir, código, itens e kamas

### 2.1 O que a comunidade descreve

Guias da comunidade dizem que cada casa tem baús, que o baú abre com um código que o dono escolhe, que o dono e os
membros de guilda autorizados abrem sem código, que o baú guarda itens e kamas sem limite de peso e que dois jogadores
podem olhar o mesmo baú ao mesmo tempo. Isso bate com o jogo. Divergência, que fica como pendência: a comunidade diz que
qualquer pessoa que sabe o código abre o baú; no jogo daqui isso só vale para membros da guilda da casa (ver 2.4).

### 2.2 A tabela dos baús

Cada baú tem número, casa, mapa e célula. O importador escreve `baus.txt`, uma linha por baú: `número:casa:mapa:célula`,
a partir da tabela do despejo `world_base_trunks` (colunas `id`, `id_house`, `mapid`, `cellid`); linha que não lê fica de fora
e é avisada; número repetido: vale o primeiro. O que muda é guardado por baú: casa, mapa e célula (para o baú que o jogo
cria sozinho, ver 2.3), dono (a conta, ou ninguém), código (`-` quando não há) e kamas. O estado vai para o armazenamento
(tabela `chests`, formato 10). Os itens do baú são objetos do inventário em nome de `#<número do baú>`, como os do banco
são em nome de `@<conta>`; os números dos objetos continuam únicos no mundo.

### 2.3 Objetos e habilidades

O baú é um objeto interativo de gráfico 7350, 7351 ou 7353 numa célula do mapa de dentro da casa. As habilidades são 104
abrir e 105 pôr o código. Abrir só vale com o personagem "na casa" (1.4). Quando a célula não tem baú na tabela, o jogo cria
um: da casa em que o personagem está, nesse mapa e nessa célula, com o dono da casa, código `-` e zero kamas, com o número
seguinte ao maior. Aqui o baú só é criado quando o mapa é o de dentro da casa (o jogo não confere; ver pendências).

### 2.4 Abrir

Habilidade 104; em luta ou ocupado: nada. Se o dono da casa é o personagem (mesma conta) e o dono do baú é outro, o baú
passa a ser dele. Depois:

1. O dono do baú, ou membro da guilda da casa quando a casa dá o direito "baús sem código" (1.9): abre sem código.
2. Membro da guilda da casa sem esse direito: recebe o pedido de código `KCK0|8`, e o `KK0|<código>` seguinte vale para o
   baú: abre quando o código é igual ao do baú; senão `KKE`, `KV`, e o pedido acaba. Não confere o direito "baús proibidos
   aos de fora".
3. Quem não tem guilda e a casa dá o direito "baús proibidos aos de fora": recebe o texto "este baú só abre para
   membros da guilda" e nada mais.
4. Baú com dono (de quem não é do caso 1 a 3): recebe o pedido `KCK0|8`, mas o jogo não marca o pedido como de baú, então o
   `KK0|<código>` seguinte é lido como o código da porta da casa (1.4). Na prática um visitante sem guilda não abre o baú
   (ver pendências).
5. Baú sem dono: nada acontece.

Abrir é: `ECK5`, `EL<conteúdo>` (a lista como a do banco, objetos `O<objeto>;` e `G<kamas>` quando há) e `KV`; o personagem
fica com o baú aberto. Vários personagens podem ter o mesmo baú aberto. `EV` fecha.

### 2.5 Código do baú

Habilidade 105 (o dono não é conferido): o personagem recebe `KCK1|8` e fica "pondo o código do baú". `KK1|<código>` troca o
código só quando o dono do baú é a conta do personagem; a janela fecha (`KV`) em qualquer caso.

### 2.6 Itens e kamas

Valem as regras do banco (spec 21 §4) com estas diferenças. `EMO+<objeto>|<quantidade>` põe do saco no baú, `EMO-` tira.
Quantidade 0 ou negativa não faz nada; mais do que há, leva o que há. Objeto equipado, ou objeto que já tem dono gravado (o
efeito 987), não entra no baú. O baú não passa de 10000 objetos diferentes; passando, nada entra (o jogo manda um texto que
não está claro; ver pendências). Um objeto igual ao que já está no baú soma a quantidade nele. Quem move recebe os pacotes
do saco e os de `EsK` do baú, e os outros que estão com o mesmo baú aberto recebem os de `EsK` (`EsKO+<objeto>|<quantidade>|
<modelo>|<efeitos>`, `EsKO-<objeto>`, `EsKG<kamas>`). `EMG<kamas>` põe kamas no baú (positivo, cortado ao que o personagem tem)
ou tira (negativo, cortado ao que o baú tem); quem move recebe a ficha (`As`).

### 2.7 Comprar uma casa e os baús

Na compra (1.6): se a casa tinha dono, os itens de cada baú vão para o banco do dono antigo; os kamas de cada baú vão para o
banco dele junto com o preço; os baús ficam com zero kamas, código `-` e o comprador como dono. Sem dono antigo os itens
ficam onde estão e os kamas dos baús somem.

### 2.9 A lixeira (habilidade 153)

Uma lixeira (objeto que não é de baú) com a habilidade 153 abre o baú que a tabela guarda na célula dela, sem código e dentro
ou fora de casa (o jogo abre com a chave `-`). Quem já tem o baú aberto bloqueia: o segundo recebe `Im120`. Célula sem baú
na tabela: nada. O baú aberto assim usa as mesmas trocas de objetos e kamas (§2.6).

### 2.8 Pendências desta seção

1. Um visitante sem guilda não consegue abrir o baú com o código (o código vai para a porta). O jogo parece não ter
   querido isso; o autor decide se o código passa a valer para o baú.
2. O jogo, quando a casa em que o personagem está é a dele e o baú é de outro dono, compara o número do personagem com o da
   conta; aqui só vale a regra de 2.4 (o dono da casa vira dono do baú ao abri-lo).
3. Os textos do baú cheio e do baú só para guilda não estão claros; vão como avisos simples.
4. O baú criado sozinho só em mapa de dentro da casa (2.3) e os itens com dono gravado (2.6) são cuidados daqui, não do jogo.
5. A habilidade 153 (lixeira) abre um baú: feito em 18/12 (§2.9).

## 3. Casas de guilda: pôr na guilda, direitos, lista e teleporte

### 3.1 O que a comunidade descreve

Guias da comunidade dizem que o dono de uma casa pode pôr a casa na guilda dele, que a guilda precisa de pelo menos dez
membros e que o número de casas da guilda cresce com o nível dela (uma a cada dez níveis). Dizem que o dono escolhe o que a
guilda pode: ver o brasão na porta, entrar sem código, abrir os baús sem código, se teleportar para a casa com a poção de
guilda. Isso bate com o jogo. Divergência, que fica como pendência: a comunidade fala em limite de uma casa por guilda a
partir do nível 10 e em direito de repouso; o jogo daqui limita a nível dividido por dez e não usa o direito de repouso.

### 3.2 O painel de guilda da casa

`hG` (sem texto), com o personagem em uma casa (1.4) e numa guilda: o servidor responde `hG<casa>` quando a casa não tem
guilda, ou `hG<casa>;<nome da guilda>;<brasão>;<direitos>` quando tem. `hG+` põe a casa na guilda do personagem, com direitos 0
e `hG-` tira a casa da guilda (direitos 0); depois dos dois o servidor manda o painel de novo. `hG<número>` guarda os direitos
(só os bits de 1.9 ficam). `hG+` é recusado em silêncio quando a guilda tem menos de 10 membros (e número maior que 2) e com
`Im1151` quando a guilda já tem casas demais: o nível da guilda dividido por dez (e número maior que 2). O jogo não confere
quem é o personagem; aqui só o dono da casa (mesma conta) faz isso (ver pendências).

### 3.3 A lista de casas no painel da guilda

`gIH` (do painel da guilda): o servidor responde `gIH+` seguido, para cada casa da guilda com direitos maiores que 0, de
`<casa>;<dono>;<x,y>;0;<direitos>`, separadas por `|`. O dono é o nome da conta e o `x,y` seria a coordenada do mapa de dentro
da casa; o servidor daqui não tem a coordenada dos mapas e deixa o campo vazio (ver pendências).

### 3.4 Teleporte para a casa da guilda

`gh<casa>`: sem guilda, `Im1135`; em luta ou ocupado, nada; casa inexistente, nada; casa de outra guilda, `Im1135`; casa
sem o direito de teleporte (128), `Im1136`; sem o item de modelo 8883 no saco, `Im1137`. Com tudo isso: gasta um item 8883
(`Im022;1~8883`) e o personagem vai para o mapa e a célula de dentro da casa.

### 3.5 Sair da guilda e fim da guilda

Quando o dono de uma casa sai da guilda ou é expulso, a casa dele deixa a guilda (guilda 0, direitos 0). Quando a guilda
acaba (o último membro saiu), todas as casas dela deixam a guilda.

### 3.6 Pendências desta seção

1. O jogo deixa qualquer membro de guilda numa casa pôr a casa na guilda e mudar os direitos; aqui só o dono. O autor decide.
2. A lista (3.3) agora traz a coordenada do mapa de dentro da casa quando um zaap a conhece (18/12); sem zaap fica vazia. O apelido do dono é o nome da conta, que é o apelido aqui.
3. O direito de repouso (256) fica guardado e não faz nada, como no jogo.
4. Quando a guilda perde membros e fica com menos de 10, a casa só sai dela quando alguém vê o mapa da porta (1.8), como no jogo.
5. O jogo, ao sair um membro, solta a casa dele se a guilda tem qualquer casa; aqui solta a casa dele quando ela é da guilda.
6. Quem chega à casa pelo teleporte de guilda não fica "na casa" (1.4), como no jogo; por isso não abre baús até passar pela porta.
