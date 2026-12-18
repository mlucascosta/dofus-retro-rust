# 53 — Guildas e coletores (percepteurs)

Escopo: a guilda (criação, membros, patentes e direitos, convite, saída e expulsão, experiência dada pelos membros), o
nível e os pontos de bônus da guilda, e o coletor (percepteur) posto num mapa. Casas e baús de guilda não entram. Este
arquivo cresce por voltas; cada volta tem a sua seção. Regras do jogo; onde algo não está claro, fica fora e entra na
lista de pendências da seção.

**Estado: regras não provadas contra o servidor real rodando.**

## 1. Guilda: criação, membros, direitos, convite, saída

### 1.1 O que a comunidade descreve

Descrições de guias da comunidade dizem que a guilda se cria com o item guildalogema, que o criador escolhe o brasão
(fundo, cor, símbolo, cor) e o nome, que o nome não muda depois e não leva acento nem caractere especial (espaço e hífen
podem), e que o criador vira o líder. Dizem também que o líder dá direitos por membro e que cada membro escolhe uma
parte da experiência que ganha para dar à guilda. Isso bate com o jogo. Divergências, que ficam como pendência: a
comunidade fala em exigir nível 50 para pôr coletor e em limite de membros que sobe com o nível da guilda a partir de
140; o jogo daqui não exige nível e limita os membros a 40 mais o nível da guilda.

### 1.2 Mensagens

Do cliente: `gC<fundo>|<cor>|<símbolo>|<cor>|<nome>` (criar; os quatro números vão em base 10), `gV` (fecha o painel de
criação), `gIG`, `gIM`, `gIB` (pedem a guilda em geral, os membros, o painel de bônus), `gJR<nome>`, `gJK<id>`,
`gJE<id>` (convidar, aceitar, recusar), `gK<nome>` (expulsar; com o próprio nome, sai), `gP<id>|<patente>|<xp>|<direitos>`
(muda patente, parte da experiência e direitos de um membro).

Do servidor: `gn` (abre o painel de criação), `gC<resposta>` (`K` criada; `Ea` já tem guilda; `Ean` nome recusado;
`Eae` brasão em uso), `gV` (fecha o painel), `gS<nome>|<brasão em quatro campos>|<direitos em base 36>` (o personagem
está na guilda: ao entrar no jogo, ao criar, ao entrar e quando seus direitos mudam), `gIG...`, `gIM+...`, `gJ...`,
`gK...` (já lidas por `retro-protocol`; as respostas `gC`, `gV`, `gn` e os pedidos novos entram nesta volta).

### 1.3 Criar

Quem já está numa guilda recebe `gCEa`. Quem está em luta ou ocupado (diálogo, loja, banco, oficina) não é atendido. Um nome vazio também é recusado. O nome fica
recusado (`gCEan`) quando já existe uma guilda com ele (sem distinguir caixa), quando passa de 20 caracteres, quando
contém `mj`, `modo`, `fuck` ou `admin` (sem distinguir caixa), ou quando tem caractere fora de letra A-Z, hífen, espaço
e apóstrofo; hífens e espaços somados passam de três ao contar o quarto, o que recusa o nome (o jogo conta os dois no
mesmo contador de três). Um brasão já usado por outra guilda recusa a criação com `gCEae`. O brasão é guardado como
`fundo,cor,símbolo,cor` com cada número em base 36. No mapa do templo das guildas (mapa 2196) a criação exige o item
guildalogema (modelo 1575), que é gasto; em outro mapa o jogo não pede o item (a resposta de diálogo que abre o painel
é quem o gasta; ver pendências). Criada: a guilda nasce com nível 1, experiência 0, nenhum ponto de bônus, nenhum coletor
permitido, os doze feitiços de coletor (451 a 462) no nível 0 e as características 176 (prospecção) em 100, 158 (pods) em
1000 e 124 (sabedoria) em 0. O criador é o líder: patente 1, direitos 1 (todos), parte da experiência 0. Ele recebe `gS`,
`gCK` e `gV`.

### 1.4 Direitos

