# 52 — Familiares, montarias e cercados

Escopo: o familiar (item de tipo 18, usado na posição 8), a montaria (dragoperu, dragopeste, etc., com o certificado como
item) e o cercado (a propriedade em que as montarias são criadas). Este arquivo cresce por voltas; cada volta tem a sua
seção. Regras do jogo; onde algo não está claro, fica fora e entra na lista de pendências da seção.

**Estado: regras não provadas contra o servidor real rodando.** Conferidas na leitura dos dados e do comportamento do
jogo; ainda não vistas num cliente de Dofus Retro.

## 1. Familiares

### 1.1 O que a comunidade descreve

Descrições de guias da comunidade dizem que o familiar tem um intervalo entre refeições, com um mínimo e um máximo de
horas; que alimentar antes do mínimo o deixa obeso, e ficar além do máximo o deixa magro; que um familiar mal alimentado
perde pontos de vida e, a zero, morre; que cada refeição dá uma quantidade fixa de uma característica, até um teto; e que
o familiar que come almas (os que se alimentam de monstros mortos) não tem intervalo e não morre de fome. Isso bate com
o que o jogo faz (abaixo). A comunidade não descreve a contagem exata de refeições e de pontos de vida; para isso vale o
jogo.

### 1.2 A tabela `familiares.txt`

O importador escreve `familiares.txt` (um registro por linha; linhas vazias e as que começam com `#` são puladas; uma
linha que não lê recusa o arquivo todo, com o número da linha). Oito campos separados por `:`:

`<modelo>:<tipo>:<min>,<max>:<ganhos>:<teto>:<ganho>:<modelo morto>:<modelo da poção>`

O importador lê a tabela de familiares do dump (colunas `TemplateID`, `Type`, `Gap`, `StatsUp`, `Max`, `Gain`,
`DeadTemplate`, `Epo`); uma linha cujo tipo ou ganhos não leem fica de fora, com aviso, e um modelo repetido mantém o
primeiro.

- `modelo`: o modelo do item do familiar vivo.
- `tipo`: 0 não come; 1 come almas de monstros; 2 come itens de modelos dados; 3 come itens de tipos (categorias) dados.
- `min,max`: horas do intervalo entre refeições (só os tipos 2 e 3 usam). Se não lê, valem 0 e 0.
- `ganhos`: `<efeito em hexa>|<lista>;<efeito em hexa>|<lista>...`. Tipos 2 e 3: a lista é de números decimais separados
  por `#` (modelos de item no tipo 2, tipos de item no tipo 3). Tipo 1: a lista é de `<monstro>,<quantidade>` separados
  por `#` (a quantidade de almas desse monstro que vale um ganho). Tipo 0: vazio.
- `teto`: o valor máximo **de cada característica** do familiar (e, no total, o peso máximo, ver 1.5).
- `ganho`: o quanto uma refeição soma à característica.
- `modelo morto`: o modelo do item em que o familiar vira ao morrer (o fantasma); 0 = o item some.
- `modelo da poção`: o item de poção que dá ao familiar o aumento de 10 por cento no teto (Eupeoh); 0 = nenhuma.

O servidor lê `familiares.txt` da pasta dos textos de coleta (`--gather`). Sem a pasta ou sem o arquivo, não há
familiares (nada muda).

### 1.3 O estado do familiar

Cada item de familiar tem um estado, guardado por número do item: o modelo vivo (para ressuscitar), a hora da última
refeição, as refeições seguidas pendentes, os pontos de vida (0 a 10; o item novo nasce com 10), a corpulência (um número
inteiro; começa em 0) e se tem a poção. O estado nasce quando o item de familiar aparece pela primeira vez.

O texto dos efeitos do item mostra o estado ao cliente: vida (efeito 800, `320` em hexa), corpulência (806, `326`), data da
última refeição (808, `328`), última comida (807, `327`) e a poção (940, `3ac`). A corpulência mostrada é 7 quando o
número guardado não é zero e 0 quando é zero. A data é mostrada como ano, mês-dia (mês de 0 a 11) e hora-minuto, em
hexadecimal.

