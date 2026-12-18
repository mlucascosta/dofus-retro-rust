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

Se o estado do familiar ainda não tem a poção, o jogo põe o efeito 940 (`3ac#1##1`) no item, manda `Im032` e mostra o
item de novo. A poção não é gasta. O estado do familiar (a marca que o teto de 110 por cento lê, 1.5) não muda: só é
ligada quando o familiar nasce de um item com o efeito, então dar a poção de novo repete `Im032`. O servidor faz o mesmo.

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

- P-F1: (resolvida em 27/11) a poção segue o jogo: só o item é marcado, o estado não muda (1.7).
- P-F2: (resolvida na seção 7.9, T289) a troca com o NPC que ressuscita o familiar.
- P-F3: o uso do item de poção pelo menu do item (ação de uso) fica pendente; só a alimentação pela posição está feita.
- P-F4: o jogo percorre as características de um familiar por uma tabela de espalhamento; o servidor as percorre em ordem
  crescente de número. Só importa quando uma comida aparece em duas características.
- P-F5: a data da última refeição é mostrada em UTC (o jogo usa o relógio do servidor).
- P-F7: (parte resolvida na seção 6) um familiar novo nasce sem as características do modelo; a criação perfeita pelo `jet` fica
  pendente (P-F10).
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

- P-M1: (resolvida na seção 5) o certificado, o estábulo e o equipar existem; a criação (P-C2) segue pendente.
- P-M2: o descanso do cansaço (o jogo tira 10 de cansaço de toda montaria a cada hora) e o cansaço que sobe no cercado ficam
  pendentes, com o cercado.
- P-M3: (a parte do mapa foi resolvida na seção 7.9; a luta segue pendente) a aparência do personagem montado no mapa e na luta (a montaria no desenho) e o aviso aos outros jogadores ficam
  pendentes: o servidor ainda não reenvia o personagem no mapa.
- P-M4: a opção de servidor "assinatura" (o jogo recusa montar com `Im1115`) e a casa (`Im1117`) não existem aqui.
- P-M5: (resolvida na seção 4) a porcentagem fica no personagem.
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

## 4. A porcentagem de experiência no personagem (rodada 3, volta 1)

Resolve P-M5. No jogo a porcentagem que o personagem dá à montaria (0 a 90) é um campo do **personagem**, não da montaria.
Por isso:

- o personagem tem o campo `porcentagem da montaria`, de 0 a 90, que começa em 0 e vale com ou sem montaria equipada;
- `Rx<n>` grava `n` (limitado a 0..90) no personagem, mesmo sem montaria, e responde `Rx<n>`;
- a experiência da luta (2.6) usa a porcentagem do personagem; trocar de montaria não a muda;
- soltar a montaria (`Rf`) não zera a porcentagem; só a perda da montaria por reinício do personagem a zera, o que não existe aqui;
- ao escolher o personagem o jogo envia, antes da ficha de seleção, `Re+<pacote>` se há montaria equipada e depois sempre
  `Rx<n>`; o servidor faz o mesmo;
- guarda (formato 7): o registro do personagem ganha a porcentagem (versão 3) e o da montaria deixa de tê-la (versão 2).
  Na migração do formato 6, cada personagem recebe a porcentagem da sua montaria equipada, ou 0 se não tem; o
  jogo não oferece outro valor, o padrão do jogo é 0.

P-M5 fica resolvida.

## 5. O estábulo e o certificado de montaria (rodada 3, volta 2)

Resolve a parte do estábulo de P-C1 e P-M1. A criação (`Ep`, objetos, filhotes) e a compra do cercado continuam
pendentes (P-C2, P-C3).

### 5.1 Onde uma montaria está

Uma montaria está em um de quatro lugares: **equipada** (o personagem a leva), **no estábulo** de um cercado, **criando**
(P-C2, não existe aqui) ou **no certificado** (um item do jogador). O servidor guarda o lugar: equipada (`equipada`), ou o
mapa do cercado em que está no estábulo; sem nenhum dos dois ela é a de um certificado. Guarda (formato 8; ver também a seção 4): o registro da
montaria passa à versão 3 e ganha o mapa do estábulo (vazio = nenhum); a versão 2 lê-se sem estábulo.