Os direitos são bits: 2 gerir bônus, 4 gerir direitos, 8 convidar, 16 expulsar, 32 gerir a divisão de experiência de todos,
64 gerir patentes, 128 pôr coletor, 256 gerir a própria parte da experiência, 512 coletar nos coletores, 4096 usar
cercados, 8192 arrumar cercados, 16384 gerir montarias dos outros. O valor 1 é o do líder e tem todos os direitos. `gS`
leva o número em base 36. Um bit fora desta lista é descartado ao guardar.

### 1.5 Convidar, aceitar, recusar

`gJR<nome>`: o personagem alvo precisa estar no jogo e quem convida precisa ter guilda, senão `gJEu`; alvo em
luta `gJEo` (o estado de troca ou de diálogo de outro jogador não é visível aqui; ver pendências); alvo já com guilda `gJEa`; quem convida sem o direito 8 (e sem ser líder) `gJEd`; guilda
com 40 mais o nível de membros já, `Im155;<limite>`. Aceito o pedido, os dois guardam o convite um do outro; quem convida
recebe `gJR<nome>` e o alvo `gJr<id>|<nome>|<guilda>`. `gJK<id>` com o id de quem convidou entra na guilda dele com
patente 0, parte 0 e direitos 0: quem convidou recebe `gJKa<nome>`, o novo membro recebe `gS` e `gJKj`. `gJE<id>`: quem
convidou recebe `gJEc`. Aqui o convite é apagado na recusa (o jogo não apaga; só um pacote forjado notaria).

### 1.6 Expulsar e sair

`gK<nome>`. Alvo de outra guilda: `gKEa`. Quem não tem o direito 16 e não é o alvo: `gKEd`. Alvo diferente de quem pede: o
líder não pode ser expulso (nada acontece); senão o alvo sai, quem pediu recebe `gKK<quem pediu>|<nome>` e o alvo, se está
no jogo, recebe `gKK<quem pediu>`. Alvo igual a quem pede: sai da guilda; o líder só sai quando é o único membro (o jogo
mostra um texto fixo quando não); sai com `gKK<nome>|<nome>`. A guilda que fica sem membros é apagada (com os seus
coletores, §3).

### 1.7 Mudar patente, parte da experiência e direitos (`gP`)

A parte da experiência vai de 0 a 90 (acima disso vale 90). O líder: ao mudar a si mesmo só a parte da experiência vale
(patente e direitos ficam); ao dar patente 1 a outro, o líder passa a patente 2 com todos os direitos (29694), e o outro
vira líder (patente 1, direitos 1) com a parte de experiência dele inalterada. Quem não é líder: se o alvo é o líder, só a
parte da experiência pode valer; senão a patente só muda com o direito 64 e nunca para 1; os direitos só mudam com o direito
4 e nunca para 1; a parte da experiência do próprio personagem só muda com o direito 256 ou 32; a de outro só com o direito
32. Depois o personagem que pediu recebe `gS` dele e o alvo no jogo também. Alvo de outra guilda: `gKEa`.

### 1.8 Painel de membros (`gIM+`)

Um membro por linha `id;nome;nível;figura;patente;experiência dada;parte;direitos;no jogo 1/0;alinhamento;horas desde a
última conexão`, com direitos em decimal. Alinhamento é 0 (o alinhamento ainda não existe aqui). Horas: dias inteiros desde
a última conexão vezes 24.

### 1.9 Guardar

Uma tabela `guildas` no arquivo do jogo (formato 9): por guilda, id, nome, brasão, nível, experiência, pontos de bônus,
coletores permitidos, feitiços, características, data de criação e os membros (personagem, patente, parte, experiência
dada, direitos, última conexão). Guarda-se ao fim de cada ação que muda a guilda.

### 1.10 Pendências desta volta

- A resposta de diálogo que abre o painel de criação: feita na §6.
- O texto que o jogo mostra quando o líder tenta sair com outros membros dentro.
- Alinhamento do membro; o de casa de guilda (alvo de expulsão perde a casa).
- Limite de membros como a comunidade descreve (a divergência da §1.1).

## 2. Experiência da guilda, nível e bônus

### 2.1 Experiência dada pelos membros

