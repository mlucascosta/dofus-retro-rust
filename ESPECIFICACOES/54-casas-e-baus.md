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
descartados). Fica para a volta 3 quem muda esses direitos e como a casa entra e sai da guilda.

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