### 5.2 O certificado

É um item de tipo 97 (o modelo vem da cor, tabela `mount_colors`). Leva três efeitos: `3e3` (995) com o número da montaria,
`3e4` (996) com o nome do dono e `3e5` (997) com o nome da montaria. O texto do item é, nessa ordem,
`3e4####<dono>,3e5####<nome>,3e3#<número em hexa>###0d0+<número>`. A montaria de um certificado é a de número igual ao
efeito 995. Cor sem certificado na tabela: nada acontece.

**Certificado ganho na luta (T294).** O item de certificado que cai de uma luta (`combat.rs`) traz uma montaria nova da cor do modelo, no máximo (nível 100, amor e resistência 10 000, energia e maturidade cheias; `Mount::to_max`), do jogador que ganhou, e os três efeitos acima; cada certificado é um objeto próprio (`stable::win_certificate`). Os outros caminhos de criação (loja, ação de diálogo, console) seguem como na referência: o certificado nasce só com o texto do modelo e a saída do estábulo o tira da bolsa (§5, saída do estábulo). A troca com NPC que cria a montaria na referência não existe aqui.

### 5.3 Abrir o estábulo

Uma resposta de diálogo com a ação `S` (no jogo, a ação 70) abre o estábulo. O cercado é o do mapa 8743, ou o do mapa 8848
quando o personagem está no mapa 10332; se esse cercado não existe, nada abre. O servidor responde
`ECK16|<montarias do estábulo do jogador, sem os filhotes de tamanho 50, separadas por ;>~<montarias criando>` (a lista de
criação fica vazia) e, para cada filhote de tamanho 50 do jogador no estábulo, `Ee~<pacote>`. A troca fica aberta até `EV`.
O jogo também recusa (`Im183`) quem tem 5 ou mais de desonra, e confere o direito de usar o cercado da guilda: sem honra
nem guilda aqui, isso fica pendente. O jogo manda os filhotes meio segundo depois do `ECK`; o servidor os manda logo em seguida.

### 5.4 Os pacotes `Er<letra><número>` (só com o estábulo aberto)

O cercado que vale é o do mapa em que o personagem está, ou o fixo da seção 5.3 se o mapa não tem cercado. O estábulo está
cheio quando o jogador tem 100 montarias nele (cercado sem dono, o único caso daqui).

- `C` (certificado para estábulo, número = item): o item tem de estar na bolsa. Estábulo cheio: `Im1105`. A montaria é a do
  efeito 995; se não existe, nada. Senão ela passa a ser do jogador, o item some (`OR<item>`), a montaria entra no estábulo
  e vem `Ee+<pacote>` (ou `Ee~` se for filhote de tamanho 50).
- `c` (estábulo para certificado, número = montaria): ela tem de estar no estábulo; senão nada. Sai do estábulo, nasce o
  certificado da cor (com os efeitos de 5.2, dono = o personagem) e vem o item (`OAKO`), depois `Ee-<número>`.
- `g` (estábulo para equipada): montaria que não está no estábulo: `Im1104`. Com montaria equipada, ou montaria em gestação
  (nunca há aqui): `BN`. Senão ela passa a ser do jogador, equipada, e vêm `Re+<pacote>`, `Ee-<número>` e `Rx<n>`.
- `p` (equipada para estábulo, número = a montaria equipada): estábulo cheio: `Im1105`. Montaria com objetos: `Im1106` (não
  há objetos de montaria aqui, nunca ocorre). Montado, desmonta primeiro (como `Rr`). Depois a montaria vai ao estábulo e
  vêm `Ee+<pacote>` (ou `Ee~`), `Re-` e `Rx<n>`.

Ao sair da troca (`EV`) o jogo responde `EV` e tira da bolsa, com `OR`, todo certificado (tipo 97) cuja montaria do efeito 995
não existe.

### 5.5 Divergências e pendências desta volta