Cada membro tem uma parte, de 0 a 90 por cento (§1.7). Quando o personagem ganha experiência numa luta vencida, a parte vai
para a guilda e o personagem fica com o resto: a experiência do personagem cai de `xp * parte / 100` (o resto é truncado
para baixo). O que a guilda recebe é no máximo um décimo do que o personagem deu (`xp * parte / 100 * 0,10`) e cai com a
distância entre o nível do personagem e o da guilda: de 0 a 9 níveis, o máximo; de 10 a 30, o máximo menos `0,20 * máximo`
por cada dezena inteira da distância; de 31 a 69, o máximo menos `0,10 * máximo` por cada dezena inteira de `distância +
30`; 70 ou mais, um décimo do máximo. O valor é arredondado (meio para cima) e, se passar de 1.000.000, vale 1.486.215. A
guilda soma o valor, o membro soma o mesmo valor à experiência que já deu. A parte da guilda sai antes da parte da
montaria (§ 52 2.6). A mensagem de fim de luta (`GE`) leva o valor no campo da experiência da guilda (vazio quando é
zero). A comunidade descreve o mesmo: um décimo no máximo e uma redução a partir de 70 níveis de distância.

### 2.2 Nível

A tabela de experiência da guilda é a do personagem vezes dez (o dado do jogo diz `mult(10, tabela do personagem)`). A
guilda sobe de nível enquanto a experiência chega ao fim do nível em que está, até o nível 200, e cada nível dá 5 pontos
de bônus. Sem tabela o nível não muda. Depois do último valor da tabela o jogo continua subindo até 200 (o jogo real tem
200 níveis na tabela, então o caso só aparece com tabelas curtas).

### 2.3 Bônus

Só quem tem o direito 2 (ou é líder) gasta pontos. `gB<o quê>`: `p` prospecção (1 ponto, +1, até 500), `x` sabedoria (1
ponto, +1, até 400), `o` pods (1 ponto, +20, até 5000), `k` um coletor a mais (10 pontos, até 50). `gb<feitiço>`: 5
pontos sobem em 1 o nível de um dos doze feitiços do coletor (451 a 462), até o nível 5; o jogo tira os 5 pontos mesmo
no nível 5 e não sobe: aqui nada é tirado no nível 5 (a perda do jogo é um erro dele). Depois de gastar, o servidor manda
`gIB` de novo: `coletores permitidos|coletores postos|100*nível|nível|pods|prospecção|sabedoria|coletores permitidos|pontos|
preço do coletor|feitiço;nível|...` (feitiços em ordem de número). `gIG`: `válida|nível|piso|experiência|teto` com piso e
teto da tabela da guilda.

### 2.4 Pendências desta seção

- A resposta de diálogo que abre o painel de criação: feita na §6.
- Os painéis de cercados, casas e coletores (`gIF`, `gIH`, `gIT`) não são respondidos: cercados e casas ficam fora desta
  rodada; o de coletores entra na §3.
- O estado de troca ou diálogo do convidado não é visto por quem convida (o jogo diz "ocupado").
- Guildas 1 e 2 do jogo (as de alinhamento) têm "membros bastantes" sem tê-los; aqui não há essas guildas.
- Alinhamento do membro (sempre 0).

## 3. Coletores (percepteurs)

### 3.1 O que a comunidade descreve

Descrições de guias da comunidade dizem que o coletor é posto num mapa por um membro com o direito, que cada guilda tem
um número máximo deles (comprado com pontos de bônus), que um mapa não leva mais de um, que um coletor retirado deixa o
mapa esperando (nível da guilda vezes dez minutos) antes de aceitar outro, e que o coletor fica com uma parte do que as
lutas daquele mapa dão (experiência, kamas e itens, sendo os itens limitados pelos pods e puxados pela prospecção da
guilda). Isso bate com o jogo. Divergência (pendência): a comunidade fala em uma poção de invocação e em nível 50 do
personagem; o jogo daqui cobra kamas (mil mais dez por nível da guilda) e não pede nível.

### 3.2 Pôr (`gH`)