### 1.4 Alimentar

O cliente alimenta movendo a comida para a posição do familiar (`OM<comida>|8`) com um familiar vestido. A comida não pode
ser de tipo 18. Ordem do jogo:

1. O modelo vivo do familiar vestido não está na tabela: nada acontece.
2. A comida é o item de poção do familiar (`modelo da poção`): o familiar ganha a poção (1.7); nada é gasto.
3. A comida não é o item 2239 e o familiar não a come (1.2): `Im153`.
4. O familiar do tipo 2 ou 3, ou a comida 2239: gasta-se 1 da comida (`OQ` ou `OR`) e depois, se é 2239, o familiar
   recupera vida (1.6); senão ele come (1.5). Em seguida o cliente recebe o item atualizado (`OCO`), os pods, e a ficha.
   Familiar de tipo 0 ou 1 com outra comida não chega aqui (já saiu no passo 3).

### 1.5 Comer (tipos 2 e 3)

Seja `c` a corpulência, `[min,max]` o intervalo em horas, `t` a refeição desta vez, e `r` o ganho necessário: uma
refeição (o jogo fixa 1).

- **c ≤ 0 (magro ou normal)**: a hora da última refeição vai para agora, `c` sobe 1, as refeições seguidas sobem 1,
  `Im029`; como bastam 1 refeição, vem o ganho (abaixo) e as refeições seguidas voltam a 0.
- **c ≥ 1 e a última refeição foi há menos que `min` horas (cedo demais)**: a hora vai para agora, `c` sobe 1; se `c` ficou
  1, as refeições seguidas sobem 1 e `Im026`; senão (`c` ≥ 2) o familiar perde 1 ponto de vida e `Im027`. Se as refeições
  seguidas chegaram a 1, vem o ganho e voltam a 0.
- **c ≥ 1 e a última refeição foi há mais que `min` horas**: a hora vai para agora; as refeições seguidas sobem 1 (o jogo
  confere que a comida dá uma característica; sempre dá, pois passou do passo 3 de 1.4); vem o ganho e voltam a 0;
  `Im032`.
- Se a última refeição foi há exatamente `min` horas (em milissegundos) e `c` ≥ 1, nada disso vale e o familiar não
  come (a comida já foi gasta).

**O ganho**: soma-se à característica da comida `ganho` pontos, mas só se o peso do familiar ainda é menor que o teto (o
teto, ou 110 por cento dele quando o familiar tem a poção). O peso é a soma dos valores de todas as características do item,
cada uma vezes um fator: 2 para o efeito 138 (`8a`), 3 para o 124 (`7c`, sabedoria), 4 para os 210 a 214 (`d2` a `d6`), 8
para o 178 (`b2`) e o 112 (`70`), 1 para as outras; os efeitos de estado do familiar (800, 806, 807, 808, 940 e as almas,
717) não contam. Se o item já tem a característica, o valor novo é o antigo mais `ganho`, no máximo o `teto`; se não tem,
a característica nasce com `ganho` (sem o corte do teto).

Depois de comer: se os pontos de vida chegaram a 0 ou menos, o familiar morre (1.8). O efeito de última comida passa a
valer o modelo da comida (hexa).

### 1.6 Recuperar vida (a comida 2239)

Com 10 ou mais pontos de vida: `Im032`, nada muda. Com 1 a 9: sobe 1 e `Im032`. Com 0 ou menos (já morto): nada. A hora
da última refeição não muda.

### 1.7 A poção (Eupeoh)

O familiar que ainda não a tem passa a tê-la e `Im032`. Ela dá 10 por cento a mais no teto do peso (1.5). O jogo guarda a
poção também no estado do familiar; o estado é lido de volta na próxima partida (o jogo, ao dar a poção, só marca o
efeito 940 no item; ver pendência P-F1).

### 1.8 Vida e morte