- P-S1: o jogo não confere o dono ao tirar ou equipar do estábulo, e o estábulo de um cercado sem dono é uma lista só, de
  todos os jogadores; o servidor só aceita montarias do próprio jogador (um cliente que mande o número de outra montaria não a
  leva). Também não deixa uma montaria estar em dois lugares: o certificado só vale se a montaria é a de um certificado.
- P-S2: a lista `ECK16` do jogo põe um `;` a mais por montaria de outro jogador no mesmo estábulo; o servidor só junta as do
  jogador. A ordem é a do número da montaria (o jogo usa a ordem de entrada no estábulo).
- P-S3: o cercado com dono (limite de 100 no total), o estábulo da guilda e a lista das montarias criando dependem de P-C2 e P-C3.
- P-S4: ao pôr a montaria no estábulo com a montaria cansada demais para desmontar, o jogo deixa o personagem "montado" sem
  montaria; o servidor o deixa a pé.
- P-S5: o jogo, ao abrir o estábulo pela ação 70, também confere se há filhote a nascer (`checkBaby`): é da criação (P-C2).
- P-S6: o jogo cria a montaria de um certificado entregue como presente da conta (castrada e no máximo); presentes não existem
  aqui, então só vale o certificado de uma montaria que existe.

## 6. O familiar novo (rodada 3, volta 3)

Resolve a parte clara de P-F7. Ao criar um objeto de familiar (tipo 18) por qualquer caminho normal (loja, drop, ofício,
presente de NPC), o jogo **não** copia o texto de efeitos do modelo: o objeto nasce sem nenhuma característica numérica;
só o estado (vida 10, data 0, corpulência 0) existe, e o servidor o mostra ao primeiro uso (1.3). As características
chegam com as refeições. Só a criação "perfeita" (o console, com o máximo) dá características ao nascer: o jogo as tira do
campo `jet` do modelo (uma das opções separadas por `|`, com a mesma chance), no valor máximo de cada efeito. Essa parte
fica pendente: o `jet` não está em `familiares.txt` (P-F10). O objeto perfeito mantém o texto do modelo, como antes.

Pendências desta volta:

- P-F10: o campo `jet` de `familiares.txt` (importador e criação perfeita, acima).
- P-F2 e P-F3 continuam pendentes por razões que não são de familiar: a troca do fantasma com o NPC depende de uma ação de
  diálogo de troca de item que o servidor não tem, e o uso de um item pelo menu (`OU`) não existe no servidor (só o
  mover para a posição do familiar); a regra do jogo para a poção (marcar só o item, só se o item do familiar vestido
  está nas condições do modelo da poção, e só fora de luta) é a da seção 1.7 e o menu de uso a reaproveitará.
- P-M6 (a energia cair ao entrar em luta com cansaço alto) e P-M2 (o descanso do cansaço) seguem pendentes: não foram lidos
  nesta rodada com o rigor das outras regras, e a luta e o relógio de montarias não existem aqui.

## 7. Criação, cercados e os pacotes `R` restantes (S15, 18/12)

Com esta seção os 11 pacotes `R` existem (`Rd`, `Rp`, `Rf`, `Rn`, `Rr`, `Rx`, `Rc`, `Rb`, `Rs`, `Rv`, `Ro`). Código:
`game_server::breeding` (regras puras, testadas com sorteios fixos), `session/park.rs` (pacotes), `mounts` (estado) e
`retro_game::mount_panels` (modelo do cliente). Textos de jogador em `retro_game::texts`.

### 7.1 Pacotes

- `Rb` (comprar o cercado do mapa): recusa, nesta ordem, `Im197` (preço 0, não está à venda), `Im1135` (sem guilda), `Im198` (não
  é o líder), aviso de espera (guilda com até uma hora de vida), `Im1103` (limite de cercados: nível da guilda ÷ 10), `Im182`
  (kamas). Dá certo: tira os kamas, paga ao dono antigo no banco da conta dele, passa dono e guilda, o preço volta a 0 (fora
  de venda) e o aviso `Rp` novo vai a todos do mapa.
- `Rs<preço>` (pôr à venda ou tirar): só do dono e só com o cercado sem montarias (aviso próprio); `Im194` sem dono, `Im195` quem
  não é o dono. O aviso `Rp` novo vai ao mapa.