Quem põe precisa ter guilda, não estar em luta nem ocupado, ter o direito 128 (ou ser líder) e a guilda precisa ter dez
membros ou mais; senão nada acontece. Depois, nesta ordem: kamas menores que o preço (1000 + 10 por nível da guilda):
`Im182`; o mapa já tem coletor: `Im1168;1`; a guilda já tem todos os que pode (os dos pontos de bônus, §2.3): nada; o mapa
espera: `Im1167;<minutos que faltam>` (nível vezes dez minutos, contados desde o momento em que o coletor anterior foi
posto, em minutos inteiros). Posto: o preço sai dos kamas do personagem (`As` de novo), o mapa passa a esperar desde agora, o
coletor nasce na célula do personagem, virado para 3, com dois números de nome sorteados (1 a 129 e 1 a 227). Quem está no
mapa recebe o coletor como ator (`GM|+<célula>;3;0;<id>;<nome>;-6;6000^100;<nível>;<guilda>;<brasão>`); cada membro no
jogo recebe `gITM` (o painel, §3.5) e `gT S<nome>|<mapa>|<x>|<y>|<quem pôs>`. O número do ator vai de -10000 para baixo.

### 3.3 Tirar (`gF<id>`)

Quem tem o direito 128 e não está em luta nem ocupado tira o coletor da sua guilda (o jogo não olha de qual guilda ele é;
aqui só tira o da própria guilda). O mapa passa a esperar desde o momento em que o coletor foi posto, se já não esperava.
Quem está no mapa vê o ator sair (`GM|-<id>`); os membros recebem `gITM` e `gT R<nome>|<mapa>|<x>|<y>|<quem tirou>`. O que
ele guardava se perde (o jogo apaga os itens junto).

### 3.4 O que ele recolhe das lutas

Numa luta contra monstros num mapa com coletor, vencida pelos personagens, o coletor da guilda recebe: experiência igual a
um décimo do que um vencedor receberia com a sabedoria do coletor (metade do nível da guilda mais a característica 124);
kamas sorteados entre os totais dos monstros na ordem em que o jogo os passa à função (que espera o maior e o menor: o
sorteio cai de `máximo` para baixo por um número inteiro menor que a diferença, de modo que o menor total e o seguinte
quase nunca saem); e itens, sorteados com as regras de item da luta (só as ações -1 e -2, o teto contra a prospecção somada
dos personagens), com a chance de cada item vezes a prospecção da guilda sobre cem, no máximo uma vez cada regra. Só entra
o que couber: com os pods já cheios (peso dos itens guardados contra a característica 158) nada entra, e um item cujo peso
levaria aos pods ou além é deixado de fora. Itens iguais se somam. A experiência, os kamas e os itens ficam no coletor
até alguém recolher (§3.6). O jogo também credita ao coletor numa luta perdida, mas o crédito é zero (§6.3).

### 3.5 Painéis e avisos

`gIT` e a cada mudança: `gITM+<id>;<n1>,<n2>,<quem pôs>,<data>,,-1,<próxima>;<mapa em base 36>,<x>,<y>;<estado>;0;45000;7;`
por coletor, separados por `|` (o primeiro leva o `+`), ou `gITMnull` sem coletores; a data é em milissegundos e a próxima
é a data mais nível da guilda vezes dez minutos. As coordenadas do mapa só existem para os mapas dos zaaps; nos outros vão
`0,0` (pendência). `gIB` passa a dizer quantos coletores a guilda tem postos. Um membro que entra no mapa recebe os coletores
dele entre os atores.

### 3.6 Pendências desta seção

- Recolher: feito na §4.
- Atacar o coletor: feito na §5; defender: a lista de defensores (`gTJ`/`gTV`, `gITP`) está feita na §5.5, falta pô-los no time 1 ao começar a luta.
- Mapas em que o jogo não aceita coletor: os de arena entraram (§6.2); os sem pontos de início de luta, os marcados e o
  limite por subárea não estão nos dados daqui.
- A assinatura do jogador (o jogo recusa sem ela) não existe aqui.
- Texto de cada aviso `Im` que o cliente mostra.

## 4. Recolher um coletor (troca `ECK8`)

Esta seção é da volta de recolher; resolve a primeira pendência da §3.6.

### 4.1 Abrir (`ER8|<ator>`)

