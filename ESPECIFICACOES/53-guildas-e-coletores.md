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

- A resposta de diálogo que abre o painel de criação (consome o guildalogema e manda `gn`).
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

- A resposta de diálogo que abre o painel de criação (a resposta com o item); sem ela o painel só abre pelo cliente que
  já o tem.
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
até alguém recolher (§3.6). O jogo também credita ao coletor numa luta perdida; isso fica como pendência (não está claro
que seja intencional).

### 3.5 Painéis e avisos

`gIT` e a cada mudança: `gITM+<id>;<n1>,<n2>,<quem pôs>,<data>,,-1,<próxima>;<mapa em base 36>,<x>,<y>;<estado>;0;45000;7;`
por coletor, separados por `|` (o primeiro leva o `+`), ou `gITMnull` sem coletores; a data é em milissegundos e a próxima
é a data mais nível da guilda vezes dez minutos. As coordenadas do mapa só existem para os mapas dos zaaps; nos outros vão
`0,0` (pendência). `gIB` passa a dizer quantos coletores a guilda tem postos. Um membro que entra no mapa recebe os coletores
dele entre os atores.

### 3.6 Pendências desta seção

- Recolher: abrir a troca com o coletor (`ECK8`), tirar itens e kamas e fechar (o jogo então manda a experiência do coletor
  à guilda, mostra o aviso `gT G...` e remove o coletor).
- Atacar e defender o coletor (luta contra coletor, `gITp`, `gITP`, `gITJ`/`gITV`, o contador de 45 segundos): precisa de
  um tipo de luta que não existe aqui.
- Mapas em que o jogo não aceita coletor: sem pontos de início de luta, os de arena e os marcados; o limite de um coletor por
  subárea da guilda. Nada disso está nos dados daqui.
- A assinatura do jogador (o jogo recusa sem ela) não existe aqui.
- Texto de cada aviso `Im` que o cliente mostra.