- `Rv`: o servidor responde `Rv` e o painel de venda fecha.
- `Ro<célula>` (tirar o objeto de criação): sem guilda a resposta é vazia; sem o direito de cercados `Im193`. O objeto volta ao
  inventário com o efeito de durabilidade (`32c####` + durabilidade em hexadecimal) e o servidor manda `GDO+` de remoção da
  célula.
- `Rp<número>` (do cliente, com cauda `|…` ignorada): descreve uma montaria do cercado como `Rd`.
- `Ef`: com o estábulo aberto, `Efp<número>` leva a montaria do estábulo ao cercado e `Efg<número>` a traz de volta; a resposta
  é `Ef+<pacote>` ou `Ef-<número>`. O cercado cheio dá `Im1107` (o limite é o tamanho do cercado; o estábulo tem o seu).

### 7.2 Objetos de criação

Cada modelo é de um tipo: maturidade, resistência, energia, amor, serenidade ou calma (faixas em `breeding::kind_of`). A montaria
só usa o objeto se não estiver no limite de cansaço (240) nem pronta para cruzar. Cada uso gasta 1 de durabilidade (alguns modelos não
gastam), dá o efeito do tipo multiplicado pelo fator de cansaço (`fatigue_factor`, 1,0 até 160 e subindo até 3,0; 0 no limite),
soma 1 de cansaço e puxa a serenidade em 2 (para baixo no macho, para cima na fêmea). Maturidade só vale com a serenidade perto de 0
e faz o filhote crescer ao chegar perto do máximo; resistência só com serenidade abaixo de 0; amor só acima de 0. A capacidade
correspondente soma 1 ao ganho. `ParkState::place` guarda as recusas de pôr o objeto (sem guilda, sem direito, célula errada ou
ocupada, cercado cheio).

### 7.3 Cansaço, descanso e o relógio

A cada hora toda montaria perde 10 de cansaço (`rest_hour`, `rest_all`; resolve P-M2 e P-C5). O servidor, a cada 30 s, deixa cada
montaria de cada cercado usar um objeto sorteado e cruza as que podem (`breeding::tick`), e manda a durabilidade nova ao mapa. O
estado de movimento é aproximado: no jogo a montaria anda pelo cercado e usa o objeto da célula vizinha; aqui o sorteio faz esse papel.

### 7.4 Pareamento, gestação e filhotes

Fêmea e macho de sexos diferentes, ambos prontos (nível, amor e resistência altos, reprodução abaixo de 20 e não castrados)
cruzam: cada um paga 500 de amor e de resistência, a fêmea guarda a data e o par, o macho conta a reprodução na hora e a fêmea no
parto. O parto vem depois de `gestation_hours` (média entre 36 e 12 horas pela geração); passada uma semana do prazo a ninhada é
perdida. A ninhada é de 1 ou 2 (a capacidade de reprodução soma 1 por pai). A cor do filhote vem da tabela de cruzamentos
(`CROSSINGS`) ou de um ancestral sorteado; os ancestrais são os 14 da mãe e do pai embaralhados em geração; o filhote nasce com
tamanho 50, nível 1 e serenidade 5000, no estábulo do cercado, e pode ganhar uma capacidade sorteada ou herdada. O macho ou a
fêmea selvagem some depois do parto. Os filhotes são contados ao abrir o estábulo (`Im1111` com a quantidade, `Im1105`, `Im1112`).
Resolve P-S5 e a parte de gestação de P-C2.

### 7.5 Persistência

A montaria guarda no banco (formato de montaria versão 4) se está criando, a data da gestação e a companheira. O estado do
cercado (dono, guilda, preço, objetos) é gravado desde a T281 (spec 49 §13).

### 7.6 Ressurreição do familiar

`pets::resurrect_ghost` gasta um item de ressurreição (modelo 8012) do saco, volta o modelo vivo, 1 de vida, corpulência 0 e refeição
nova, e devolve o objeto com os efeitos. A troca com o NPC (P-F2) chama a regra desde a T289 (7.9).

### 7.7 Cliente