- **Perder uma luta** (o personagem perde a luta ou a abandona nas lutas em que se perde energia) com familiar vestido: o
  familiar perde 1 ponto de vida (`Im` não há; só o item muda). Em 0, morre.
- **Entrar no jogo**: para cada familiar do tipo 2 ou 3 que o personagem leva (vestido ou na bolsa), que não está morto: se
  a última refeição foi há mais que `max` horas, o familiar perde `floor(tempo / max)` de corpulência (o jogo só mostra o
  novo número quando `floor` é diferente de 0), perde 1 ponto de vida, e a hora da última refeição vai para agora;
  se não, e ele tem vida, `Im025`. Familiares dos tipos 0 e 1 não envelhecem.
- **Morrer**: vida 0; se o `modelo morto` é 0 o item some (`OR`); senão o item passa a ser do modelo morto e, se estava
  vestido, vai para a bolsa (`OM`). `Im154`. O fantasma não está na tabela, então não come nem sofre nada.
- **Ressuscitar**: o item volta ao modelo vivo, vida 1, corpulência 0, refeições 0, última refeição agora.

### 1.9 Almas (tipo 1)

Ao vencer uma luta contra monstros, o familiar do tipo 1 vestido come as almas: cada monstro derrotado (de qualquer
característica da lista) soma 1 ao contador de almas daquele monstro no item (efeito 717, `2cd#<monstro em hexa>#0#<contador
em hexa>`). Depois, para cada característica `e` da tabela e cada par `(monstro, quantidade)` dela com quantidade ≠ 0, os
pontos são `soma sobre todas as almas do item de floor(contador / q) * ganho`, onde `q` é a quantidade do par do monstro
daquela alma na característica `e` (0 vale 1). Os pontos têm o corte do `teto`. Se o item já tem a característica `e` com
valor maior que os pontos, mantém o valor. A característica passa a valer os pontos.

### 1.10 Pendências (volta 1)

- P-F1: o jogo, ao dar a poção, não liga a marca interna que o teto de 110 por cento lê (só o efeito 940 do item); como o
  efeito é a intenção, o servidor liga a marca ao dar a poção. Se o jogo real nunca aumenta o teto na mesma sessão, a
  diferença é só até a próxima partida.
- P-F2: a troca com o NPC que ressuscita o familiar (o jogador entrega o fantasma) fica pendente: depende do diálogo.
- P-F3: o uso do item de poção pelo menu do item (ação de uso) fica pendente; só a alimentação pela posição está feita.
- P-F4: o jogo percorre as características de um familiar por uma tabela de espalhamento; o servidor as percorre em ordem
  crescente de número. Só importa quando uma comida aparece em duas características.
- P-F5: a data da última refeição é mostrada em UTC (o jogo usa o relógio do servidor).
- P-F7: a jogada inicial das características de um familiar novo (o jogo sorteia uma das jogadas do modelo e a escreve
  nos efeitos) fica pendente: um familiar novo nasce só com o estado (vida 10, corpulência 0) mais os efeitos base do
  modelo. A criação do item de familiar por outras vias (loja, drop) usa o estado inicial ao aparecer.
- P-F8: a luta perdida: o jogo gasta a vida do familiar em toda luta perdida que não é desafio, e também quando o
  personagem abandona a luta em que se perde energia; o servidor faz o mesmo nos dois casos (só lutas contra monstros
  existem hoje).
- P-F9: o jogo guarda a corpulência como número e a mostra como 7 ou 0; a comunidade fala em obeso e magro. O servidor só
  tem o que o jogo tem (sinal do número); o cliente decide o desenho.
- P-F6: o jogo confere, ao morrer na luta, que o modelo morto existe na tabela de itens; o servidor só confere se é 0.

## 2. Montarias

### 2.1 O que a comunidade descreve

Os guias da comunidade dizem que a montaria (dragoperu, dragopeste, dragotubo, conforme a versão) se monta a partir do
nível 60, dá bônus de características enquanto o personagem está montado, sobe de nível recebendo uma parte da
experiência das lutas (o jogador escolhe a porcentagem), gasta energia ao ser montada e cansa; que a cor decide o bônus e
a geração; e que a cria acontece no cercado (seção 3). O que o jogo faz com cada número é o abaixo.