O pedido vale quando: o coletor existe, não está em luta, não está já numa troca (de outro membro), é da guilda de quem
pede e está no mapa de quem pede; caso contrário nada acontece. Quem pede precisa do direito 512 (ou ser líder); sem ele
recebe `Im1101` e nada abre. Quem está em luta, em diálogo, em loja, no banco, na oficina ou em troca com outro jogador
também não é atendido. Aberta a troca, o coletor fica marcado como em troca (nenhum outro membro o abre, e ele não entra
em luta) e o personagem recebe `ECK8|<ator>` e `EL<itens>G<kamas>` (cada item como no inventário, `O...;`, e os kamas só
quando não são zero). Como os itens do coletor não têm número de objeto próprio, o número que o cliente usa para cada
item na janela é o do modelo dele.

### 4.2 Tirar kamas e itens

Só há retirada: `EMG-<kamas>` (a soma só vale se o coletor tem ao menos esse tanto; senão nada acontece) passa os kamas ao
personagem, que recebe a ficha (`As`) e `EsKG<kamas que sobram>`. `EMO-<item>|<quantidade>`: a quantidade é cortada no que
o coletor guarda; o item chega ao personagem (soma-se ao objeto igual que ele já tenha, senão é um objeto novo, com
`ItemsAdded` ou `ItemQuantity`, como no banco), o coletor perde a quantidade, o cliente recebe `EsKO+` com o que resta ou
`EsKO-<item>` quando acabou, e a ficha de pods do personagem. Depositar (`EMG+`, `EMO+`) não faz nada. Cada retirada de
item é anotada no registro do aviso (§4.3); o jogo anota, para o item tirado só em parte, o que sobrou no coletor, e para o
item tirado por inteiro, o que havia (não o que saiu); isso é mantido. Cada retirada grava o coletor.

### 4.3 Fechar (`EV`)

Fechar a troca faz, nesta ordem: cada membro da guilda no jogo (quem fechou também) recebe o painel `gITM` (ainda com o
coletor: o jogo o manda antes de remover) e o aviso `gT G<nome>|.|<x>|<y>|<quem fechou>|<experiência do coletor><;modelo,
quantidade...>` (o registro das retiradas; nada depois da experiência quando não houve retirada); a experiência inteira
do coletor vai para a guilda (soma-se à experiência dada por quem fechou, e a guilda sobe de nível se chegar); o ator sai
do mapa (`GM|-<id>`, para todos no mapa); o mapa passa a esperar desde que o coletor foi posto, se já não esperava; o
coletor e o que ainda guardava somem; quem fechou recebe `EV`. O jogo trata o `EV` de quem sai de uma troca de coletor
assim sempre, mesmo sem ter tirado nada.

### 4.4 Pendências desta seção

- O jogo fecha a troca sozinho depois de cinco minutos (com o mesmo efeito de fechar, mas mandando o experiência da guilda
  uma vez por membro no jogo, o que parece erro); fica fora até haver relógio de sessão.
- Cair da conexão com a troca aberta: o jogo não deixa claro; aqui só se libera a marca de troca e o coletor fica.
- O jogo anota no registro mesmo item que o coletor não tinha; aqui não se anota (erro óbvio).
- O número de objeto dos itens do coletor na janela (aqui o do modelo).

## 5. Atacar um coletor (luta tipo 5)

Esta seção é da volta de atacar; resolve em parte a segunda pendência da §3.6.

### 5.1 Quem pode atacar e como começa (`GA909<ator>`)

O pedido vale para um personagem que não está em luta, não está em troca nem em diálogo, e não está morto (sem energia);
o coletor precisa existir, não estar em luta e estar no mapa do personagem; um coletor com uma troca aberta recusa com
`Im1180`. O jogo não olha a guilda de quem ataca: um membro da própria guilda também pode atacar o seu coletor. Não
existem aqui: assinatura vencida, o bloqueio de luta do servidor, a regra de agressão (`canAggro`); ficam fora. A luta
começa já na colocação, com o tempo de 45 segundos como nas lutas contra monstros; o atacante fica sozinho no time 0 e o
coletor sozinho no time 1. Quem está no mapa vê o ator do coletor sair (`GM|-<ator>`); o jogo também manda uma bandeira de
luta ao mapa, o que as lutas daqui ainda não fazem (pendência). Um coletor em luta não abre troca e não aparece como ator
para quem entra no mapa.

### 5.2 O coletor como lutador