`retro_game::mount_panels` (`UI_Mount`, `UI_MountStorage`, `UI_MountParkSale`, `UI_MountViewer`, `UI_MountAncestorsViewer`): estado do
estábulo e do cercado (`ECK16`, `Ee`, `Ef`, `Rd`, `Rv`) em `GameState::mounts` e os cliques que viram pacotes (`Efp`/`Efg`, `Rs`,
`Rv`, `Rb`, `Rp`, `Ro`). O desenho não entra.

### 7.8 Pendências

- P-C2b, P-C6, P-F2: resolvidas na seção 7.9 (T289).
- P-C4: resolvida em parte (7.9): as montarias são atores do mapa; falta o caminho: a montaria não anda sozinha pelo cercado.

### 7.9 Objetos postos, montaria no mapa e troca do fantasma (T289, 18/12/2026)

- **`OU<objeto>|<alvo>|<célula>`** (`UseItemAt`): põe um objeto de criação (modelo das faixas de `kind_of`) na célula do cercado do
  mapa. Recusas, nesta ordem: sem guilda e célula que não leva objeto ou já ocupada, resposta `BN`; sem o direito de cercados
  `Im193`; cercado com todos os objetos `Im1107`. Dá certo: um objeto sai da bolsa, `Im022;1~<modelo>`, `GDO+<célula>;<modelo>;1;<dur>;<máx>`
  ao mapa. A durabilidade vem do efeito `32c#<máx>#<agora>#<máx>` do objeto (em hexadecimal); a forma `32c####<agora>` (a que o `Ro`
  escreve) tem só o agora e o máximo vem do modelo; sem efeito o objeto é novo e tem a durabilidade do modelo. Qualquer outro
  objeto com `OU` e alvo segue o uso de antes.
- **Montaria no cercado como ator do mapa**: `GM|+<célula>;1;0;<número>;<nome>;-9;<7002 ou 7005 (cor 88)>^<tamanho>;<dono>;<nível>;<cor>`
  (`breeding::pen_actor`; o dono vazio mostra "Sem dono"). Quem entra no mapa as recebe junto dos outros atores; `Efp` manda o
  `GM|+` ao mapa do cercado e `Efg` o `GM|-`. A célula é a de partida do cercado (`mount_cell`).
- **Montaria montada**: o campo da montaria do ator do personagem (`Actor::set_mount`) leva a cor da montaria e, se ela tem a
  capacidade 9, as três cores do personagem em decimal (`10,-1,-1,-1`). Montar e desmontar manda `GM|~` ao mapa (quem monta
  também), e quem entra montado aparece assim. Não se manda nada quando a energia acaba na troca (`Im1114`).
- **`Im0111;~x,y`**: o macho selvagem que cruza e sai do cercado (`Schedule::left`, consumido pelo relógio) some do mapa (`GM|-`)
  e o dono, se está no jogo, recebe o aviso com as coordenadas do mapa, `Ee-<número>` e `Ef-<número>`.
- **Troca do fantasma (`session/ghost.rs`)**: `ER17|<npc>` abre a janela (`ECK9|<npc>`) se o NPC está no mapa; `EMO+`/`EMO-` põem e
  tiram objetos (a quantidade cabe no que a bolsa tem); com o fantasma e um item de ressurreição, um de cada, o NPC mostra o familiar
  vivo; `EK` com os dois no lugar chama `resurrect_ghost`, manda o objeto de novo (`OCO`) e fecha com `EVa`; `EV` fecha sem mudar a bolsa.
  A mudança de qualquer objeto tira a marca de pronto.
- **Fica de fora**: o caminho automático da montaria pelo cercado (cada uma fica na célula de partida).

Testes: `session/park.rs` (montaria no cercado como ator ao entrar e ao sair, `OU` com as três recusas, objetos do cercado ao entrar, aviso do
macho que saiu), `session/mount.rs` (montar mostra a montaria ao mapa e à entrada), `session/ghost.rs`, `breeding/tests.rs` (o relógio
registra o macho que saiu; o ator do cercado), `retro-protocol/tests` (`OU` com célula; campo da montaria do ator).