### 2.2 A montaria

Cada montaria tem um número, um dono (o nome do personagem), uma cor, um sexo (0 ou 1, sorteado com a mesma chance ao
nascer), um nome (`SansNom` ao nascer), nível, experiência, cansaço (0 a 240), energia, maturidade, amor, resistência
(os dois últimos de 0 a 10000), estado (de -10000 a 10000), reprodução (-1 = castrada), tamanho (100 de adulta, 50 de
filhote), se é selvagem, os ancestrais (14 campos, `?` quando não há) e as capacidades (lista de números). Uma montaria
nova começa no nível 1, com 0 de experiência, cansaço, energia, maturidade e estado, tamanho 100 e reprodução 0 (as cores
75 e 88 nascem com -1: não se reproduzem).

A **geração** vem da cor (tabela `mount_colors`: 1 a 10; cor desconhecida = 1). Dela vêm:
- pods máximos: `(100 + 50·g - 1) + (5 + 5·(g/2))·nível` (divisão inteira em `g/2`);
- energia máxima: `(1000 + 100·g - 1) + (10 + 5·(g/2))`;
- maturidade máxima: `g · 1000`.

**Montável** (o campo `montável` do pacote): 0 se a maturidade é menor que a máxima, ou o cansaço é 240, ou é selvagem;
senão 1 (e um filhote de tamanho 50 passa a 100 ao ser consultada). **Fecunda** (campo do pacote): 10 se reprodução ≠ -1,
amor ≥ 7500, resistência ≥ 7500, maturidade = máxima e (selvagem, ou não selvagem e nível ≥ 5); senão 0.

**Características** (bônus de montar): cada cor dá uma lista de efeitos, cada um com uma regra do nível `n` (tabela
`mount_colors`: produto inteiro `n·k`, divisão inteira `n/k`, ou o produto/divisão por um número com vírgula cortado para
inteiro). Cor que não está na tabela não dá nada. O pacote só mostra os efeitos com valor maior que zero, em ordem
crescente do número do efeito, como `<efeito hexa>#<valor hexa>#0#0`.

**Experiência e nível**: a tabela de experiência da montaria tem 100 entradas `T`: `T[0] = 0` e `T[k] = 125·(k+1)·(k+2) + 250`
para `k` de 1 a 99. O piso do nível `L` é `T[L-1]` e o teto é `T[L]` (o do nível 100 é o próprio `T[99]`). Ao somar
experiência, enquanto ela for maior ou igual ao teto do nível e o nível for menor que 100, o nível sobe 1.

### 2.3 O pacote da montaria (`Re+`, `Rd`)

`<número>:<cor>:<ancestrais>:,,<capacidades>:<nome>:<sexo>:<exp>,<piso>,<teto>:<nível>:<montável>:<pods máximos>:<selvagem 0/1>:<resistência>,10000:<maturidade>,<máxima>:<energia>,<máxima>:<estado>,-10000,10000:<amor>,10000:<horas de gestação>:<fecunda>:<características>:<cansaço>,240:<reprodução>,20:`

- as capacidades são os números separados por `,`, ou `0` quando não há;
- as horas de gestação são -1 sem gestação, ou as horas passadas desde a data mais 1.

### 2.4 Os pacotes do cliente e do servidor

| Cliente | Faz |
|---|---|
| `Rr` | monta ou desmonta (2.5) |
| `Rx<n>` | a porcentagem da experiência que vai para a montaria: `n` fica entre 0 e 90; o servidor responde `Rx<n>` |
| `Rn<nome>` | renomeia a montaria equipada; responde `Rn<nome>`; sem montaria equipada nada acontece |
| `Rd<número>` | descreve a montaria `número` (`Rd<pacote>`); número 0 ou desconhecido: nada |
| `Rf` | solta (mata) a montaria equipada (2.7) |
| `Rc` | castra a montaria equipada: reprodução -1 e `Re+<pacote>`; sem montaria: `ReEr` |