Nível igual ao da guilda; vida máxima `100 * nível`; pontos de ação e de movimento 0 e iniciativa 0 (o jogo não dá
características-base ao coletor); resistência a cada um dos sete tipos de `min(50, nível / 2)`; feitiços os da guilda
(451 a 462) nos níveis dela, os de nível 0 deixados de fora. A IA do coletor (modelo 7) não está portada: o coletor não
joga (como um monstro sem IA). Sem recompensa de experiência nem de itens por morrer, e a luta não conta desafios. Linha
do lutador: `+<célula>;1;0;<ator>;<nome>;-6;6000^100;<nível>;1;2;4;<resistência>x7;<vida>;<PA>;<PM>;<time>` (as partes do
coletor são as do jogo; o fim segue o layout das linhas de monstro daqui, não conferido com o cliente).

### 5.3 Avisos à guilda

Ao começar, a cada membro no jogo: `gITM` (o painel), `gITp+<ator>|<id36>;<nome>;<nível>;0;` por atacante (lista dos
atacantes), `gITP+<ator>` (lista dos defensores, vazia) e `gA<A><nome>|.|<x>|<y>` (aviso). Ao acabar: `gITM` e `gA<S ou D><nome>|-1|<x>|<y>`
(`S` o coletor sobreviveu, `D` morreu). As coordenadas só existem para os mapas dos zaaps (0,0 nos outros, como na §3.5).

### 5.4 O fim

Os atacantes vencem quando o coletor morre (a luta acaba na hora, como a de monstros). Então o coletor sai da lista e do
mapa; o mapa passa a esperar desde que o coletor foi posto (§3.3); o que ele guardava vai para os vencedores: os kamas, o
jogo divide duas vezes pelo número de vencedores (o teto da divisão e depois o piso da parte de cada um); cada vencedor
leva `piso(itens / vencedores) + 1` dos itens do coletor, embaralhados, e cada item inteiro (a pilha toda); a experiência
do coletor, dividida (piso) pelos vencedores que têm guilda (qualquer guilda), vai para a guilda de cada um deles e para a
experiência que o vencedor deu (aparece na entrada de fim de luta, campo da guilda). Os vencedores não ganham experiência
própria. Se o coletor vence, ele fica no mapa, volta a ser ator, e os atacantes perdem como numa luta perdida (energia
etc.). A parte do coletor numa luta ganha contra monstros (§3.4) não se aplica.

### 5.5 Pendências desta seção

- Defender: feito em 18/12 (§6.5).
- A IA do coletor (modelo 7).
- A bandeira da luta no mapa e o contador `GJK` para quem está no mapa.
- O estado 2 (luta já começada) do painel `gITM`: o painel mostra 1 durante toda a luta; as vagas de defensor são sempre 7.
- A luta tipo 5 manda o fim com o tipo de desafio (0) no cabeçalho; mantido como o das lutas de monstros.

## 6. O painel de criação por diálogo, mapas proibidos e a luta perdida

Esta seção é da volta 3 (`gn`, mapas proibidos, crédito na luta perdida).

### 6.1 O painel de criação aberto por uma resposta de diálogo

Uma resposta de diálogo pode ter a ação de criar guilda (no arquivo de diálogos, `C` sem campos: `R<resposta>:C`; o
importador ainda não a escreve, vai como `X`). O diálogo termina (`DV`) e então: quem está em luta, em loja, no banco ou
na oficina não é atendido; quem já tem guilda recebe `gCEa`; quem tem o guildalogema (modelo 1575) recebe `gn`, perde uma
unidade do item (o jogo escreve a perda no aviso `Im022;-1~1575`, e a conta de remoção que ele faz com -1 na verdade soma
um; aqui tira-se um, como o aviso diz) e recebe o aviso `Im022;-1~1575`; quem não tem o item não recebe nada (o jogo mostra
um texto que não temos). O painel aberto assim já gastou o item: no mapa do templo (2196) a criação (`gC`, §1.3) cobra
outro guildalogema, como o jogo faz.

### 6.2 Mapas proibidos para o coletor