Servidor: `Re+<pacote>` (montaria equipada), `Re-` (nenhuma), `ReEr` (erro), `Rr+`/`Rr-` (montado ou a pé).

### 2.5 Montar e desmontar

Na ordem em que o jogo confere (a primeira que falha encerra, sem mais resposta, salvo onde se diz):
1. sem montaria equipada, ou nível menor que 60, ou o personagem é um fantasma: nada;
2. montando e a montaria não é montável: `ReEr`;
3. a energia da montaria é menor que o custo do cansaço atual: `Im1113` (a regra vale também para desmontar);
4. ao montar, a energia perde o custo;
5. o estado de montado inverte; se passou a montado e há um familiar vestido, o familiar vai para a bolsa (`OM`);
6. se a energia ficou em 0 ou menos: energia 0 e `Im1114`, e nada mais é enviado (o estado já inverteu);
7. senão: `Re+<pacote>`, `Rr+` ou `Rr-`, e a ficha (`As`).

Custo pelo cansaço `c`: até 170: 4; 171 a 179: 5; 180 a 199: 6; 200 a 209: 7; 210 a 219: 8; 220 a 229: 10; 230 a 240: 12;
acima de 240: 10.

Enquanto montado, as características da montaria somam-se à ficha do personagem. O personagem sempre entra no jogo a pé.
Perder a condição de montar (morrer, virar fantasma) desmonta. Vestir um familiar montado desmonta.

### 2.6 Experiência da luta

Se o personagem vence uma luta montado, a montaria recebe experiência. `p = porcentagem/100 + 0.2`; `d = |nível do personagem
- nível da montaria|`; o coeficiente `k` é 0,1 para `d` de 0 a 9; 0,08 de 10 a 19; 0,06 de 20 a 29; 0,04 de 30 a 39; 0,03 de
40 a 49; 0,02 de 50 a 59; 0,015 de 60 a 69; 0,01 de 70 em diante. A montaria ganha `round(xp · p · k)`. Se `p > 0.2`, o
personagem fica com `xp - xp·(p - 0.2)` (truncado); com a porcentagem 0, `p = 0.2` e o personagem fica com toda a experiência.
Depois da soma o cliente recebe `Re+<pacote>`.

### 2.7 Soltar a montaria

Com objetos na montaria: `Im1106`, nada mais. Senão: se montado, desmonta; `Re-`; a montaria some do mundo.

### 2.8 Guarda

O estado de cada montaria vai para o banco (formato 6): número, dono, cor, sexo, nome, nível, experiência, cansaço, energia,
maturidade, amor, resistência, estado, reprodução, tamanho, selvagem, ancestrais, capacidades, se está equipada e a
porcentagem da experiência. Estar montado não é guardado.

### 2.9 Pendências (volta 2)

- P-M1: como se obtém a montaria equipada (certificado → cercado → equipar) depende do cercado (seção 3); a volta 2 só tem a
  montaria equipada e uma montaria criada por código de teste.
- P-M2: o descanso do cansaço (o jogo tira 10 de cansaço de toda montaria a cada hora) e o cansaço que sobe no cercado ficam
  pendentes, com o cercado.
- P-M3: a aparência do personagem montado no mapa e na luta (a montaria no desenho) e o aviso aos outros jogadores ficam
  pendentes: o servidor ainda não reenvia o personagem no mapa.
- P-M4: a opção de servidor "assinatura" (o jogo recusa montar com `Im1115`) e a casa (`Im1117`) não existem aqui.
- P-M5: o jogo guarda a porcentagem de experiência no personagem; o servidor a guarda na montaria equipada (sem montaria o
  valor se perde). A diferença só se vê ao trocar de montaria.
- P-M6: a energia só cai (o jogo também a baixa ao entrar na luta com cansaço ≥ 220): esse desgaste fica pendente.