Depois de `Im1168;1` (o mapa já tem coletor) e antes do limite da guilda, a posição é recusada com `Im113` nos mapas de
arena 10131 a 10138 (o jogo compara o número do mapa com o texto da lista, de modo que números que são pedaço do texto
também seriam recusados; isso é um erro do jogo e aqui vale a lista). O jogo recusa também os mapas com menos de dois pontos
de início de luta e os marcados como sem coletor, e limita um coletor por subárea da guilda (`Im1168;1`, depois da espera);
o limite por subárea usa o dado do importador (§6.5); os mapas com menos de dois pontos de início e os marcados sem coletor continuam sem dado (pendência).

### 6.3 O crédito do coletor na luta perdida

Numa luta contra monstros num mapa com coletor, o jogo põe a entrada do coletor no fim da luta também quando os
personagens perdem. Ali a experiência, os kamas e os itens saem do que os perdedores dão (os totais vêm do lado perdedor,
que são os personagens: sem experiência de monstro, sem kamas, sem itens), então o crédito é zero. Aqui a entrada aparece
com zeros e o coletor não muda.

### 6.4 Pendências desta seção

- O importador escrever `C` para a ação de criar guilda dos diálogos.
- O texto mostrado a quem abre o painel sem o item.
- Os mapas sem pontos de início e os marcados sem coletor. O dado de subárea vem de `mapas-posicao.txt` (§6.5); enquanto o arquivo não estiver no pacote, a regra nunca recusa.

### 6.5 Limite por subárea, defensores, IA e cercado da guilda (18/12)

- **Subárea.** Depois da espera, o jogo recusa o coletor com `Im1168;1` quando a guilda já tem outro na mesma subárea do
  mapa. O servidor tem a regra (`Collectors::subarea_taken`) e a tabela de posição dos mapas (`mapas-posicao.txt`, `load_map_positions`, spec 46 §31): a subárea de cada mapa vem dela, e
  as coordenadas dos avisos (`gITM`, `gA`) também (antes só as dos zaaps). Sem o arquivo a regra nunca recusa e as
  coordenadas voltam às dos zaaps.
- **Defensores (`gTJ<id>`, `gTV<id>`).** Quem tem guilda e está livre (fora de luta, conversa, loja, banco, oficina) entra na
  lista de defensores de um coletor da guilda que está em luta, até oito (o tamanho do time); sai com `gTV`. Entrar duas vezes
  não vale. A lista some quando a luta acaba. A guilda recebe `gITP+<coletor>|<id36>;<nome>;<figura>;<nível>;<cores em base
  36>;` a cada mudança. **No time (T283).** Quando o último atacante fica pronto, ou o tempo de colocação acaba, os defensores
  da lista que estão no jogo e fora de luta entram no time 1 numa casa livre dele, prontos, vindos de qualquer mapa (a sessão
  do defensor adota a luta e o mapa dela na linha seguinte); quem não pode entrar sai da lista; cada um da lista recebe
  `gITP-<coletor>|<id36>`. Os defensores ficam do lado do coletor: se ele morre, os atacantes dividem o que ele guardava
  (o resto da §5.4 só vale para os atacantes) e os defensores perdem como o lado perdedor (energia, arma); se ele vence, os
  defensores ganham e os atacantes perdem. O `GE` marca o lado de cada um (2 vencedor, 0 perdedor) quando há defensores.
  A IA 7 já escolhe inimigos por time. Stand-in: o jogo dá mais 15 s de colocação depois da entrada dos defensores; aqui a
  luta começa na hora.
- **IA do coletor (modelo 7).** Sete passos por turno, numa fase que sobe um a cada passo com inimigo: fase 0 usa um dos feitiços
  de reforço (461, 451 a 454) em si e fica na fase enquanto restar outro; fase 1 usa 460 num inimigo a até doze casas com mais
  de um efeito; fase 2 usa o primeiro ataque (458, 456, 457, 462) que alcança o inimigo mais perto (458, a pedra, só onde
  atinge dois ou mais); fase 3 usa 459 em si; fase 4 foge dos inimigos. Sem inimigo, foge e a fase não sobe. Aqui não há andar
  até o alcance e o inimigo do debuff é o primeiro da ordem de luta.
- **`gf<mapa>`.** Teleporte ao cercado da guilda: sem guilda ou cercado de outra guilda, `Im1135`; sem o item de modelo 9035,
  `Im1159`; com ele, gasta um (`Im022;1~9035`) e vai à casa do cercado. Em luta ou ocupado, nada.