## 3. Cercados

### 3.1 O que a comunidade descreve

Os guias dizem que o cercado é um terreno que um guilda compra; que nele as montarias ficam criando; que um objeto de
criação posto no cercado aumenta o amor, a maturidade ou a resistência da montaria que passa por ele; que duas
montarias, uma fêmea e um macho, geram um filhote depois de uma gestação; e que o cercado tem um estábulo, onde o
jogador guarda as montarias que não está criando. O servidor porta, nesta volta, só o terreno e o seu aviso ao cliente.

### 3.2 A tabela `cercados.txt`

O importador escreve `cercados.txt` a partir da tabela de cercados do dump (`world_base_mountparks`: `mapid`, `cellid`,
`size`, `priceBase`, `cellMount`, `cellporte`, `cellEnclos`, `sizeObj`). Uma linha por cercado; linhas vazias e as que
começam com `#` são puladas; linha que não lê recusa o arquivo todo, com o número da linha:

`<mapa>:<célula>:<tamanho>:<preço base>:<célula da montaria>:<porta>:<células dos objetos>:<máximo de objetos>`

- `células dos objetos`: números separados por `;`; os que não são maiores que zero são ignorados;
- um mapa aparece uma vez só.

O servidor lê `cercados.txt` da pasta de coleta (`--gather`); sem o arquivo, não há cercados (nada muda).

### 3.3 O aviso do cercado (`Rp`)

Quando o personagem pede o conteúdo de um mapa que tem cercado, o servidor envia, depois do estado do personagem:
`Rp<dono>;<preço>;<tamanho>;<máximo de objetos>;;`. Sem dono guardado, o dono é `0` e o preço é o preço base. (O jogo
acrescenta o nome e o emblema da guilda dona; a guilda não existe aqui, então o campo fica vazio.)

### 3.4 O que o jogo faz e ainda não está aqui (pendências)

- P-C1 (estábulo): o cliente abre o estábulo por uma ação de diálogo, recebe `ECK16|<montarias do estábulo>~<montarias
  criando>` e mexe nele por `Er<letra><número>`: `C` certificado para estábulo (a montaria do certificado, lida do efeito
  995, passa a ser do jogador e o certificado some; estábulo cheio: `Im1105`), `c` estábulo para certificado (nasce um
  item do certificado da cor, com os efeitos 995, 996 e 997 do número, do dono e do nome da montaria), `g` estábulo para
  equipada (só sem montaria equipada; montaria em gestação recusa; `Im1104` se não está no estábulo; resposta `Re+`, `Ee-`
  e `Rx`), `p` equipada para estábulo (só se a montaria não leva objetos: `Im1106`; desmonta antes). O estábulo guarda até
  100 montarias por jogador (cercado sem dono) ou 100 no total (cercado com dono). Ao fechar a troca, os certificados sem
  montaria que o jogador levar são tirados dele. A tabela de certificados por cor está em `mount_colors`. Sem o estábulo
  não há como o servidor dar uma montaria equipada a um jogador (só por código).
- P-C2 (criação): pôr a montaria para criar (`Ep`), tirá-la, os objetos de criação (durabilidade, máximo de objetos, o
  efeito de cada um sobre amor, maturidade e resistência), o cansaço que sobe com o movimento, o filhote (gestação, o
  sorteio da cor e das capacidades, os ancestrais) e a mensagem `Ee` do filhote.
- P-C3 (compra e venda): comprar o cercado (só o líder da guilda, depois de um tempo da guilda, dentro do limite de
  cercados da guilda, com o preço), vender (preço ou retirar), o dono, a guilda e o aviso `Rp` atualizado a quem está no mapa.
  Dependem de guildas.
- P-C4 (montarias no mapa): mostrar as montarias que criam como atores do mapa (`GM`) e os objetos de criação (`GDO`) quando
  o personagem entra no mapa; o movimento automático das montarias.
- P-C5: o descanso de 10 de cansaço por hora das montarias (seção 2, P-M2).
