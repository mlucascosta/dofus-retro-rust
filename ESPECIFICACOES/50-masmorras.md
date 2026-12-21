# 50 — Masmorras (dungeons)

Uma masmorra é uma fila de salas. Cada sala tem um grupo de monstros fixo; vencê-lo leva o grupo vencedor para a sala
seguinte; a última sala tem o chefe. Esta seção trata de: a entrada (o guardião da porta, a chave e o chaveiro), a
passagem de sala em sala depois da vitória, o que acontece com quem perde ou morre lá dentro, e as tabelas que o
importador escreve para isso.

**Estado: regras não provadas contra o servidor real rodando.** O que está aqui foi conferido na descrição das regras
do jogo e na leitura dos scripts de dados; ainda não foi visto num cliente de Dofus Retro.

## 1. O que a comunidade descreve

Uma fonte da comunidade (artigo de guia sobre masmorras, em francês) diz que a masmorra se entra de graça, com uma
chave ou chaveiro, com um item específico ou por uma missão; que a maioria das chaves cai do chefe ou de monstros fora
da masmorra; que o chaveiro, entregue pelo NPC do templo da classe, abre todas as masmorras menos uma, uma vez por
semana; e que a masmorra é uma série de salas em que se vence o grupo da sala para avançar. A fonte não diz se a chave
é gasta na entrada, nem o que acontece ao sair, perder ou morrer. Para isso vale o jogo (as regras abaixo).

## 2. Entrada: o guardião e a chave

Cada masmorra tem: o item da chave, a pergunta do guardião, a resposta "usar a chave", a resposta "usar o chaveiro" e o
destino (mapa e célula da primeira sala). Regras do jogo:

1. Ao falar com o guardião, a pergunta da masmorra é mostrada. As respostas oferecidas **não** são as da tabela de
   diálogos: são calculadas na hora. A resposta da chave só aparece se o personagem leva pelo menos 1 do item da chave;
   a resposta do chaveiro só aparece se o chaveiro do personagem guarda a chave desta masmorra. Sem nenhuma das duas, a
   pergunta aparece sem respostas (o jogador só pode sair).
2. Responder "usar a chave" tira 1 do item da chave e, se tirou, leva o personagem ao destino. Se não tinha a chave,
   nada acontece. Nos dois casos o diálogo termina.
3. Responder "usar o chaveiro" tira esta chave do chaveiro e, se tirou, leva ao destino. O chaveiro guarda chaves como
   efeitos de texto do tipo 814 (`32e###<número da chave em hexadecimal minúsculo>`, um efeito por chave); usar a
   chave tira todos os efeitos iguais àquele número. O item do chaveiro é o modelo 10207. Se a chave não estava lá, nada
   acontece. O diálogo termina.
4. A chave é gasta **na entrada**, ao responder; o teletransporte é o mesmo de uma resposta de diálogo que teletransporta
   (spec 18 §7).
5. Não há nenhuma outra condição de entrada (nível, grupo, missão) nesse caminho do jogo.

**Linha da primeira masmorra (a do mapa 10360, onde está o grupo fixo do 973; tabela gerada em 07/12 pelo importador
`--only dungeons` sobre os scripts do servidor de referência):** a criação da masmorra no script dá a chave **8545**, a
pergunta **3828**, a resposta **3358**, igual para a chave e para o chaveiro (a **3359** é só a recusa: fecha o diálogo e a chave fica na mochila), e o destino **mapa 10360, célula 364**;
a sala vem como `S10360:10361:379` (vencer no 10360 leva ao 10361, célula 379). as salas seguintes da tabela são `S10361:10362:320`, `S10362:10363:305` e `S10363:10364:305`; as células de grupo dessas salas não estão no pacote de dados. O pacote regenerado traz a linha `E886:3828:8545:3358:3358:10360:364:1` (guardião de modelo 886; chave e chaveiro
respondem a 3358; a 3359 só recusa).

Há guardiões em duas formas nos scripts: a forma padrão (a primeira pergunta do NPC já é a da masmorra) e uma forma
com pergunta de abertura (o NPC abre com uma pergunta fixa, e uma resposta dela leva à da masmorra; são poucos NPCs).
Nas duas, a pergunta da masmorra recebe as respostas calculadas (regra 1) e as respostas da chave e do chaveiro fazem o
que dizem as regras 2 e 3. Na forma padrão a primeira pergunta do NPC é a da masmorra, sem olhar a tabela de diálogos;
na forma com abertura a primeira pergunta e a passagem para a da masmorra continuam as da tabela de diálogos (P-M1).
Duas masmorras têm a mesma pergunta mas respostas e chaves diferentes, por isso o registro é por modelo de NPC: o
guardião que fala decide qual masmorra vale.

## 3. De sala em sala

- O grupo de cada sala é **fixo**: tem célula e composição definidas no script da masmorra, cada monstro com a lista de
  graus possíveis (o grau é sorteado entre os da lista, com a mesma chance, quando o grupo é montado). Esses grupos
  entram na tabela de grupos dos mapas (`grupos-mapas.txt`, spec 46 §6.16) como grupos fixos, com o tempo de volta da
  tabela de grupos fixos do dump (spec 46 §6.19).
- Cada sala tem um destino de vitória (mapa e célula da sala seguinte). Quando uma luta contra monstros **numa dessas
  salas** termina com vitória do personagem, ele é levado ao destino. Só os vencedores são levados; quem perdeu não é.
  Vale para toda luta contra monstros naquele mapa (não só contra o grupo fixo). Salas sem grupo fixo (só o destino)
  também têm essa regra.
- No jogo o teletransporte acontece quando o cliente pede as informações do mapa depois da tela de fim de luta; para um
  personagem desconectado, na hora. No servidor o efeito é o mesmo: o fim da luta (`GE`) já deixa o personagem na célula
  do destino e manda os dados do novo mapa, como já se faz com quem volta ao ponto de salvamento.
- A última sala dá, ao vencer, num destino que já é a sala do tesouro ou a saída: é só mais um destino da tabela.

**Primeira sala (mapa, grupo e ficha grau 1):** o mapa e a célula da primeira sala são o `destino` do guardião
(spec 50 §2), fixado pelo script da masmorra (spec 50 §6); o teste de sessão usa um mapa de sala sintético, porque esse
mapa não vem numa linha de ficha do pacote. O grupo fixo da sala é **um 973**, o monstro da classe do tutorial
(spec 31 §3, §11), grau 1. Linhas grau 1 do pacote de dados: `monstros.txt` `973:1:1571:100:-1:-1:-1:1:1`;
`monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1` (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no
nível 1); `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (o feitiço de nível baixo da classe 8, 4 PA, alcance 1, 1 a 2 de
dano neutro), `250:1:4:1:2:1:127,1,-1` (drena PA) e `259:1:3:1:1:0:100,1,5` (1 a 5 de dano).

**Sala seguinte (mapa, grupo e ficha grau 1):** o mapa e a célula da sala seguinte são o destino de vitória da
primeira sala (spec 50 §3), fixado pelo script da masmorra (spec 50 §6); o teste de sessão usa um mapa de sala
sintético, porque esse mapa não vem numa linha de ficha do pacote. O grupo fixo da sala é **um 1002**, o chefe da
primeira masmorra (figura 20, nível 10; o monstro que o NPC 880 enfrenta na missão 191, spec 31 §20), grau 1. Linhas
grau 1 do pacote de dados: `monstros.txt` `1002:1:20:100:-1:-1:-1:10` (8 campos, sem IA: a IA fica 0);
`monstros-fichas.txt` `1002:1:10:70:1:1:0:5,5,5,5,5,2,2:35@1,34@1` (vida 70, 1 PA, 1 PM, feitiços 35 e 34 no nível 1);
`feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (o feitiço de nível baixo da classe 8, 4 PA, alcance 1, 1 a 2 de dano
neutro), `34:1:5:1:1:1:181,43,1` e `35:1:6:1:1:1:181,36,1` (os dois feitiços do chefe, 5 e 6 PA, efeito 181 de
invocação).

**No servidor em Rust (30/11):** um teste de sessão (`crates/game-server/src/session/dungeon.rs`) joga a primeira
masmorra do começo ao fim com dados sintéticos — entra pela resposta da chave do guardião, vence a luta da primeira
sala e é levado à segunda, vence a sala do chefe e chega ao tesouro —, encadeando a entrada (§2) e a passagem de sala
em sala desta seção. As duas lutas de sala são vencidas com feitiços reais (dois lançamentos do feitiço de nível
baixo, 3 PA cada, derrubam os dois monstros da sala), sem reescrever a vida dos monstros.

**No servidor em Rust (01/12):** um teste de sessão joga a primeira masmorra do guardião ao tesouro contra um monstro
de IA real (ia 1) que toma o seu turno em vez da IA em branco (0) — o personagem de nível baixo sobrevive ao turno do
monstro e o derruba com o feitiço de classe (dois lançamentos de 3 PA tiram 4 e depois 2 da vida real de 6), sem
reescrever a vida do monstro, e a vitória o leva à sala do tesouro (teste
`the_first_dungeon_is_played_to_the_treasure_against_a_monster_that_fights_back`).

**No servidor em Rust (01/12, de verdade):** um teste de sessão joga a sala da primeira masmorra contra um monstro de
Incarnam de verdade — o 973 da classe do tutorial (spec 31 §3, §11), com IA real (o nono campo, ia 1, spec 44 §1) e a
ficha real (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; spec 31 §52). Fontes, grau 1: `monstros.txt`
`973:1:1571:100:-1:-1:-1:1:1`; `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`;
`feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (o feitiço de nível baixo da classe 8, 4 PA, alcance 1, 1 a 2 de dano
neutro), `250:1:4:1:2:1:127,1,-1` (drena PA) e `259:1:3:1:1:0:100,1,5` (1 a 5 de dano). O personagem de breed 8
anda, **na grade da luta**, até a casa em que o 973 foi colocado (a casa do monstro **não** é reescrita, nada de
`target.cell =`) e o derruba com o 143, sem reescrever a vida; a vitória o leva à sala do tesouro (teste
`the_first_dungeon_room_is_won_by_walking_to_a_real_monster_that_fights_back`).

**No servidor em Rust (01/12, sala do chefe):** um teste de sessão joga a sala do chefe da primeira masmorra contra o
chefe de verdade — o 1002 (figura 20, nível 10; o monstro que o NPC 880 enfrenta na missão 191, spec 31 §20), com a
ficha real (vida 70, 1 PA, 1 PM, feitiços 35 e 34 no nível 1; spec 31 §52). Fontes, grau 1: `monstros.txt`
`1002:1:20:100:-1:-1:-1:10` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt`
`1002:1:10:70:1:1:0:5,5,5,5,5,2,2:35@1,34@1`; `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (o feitiço de
nível baixo da classe 8, 4 PA, alcance 1, 1 a 2 de dano neutro), `34:1:5:1:1:1:181,43,1` e `35:1:6:1:1:1:181,36,1`
(os dois feitiços do chefe, 5 e 6 PA, efeito 181 de invocação). O personagem de breed 8 anda, **na grade da luta**,
até a casa em que o 1002 foi colocado (a casa do monstro **não** é reescrita, nada de `target.cell =`) e o derruba
com o 143, sem reescrever a vida; a vitória o leva à sala do tesouro (teste
`the_first_dungeon_boss_room_is_won_by_walking_to_a_real_boss`).

## 4. Perder, morrer e sair

O jogo não tem regra própria de masmorra para isso: vale a regra comum de luta (spec 41 §22 e §23). Quem perde perde
energia; com energia sobrando volta ao ponto de salvamento, sem energia morre. O grupo fixo da sala que venceu continua
no mapa. O personagem que perde ou morre **não** vai para o destino de vitória. Sair andando por uma célula de saída
do mapa vale a regra comum de saídas (tabela de saídas); essas saídas não são desta seção (P-M2).

## 5. Tabela `masmorras.txt` (formato)

O importador escreve `masmorras.txt` (um registro por linha; linhas vazias e as que começam com `#` são puladas; linha
que não lê recusa o arquivo todo, com o número da linha):

- `E<modelo do NPC>:<pergunta>:<chave>:<resp-chave>:<resp-chaveiro>:<mapa>:<célula>:<direta>` — o guardião: a pergunta
  da masmorra, o item da chave, a resposta da chave, a resposta do chaveiro, o destino, e `direta` = 1 na forma padrão
  (o NPC abre na pergunta da masmorra) ou 0 na forma com abertura. Um modelo aparece uma vez só.
- `S<mapa>:<mapa destino>:<célula destino>` — a sala: vencer uma luta contra monstros neste mapa leva o vencedor ao
  destino. Um mapa aparece uma vez só.

O servidor lê `masmorras.txt` da pasta dos textos de coleta (`--gather`), como `zaaps.txt`. Sem a pasta ou sem o
arquivo, não há masmorras (nada muda). Os grupos fixos das salas vão em `grupos-mapas.txt`, não neste arquivo: o passo
dos grupos do importador lê, além dos mapas, os scripts das masmorras e dá a cada sala o seu grupo fixo (o do script
da masmorra substitui a lista de grupos fixos do mapa, como o jogo faz ao carregar).

## 6. Importador (`--only dungeons`, só precisa dos scripts)

- As masmorras vêm do script que as cria (as chamadas com os cinco dados: chave, pergunta, resposta do chaveiro,
  resposta da chave, destino, cada uma guardada numa variável com o nome da masmorra) e dos scripts dos NPCs (o modelo
  do NPC e o nome da masmorra que o guardião abre).
- As salas vêm de cada script de masmorra (a tabela local de mapas: destino de vitória, célula e composição do grupo).
  Cada arquivo é lido sozinho (a tabela tem o mesmo nome em todos). Um mapa que dois scripts dão como sala fica com o
  do script lido por último (os arquivos são lidos em ordem de nome), com um aviso: no jogo vale o último carregado, e
  a ordem de carga do jogo não é conhecida (P-M6).
- Um guardião cuja masmorra não está no script, ou um script de masmorra que não lê, entra como aviso; um modelo que é
  guardião em dois scripts recusa o arquivo.

## 7. Pendências

- **P-M0 (07/12).** Até onde chega o recém-nascido: o teste `a_newborn_character_chains_the_first_eleven_incarnam_quests`
  (spec 31 §3) faz as onze missões e chega à porta da primeira masmorra no nível 3, mas **sem a chave**: nenhuma das
  onze missões a paga e a spec não diz de onde ela vem. Pela regra de entrada (§2, regras 1 e 2) o guardião não oferece
  a resposta e a resposta da chave só encerra o diálogo; o personagem fica fora. Falta achar a origem da chave (dado do
  jogo); sem ela as salas (973, 1002, chefe) são jogadas nos testes de masmorra com a chave dada à mão.
  **Atualização de 07/12 (tabela existe).** A `masmorras.txt` agora existe em `~/DofusDados/servidor/` (23 entradas, 318
  salas), gerada pelo importador; a chave da primeira masmorra é o item 8545 (linha na §2). Falta achar o guardião (sem
  linha `E` para ela) e de onde vem o item 8545 em `drops.txt` ou `lojas.txt`.
  **Busca de 07/12 (sem achado).** No pacote de dados (`~/DofusDados/servidor/`: `chaves-mapas`, `dialogos`, `drops`,
  `experiencia`, `feiticos-classe`, `feiticos`, `grupos-mapas`, `itens`, `lojas`, `monstros-fichas`,
  `monstros-recompensas`, `monstros`, `npcs`, `saidas`) **não existe `masmorras.txt`**: ele só sai do importador
  `--only dungeons` (§6), que lê os scripts do jogo, e esses scripts não estão no pacote. Sem ele não há o modelo da
  chave, a pergunta do guardião, as respostas nem o destino; as demais tabelas não ligam uma chave a uma masmorra (o
  `drops.txt` e o `lojas.txt` listam itens por monstro e por loja, sem dizer qual é a chave), e a pasta `idioma` só
  traz textos de nomes. Por isso os valores do teste da cadeia (chave 9400, pergunta 9301, respostas 9311 e 9312,
  sala 1002) seguem como substitutos e o teste não muda; resolver exige rodar o importador de masmorras sobre os
  scripts e então ler a linha `E` do guardião (modelo de NPC, chave, pergunta, destino) e achar a chave em `drops.txt`
  ou `lojas.txt`.
  **Atualização de 07/12 (valores reais nos testes).** O teste da cadeia e o da entrada na primeira masmorra usam agora
  os números da linha da §2 (chave 8545, pergunta 3828, resposta 3358 para chave e chaveiro, sala 10360). **P-M0 reduzida:** falta só
  o modelo de NPC do guardião (sem linha `E`), que os testes ainda trazem como substituto (7004), e a origem do item 8545.
  **Origem da chave (busca de 07/12, achada).** Procurado: `drops.txt`, `lojas.txt`, `itens.txt`, `npcs.txt`,
  `dialogos.txt`, `monstros-recompensas.txt` e `masmorras.txt` do pacote, e os scripts do servidor de referência (só
  leitura; nada copiado). Linhas numéricas que dão o item 8545 (formato `monstro:item:...:chances`):
  - `drops.txt:12778`: `973:8545:-1::0:1,1,1,1,1` (monstro 973, o do grupo fixo da sala 10360); o mesmo item cai, com a
    mesma linha, de 18 monstros no total (970 a 984, 996, 998, 1001 nas linhas 12708 a 13230, e 2781 na linha 22462
    com chances `100,100,100,100,100`). As chances `1,1,1,1,1` valem as da spec 46 (1 por mil); a do 2781 é 100.
  - `itens.txt:7717`: `8545:84:1:1:10::` (o modelo existe).
  - A missão 193 (spec 31 §20; NPC 884, mapa 10332) paga **55 de XP e 1 item 8545** ao terminar; o pacote de dados não
    tem tabela de missões, por isso a recompensa vem só do script da missão e o teste da cadeia ainda não a paga.
  - `lojas.txt` **não** tem o 8545 (0 linhas); o script de uma loja de chaves (NPC 786) o lista, mas esse NPC não está
    em `lojas.txt`.
  Como o jogador consegue a chave: (a) terminando a missão 193, a única que a dá de graça; (b) derrubando monstros da
  lista acima (chance de 1 por mil por morte); (c) a loja do NPC 786, se ela entrar no pacote. **Guardião:** o script
  do NPC 886 usa a chave 8545, a pergunta 3828, a resposta 3358 (chave e chaveiro; 3359 recusa) e o destino 10360, célula 364; em `npcs.txt:746`
  ele está no mapa 10352, célula 255 (`10352:255:1:886:...`). Logo o guardião é o modelo **886**, não o 7004 dos testes.
  **P-M0 agora:** a missão 193 está semeada (spec 31 §3, linha 12) e os testes de sessão usam o guardião 886; falta só a cadeia do recém-nascido jogar a luta contra o 984 e receber a chave.
- **P-M1 (fechada na T295, §9).** Guardiões com pergunta de abertura (forma com abertura): a primeira pergunta e a passagem para a da masmorra
  vêm da tabela de diálogos do dump ou de regras do mapa; o teste confere cada mapa.
- **P-M2 (11/12, em parte).** Lido do script da referência: o guardião 886 aparece em três mapas, e o da **entrada da
  masmorra é o do mapa 10359, célula 213** (o do 10352 é o da missão 198; o do 10364, célula 170, é o da saída). O 10359
  se alcança pela saída por célula 84 do 10352 (`saidas.txt`), mas essa saída fica atrás de uma rocha deslizante (célula 98,
  animação 6571) que só abre quando alguém pisa numa das três lajes (células 299, 327, 355) e fica aberta 30 s (fase
  pronta, movimento 4). Feito (12/12, T184): a máquina de estados da porta (`doors.rs`, tabela `portas.txt` do gerador
  `gerar_portas.py`: `mapa|porta|gatilhos|jogadores|ms aberta|ms abrindo|ms fechando`; 10352 tem a rocha 98 com as lajes 299,
  327 e 355, 30000, 3333 e 3700; 736 e 8538 têm uma célula de gatilho). Como a referência: fechada (quadro 1); quando a
  caminhada de um personagem termina numa laje e há ao menos 1 laje ocupada, uma porta fechada abre (quadro 2, `GDF`, por
  3333 ms), fica aberta (quadro 3, `GDC` com o movimento 4 na máscara `800`, a célula anda) até 30 s **contados do
  gatilho**, fecha (quadro 4, 3700 ms) e volta a fechada (quadro 1); um gatilho em qualquer outra fase não faz nada. A fase
  é função do instante do gatilho (a caminhada é julgada exata) e os quadros vão ao mapa pelo relógio do servidor
  (`Doors::tick`); quem entra no mapa recebe `GDC` e `GDF` das portas que não estão fechadas. O teste de sessão deixou a grade
  com a célula 98 aberta: o personagem pisa na laje 299, o relógio passa 3400 ms e a saída 84 é andada; com a rocha fechada a
  caminhada planejada através dela é cortada antes da célula 98. Feito também: a regra de diálogo por mapa (`map:N`,
  `scripts.rs`) e a tabela `roteiros-masmorra.txt` (gerador `gerar_roteiros_masmorra.py`), que dá ao 886 do 10364 a pergunta
  3829 e as respostas 3360 (volta ao 10335, célula 267) e 3361 (10354, célula 297); ao 886 do 10359 a resposta 3359, sempre
  oferecida depois das da chave (3358, 3359 com a chave; só 3359 sem ela), que leva ao 10335, célula 267, sem tirar nada; e à
  missão 198 no 886 do 10352 (3823 com 3354 ou 3353, 3824 com 3355, 3826 com 3356 que começa a missão, depois 3847; sem missão
  a dar, a conversa acaba). Falta: os guardiões das outras masmorras (as linhas geradas do 784 e do 797 não têm teste).
  Salas 10360 a 10363 (e 10359 e 10364) **não têm saída por célula** (os scripts não têm `onMovementEnd`): só a vitória leva
  à seguinte.
  **Teste de ponta a ponta (11/12, servidor real, grades reais):** `newborn_breed_8_grown_by_real_fights_wins_three_dungeon_rooms_and_loses_the_boss_room_over_sockets`:
  o recém-nascido (nível 1, sem XP dado) chega ao nível 14 só com 275 lutas reais contra o grupo mais fraco dos mapas 10295,
  10297, 10301, 10302 e 10312 (pontos de capital e de feitiço gastos por `AB` e `SB`), faz a 193 no 884 (luta forçada
  contra o 984 nas casas reais de 10332), recebe a chave 8545, anda as saídas reais até o 10352 e a célula 84, gasta a chave
  no guardião do 10359 e vence as salas 10360, 10361 e 10362 sozinho nos grupos fixos reais (cada candidato do script é um
  membro, o grau sorteado: 5, 6 e 7 monstros). **A sala do chefe (10363) perde** (8 monstros, com o 1001 de nível 24; **o
  chefe da masmorra é o 1001, não o 1002**, que é o da missão 191); o mesmo vale para o personagem levado ao nível 30 pelo
  console (300 de vida duram seis turnos contra oito atacantes): a regra de derrota vale (§4), sem destino de vitória.
  A sala 10362 que o teste antigo perdia (grades escolhidas à mão) é vencida com o sorteio real. As missões 172 a 191 não
  são jogadas nesse teste (dão XP e itens opcionais; a 193 não exige nenhuma).
- **P-M3.** Masmorras que mudam o personagem (transformação, reset de nível) e as de "sem perda de chave" (teletransporte
  que só confere o item) não estão feitas.
- **P-M4 (fechada em T186).** O tempo de volta do grupo fixo de uma sala depois de vencido vem do dump e é o que o
  motor usa; o jogo não reinicia o mapa quando todos saem (teste de sockets na segunda masmorra).
- **P-M5.** O texto da mensagem de "sem chave" e de "mapa errado" das ações antigas de teletransporte de masmorra não
  entra: o caminho dos scripts atuais não manda mensagem.
- **P-M6.** Dois scripts de masmorra dão sala ao mesmo mapa; o jogo usa o carregado por último, que depende da ordem do
  sistema de arquivos. Aqui vale o último por nome.

- **Sala do chefe 10363 (T183).** Medido num turno a turno com um personagem de nível 30 (vida 300, 6 PA, 3 PM; feitiços
  de fogo de 12 a 47 de dano): os oito monstros (971 grau 4, 976 g2, 978 g4, 980 g2, 981 g5, 983 g1, 996 g1 e o chefe
  1001 grau 4: 230 de vida, 7 PA, 5 PM) somam 504 de vida; o personagem tira 12 a 47 por turno e recebe 34 a 73, então cai
  no sexto turno com mais de 400 de vida de monstro de pé. O motor bate com a referência nas fórmulas de dano e nos
  alvos de feitiço; o que faltava era o Odorat (115) do chefe, cujos efeitos 111, 168 e 169 não eram aplicados (agora
  são, e o sorteio é um só para todos os alvos), e a regra por mapa do guardião 886 em 10364, que lia o lugar guardado
  no início do servidor em vez do lugar vivo. Um personagem sozinho não vence a sala (nem dois de nível 30); **quatro
  de nível 30** a vencem (três vencem com uma baixa), chegam ao 10364 e saem pelo guardião 886: a resposta 3360 leva ao
  mapa 10335 (célula 267) e a 3361 ao 10354 (célula 297). Os de grupo entram na luta pelo `JoinFight` na colocação.

- **Segunda masmorra (T185).** Guardião de modelo 174 no mapa 1856, célula 212 (linha `E174:660:1568:564:6602:2073:409:1`:
  pergunta 660, chave 1568, resposta da chave 564, do chaveiro 6602, destino 2073 célula 409). O 1856 se alcança do mapa
  do zaap de Astrub (7411) por 19 saídas reais (7410, 7409, 7408, 7424 a 7418, 7434, 8551, 8550, 1868, 1869, 1859, 1858,
  1857, 1856). Dez salas por linhas `S` (2073 a 2077, 2079 a 2083; a 2078 não existe no script), todas com destino de
  vitória na célula 409, menos a última (2083 para 2084, célula 395); grupos fixos de `grupos-fixos.txt` nas células 270,
  267, 211, 282, 270, 183, 183, 296, 268 e 269, de 4 a 8 monstros de cada vez, nos graus sorteados da lista 1 a 5 (os
  modelos 134 e 149 nas primeiras salas, o 101 no meio, o 148 e, na sala 2083, o chefe 147 de grau 1 a 5 com três 148 e
  quatro 101). Os feitiços dos monstros (249, 250, 253, 202, 252, 251, 259) usam efeitos que o motor já aplica (100, 101,
  108, 112, 127): nada precisou mudar no motor. **Saída:** o guardião 177 do mapa 2084 (célula 255) pergunta 677 e, na
  resposta 605, paga o item 1728 e leva ao 1856, célula 226. Era o único guardião de saída de forma plana (sem tabela
  por mapa) que `roteiros-masmorra.txt` não tinha: o gerador (`gerar_roteiros_masmorra.py`) passou a lê-la e escreve
  `177|-|0|ask:677:605` e `177|-|605|give:1728:1;tp:1856:226`; as mesmas linhas saem para as Forças Estranhas 1282 e 1283
  (pergunta 7678, respostas 7703, 7705 e 7706, destinos 11975:282 e 11976:436), que também eram dessa forma e não
  tinham regra. **Teste de ponta a ponta (servidor real, grades reais, sockets):**
  `four_console_raised_breed_8_characters_win_the_ten_rooms_of_the_second_dungeon_over_sockets`: quatro personagens de
  breed 8 (nível 50 pelo console `LEVEL`, características e feitiços por `AB` e `SB`, como na primeira masmorra), saindo
  do mapa 7411, andam as saídas reais até o 1856, gastam a chave 1568 no guardião 174 (pergunta 660, resposta 564; aviso
  `022`), vencem as dez salas juntos (o líder anda até o grupo, os outros entram na luta pelo `JoinFight`, cada um joga os
  seus turnos) e saem pelo 177 com o item 1728 (aviso `021`) no 1856, célula 226. Em nível 30 o grupo também vence (um
  sorteio); em 25 e em 20 perde numa das salas.

  **T186.** (1) **Chave ganha no jogo:** `character_plays_quest_151_and_spends_the_key_it_pays_on_the_guardian_of_the_second_dungeon_over_sockets`
  joga a missão 151 até o fim (o item 1568 vem da etapa 267, aviso `021`), anda as saídas reais do último combate ao 1856 e gasta
  essa chave no guardião 174 (pergunta 660, resposta 564, aviso `022`, célula 409 da sala 2073), sem `ITEM`. **T194 (roteiro sem substituto):**
  o roteiro do NPC 810 agora é o real, gerado do script de referência (`roteiros-npc.txt`, zona de Astrub, `810|-|0|ask:3353:2987,2988`):
  a pergunta 3353 sempre mostra as duas respostas e o script só encerra o diálogo nas respostas 2987 e 2988, então o conversor
  não gera regra para elas e o efeito fica com a tabela de diálogos (`R2987:M151` começa a missão, `R2988:X` fecha). Abrir de novo
  o diálogo com o 810 marca a conversa (569); o teste não escreve mais regras do 810. Nenhum outro caminho do pacote dá a 1568 (a loja do 786 e a receita 182 não servem).
  (2) **Crescimento só por lutas reais: não feito.** O nível 30 exige 621 600 de experiência, o 14 da primeira masmorra 50 500
  (275 lutas); a rotina de lutas (`Grind`) só gasta ponto no feitiço 141 e na força. Medido com o nível pelo console: grupo de
  quatro vence as dez salas em 35, 30 (três de três) e 28 (duas de duas); em 25 uma baixa na sala 2080, em 20 uma baixa na 2079
  (o grupo vence a luta, mas um personagem cai); um personagem sozinho cai na 2079 em 50 e na 2082 em 80 e 90 (4 monstros 148
  e 4 101) e vence as dez salas em 100, 110 e 120. Nada diferiu da referência nas fórmulas e nos alvos dos feitiços 202, 249,
  250, 251, 252, 253 e 259: a sala é pesada porque são oito atacantes. (3) **Chaveiro:** `character_with_the_keychain_enters_the_second_dungeon_by_the_answer_6602_over_sockets`:
  com o chaveiro 10207 de efeito `32e###620` (chave 1568) e sem a chave na mochila, o guardião 174 oferece só a 6602, que leva à
  sala 2073 (célula 409) e reenvia o chaveiro sem a chave; um chaveiro que guarda outra chave (`32e###621`) deixa a pergunta 660
  sem respostas. (4) **Perda:** `character_alone_falls_in_a_room_of_the_second_dungeon_and_leaves_the_dungeon_over_sockets`:
  um personagem de nível 10 sozinho vence a sala 2073 e cai na 2074; a queda não dá o destino de vitória e o leva ao mapa 7411
  (ponto de salvamento), fora da masmorra. (5) **P-M4:** `fixed_group_of_the_second_dungeon_comes_back_after_its_wait_over_sockets`:
  vencida a sala 2073 (espera de 30 000 ms do `grupos-fixos.txt`), um segundo personagem que ficou na sala vê o mapa sem o grupo
  aos 20 s e o grupo de volta na célula 270 aos 35 s; a referência também só conta o tempo do grupo (`timer` desde a vitória) e
  não reinicia o mapa quando os jogadores saem. **Falta:** um personagem (ou grupo) crescido só por lutas reais até o nível que
  vence as salas (30 em quatro, cerca de 100 sozinho).

  **T187.** O crescimento por lutas reais ganhou uma rotina de grupo (`PartyGrind` em `incarnam_birth.rs`): quatro recém-nascidos
  da classe 8 nascem em Incarnam sem o console `LEVEL` (contas de jogador), lutam juntos (o líder anda até o grupo, os outros
  entram com `JoinFight`, cada um joga o seu turno), gastam capital e pontos de feitiço a cada nível como o `grow_character`
  (elemento dos três melhores feitiços do nível final; capital no elemento até o teto de um ponto por nível e o resto em
  vitalidade; pontos de feitiço nos três melhores) e escolhem o mapa pela faixa de nível dos grupos sorteados de
  `grupos-mapas.txt` (nível médio dos candidatos de um terço do nível do grupo até três acima, pelo valor de experiência do
  mapa), só lutando contra o grupo mais forte que vence (soma dos níveis até nível mais 3, nenhum membro acima de nível mais 2).
  Chegando ao nível 4 conta como perto o entorno do zaap de Astrub. Testes: `four_newborns_grow_to_level_5_by_real_fights_alone_over_sockets`
  (rápido: nível 5, 83 lutas, cerca de 70 s) e `four_newborns_grown_by_real_fights_play_quest_151_and_win_the_second_dungeon_over_sockets`
  (`#[ignore]`: nível 30, missão 151 jogada pelo grupo junto, chave gasta no guardião e as dez salas; **não foi medido até o fim**).
  Medido: nível 6 em 147 lutas (cerca de 115 s, em Incarnam) e nível 9 em 137 lutas (cerca de 800 s) com a escolha de mapa
  mais solta: o custo é a caminhada entre mapas com poucos grupos, não a luta. Nada diferiu do motor de referência que
  precisasse de correção: as baixas vistas (um personagem cai contra grupos de cinco monstros em nível 3 e 6) são de grupo
  forte demais para o jogador de teste, e a soma de níveis acima as evita. **Falta:** medir a subida até 30 (a taxa de
  experiência por luta em Astrub, de cerca de 3 000 por monstro de nível 20, deve fechar em algumas centenas de lutas) e afinar a
  escolha de mapa para andar menos.

  **T188 (medido, sem fechar).** Afinar a escolha de mapa sozinha não basta; o que limita a subida não é a caminhada, é que um
  grupo de monstros só é sorteado de novo quando é lutado: o que o grupo de quatro não vence fica parado no mapa e esperar o
  reaparecimento não muda nada (vinte esperas seguidas mostraram os mesmos três grupos). Cada mapa dá então cerca de
  `grupos * p / (1 - p)` lutas (p = chance de um sorteio ser vencível) antes de só restarem grupos fortes, e o custo passa a ser a
  caminhada de cerca de 8 lutas até o próximo mapa. Tentado (valor do mapa por sorteios dos candidatos com a regra de vitória,
  ficar em Incarnam até o nível 5, mapas até doze saídas, não lutar o grupo que fecha o caminho quando ele não é vencível,
  tolerar o fim de luta em que um membro perde a última mensagem): o teste longo chegou a nível 10 em 435 lutas e cerca de
  470 s (o anterior, nível 11 em 659 lutas e 590 s) e parou aí, com o mapa 7805 e todos os vizinhos cheios de grupos de
  nível 15 que a regra de vitória (no máximo três monstros, soma até 1,25 vez o nível mais 3, nenhum acima de nível mais 2)
  não deixa lutar; regra mais solta (quatro ou cinco monstros) derrubou um membro nos níveis 5, 7 e 8. **Falta:** um critério de
  vitória pela força real do grupo (vida e dano dos feitiços contra a vida e o dano do grupo), em vez da soma de níveis, para
  lutar os grupos de nível 12 a 20 que pagam de 1 000 a 4 000 por monstro; sem isso o nível 28 pede mais de 2 000 lutas.

  **T195 (medido, sem fechar).** (1) **Fórmula de experiência conferida e corrigida.** Contra a referência divergiam três coisas:
  o bônus (o motor usava 1; o jogo usa uma tabela pelo número de personagens vencedores de nível acima de um terço do maior:
  0,5; 0,5; 2,1; 3,2; 4,3; 5,4; 6,5; 7,8; 9 para 0 a 8), o fator do grupo (o motor usava a razão entre o maior e o menor monstro; o
  jogo usa a razão entre as somas de níveis, perdedores contra vencedores, 1 abaixo de 3 e o inverso acima) e, por consequência,
  a conta de um só personagem (0,5 + 0,6 em vez de 1 + 0,6). Um grupo de quatro do mesmo nível ganha agora (4,3 + rapport)
  por cabeça, mais de duas vezes o de antes; um personagem sozinho contra monstros fracos ganha bem menos (o 973, nível 1, contra
  nível 3 paga 18 e não 81). Testes de unidade: `party_bonus`, `group_factor`, partilha de um e de dois vencedores; os testes de
  sessão do 973 (48 lutas de 18 XP) e da luta de um nível 1 foram ajustados aos números novos. (2) **PartyGrind:** o valor do mapa
  passou a ser a experiência estimada pela mesma fórmula (grupo de até três candidatos que o grupo vence, vezes a chance de o
  sorteio ser todo vencível), e o grupo lutado é o de maior estimativa, não o de maior soma de níveis. Resultado: nível 5 em
  73 lutas (antes 83) e nível 6 em 43 (antes cerca de 150 estacionado em Incarnam). (3) **Teste longo** (`#[ignore]`): em 237 s
  chegou ao nível 6 em 62 lutas e parou numa caminhada de `travel` (um personagem sem resposta `GA` ao pedido de movimento no
  mapa 7298 para 7314, enquanto um grupo se mexia); **ainda não fechou** a subida até 30 nem a masmorra. **Falta:** tornar a
  caminhada do grupo robusta a esse grupo móvel e medir os níveis 10 a 30 com a fórmula nova.

  **T197 (só teste).** A rota do teste do recém-nascido (`first_dungeon_end_to_end`) falhava de forma intermitente com "a path
  from cell 238 to cell 28": outro grupo fechava o caminho até o grupo escolhido, ou o grupo escolhido ficava num bolsão
  fechado do mapa. O motor não mudou (o `find_path` trata a célula ocupada como bloqueio, como o resto). No teste: a luta
  contra um grupo cujo caminho está fechado por outro passa a lutar com o primeiro grupo que está no caminho simples; grupos
  em células sem caminho são deixados de lado; e o `travel` do grupo julga cada membro pelos grupos do seu próprio conteúdo
  de mapa, relê o mapa depois de uma espera e tenta no máximo 10 vezes antes de falhar com mensagem. O teste foi verde em
  3 execuções seguidas e a suíte do crate `server` ficou verde. A subida do grupo de quatro até 30 não foi medida nesta volta.

  **T198 (nível 200 em Incarnam).** Pelo pacote, Incarnam tem **uma** masmorra formal: a do guardião 886 (mapa 10359, chave
  8545, salas 10360 a 10364, chefe na 10363); as demais linhas `E` de `masmorras.txt` são de outras áreas. Teste por socket
  `#[ignore]` `level_200_breed_8_plays_the_dungeon_of_incarnam_over_sockets` (14 s): personagem de classe 8 levado a 200 pelo
  console (`LEVEL`, depois `AB` e `SB`), caminho real até o 884, quest 193 (chave), quest 198, rocha, chave gasta e as quatro
  salas; venceu **todas, inclusive o chefe** (no nível 30 ele cai). Vida 1740. Tabela de uma execução (o dano varia entre
  execuções; a classe 8 não tem feitiço de cura, então a cura de luta é 0):

  | Sala | Grupo (modelo, grau) | Vida início → fim | Dano | Turnos | XP | Kamas | Itens |
  |---|---|---|---|---|---|---|---|
  | 10360 | 970/4, 974/1, 975/4, 978/1, 982/2 | 1740 → 1727 | 13 | 5 | 102 | 300 | 301, 367, 2269, 2270 |
  | 10361 | 970/1, 971/3, 979/4, 980/2, 981/2, 998/4 | 1740 → 1701 | 39 | 4 | 497 | 352 | 311, 374, 383, 384, 1870, 2659, 6818, 8545, 12793 |
  | 10362 | 972/4, 973/2, 976/2, 977/3, 983/3, 984/2, 996/1 | 1740 → 1706 | 34 | 6 | 1610 | 433 | 310, 385, 386, 393, 486, 883 |
  | 10363 (chefe) | 971/4, 976/2, 978/4, 980/2, 981/5, 983/1, 996/1, 1001/4 | 1740 → 1676 | 64 | 4 | 12903 | 455 | 300, 304, 309, 377, 383, 384, 393, 486, 519, 1870, 6818, 12721, 12793 |

  Recuperação: sentar (60 s em pé e 60 s sentado) devolveu exatamente o dano (`ILF` 13); o pão do inventário (modelo 520,
  `OU`) levou a vida ao máximo (a folha `As` 1740/1740, `Im01`); descanso longo devolveu 34 e 64. Morte e volta: não houve
  com nível 200; o caso (cair na sala do chefe, voltar ao mapa 10335 com energia) segue no teste de nível 30.
  **Diferenças achadas e corrigidas no motor:** (1) o servidor não tratava `OU` (usar consumível): agora o efeito de vida (110)
  cura até o máximo, gasta um e responde objeto, folha e `Im01;<pontos>`; vida cheia não gasta (teste
  `a_bread_gives_its_life_points_and_is_spent_but_a_full_life_keeps_it`). (2) `DV` (sair do diálogo) não era respondido; a
  referência responde `DV` quando há diálogo aberto, e sem ele o cliente nunca fechava o balão (nove asserções de testes
  curtos mudaram de "nada" para `DV`). **Modo visual:** o cliente ganhou `--script incarnam200` (console `LEVEL 200`, a
  cadeia de missões, a rota até a porta, quest 198, rocha, chave e as quatro salas) e a janela (`--features window`) passou a
  aceitar `--script`, `--enter` e `--record`. Em execução sem janela o roteiro jogou a 172 (nível 200, 105 XP) e várias
  missões, mas **parou numa luta** do mapa 10281 (a luta automática do cliente ficou no turno 1 por minutos): ainda não
  chegou às masmorras. As demais missões de Incarnam seguem provadas por teste (spec 31).

  **T200 (modo visual do nível 200).** O roteiro `--script incarnam200` do cliente agora joga a partida inteira contra o
  servidor em Rust, sem janela, até sair da masmorra (teste `#[ignore]`
  `the_client_script_plays_incarnam_at_level_200_to_the_end_of_the_dungeon`, 19 minutos em tempo real, em primeiro plano,
  com `DOFUS_RETRO_DADOS`): nível 200 pelo console, capital em força e pontos de feitiço nos dois feitiços de terra
  (`Goal::Boost`), cadeia de missões, rota até a porta, missão 198, rocha, chave e as quatro salas, vencidas todas, inclusive
  o chefe, e a saída (o guardião manda o personagem de volta ao mapa 10335). **Por que a luta travava (achados no cliente):**
  (1) a luta automática começou por um clique que caiu em cima de um PNJ, e o balão de diálogo aberto engolia todo clique
  da luta: o piloto agora fecha o balão antes de agir, e o passo "sai da célula do grupo" escolhe uma célula sem ator;
  (2) células de alturas diferentes se cobrem, e o clique no centro de uma célula escondida caía na da frente (sem
  caminho): o piloto só pisa em célula cujo ponto de clique resolve para ela (`clickable_point`) e tenta cada célula uma vez
  por turno; (3) o estado do jogo ignorava `GDC` (célula do mapa muda: a rocha da porta 98 abre): agora a célula troca o
  campo de movimento (máscara 800) ou volta ao mapa (máscara 0), e a caminhada 299 seguida da saída 84 passa. O piloto da luta
  é o que já existia (pronto na colocação; no turno, feitiço de dano mais perto, passo em direção ao inimigo, passar o turno)
  com essas correções. Com o capital todo em força o personagem tem vida máxima 1045 (no teste por pacotes, com o capital
  em vitalidade acima do limite, 1740); o roteiro cura com `LIFE 100` antes de cada sala no lugar dos descansos, que
  seguem provados pelo teste por pacotes (sentar, pão). `--script incarnam200-dungeon` pula a cadeia (nível 200, chave
  8545 e `TP 10352 123` pelo console) para ver só a masmorra em uns 3 minutos; `--from N` vale nos dois.


## T201: gravação por turno, saída da janela e prova de ponta a ponta

- `--record` grava um quadro no início de cada turno do jogador na luta (`record::new_turn`, um por valor de `my_turns`),
  além da colocação e das trocas de passo; os nomes seguem numerados em ordem.
- Com `--script`, a janela fecha sozinha ao fim do roteiro e o processo sai com código 0 (terminou) ou 1 (falha ou tempo
  esgotado); a decisão é a função pura `record::exit_code`, coberta por teste sem janela.
- O teste ignorado `the_client_script_plays_incarnam_at_level_200_to_the_end_of_the_dungeon` (cliente sem janela contra o
  servidor em Rust, com o pacote real) passou em 1122,73 s (cerca de 19 min), sem alteração de causa a corrigir.

## T203 (grupo de quatro recém-nascidos até o nível 30: medido, sem fechar)

Teste `#[ignore]` `four_newborns_grown_by_real_fights_play_quest_151_and_win_the_second_dungeon_over_sockets`, `GRIND_LOG=1`,
pacote real, `--release`. Correções só do teste (o motor não mudou; a fórmula de experiência não divergiu da referência):
(1) `walk_around` com origem igual ao destino (uma luta deixou o personagem sobre a célula de saída) agora sai para uma
casa vizinha e volta; antes pedia um caminho vazio e o servidor não respondia, o que parava a volta no mapa 7314 (T195);
(2) `travel_gated`: o grupo que fecha o caminho só é lutado se `beatable` o aceita (antes o grupo (106, 4)+(31, 3) do mapa
2060 matava o grupo de nível 9), espera avança o relógio para o sorteio mudar e, se um grupo parado fecha o caminho depois
de 12 tentativas, o mapa-destino entra na lista de pulados e a subida continua de onde está; (3) a partir do nível 12
`beatable` exige monstro mais forte `<=` ao nível do grupo e soma de níveis `<= nível + 5`.
**Estado:** a melhor execução chegou ao nível 15 em 248 lutas e 996 s, ritmo cerca de 4 s por luta; o nível 30 pede
621 600 de experiência, ou seja, de 40 a 50 min no ritmo atual. **Bloqueio:** a partir do nível 14 um membro morre em
lutas contra o grupo com o modelo 48 (nível 14 a 15, vida 125 a 140; fichas 4 e 5), mesmo com o monstro dentro do limite
do nível do grupo (lutas 248, 251 e 237 em três execuções). Falta saber se é só variância do dano dos feitiços 183 e 200 contra
a vida dos quatro (o teste não gasta pontos além de `AB`/`SB`) ou divergência do motor; próximo passo: medir dano e vida
por turno dessa luta contra a referência antes de seguir para os níveis 15 a 30.

## T204 (o grupo de quatro chega ao nível 30 pelo jogo; a fase da missão 151 ainda não)

**Morte de aliado numa luta vencida.** Na referência, o vencedor que caiu durante a luta sai dela com 1 de vida, sem perda
de energia (a perda e o retorno ao ponto de salvamento são só de quem perde ou sai) e dividindo a experiência como os
outros; o servidor em Rust faz o mesmo (`conclude`: `life = hero_life.max(1)`, perda só em `lost` ou `has_left`). Logo a
morte de um membro numa luta ganha pelo grupo **não era derrota**: o teste a tratava como falha (`alive` por membro). Agora
a luta do grupo vale se terminou, os inimigos caíram e há ao menos um membro de pé; o que caiu volta a andar depois de
sentar para regenerar, como um grupo real (sem console, sem escrever vida). Nenhuma divergência de motor foi achada: o
modelo 48 (graus 4 e 5: feitiços 183, dano de terra 9 a 17, 4 a 5 PA, e 200) e a vida dos quatro explicam a queda de um
membro por variância; não houve medida por turno nesta volta.
**Segunda correção do teste:** `pick_map` sem mapa (todos pulados) limpa a lista de pulados e tenta de novo, em vez de
parar o teste (parou no nível 16 depois de 360 lutas).
**Medida:** nível 15 na luta 305 (cerca de 18 min), nível 16 na 331, o grupo do modelo 101 rende a subida a partir do 20;
os quatro chegam ao nível 30 (621 612 de experiência) em 3711 lutas e 3729 s (62 min). **Bloqueio seguinte:** na fase da
missão 151 (`play_quest_151_together`), numa luta no mapa 488 contra o grupo `[(255, 5), (104, 3), (104, 5), (48, 5),
(104, 5), (48, 5), (48, 2)]` (sete monstros) a asserção de vitória falhou; a mensagem agora mostra `(ended, alive, down)` de
cada membro. Falta ver se foi derrota real ou só queda de aliado (a asserção tem a mesma tolerância do crescimento desde
esta volta); uma corrida completa leva cerca de uma hora.

## T205 (estado salvo do grupo de nível 30; a subida ficou sem terminar)

**Feito.** O teste longo (`four_newborns_grown_by_real_fights_...`) agora, depois da subida, copia o arquivo de estado do
próprio servidor (`estado.redb`, escrito por ele a cada luta e a cada saída) para `PARTY_STATE` (padrão
`party-level30.redb` na pasta temporária) e confere a cópia carregando-a: quatro personagens, todos no nível 30 pela
experiência. Um segundo teste ignorado (`saved_party_of_four_plays_quest_151_and_wins_the_second_dungeon_over_sockets`)
sobe um servidor novo sobre uma cópia desse arquivo e roda só a missão 151 e a segunda masmorra; sem console, sem nível,
experiência ou vida escritos (`real_server_from` aceita o arquivo salvo). Na missão 151 o grupo só escolhe grupos de até
quatro monstros nas seis primeiras tentativas (um grupo real espera um novo sorteio em vez de atacar sete monstros); esta
correção do mapa 488 **não foi verificada** (a luta nunca foi alcançada).
**Bloqueio.** A corrida de subida (release) passou de 2h10 sem chegar ao nível 30 (cerca de 174 mil de experiência, nível
cerca de 21, aos 1h54) e foi encerrada por SIGTERM; o registro termina em repetições de «the way from cell 184 to the exit
450 of map 2060 stays shut»: o grupo ficou girando em um mapa de passagem fechada em vez de seguir adiante, o que a corrida
de T204 (62 min) não mostrou. Falta: achar por que o `pick_map`/viagem insiste no mapa 2060 (pular o mapa quando a saída
está fechada), produzir o estado salvo uma vez e então rodar o segundo teste.

## T206 (a subida de 62 min fecha; a missão 151 em grupo ainda não)

**Saída 450 do mapa 2060 (e a 192 do 1866).** Não é divergência de motor: a saída é a do pacote (`2060:450>2059:71`) e o
caminho existe; o que a fecha é o teste, que só luta com grupos que ele vence (`beatable`) e deixa de pé grupos de 7 e 8
monstros parados no corredor (no 2060, três grupos de 3, 8 e 8). Como o servidor não sorteia de novo um grupo que ninguém
matou, ele não sai dali. Correção no teste: `travel_gated` anota a saída que não abriu (`shut_exits`, que a rota seguinte
evita, `real_route_avoiding`) e o mapa fica em `closed`, de onde `pick_map` nunca mais escolhe nem volta. Nenhuma linha do
servidor mudou.
**Medida e limite.** A subida imprime uma linha por luta no `stderr` (tempo, mapa, grupo, nível, experiência) e falha com
mensagem clara depois de 75 min (`CLIMB_LIMIT`). Rodada: nível 30 (621 710) em 3665 lutas e 3674 s; o 2060 e o 1866 foram
fechados no nível 9, sem volta. Para guardar o registro: `... --nocapture 2>&1 | tee <arquivo> | head -c 20000000`.
**Missão 151 em grupo.** (1) O objetivo «derrotar» só conta com o personagem sozinho na luta (regra do motor, `defeat`
com `alone`): em grupo as marcas 566 a 568 ficam em 0. Agora cada membro luta sozinho, um depois do outro, e senta para
curar. (2) O grupo de 7 monstros do mapa 488 (`255`, três `104`, três `48`) foi derrota real, não aliado caído: os quatro
terminaram sem vida e sem derrubar os inimigos; mas no teste salvo os lutadores nem tinham a lista de feitiços (`PACK_SPELLS`
só era preenchida por `spend`, que o estado salvo não chama): `party_from_saved_state` agora lê os feitiços do `SL` e chama
`spend`. O sorteio do 488 virou estand-in no estado do grupo (só o 104, dois por grupo, como o do 188), pois o sorteio real
só dá o par de 104 em grupos de 6 a 8. (3) O grupo espera um sorteio novo de até quatro monstros (80 tentativas), em vez de
atacar sete.
**Bloqueio.** No teste salvo o membro 0 vence o grupo `[(31, 2), (63, 3)]` do 174 sozinho; o membro 1, contra
`[(31, 2), (31, 4)]`, sai da colocação (`FighterReady`) sem que a luta comece e o resultado é `(true, false, false)`. Falta
achar por que a luta do segundo membro sozinho não inicia (vida salva, ou o `FightState` de um só lutador depois da luta do
primeiro) e então rodar o resto da missão 151 e a segunda masmorra. Estado salvo da subida:
`scratchpad/party-level30.redb` (`PARTY_STATE`), refazer com o teste longo (cerca de 62 min).

## T207 (a luta sozinha do segundo membro: não era o motor)

**Causa.** A luta começa e termina normalmente; o membro 1 perdeu porque o jogador de luta do teste só conhecia os três
melhores feitiços do estado salvo, que custam 6, 6 e 5 PA. Os monstros 31 do mapa 174 tiram PA (feitiço 212) e o membro
ficava com 3 a 5 PA no começo do turno: nenhum feitiço cabia, ele passava o turno ao lado de um inimigo que fugia e
atirava, e caía por desgaste (`ended`, sem vida, inimigos de pé). Não havia estado sobrando no mapa nem no servidor, a
partida de um lutador só funciona como a do grupo (`set_ready`) e a vida salva estava cheia. Nenhuma linha do servidor
mudou; sem teste de unidade novo, pois não há defeito de motor.
**Correção do teste.** `party_from_saved_state` junta aos melhores feitiços os feitiços de dano baratos (até 4 PA) que
os personagens têm. Com isso o membro 1 vence o 174 sozinho.
**Bloqueio que sobra.** O servidor só sorteia de novo um grupo depois que um grupo é vencido, e o mapa 174 (tamanho de
grupo sem limite no pacote) passa a dar grupos de 4, 6, 7 e 8 monstros: um membro sozinho perde para os de 4 (membro 2,
duas vezes) e o quarto membro fica sem grupo de até 3 depois de 80 tentativas. O teste agora faz os quatro juntos
vencerem o menor grupo (até 6) quando nenhum serve ao membro sozinho, sem contar o objetivo, só para o mapa sortear de
novo; os sorteios seguintes do 174 saem todos com 7 e 8 monstros. Falta uma de duas saídas: o quarto membro cumprir o
«31 ×1» em outro mapa com monstro 31 em grupos pequenos (rota fora do 174), ou o jogador de luta ficar forte o bastante
para vencer sozinho um grupo de 4 (o AP tirado pelo 31 e o dano de uns 10 por turno de um nível 30 é o que o derrota).
O resto da missão 151 e a segunda masmorra não foram jogados nesta rodada.
**Estande-in do mapa 488 (provisório).** Só o monstro 104, dois por grupo, como o do 188. A meta é largar o estande-in e
cumprir o objetivo com o sorteio real do pacote (que dá o par de 104 só em grupos de 6 a 8); não foi retirado porque isso
pede um jogador de luta que vença esses grupos sozinho.

## T208 (a regra «sozinho» era do motor, não da referência; a missão 151 em grupo e a segunda masmorra fecham)

**Referência.** No servidor de referência o evento de fim de luta roda uma vez para cada jogador da luta
(`earlyEndfightEvent`), só conta se o jogador está do lado vencedor e a luta é contra monstros (tipo PvM), e o objetivo de
«derrotar» compara a quantidade de monstros do modelo entre os perdedores da luta com a contagem pedida. Não há teste de
«sozinho»; os objetivos de tipo 6 (uma luta) e 7 (usado só por um objetivo) usam a mesma contagem, e a tabela do pacote
(`defeat:<modelo>:<qtd>`) não traz marca de «sozinho». A palavra «sozinho» da spec 31 vinha do texto do jogo, não do código.
**Motor.** `QuestBooks::defeat` não recebe mais `alone`: cada vencedor da luta tem o objetivo marcado, com ou sem
companheiros (`session/combat.rs` deixou de calcular `fight.heroes.len() == 1`). Teste de unidade
`defeating_the_monsters_alone_marks_only_that_objective` agora exige o crédito sem `alone` (falhava antes da correção:
`left: []`). Servidor mudou.
**Teste longo.** `play_quest_151_together` voltou às lutas em grupo (os quatro juntos, até quatro monstros nas primeiras
tentativas, até 80 tentativas); o estande-in do mapa 488 (só o 104, dois por grupo) fica. O teste
`saved_party_of_four_plays_quest_151_and_wins_the_second_dungeon_over_sockets` passa sobre uma cópia do estado salvo
(23,6 s em release): a missão 151 termina para os quatro e as dez salas da segunda masmorra caem, sem console e sem
escrever nível, experiência ou vida.

## T209 (a missão 151 em grupo com o sorteio real do pacote, sem estande-in)

**Estande-ins retirados.** O estado do servidor dos testes de grupo (`party_server_state`) não troca mais o sorteio dos mapas
188 e 488: todos os mapas têm os grupos do pacote. Com o sorteio real, dois `61` num grupo no 188 saem em cerca de 2 % dos
grupos (0,3 % nos de até quatro monstros): esperar não fecha. Um grupo de verdade vai ao mapa certo: o pacote tem mapas
feitos só do `61` (grau 5: 7912, 7984, 7989, 8014, 8180, 8181) e campos de Astrub onde o `104` é um candidato em quatro
(8554: 5,5 % dos grupos de até quatro têm dois `104`). O teste segue `QUEST_151_MAPS`: 174 (um `31`), 7989 (dois `61`,
31 passagens reais de Astrub) e 8554 (dois `104`). Nenhum mapa, tabela ou regra do pacote mudou; os quatro lutam juntos,
esperam sorteios novos e descansam entre as lutas como antes. O servidor não mudou nesta rodada.
**Resultado.** Sobre a cópia do estado salvo de nível 30, a missão 151 termina para os quatro com o sorteio real e as dez
salas da segunda masmorra caem (26 s em release), sem console e sem escrever nível, experiência ou vida.
**Teste longo (desde o nível 1): FALHOU na subida, não na missão.** Com o sorteio real em todos os mapas a subida não
fecha em 75 min: parou em `CLIMB_LIMIT` no nível 24 (321 988 de experiência, 1289 lutas, 4500 s), contra o nível 30
(621 710) em 3665 s da T206. A diferença é o sorteio: os estande-ins de 188 e 488 (dois `61` e dois `104` por grupo)
eram também os melhores mapas de experiência da subida. Não foi verificado em separado (uma rodada custa 75 min). Falta:
manter o sorteio do pacote só para a missão (ou fazer a subida passar mais tempo nos mapas reais de nível 20 a 30), e
rodar o teste longo de novo. O estande-in da missão 151 de **um** personagem (`quest_151_rules`) continua.

## T210 (a subida de 1 a 30 com o sorteio real: onde o tempo vai)

**Experiência por luta (medida sem rodar o teste longo).** Com o modelo de escolha de mapa do teste (`PartyGrind::value`) sobre
o sorteio do pacote, a experiência esperada por luta de um grupo de quatro (por personagem) nos mapas a até seis saídas do
zaap de Astrub é de cerca de 500 a 650 nos níveis 18 a 22 (8569, 8611, 7422, 2060) e de 500 a 830 nos níveis 24 a 30 (2060,
2059, 2057, 742). Cada nível de 24 a 30 pede de 43 000 a 65 400: umas 70 a 100 lutas por nível, nada que a regra de
experiência do motor impeça. A fórmula do motor (`share_xp_with`: sabedoria metade do nível, bônus de quatro = 4,3, razão
das somas de níveis, fator de diferença a partir de 3) é a mesma da spec 42 e do modelo do teste; **o motor não mudou**.
**Onde o tempo vai.** Duas subidas completas (4500 s cada) paradas em nível 23 e 24. A experiência por mapa no registro:
o mapa 7805 (um só candidato, o `101`, dez grupos de um monstro, sorteio novo a cada descanso) rende **cerca de 500 de
experiência por segundo** (541 lutas, 190 s); todos os outros mapas visitados nos níveis 17 a 23 rendem de 3 a 25 por
segundo, porque o grupo anda um mapa por vez (uma luta, uma saída, às vezes um mapa sem grupo que dê para vencer) e
quase 95 % dos 4500 s são caminhada. Uma luta custa uma fração de segundo; uma viagem, dezenas. O `pick_map` mede o mapa por
experiência por luta e distância e deixa o mapa quando ele paga menos de um terço do melhor: troca um mapa de 500 por
segundo por um de 15.
**Tentativas (não entram: nenhuma fechou).** (1) Esvaziar `closed` e `shut_exits` a cada três níveis (os mapas 2060 e 2059
ficavam fechados para sempre desde o nível 9 por um grupo na saída que, mais tarde, seria vencível): subida parou no nível 23
(307 283), sem ganho. (2) Fator de permanência 12 em vez de 3: a rodada caiu aos 760 s, no nível 13, ao sair do 7805 cheio
de grupos (dez dos dez ocupam o campo; o caminho até a saída fecha e `walk_around` não acha rota até o grupo). Falta:
(a) fazer o teste sair de um mapa lotado (lutar com o grupo mais próximo da saída em vez de exigir caminho livre até a
casa dele), depois (b) subir o fator de permanência e (c) guardar a taxa medida por mapa (experiência por segundo) para
escolher o mapa, no lugar do valor por luta. O teste longo não passou; o `CLIMB_LIMIT` continua em 75 min. O diff das
tentativas está só no ambiente de trabalho da rodada, não no repositório.

## T211 (o laço da subida: grupo mais próximo, taxa medida, permanência)

**Só o teste mudou; o motor não.** (1) Num mapa lotado, quando outros grupos fecham o caminho até o grupo escolhido, o
líder luta com o primeiro grupo que está no caminho (`group_in_way`), na subida e nas viagens, no lugar de entrar em pânico
(o pânico "a path from cell 193 to cell 285" da T210 vinha de um mate sem rota). (2) A permanência subiu de 3 para 12
(`STAY_FACTOR`). (3) Os mapas passam a ser ordenados por experiência por segundo medida na própria rodada (`MapRate`, soma
decrescente de experiência e segundos por mapa, com os descansos e esperas), com uma estimativa de visita (experiência dos
grupos que o grupo vence sobre segundos de luta, espera e caminhada) calibrada pelo que os mapas visitados pagaram
(`optimism`). Sonda curta nova: `four_newborns_grow_to_level_15_by_real_fights_alone_over_sockets` (ignorada).
**Medida.** Nível 15 em 945 s, contra 984 s da T210 (4 %): a sonda curta quase não mostra ganho porque o mapa 7805 só entra
a partir do nível 14. A caminhada entre mapas custa cerca de 0,1 s por saída; o tempo vai nas esperas por grupos novos.
**Teste longo: FALHOU de novo, por outro motivo.** Nível 17 em 1555 s, 18 em 2293 s, 19 em 2964 s (T210: 1755, 2626, 3008) e,
aos 3543 s, a luta 558 no mapa 5004 contra `[(281, 2), (153, 1)]` foi perdida pelos quatro no nível 19: a subida visita mais
mapas variados e sorteia um grupo de risco que a margem de `cap_sum` não cobre. Falta: margem menor para grupos de três
monstros a partir do nível 15, e ainda assim a subida estimada passa de 75 min.

## T212 (a subida de 1 a 30 fecha: reaparecimento conferido, margem de três monstros, subida em trechos)

**Reaparecimento: o motor não mudou.** Conferido contra a regra do jogo de referência (sala suja): ao começar uma luta
contra um grupo sorteado, o mapa agenda uma volta; a cada 30 s a rotina sorteia uma espera nova de 120 a 300 s para os
pendentes e devolve um grupo quando o tempo desde o agendamento passa dela, desde que o mapa tenha menos grupos que o
limite do mapa (grupos fixos contam à parte, e entram também na conta dos sorteados, como o motor já faz). A espera
média da referência fica perto de 205 s mais a graduação de 30 s (cerca de 218 s); a do motor, 120 a 300 s sorteados por
grupo e geração, passa de 210 s e conta a partir da vitória. Não é mais lenta; o número de grupos por mapa é o da coluna
do pacote nos dois. O tempo da subida da T211 não vinha do motor.
**Teste.** (1) `cap_sum` ganhou a quantidade de monstros do grupo: de grupos de três ou mais, a partir do nível 15, a soma
de níveis cabe em nível + 3 (antes nível + 5). (2) A subida é retomável: `grow_in_stretches` sobe de cinco em cinco níveis
e, com `PARTY_CHECKPOINT_DIR`, copia o estado do servidor para `checkpoint-L<nível>.redb` (conferido por leitura); com
`PARTY_RESUME=<arquivo>` o teste longo recomeça dali, só com lutas reais, e o limite de 75 min (`CLIMB_LIMIT`) conta por
trecho (`born`). (3) O estado salvo lia a lista de feitiços depois de o mapa limpar a conexão: ficava vazia e a retomada
com pontos de feitiço por gastar recusava o aumento; agora a lista é lida antes de limpar.
**Resultado.** Um trecho só, do nível 1 ao 30, passou: subida em 3859 lutas, nível 15 em 614 s do trecho, 20 em 303 s, 25
em 361 s, 30 em 595 s; o teste inteiro (missão 151 e dez salas da segunda masmorra incluídas) em 2340 s, longe dos
75 min. A subida passou a ser dominada pelo mapa 7805 desde o nível 14, sem a luta perdida da T211.
**Retomada provada.** Um segundo trecho recomeçou do ponto de controle do nível 25 (`PARTY_RESUME`), subiu só com lutas
reais (1940 lutas) ao nível 30 em 572 s e passou a missão 151 e a segunda masmorra: teste inteiro em 598 s.

## T213 (a descida a Astrub e a primeira missão de Astrub com o personagem de nível 30 salvo)

**Levantamento da descida.** A saída de Incarnam já está inteira no motor e provada pela rede (spec 31 §23): o NPC 888 (mapa
10318, pergunta 3840, resposta 3373, regra `breed:<classe>` com `tp:`) leva à estátua da classe em Astrub, e as casas 198 e
320 de 10318 levam a 7395 e depois a 7411. O pacote não traz condição de nível nem para a pergunta 3840 nem para as respostas
(`dialogos.txt`, `roteiros-npc.txt`): quem chega à estátua sai em qualquer nível. O grupo salvo nasceu em Incarnam (mapa
10294) e subiu a 30 andando só por essas saídas reais, então o estado salvo já é o de quem desceu. Nada faltava no motor
(ações de NPC, diálogos, transportes, etapas de missão); nenhum código de servidor mudou.

**Primeira missão de Astrub.** Escolhida a 25 (NPC 480 em 7381, a duas trocas de mapa do zaap): dá luta de verdade (a lã 384
vem dos grupos reais de 7607 com um `101`, 60 % no grau 1) e passa por onze mapas reais. O corpo do teste de nível 80 virou
`play_quest_25` (sem mudança de comportamento) e o carregador do grupo salvo ganhou `party_from_state_file_with`, que roda
regras e mochila do teste depois do estado do servidor do grupo.
**Teste.** `saved_level_30_character_plays_quest_25_in_astrub_over_sockets` (ignorado, precisa do estado salvo; uma cópia
dele em `PARTY_STATE`): o primeiro membro do grupo de nível 30, parado em 7805 (porto), anda pelas saídas reais até o mapa do
zaap 7411, luta os grupos reais de 7607 com os feitiços do próprio personagem até a lã cair, e termina a missão 25 (055, 056,
08 1200). 4,4 s em release; sem console, sem nível, sem vida escrita.
**Substitutos que ficam** (os da spec 41 §26): a regra que começa a 25 e a luta forçada do `472` (nenhum grupo o traz), o
objetivo 155 como a resposta 176 e o item 88 na mochila; o 6853 vem da missão 39, que o teste joga.
**Falta:** a 25 não é a primeira missão que o jogo original oferece na ordem de uma conta nova (isso exigiria saber a ordem
real de oferta, que o pacote não traz); as missões 9, 12 e 147, com itens de ofício, ficam sem os itens vindos de luta ou
ofício reais (a 9 pede 151, 6868 e 468, feitos por receita, nenhum cai de monstro).

## T214 (os substitutos da missão 25 conferidos contra a referência)

Cada um dos cinco substitutos do teste da 25 foi procurado de novo na referência (scripts de NPC e de mapa, tabelas do
banco e código do servidor). Resultado: o motor não deixa nada de fora; **a referência não tem comportamento a portar** para
quatro deles, e o quinto já é real. Nenhum código de servidor mudou e nenhum teste novo entrou.
- **Começo da 25.** O NPC 480 só faz a pergunta 2080, que no banco não tem resposta nenhuma (texto de quem não tem tempo). A
  missão não tem script próprio (só a 43 e a 45 têm, em Astrub), nenhuma ação de resposta `M` a nomeia, a linha da missão não
  traz NPC nem condição. Nada a começa; o conversor já escreve isso.
- **Luta contra o 472.** Nenhum grupo de mapa, de script ou de masmorra traz o monstro; o script do NPC 480 não força luta
  (o `472` que aparece nos scripts de 7581 é o NPC Saketsu, não o monstro). Sem gatilho real.
- **Objetivo 155.** É um objetivo genérico (sem NPC, sem item, sem monstro). Nenhum script nem código do servidor o cumpre; a
  resposta 176 da pergunta 2083 não tem ação. A resposta 176 como cumprimento segue como escolha do porte (§26).
- **Item 88.** Só receita (`303*4;420*1`, ofício 13, bancada 7013). O 303 se colhe (ofício 2), mas o 420 só cai de seis grupos
  de monstros longe de Astrub a 0,1 a 0,2 % e de nenhum outro lugar (sem colheita, loja nem recompensa), além de exigir
  aprender dois ofícios. Não cabe num teste de socket; segue na bolsa.
- **Item 6853.** Já é real desde a T167: vem da etapa 102 da missão 39, que o teste joga de ponta a ponta. O que continua
  escrito no teste é só o começo da 39 pelo NPC 484 (sem fonte real, como o da 25).
Resta, portanto, o mesmo da T213: começo da 25, luta do 472, objetivo 155 e item 88 como substitutos, todos por falta de
comportamento na referência (ou, no 88, custo de prospecção), não por falta de motor. O teste da 25 (rede, cópia do estado de
nível 30 e o de nível 80) segue passando.


## T215 (levantamento das missões de Astrub que a referência roda de ponta a ponta; a 53 jogada pelo personagem de nível 30 salvo, sem estande-in)

**Critério.** Uma missão é «de verdade» quando a referência (a) a começa por um NPC ou por ação real, (b) cumpre todos os
objetivos no servidor, (c) tem para todo item pedido uma fonte alcançável por um personagem de uns 30 níveis (drop de monstro
em grupo de mapa ou fixo, colheita, loja, recompensa de etapa) e para todo monstro pedido um grupo, e (d) põe no mapa os NPCs
que ela pede para falar. Levantadas as 64 missões do guia de Astrub mais a 43 (pacote: `missoes.txt`, `dialogos.txt`,
`roteiros-npc.txt`, `drops.txt`, `grupos-mapas.txt`, `grupos-fixos.txt`, `lojas.txt`, `receitas.txt`, `npcs.txt`).

**Por que as missões com resposta `M` quase nunca começam.** A pergunta que leva à resposta `M<n>` traz a condição `QE!=<n>` em
11 das 12 missões de Astrub (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151). Pela tabela do §26 da spec 41, `QE!=` não vale para
quem nunca teve a missão, então o diálogo cai na pergunta de «já concluída» (para a 14: 1856 mostra 2133) e a resposta que
começa nunca aparece a um personagem novo. Foi o que o teste da 14 com o personagem salvo mostrou: o primeiro `DQ` já veio
com a 2133. As regras `avail:<n>` escritas nos testes das missões 5, 9, 14 e semelhantes são, portanto, substitutos de começo
que a referência não tem.

| Veredito | Missões | Nº |
|---|---|---|
| **De verdade** | 43 (NPC 524 em 7423: resposta 1878 e luta forçada dos 469, ambos da regra do pacote; teste de socket de nível 14 já existente), **53** (NPC 477 em 7551: pergunta 1852 sem condição, resposta 1610 `M53`; oito 480 do grupo fixo de 7552; fala final com o 477) | 2 |
| Começa de verdade, mas não fecha | 4 (3 objetivos `later`), 44 (1 `later` e o item 6859 sem fonte), 45 (a fala com o NPC 506, que não está em mapa nenhum), 152 (a fala com o NPC 813, sem mapa, na etapa 281) | 4 |
| Começo barrado por `QE!=` | 3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151 | 11 |
| Quadro do 606 | 29, 30, 32, 33, 34, 35, 115 a 119: objetivos genéricos, o procurado (459, 460, 462, 463, 464, 481, 446, 550, 552, 554, 555) não está em grupo nenhum e o drop de troféu é de ação 4, que ninguém sorteia | 11 |
| Sem começo na referência | 7, 8, 12, 15, 16, 19, 20, 21, 25, 27, 36 a 39, 42, 47 a 52, 112, 126, 127, 130, 146 a 150, 157, 281, 304, 446, 471, 493, 494 (T164 e T214); entre elas 8, 16, 19, 21, 27, 147 e 281 pedem ainda itens sem fonte (6815, 6803, 6806 a 6814, 6833 a 6838, 6820 a 6826, 593, 10016, 471) | 37 |

Total: 2 de verdade, 63 não. Das barradas por `QE!=`, a 14 e a 5 teriam fontes reais para todos os itens (881 e 885 dos 134 e 149 de 7289,
384 do 101, 387 e 388 do 104, 1690 do 159 e 407 do 103 de 7375 a 8 trocas do zaap; 365, 385 e 377 dos 52, 101 e 59 e o 47 de 3676 na 5), mas
não começam; se um dia a referência as começar de outra forma, os itens já têm de onde sair.

**Escolhida: a 53.** `saved_level_30_character_plays_quest_53_in_astrub_over_sockets` (ignorado, precisa do estado salvo; uma cópia em
`PARTY_STATE`): o primeiro membro do grupo salvo de nível 30 (parado em 7805) anda pelas saídas reais até o 477 em 7551, começa a
missão pela resposta real 1610, vence sozinho o grupo fixo real dos oito 480 de 7552 com os próprios feitiços (marca a derrota, 10 de XP),
e a fala seguinte com o 477 paga a etapa 148 (40 de XP, 30 kamas) e a termina. Sem regra escrita (`set_rules(game, "")`), nada na
mochila, sem console, nível nem vida escritos. 2 s em release. A única regra do teste é a lista de grupos: só o grupo fixo de 7552.

**Portado.** Nada: o motor já tinha tudo (resposta `M`, derrota por grupo fixo, fala que cumpre objetivo). Nenhum código de servidor mudou;
só entrou o teste. A tentativa com a 14 (`farm_items`, grupo de quatro lutando as fontes reais) ficou de fora do código pelo bloqueio acima;
o desvio fica em `scratchpad/t215/quest14-attempt.diff`. Achado de passagem: o personagem de nível 30 sozinho perde para os grupos de
quatro a oito monstros dos campos de Astrub (7289, 7607, 7423, 7440 não têm grupo de gen. zero com menos de quatro monstros nem após o relógio avançar); esses campos pedem o grupo de
quatro, como a subida.
**Falta:** o jogo original deixa o personagem de nível 30 sem missão de Astrub com item e luta jogável sem estande-in (só a 43 e a 53, sem item);
as barradas por `QE!=` dependem de uma leitura diferente da condição (a spec 41 §26 segue a tabela da referência).

## T216 (a condição `QE!=` conferida na referência; nenhuma das 11 missões barradas começa de verdade)

**Achado.** A leitura do §26 da spec 41 está certa: o avaliador de condições da referência devolve, para `QE` sem a missão,
«o operador contém `==`» (`!=` não vale) e, com ela, «concluída». Mas o motivo de a 14 e a 5 não começarem não é a condição. Os
NPCs da referência falam por roteiro de NPC que pergunta direto (pergunta e lista de respostas fixas, sem avaliar a condição da
tabela legada) e, nos roteiros dos NPCs das missões 3, 5, 9, 10, 11, 13, 14, 24, 128, 131 e 151, nenhuma resposta começa a
missão: o da 14 vai de 1856 a 1612/1613, 1858, 1649 e termina na 2133 sem ação; o da 9 termina na 2069. A resposta `M<n>` da
tabela do pacote só existe na tabela legada, que esses NPCs não usam. Só um roteiro de NPC da referência começa missão (NPC
196 em 7388, missão 18, resposta 685), e as perguntas 985, 986 e 685 dele não estão no `dialogos.txt` do pacote.

**Motor.** Nada mudou (o teste da tabela `QE`/`QT`/`Qa` em `conditions.rs` já fixa a leitura). Nenhuma missão jogada: a 14 e a 5 só
andariam com regra `avail:<n>`, que é estande-in.

**Falta.** Quando o gerador de roteiros ler a missão 18 (NPC 196 em 7388: perguntas 985/986, resposta 685 que começa; etapas 55,
57 e 58: descobrir, vencer um 182 e levar os itens 1746 e 1747), ela é a candidata a missão de Astrub com começo real e item.

## T217 (a tabela de diálogo do cliente original começa as missões que o roteiro da referência não começa; a 14 jogada pelo grupo de quatro salvo, sem estande-in)

**A missão 18 não se joga.** O roteiro do NPC 196 começa a missão 18 pela resposta 685 depois da pergunta 985, e o
conversor de roteiros passou a lê-lo (`p:questFinished`, `p:questOngoing`, `p:startQuest` e `p:ask()` vazio, este só na zona
`specials`; regras `196|done:18|0|end`, `196|open:18|0|ask:986`, `196|-|0|ask:985:685`, `196|-|685|quest:18;ask:986`), e o gerador do
pacote passou a pôr no `dialogos.txt` as perguntas dos roteiros de NPC sem modelo no despejo (Q985, Q986 e R685; as demais linhas
do arquivo não mudaram). Mas o NPC 196 não está em mapa nenhum do pacote nem do despejo: a linha `7388:196:1:564` de `npcs.txt` é o
NPC 564 na célula 196, e o T216 a tomou pelo modelo 196. Além disso nenhum grupo do pacote tem o monstro 182, nenhuma
tabela dá o item 1747 e o objetivo 102 (descobrir) não tem mapa. Sem NPC no mundo, a missão 18 não começa em jogo nenhum, e o
roteiro convertido não foi instalado no pacote (nada a jogar). Nenhum teste de socket da 18.

**Decisão de porte** (spec 41 §26, T217): quando o roteiro da referência não começa a missão, o motor segue a tabela de diálogo do
cliente original; `QE!=n` vale só para quem nunca teve a missão `n`. Mudança: `conditions.rs` (`QE` sem a missão vale com os dois
operadores; com a missão, só `==` e só concluída). Testes que falhavam antes: `quest_state` (linha `QE!=` ajustada) e
`a_start_answer_gated_on_not_having_the_quest_is_shown_to_a_character_who_never_had_it`. Teste de socket que fixava a leitura só da
referência e foi ajustado: `newborn_breed_8_plays_quest_194_to_the_end_over_sockets` (começa a 190 pela cadeia real antes da 3788).

**Quantas das 11 começam.** As 11 (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151) começam pela tabela do pacote para um personagem que
nunca as teve, e nenhuma é oferecida de novo a quem a tem em andamento ou concluída
(`the_dialog_table_of_the_pack_starts_the_eleven_astrub_quests_for_a_character_who_never_had_them`). A 151 já começava, pelo roteiro
do 810 que só pergunta a 3353 (a resposta 2987 cai na tabela); as outras 10 passam a começar agora.

**Jogada: a 14.** `saved_level_30_party_plays_quest_14_started_by_the_dialog_table_over_sockets` (ignorado, precisa do estado salvo;
uma cópia em `PARTY_STATE`): o grupo de quatro de nível 30 salvo luta os grupos reais dos campos (regras do pacote, sem regra
escrita, nada na mochila, sem console, nível nem vida escritos) e o primeiro membro junta pelos drops reais 881, 885 e 384 dos 134,
149 e 101 e 387, 388, 1690 e 407 dos 104, 159 e 103 (nesta rodada: 6, 7 e 11, e 1, 6, 2 e 2); anda até o NPC 467 em 7548, é mostrado
1856 e começa pelas respostas reais 1613 e 1649 (`M14`); as três entregas são da própria tabela (abre o diálogo, o servidor tira os
itens e paga a etapa): 2500 XP e o item 6800, 3500 XP e o 6801, e por fim 11000 XP, 500 kamas e o 6802, com a missão concluída
(056). 52 s em modo de teste. O auxiliar novo é `farm_with_party` (o grupo luta os grupos de mapas com os monstros pedidos, até caírem
os itens) e `MateOutcome` passou a levar os itens do fim de luta de cada membro.

**Falta.** Os testes das missões 5, 9, 14 e semelhantes com regras `avail:<n>` (um só para a 14, de nível 80 com console) continuam,
mas já não são substitutos de começo necessários; trocá-los pela tabela é trabalho de uma volta própria. A missão 5 (365, 385 e 377
dos 52, 101 e 59, e o 47 de 4239) tem fontes para todos os itens e é a candidata seguinte para o grupo salvo. A 18 só joga se um
mapa pôr o NPC 196, o monstro 182 e a fonte do item 1747.

## T218 (os substitutos `avail:<n>` trocados pelo começo real da tabela de diálogo; a missão 5 jogada pelo grupo de quatro salvo, sem substituto)

**Trocados: 8 de 11.** Os testes das missões 9, 11, 128, 131, 5, 14, 53 e 152 deixaram de escrever a regra `avail:<n>`: o
personagem começa pela tabela do pacote (perguntas 1840, 1910, 3016, 3044, 1918, 1856, 1852 e 3364 com as respostas reais). Duas
coisas mudaram junto: as regras de reserva `-|0|ask:<n>` dos mesmos NPC foram tiradas (com uma regra de roteiro no NPC, o roteiro
ganha da tabela e a esconderia), e na 53 sobrou a regra `477|open:53|0|ask:1854`, porque a tabela mostra a 1852 também depois do
começo (a pergunta não tem condição); esse trecho segue substituto, só do depois. As regras de etapa (`step:`, `bring:`, `obj:`)
dos testes antigos continuam como estavam: o que a tabela dispensa é só o começo.

**Seguem com regra de começo (3).** A 147 (NPC 807), a 12 (449) e a 27 (486) começam por `quest:<n>` de roteiro; as perguntas da
tabela deles (3330, 1841 com `QE!=3`, 2030) não têm resposta com `M<n>`, então a tabela não começa essas missões e o começo segue
sendo regra escrita. Os demais `avail:` (missões 179 a 199, NPC de Incarnam) não foram examinados nesta volta: os testes dizem copiar as
linhas reais do roteiro; fica para uma volta própria conferir um a um.

**Missão 5 jogada.** `saved_level_30_party_plays_quest_5_started_by_the_dialog_table_over_sockets` (ignorado, precisa do estado
salvo; cópia em `PARTY_STATE`): o grupo de quatro de nível 30 luta os grupos reais dos campos (365 do 52, 385 do 101 e 377 do 59:
11, 14 e 6 de cada nesta rodada), o primeiro membro anda até o NPC 462 em 7544, a 1918 é mostrada pela tabela e as respostas 1657
e 1658 (`M5`) começam; as três entregas são da tabela (1700 XP e o 6773; 1700 XP e 200 kamas; 2600 XP e 250 kamas) e o grupo
vence o monstro 47 no grupo real de 4239; a missão termina. 86 s em modo de teste. Nenhuma regra escrita, nada na mochila, sem
console, nível nem vida escritos. Nenhuma mudança no motor. Os avisos do fim da luta (055, 056, 11000 XP) não se conferem no teste
em grupo: o auxiliar lê o mapa de novo depois da luta e os apaga; vale o estado da missão (concluída).

## T219 (o teste de nível 5 sem sorteio solto; as missões 12, 27, 4, 44 e 45 conferidas na referência)

**O teste instável.** `four_newborns_grow_to_level_5_by_real_fights_alone_over_sockets` perdeu uma luta sorteada numa rodada completa e passou
sozinho. O servidor já é determinístico (grupos de um mapa por semente fixa de mapa e geração; sorteios da luta por semente da luta), então
não havia semente a injetar. A variação vem do próprio teste: o grupo escolhe o mapa pelas taxas medidas em segundos de relógio de parede
(`record`, `hop_secs`), e o grupo de cada mapa se move com o tempo; duas rodadas seguidas passavam por mapas e lutas diferentes (a partir da
luta 4). Mudança, só no teste: nas subidas curtas (alvo até 5 níveis) os segundos das taxas vêm do modelo (`FIGHT_SECS`, `VISIT_SECS`) e
não do relógio, e a margem de soma de níveis abaixo do nível 12 cai de `1,25 n + 3` para `1,25 n + 2`. Nenhuma regra do motor mudou. A rota
continua a depender de quais grupos o mapa mostra no momento, então a subida não é idêntica a cada rodada, mas a margem mais segura é a que
afasta a luta perdida. Cinco rodadas seguidas passam (registros em `scratchpad/t219`).

**Missões 12 e 27: não se jogam sem substituto.** Nenhuma resposta do pacote começa a 12 nem a 27 (as respostas do 449 são 1637 `M3+P1881`
e 1636; a pergunta 2030 do 486 leva só à 1952, `P2347`); `roteiros-npc.txt` não tem `quest:12` nem `quest:27`, e os roteiros da referência
(`scripts/data`) só chamam `finishQuest(12)` no NPC 891 de Incarnam, que é outra missão 12 do ciclo 6, 12, 18, 24. Os itens também não têm
fonte: 6850 (as três etapas da 12) e 6820, 6822 a 6824 e 6826 (a 27) não estão em `drops.txt`, `lojas.txt` nem `receitas.txt`. O começo e os
itens dos dois testes de socket existentes seguem sendo regras escritas e a mochila cheia; é o que há para jogar enquanto a referência não
tiver começo.

**Missões 4, 44 e 45: começam e não fecham, e a referência também não fecha.**
- 4: os roteiros do NPC 457 (`457_Soki_q4`) e do 470 (`470_Raih_Resserd_q44`) trazem a marca «TODO: ligado à missão 4 / 44» e só perguntam e
  terminam o diálogo; os objetivos `later` (35, 41, 39 na 4; 263 na 44) não têm código que os cumpra. Nada a portar: o motor segue a referência.
- 44: além disso o item 6859 (etapa 145) não tem fonte.
- 45: o roteiro do NPC 506 existe e cumpre o objetivo 306 depois das respostas 1859, 1959, 1960 e 2106, mas só para quem a missão está
  disponível; o NPC é posto nos mapas 5803 e 7571 (célula 164) pelo roteiro de mapa da referência, e o gerador do pacote lê as posições
  só do despejo SQL, por isso `npcs.txt` não o tem. Porte que falta: o conversor ler `map.npcs` dos roteiros de mapa e o pacote ganhar a linha;
  não feito nesta volta (é dado do pacote e do conversor, não do motor), e a 45 pede ainda o monstro 465, o 505 e o objetivo «descobrir» 264.

**Motor.** Nada mudou no motor (`crates/game-server` intacto); só o teste de socket e esta seção.

## T220 (NPCs postos por roteiro de mapa no pacote; a missão 45 jogada até o fim pelo grupo salvo)

**O que faltava.** O gerador do pacote lia as posições dos NPCs só do despejo SQL. A referência também põe NPCs por `map.npcs` nos roteiros de
mapa (mapa, modelo, casa, direção) e declara modelos em roteiros de NPC (`Npc(id, figura)`, sexo 0, tamanho 100 e cores -1 por padrão). O
NPC 506, que a missão 45 pede, só existe por esses dois caminhos. Mudança no conversor (sala suja): `le_lua_npcs` e `le_lua_npc_modelos`, com
testes; o modelo do roteiro só vale onde o despejo não tem o modelo. Resultado: `npcs.txt` passa de 803 para 887 linhas (84 NPCs a mais; o 506
nos mapas 5803 e 7571, casa 164). O mapa de objetivos do conversor de roteiros ganhou o 306 da missão 45 (identidade), e o roteiro do 506 foi
posto em `roteiros-npc.txt`. `dialogos.txt` regenerado difere do do pacote (edições à mão de antes), por isso não foi trocado. Cópias:
`npcs.txt.bak-t220` e `roteiros-npc.txt.bak-t220`.

**Missão 45, sem substituto.** `saved_level_30_party_plays_quest_45_over_sockets` (cópia do grupo salvo, nada escrito): o 505 (mapa 7557)
inicia pela tabela de diálogos (pergunta 2214, resposta 1858); chegar ao 7571 cumpre o objetivo 264 (descobrir, 4000 XP); o grupo fixo do
monstro 465 de 7571 cai para os quatro (objetivo 305); falar com o 506 cumpre o 306; voltar ao 505 cumpre o 309, paga 8000 XP e fecha a missão.
O motor já tinha tudo (descobrir mapa, falar, derrotar, tabela de diálogos); nada precisou ser portado.

**Motor.** Nada mudou em `crates/game-server`; mudaram o teste de socket e esta seção.

## T221 (o pacote inteiro sai do gerador de novo: `dialogos.txt` e `roteiros-npc.txt` regenerados e instalados)

**A comparação.** As 40 tabelas do pacote (`servidor/*.txt`): 27 saem dos conversores Python da sala suja (`gerar_roteiros_npc.py`, `gerar_tabelas_servidor.py`,
`gerar_missoes.py`, `gerar_portas.py`, `gerar_custos_capital.py`, `gerar_roteiros_masmorra.py`), regeneradas numa cópia e comparadas byte a
byte com as instaladas. Só dois arquivos diferiam: `dialogos.txt` e `roteiros-npc.txt`.
Eram 3 diferenças de linha no diálogo (Q985, Q986 e R685, as da missão 18 do T217) e 5 no roteiro (as quatro regras do NPC 196 e o
cabeçalho), e as causas eram duas falhas do conversor, não edições legítimas à mão:
1. **Roteiro do NPC 196 não instalado, e a zona `specials` sem lugar no conversor.** O roteiro do 196 só sai com `--zona specials:196`, e
   essa zona ligava a pergunta vazia (`p:ask()` vira `end`) para todas as zonas da execução, o que mudava o NPC 382 de Incarnam
   (antes pulado, passava a sair `382|-|0|end`). Agora o sinal vale só durante a zona `specials`, e sem `--zona` o conversor gera as zonas
   do pacote (`ZONAS_DO_PACOTE`: Incarnam, Astrub 505, 506, 524, 606 e 810, e `specials:196`), o que reproduz o arquivo instalado mais as
   quatro regras do 196 (órfãs: nenhum mapa põe o NPC 196, nada a jogar).
2. **Perguntas de roteiro perdidas depois do T220.** O gerador das tabelas só aceitava as perguntas de roteiro de NPC «sem modelo»; desde o
   T220 o modelo declarado só em script (196, 506) existe, sem pergunta inicial, e Q985, Q986 e R685 deixavam de sair. Agora vale «sem
   pergunta inicial no despejo» (`tem_pergunta_inicial`). Efeito colateral certo: as perguntas do roteiro do NPC 506 (2215 a 2217, 2353 e
   2354, com as respostas 1859, 1959, 1960 e 2106) ganham linha em `dialogos.txt` (nove linhas novas; o roteiro do 506 mostra essas
   perguntas e a tabela as conhecia só pelo despejo).
Nenhuma diferença ficou sem origem na fonte. Instalados com cópia `.bak-t221`; depois disso, as 27 tabelas geradas são idênticas às instaladas. As outras 13 (`zaaps`, `zaapi`,
`bancadas-oficios`, `experiencia-oficios`, `coleta-pericias`, `masmorras`, `familiares`, `casas`, `receitas`, `animacoes-coleta`,
`cercados`, `ferramentas-oficios`, `baus`) não têm conversor Python na sala suja (vêm dos importadores em Rust ou de outra origem) e não
foram tocadas: nada a conferir aqui. Conversores: 4 testes novos nos dois arquivos de teste (zonas do pacote, pergunta vazia só em `specials`, modelo só de script).

**Prova.** `cargo test -p game-server -p server` (cortado a 20 MB): 1282 passam, 10 ignorados. Nenhuma mudança no motor.

**Missões do estado salvo (cópias de `party-level30.redb`, nada escrito).** Passam com o pacote regenerado: 14 (37 s), 5 (53 s), 45 (4 s),
53 (2 s), 25 (4 s) e a 151 em grupo com a segunda masmorra (25 s), todas em modo de lançamento.

**Subida longa em trechos.** `four_newborns_grown_by_real_fights_play_quest_151_and_win_the_second_dungeon_over_sockets` com
`PARTY_CHECKPOINT_DIR`: um trecho só, do nível 1 ao 30 por lutas reais, pontos de controle nos níveis 5, 10, 15, 20 e 25, a missão 151 em grupo
e as dez salas da segunda masmorra; teste inteiro em 2466 s (limite de 75 min por trecho), sem precisar de retomada.

## T222 (as outras 13 tabelas do pacote ganham conversor na sala suja; as 40 saem do gerador)

**Conversores.** Novo `gerar_tabelas_dados.py` (sala suja, com testes) lê o dump SQL e os scripts de dados e escreve, uma a uma: `zaaps`, `zaapi`,
`bancadas-oficios`, `experiencia-oficios`, `coleta-pericias`, `ferramentas-oficios`, `animacoes-coleta`, `masmorras`, `familiares`, `casas`,
`receitas`, `cercados` e `baus`. Só código e testes de conversor ficam no repositório sujo; os dados ficam só no pacote. Comparado byte a byte
com o pacote instalado (e com a saída do importador em Rust): 11 das 13 são idênticas de saída. Com as 27 do T221, 38 das 40 saem iguais; as duas
que diferiam foram decididas pela fonte e instaladas (cópias `.bak-t222`). Depois disso, as 40 tabelas geradas são idênticas às instaladas.

**Diferença 1, `receitas.txt` (128 linhas a menos).** O pacote tinha as receitas da carga inicial; a atualização de 16/04/23 apaga e recria a tabela
de receitas (2.261 linhas contra 2.369) e o servidor de referência só roda com essa. Os 128 itens que ficaram sem receita (por exemplo 7040, 3204,
638) continuam nas listas dos ofícios e agora saem como «sem receita», como o jogo os trata. Decisão: vale a fonte aplicada em ordem
(2.210 linhas).

**Diferença 2, `masmorras.txt` (as salas `S1` a `S10` trocadas pelas de `S8541` a `S8549`).** O script de uma das masmorras guarda as salas
em lista (`{mapId = 8541, ...}`) e o importador em Rust lia a posição da lista como número do mapa, o que gerava dez salas falsas (mapas 1 a 10) e
deixava a masmorra sem destino de vitória. Agora a sala vale pelo campo `mapId` (corrigido também em `rooms_of`, com teste). O mapa 8545 aparece
duas vezes na lista e o script ainda dá a ele uma regra própria (destino pela contagem de monstros 123 derrotados); a tabela tem um só destino por
sala, então vale a entrada de baixo (sala 7, 8547:393), igual ao laço do script. A regra por contagem não cabe no formato e fica como pendência.

**Sem fonte / lacunas conhecidas.** Pesca: o arquivo do pescador não chama o registro de coleta, só traz uma lista local; por isso `coleta-pericias`
não tem as perícias de pesca (P16 da spec 46), igual ao instalado. Não mudou nada.

**Prova.** `cargo test -p game-server -p server` (cortado a 20 MB, modo de lançamento): 1282 passam, 10 ignorados. Testes do importador: 156 passam.

## T223 (a sala 8545 da masmorra em lista escolhe o destino pelos monstros derrotados)

**Regra da referência.** O script da masmorra põe, no mapa 8545, uma função de fim de luta própria: ela conta quantos monstros do modelo 123
estavam entre os derrotados; com exatamente 2 os vencedores vão para o mapa 8543 (célula 403, a terceira entrada da lista), com qualquer outra
contagem vão para o 8547 (célula 393, a sétima). O mapa tem dois grupos fixos do script: o da célula 373 (quatro do 603 e dois do 123, contagem
2, vai à sala 4) e o da célula 150 (três do 123 e três do 603, contagem 3, vai à sala 8); os outros grupos do mapa que vêm do banco (células 123,
164 e 359, três do 123 cada) também dão contagem 3.

**O que mudou.** `masmorras.txt` ganha o registro `R<mapa>:<modelo>:<contagem>:<mapa destino>:<célula>`: com exatamente essa contagem de monstros do
modelo derrotados, os vencedores vão ao destino do `R`; senão vale o `S` da sala (o ramo `senão`, `S8545:8547:393`). Servidor: `Dungeons` lê o `R`
(duas regras iguais recusam o texto) e `win_destination_after(mapa, derrotados)` escolhe; o fim de luta em `session/combat.rs` conta os monstros do
time 1 por modelo e usa essa função. Importador em Rust: `count_rule_of` lê a função (contagem, modelo, as duas entradas da lista por posição e o mapa
de `v.mapId ==`) e `convert` grava o `R` depois dos `S`. Conversor da sala suja: `regra_de_contagem` faz o mesmo. As duas saídas são idênticas
byte a byte e o pacote instalado recebeu a única linha nova (`R8545:123:2:8543:403`; cópia `.bak-t223`).

**Provas.** Testes novos: `a_room_rule_depends_on_the_monsters_killed` (servidor), `a_count_rule_picks_between_two_list_entries_by_the_monsters_defeated`
(importador) e `test_regra_de_contagem_escolhe_entre_duas_entradas_da_lista` (conversor).

**Pendência (jogo por soquetes não feito).** A masmorra do Dragão Porco não tem guardião de forma padrão: a entrada exige a chave do labirinto (7511)
e a da masmorra (8320), ambas na loja do NPC 786 (mapa 10121, 2000 kamas cada), a travessia do labirinto (mapas 9371 a 9394, entrada pelo mapa 1413 saída 210)
e só então o NPC 784 do mapa 9395 leva à sala 1 (8541). As conversas do 784 nos mapas 9397, 9396 e 9395 (chave do labirinto, laje, duas chaves) não têm roteiro no pacote nem teste, e a rota de Incarnam a
10121 e 1413 passa por mais de cinquenta mapas; as salas 1 a 3 pedem um grupo de nível acima de 30 (o 603 tem de 30 a 38 de nível, 300 a 420 de vida). Os dois ramos da 8545 ficam
provados só em unidade (o jogo real de ponta a ponta fica para a volta que modelar a entrada).


## T224 (a entrada da masmorra em lista: a loja do NPC 786, o guardião 784 e o labirinto, jogados por soquetes)

**Regra da referência.** A entrada pede duas chaves: a do labirinto (7511) e a da masmorra (8320), vendidas pelo NPC 786 no mapa 10121 (o salão do
2000 kamas cada). O salão e os oito mapas em volta não têm saída para o mundo: o jeito de sair é o zaap do mapa 10114 (objeto na casa
268, ponto do zaap na 282). O NPC 784 fala em todos os mapas do caminho, e cada função de conversa é escolhida pelo mapa:
- **9397 (entrada do labirinto):** a pergunta 3216 mostra a resposta 2847 só a quem tem a chave 7511 (a outra, 2849, abre a explicação de sete
  perguntas); 2847 leva ao mapa 9396, casa 387.
- **9371 a 9394 (dentro do labirinto):** a pergunta 3220 oferece sair (2853, de volta ao 9396 casa 387) ou a explicação (2852).
- **9396 (laje):** 3221, 2854, 3222 e 2855, que devolve ao 9397 casa 90.
- **9395 (saída do labirinto):** a pergunta 3223 mostra a resposta 2856 só a quem tem as duas chaves; a resposta gasta uma de cada e leva à sala 1
  (mapa 8541, casa 336).
O labirinto em si são as casas de teletransporte dos mapas 9371 a 9395, e o despejo do banco as guarda com a ação 979 (a 0 é o teletransporte
simples). Os quatro teletransportes que o script de Lua põe no 9395 são o inverso exato de quatro dessas casas, o que mostra que 979 é o mesmo
teletransporte; o servidor de referência não lê a tabela antiga, só os scripts, então sem a ação 979 o labirinto não teria saídas internas.
O chaveiro (`hasKeyChainFor`) não é portado: o pacote não tem o item para a chave do labirinto (o caso do chaveiro da segunda masmorra segue como
está).

**O que mudou no pacote e nos conversores.**
1. `gerar_tabelas_servidor.py` lê as casas de ação 979 como teletransporte (teste `test_celula_de_teletransporte_do_labirinto_vale_como_a_de_acao_zero`,
   visto falhar antes). Efeito: `saidas.txt` ganha 108 linhas (as 96 casas do labirinto que o script não cobre e as 12 do mapa 9396 que faltavam).
2. Dezesseis mapas do labirinto não estavam no pacote (9372, 9373, 9376, 9380, 9382 a 9386, 9388 a 9394): decifrados com `decifrar_mapas.py`
   do cliente de macOS e instalados em `mapas/`; `chaves-mapas.txt` e `posicoes-luta.txt` ganham 16 linhas cada.
3. `gerar_roteiros_masmorra.py` ganha `converte_chave` e leitores de constantes, ramos e laços de mapa: 257 regras do 784 em `roteiros-masmorra.txt`
   (gasto de item como passos `take`, condição `item:` para mostrar a resposta). Só o 784 usa a leitura nova (`NPCS_DE_CHAVE`); as funções da mesma
   forma do 783 ficam para a volta que as jogar. Três testes novos no conversor, vistos falhar antes.
4. Cópias `.bak-t224` de `chaves-mapas`, `posicoes-luta`, `saidas` e `roteiros-masmorra`; as 40 tabelas voltam a sair iguais do gerador.

**Motor.** Nenhuma peça nova: a gramática de roteiros (`item:`, `map:`, `take`, `tp`, `ask`) já cobria a porta de duas chaves, e a loja do NPC
(`ER0`) abre qualquer NPC com venda. Por isso o teste de unidade novo (`a_key_door_takes_both_keys_and_moves_the_character_only_when_the_bag_holds_them`)
passou de primeira (não foi visto falhar: não havia código a escrever); ele fixa a regra.

**Jogo por soquetes (sem substitutos).** `saved_level_30_party_buys_the_keys_crosses_the_maze_and_enters_the_first_room_over_sockets` (cópia de
`party-level30.redb`, modo de lançamento): os quatro do estado salvo, que já guardam 208 a 246 mil kamas ganhos nas lutas da subida (nenhum kama
escrito, nada de venda precisou), aprendem o zaap de Astrub (7411) e o do salão (10114), andam pelas saídas reais, compram as duas chaves do 786
(2000 kamas cada, folha de kamas conferida), saem pelo zaap do salão até 7411 (a viagem custa pelas coordenadas), andam as 49 trocas de mapa até 1413
e pela saída 210 até 9397; o 784 mostra a chave (3216, resposta 2847), o grupo cruza o labirinto (9396, 9373, 9375 e 9395) e o 784 de 9395 (3223,
2856) gasta as duas chaves (avisos 022) e leva os quatro à casa 336 da sala 1 (8541). Jogar as salas fica para a próxima volta.


## T225 (as salas da masmorra em lista jogadas por soquetes: os dois ramos da 8545 provados, as salas fortes pedem um grupo de nível 60 ou mais)

**Jogo (cópias do estado salvo, sem substitutos, nada escrito).** `saved_party_plays_the_rooms_of_the_list_dungeon_taking_both_branches_of_room_8545_over_sockets`
e `..._taking_the_direct_branch_of_room_8545_over_sockets` entram pela porta de duas chaves (a mesma entrada do T224, agora no auxiliar
`party_in_the_first_room_of_the_list_dungeon`) e jogam as salas em grupo de quatro. O grupo de cada sala é o do pacote (duas ou mais
marcas por sala; o grupo mais perto do caminho é o que se enfrenta).
- **Sala 1 (8541, cinco do 123) e sala 2 (8542, cinco do 603):** vencidas pelo grupo de nível 30 e pelo de nível 40; o ganho leva à casa 198 da 8542 e à 320 da 8545.
- **Sala 8545, ramo da contagem 2:** o grupo da casa 373 (quatro do 603 e dois do 123) vence e leva os quatro ao **8543, casa 403** (regra `R8545:123:2:8543:403`).
- **Sala 8545, ramo contrário:** um grupo de três do 123 (qualquer outro que não o da 373) vence e leva ao **8547, casa 393** (o `S` da sala). O segundo teste prova esse
  ramo direto; o primeiro, pelo 8543, volta ao 8545 depois da 8544 e da 8546, mas só chega lá com um grupo que vença a sala 8543.
- **Sala 8543:** o grupo (uma marca do 601 mais cinco do 123, ou três do 601 e três do 123) cai por inteiro, tanto no nível 30 quanto no 40; na 8547 (dois ou três do 600 e seis ou cinco do 123), também.
  O 601 tem nível de 60 a 72, 700 a 900 de vida, e o feitiço dele dá 100 a 150 de dano por lançamento; o 600, nível 60; o chefe 113, nível 100 a 120, 2250 a 2650 de vida.
  Sem pecinha de motor faltando que se tenha achado: a derrota é de força, não de regra (as quatro salas anteriores e os dois destinos funcionam).
  Os testes param na primeira sala perdida (`play_list_dungeon_rounds`) e exigem as rodadas de `LIST_ROUNDS_MIN` (padrão 3); com um grupo mais forte, `LIST_ROUNDS_MIN=10` exige a masmorra inteira.

**Subida em trechos.** Novo teste `saved_party_climbs_on_past_level_30_by_real_fights_over_sockets` (`PARTY_STATE` cópia, `PARTY_GROW_TO`, `PARTY_CHECKPOINT_DIR`,
`PARTY_GROWN_STATE`): um trecho de ~35 min do nível 30 ao 40, só lutas reais (10 841 lutas, sempre no mapa 7805), pontos de controle nos níveis 35 e 40. O ritmo cai
com o nível (143 s para o 31, 250 s para o 36, cerca de 500 s para o 40), e o grupo gasta quase todo o tempo em grupos de um único monstro do 101, que rendem pouco:
chegar ao 60 pelo mesmo caminho custaria muitas horas (vários trechos de 75 min). O escolhedor de mapas da subida (`pick_map`/`beatable`) ficou no mapa 7805 o trecho inteiro; ver se ele deixa de procurar mapas mais
fortes é o que a próxima volta deve olhar antes de gastar mais horas.

**Motor.** Nada novo portado (o motor já cobria a regra por contagem, a porta de duas chaves e o fim de luta por destino); mudaram só os testes de soquete e esta seção.
**Estado salvo mais forte:** nível 40, `checkpoint-L40.redb` na área de rascunho da sessão.

## T226 (a subida do grupo: por que ela fica no mapa 7805, e o que o ritmo diz sobre chegar ao nível 60)

**O escolhedor de mapas (só ajudante de teste; o motor não mudou).** Achados, com `GRIND_RANK` ligado e cópias do estado do nível 40:
- Dois defeitos do modelo de visita (`visit`) corrigidos. (1) Ele contava, para cada tamanho de 1 a 3 monstros, *todos* os grupos do mapa; mas o tamanho de cada grupo
  é sorteado de `minSize` a `maxSize` (spec 46 §6.20), de modo que um mapa de 3 grupos com tamanho de 1 a 8 tem em média 3/8 de grupo de cada tamanho. Os mapas 2057 a 2060 (e a 742)
  apareciam 3 vezes melhores do que são. (2) Contava candidatos até o nível+2, mas `beatable` só deixa o mais alto ser o do nível (a partir do 12).
  Com o modelo certo o mapa 7805 (dez grupos fixos de um único monstro 101) é, de fato, o melhor ao alcance do grupo de nível 40: 350 a 600 de experiência por segundo medidos, contra 50 a 60 estimados nos outros.
- Testado com `STAY_FACTOR` baixo (o grupo sai do 7805 quando o outro mapa promete só 2 vezes mais): o grupo foi aos mapas 2057 a 2060, onde só havia grupos de 6 a 8 monstros
  (os três grupos do mapa, tamanho de 1 a 8), a saída ficou fechada por eles (`map ... is closed`) e a subida parou sem luta nenhuma. Não é um defeito de `pick_map`.
- Testado com a soma de níveis permitida maior (3 vezes o nível): o grupo perdeu os quatro contra **um único** monstro 447 (nível 40, 270 de vida, 8 PA, magias que somam força
  de 1 a 100 e invocam): o nível do monstro não mede a força, e `beatable` só conhece nível e soma. Com o teto de nível mais baixo (0,75 do nível) o grupo só vagou entre os mapas 96xx por falta de grupos pequenos.
  Nada disso virou código: o limite é a força do grupo (quatro cópias do mesmo personagem, sem equipamento), não a escolha do mapa.
- Por que o ritmo cai: o ganho de experiência de um grupo de soma de níveis `s` contra o grupo de quatro do nível `n` vale `(4,3 + s/4n) * (4n/s)^-1 / 4` quando `4n/s > 3`: no 7805 (monstro 101,
  níveis 3 a 15) cada luta paga cerca de 30 a 200 e cai com 1/n, enquanto a experiência por nível sobe cerca de 12 % ao nível.

**Subida medida (cópia do nível 40, só lutas reais, mapa 7805 o tempo todo; `climb.sh` na área de rascunho):** nível 41 em 583 s (2244 lutas), nível 42 em 677 s (2642 lutas), com 0,26 s por luta.
Extrapolação: nível 43 perto de 13 min, nível 44 perto de 15 min, depois disso mais de 15 min por nível. Chegar ao 60 (11,65 milhões de experiência contra 1,8 milhão no 40) por esse caminho passa de 10 horas.
Por isso o trecho parou no nível 42 e o grupo **não** chegou ao nível 60 a 70; as salas 8543 e 8547 continuam perdidas (grupo do nível 40 e do 30; ver T225) e a masmorra inteira (`LIST_ROUNDS_MIN=10`) não foi jogada.
**Cuidado de operação:** o `ps` do hook do `rtk` embaralha a saída; para ver processos use `/bin/ps -eo pid,etime,args`. Duas subidas ao mesmo tempo no mesmo log (e na mesma máquina) já deram uma luta "perdida" falsa (três conexões sem ver o fim da luta).

**Para a próxima volta.** O que falta para o nível 60 não é tempo, é força e fonte de experiência: (a) equipar o grupo com o que cai das lutas (hoje nenhum personagem veste nada) e diversificar as classes;
(b) um critério de risco por ficha do monstro (vida, PA, danos das magias, invocação e reforços) em vez de só nível e soma; (c) experiência de missões (as de Astrub e Incarnam pagam em blocos grandes).
**Motor.** Nada novo portado. **Estado mais forte salvo:** o do nível 40 (`checkpoint-L40.redb` do T225); o do 42 não foi guardado (a subida foi interrompida de propósito).

## T227 (os objetos vestidos chegam às lutas: as mudanças de magia da classe, o grupo equipado pelas lojas do saguão e um critério de risco pela ficha do monstro)

**Objetos vestidos na luta (provado).** Dois testes novos em `session/combat/tests.rs`: `worn_objects_change_the_fighter_life_damage_and_resistances_in_the_fight` (vida, vitalidade, força, dano
fixo e resistências de objetos vestidos aparecem na luta, em `FightStats` pelo caminho `worn_bonus`, `hero_of`, `Hero.stats`; já passava) e `class_pieces_worn_on_the_armour_positions_give_the_spell_changes_and_a_spell_keeps_the_first_one`.

**Motor portado: as mudanças de magia da classe (efeitos 281 a 291 do objeto).** Faltavam por inteiro: o chapéu e a capa de classe não mudavam nenhuma magia. Os testes foram escritos e **falharam antes**
(registro `class-mods-fail-first.log`, na área de rascunho): custo, alcance, dano mais dado crítico, espera e limite por turno, taxa de crítico e linha de visão de `fight/class_mods/tests.rs`.
- `fight/class_mods.rs`: `Fight::class_mod` e `Fight::modified_level` aplicam ao nível da magia (antes da validação do lançamento) o PA (285, tira pontos), o alcance (281 soma, 282 liga o alcance
  modificável), dano (283) e cura (284) somados em cada efeito e no dado crítico, espera (286), crítico (287, tira da taxa), linha reta (288), linha de visão (289), limite por turno (290) e por alvo (291).
  `Hero.class_mods` e `Fight.class_mods` (por lutador) guardam as mudanças; `Bonus::class_mods_of` lê o valor do **texto do modelo** (`id#magia#_#valor`, campo 3): o texto do objeto já rolado perde o valor.
  `worn_bonus` lê só as posições 2 a 7 (anéis, cinto, botas, chapéu, capa); uma magia guarda a primeira mudança que recebe.
- **Divergência registrada:** a referência liga essas mudanças ao conjunto 81 a 92 do objeto; o pacote não traz `conjuntos.txt`, e as portamos pelo intervalo de efeitos e pela posição.
- **Lacuna:** o golpe de arma (GA303) não está portado e o jogador de luta dos testes só lança magias: armas e escudos não servem ao grupo nas simulações.

**Equipamento comprado (soquetes, só caminho jogável, kamas dos próprios personagens).** Teste novo `saved_party_buys_and_wears_the_gear_of_the_hall_shops_over_sockets`
(`PARTY_STATE` e `PARTY_GEAR_STATE`): cópia do `checkpoint-L40.redb`, aprende os zaapes 297 (7411) e 268 (10114), anda ao saguão (10117 e 10122), compra e veste (`OM`), volta pelo zaap ao 7411
e salva `checkpoint-L40-geared.redb`; confere os objetos vestidos no estado salvo. Cada um dos quatro comprou: o **chapéu de classe 8619** do NPC 958 (10117) a 10 000 kamas
(muda as magias 141, 145, 154 e 155; o da 154 tira 1 PA) e **três capas 958** do NPC 1158 (10122) a 200 000 cada (600 000), vestindo a de maior inteligência (a construção é de fogo). Total por personagem:
610 000 kamas; sobraram 161 937, 190 860, 258 721 e 318 871. A capa vestida deu inteligência 36, 49, 46 e 42 (as outras duas rolaram menos). Os familiares da loja do NPC 812 (7415, 7518, 7711, 7712)
foram comprados e vestidos nas voltas de teste (1 kama cada), mas o texto do familiar novo vem sem característica (spec 52 §6): não dão estatística, e saíram da lista. Escudos, armas e anéis não foram comprados: o jogador de luta só lança magias e os anéis de conjunto não estão nas lojas do saguão. Ficha depois de vestir: vida 404, 415, 412 e 378; PA 6, PM 3.

**Critério de risco pela ficha (`PartyGrind::risk` e `beatable` no ajudante de teste).** Substitui a checagem de nível e soma quando o grupo está montado (a antiga fica como reserva antes da primeira
ficha). Do lado dos monstros, lê de `monstros-fichas.txt` e `feiticos.txt`: vida, PA, o dano médio dos efeitos 91 a 100 de cada magia (lançadas pelo melhor dano por PA), a maior das características
da ficha como multiplicador e um quinto a mais por magia de invocação (180, 181). Do lado do grupo, a ficha de cada membro (vida máxima, PA, característica do elemento e as magias escolhidas com seus
limites). Estimativa: rodadas = vida dos monstros / dano do grupo por rodada (com `FIGHT_EFFICIENCY` 0,35, medida nas lutas); dano levado = dano dos monstros por rodada x rodadas x `FOE_UPTIME` 0,4;
só é "vencível" se `dano levado x 1,5 <= vida do grupo` (1609). Resultado nas salas jogadas (rodadas, dano levado): 8541 (12 a 13, 711 a 770), 8545 (26 a 30, 680 a 970), vencidas de verdade;
8544 (60, 4717 a 7016) e 8547 (43 a 57, 8786 a 22 401), perdidas de verdade; 8543 estima 2374 a 6842 e foi vencida (o critério é conservador com os monstros 601: a característica 100 da ficha dobra o dano).
Cada rodada de `play_list_dungeon_rounds` agora imprime a estimativa de cada grupo. A subida longa (a saída do nível 1) não foi rodada de novo: ela usa o critério antigo até a primeira ficha e este depois.

**Salas, com o grupo equipado (nível 40, quatro personagens, soquetes):**
- 8541, 8542, 8545: vencidas. **8543: vencida agora** (antes perdida). Ramo direto (8545 -> 8547): perde na **8547** (monstros 600, de nível 60, dois a três deles com cinco a seis monstros 123).
  Ramo por 8543: perde na **8544** (monstros 601 e 603, seis a sete).
- Números por rodada de quatro turnos (`FIGHT_LOG`): **8547**, vida dos monstros 2510 -> 2127 em 5 rodadas (cerca de 77 por rodada, 22 por turno de personagem); o grupo levou cerca de 300 por rodada
  e caiu em 5 rodadas (vida do grupo 1609). **8544**, 3530 -> 1182 em 7,75 rodadas (cerca de 300 por rodada), seis monstros caem para três; o grupo caiu na 8a rodada, a 2 de vida do último.
  **8543** (vencida): 1450 -> 278 em 8,75 rodadas (134 por rodada), seis monstros para dois, o grupo desceu até 37 de vida.
- Lacuna para a próxima volta: o dano do grupo é de 20 a 35 por turno de personagem com 6 PA (a magia 154 tem cerca de 23 de dano médio); a 8547 pede cerca de 5 vezes mais dano por rodada, ou
  muito mais vida e resistência. Caminhos: o nível (cada nível dá pontos de característica e magia), o golpe de arma (GA303, hoje não portado) e os anéis e cintos de conjunto, que não estão à venda ao alcance do grupo.

## T228 (a luta de grupo que falhava sozinha, o golpe de arma portado e a arma comprada pelo grupo)

**O teste que falhava sozinho (`four_newborns_grow_to_level_5_by_real_fights_alone_over_sockets`).** Reproduzido só com três baterias completas ao mesmo tempo (uma em cada três, em média),
nunca sozinho. Prova: o servidor mandava tudo certo (a vida dos monstros chegava a 0 e o fim da luta vinha), mas no estado de luta **do cliente** de três das quatro conexões (as que entram na luta do
líder) o líder aparecia no time dos monstros; `foes_down` contava o líder como inimigo vivo. Causa: o líder da luta começa na casa do grupo, e essa casa está na lista de colocação do **outro**
time; o cliente deduzia o time pela casa na primeira vez que via o lutador e o guardava para sempre (`FightState::put`). Quem entra depois vê o líder antes de receber as listas
(ou as recebe com o líder ainda na casa do grupo) e o time ficava errado; quando o líder se colocava na casa do próprio time, nada corrigia. Corrigido em `retro-game/src/fight.rs`:
durante a colocação, uma casa de lista dá o time do lutador (a última vale); com a luta em curso as casas não dizem mais nada e o time fica. Teste novo, visto **falhar antes**
(`retro-game/tests/fight.rs`, `a_fighter_that_starts_on_a_cell_of_the_other_side_takes_its_team_from_the_cell_it_places_on`: `left: Some(1) right: Some(0)`).

**Golpe de arma (GA303), portado.** Faltava por inteiro (T227: lacuna). Camadas:
- Pacote: `servidor/armas.txt` (novo, `modelo:pa:alcance_min:alcance_max:taxa_critico:taxa_falha:bonus_critico:duas_maos`), gerado do campo de armas do dump pelo gerador (`monta_armas`, com teste).
  `ItemTable::with_weapons` e `WeaponSheet` o leem; sem o arquivo, nenhuma arma golpeia (cai no punho, a magia 0).
- Protocolo: `GA303<casa>` do cliente (`UseWeapon`) e, do servidor, `GA;303` (golpe com a casa), `GA;301` (crítico) e `GA;305` (falha crítica), em `FightAction`.
- Motor (`fight/strike.rs`): `Fight::strike` cobra o PA da arma (`Im1170` se faltar), confere o alcance da arma (`Im1171`, sem linha de visão), sorteia a falha crítica (o golpe não faz nada e o turno acaba)
  e o crítico (taxa da arma menos o crítico do personagem, reduzida pela agilidade como nas magias), e aplica as linhas de dano da arma (efeitos 91 a 101 e 108 do texto do objeto) à primeira presença da casa
  pelas mesmas contas das magias (`apply_spell`), com um fator a mais: `(100 + maestria da arma) x fator da classe com aquela arma` (classe 8: espada 100, martelo 95, as outras 90; a maestria vem
  dos efeitos das magias 390 a 397). O crítico soma o bônus da arma ao mínimo e ao máximo de cada linha (menos a de tirar PA). Sem arma vestida, o golpe lança o punho (magia 0).
  `worn_bonus` monta a arma da posição 1 (`Bonus.weapon`), `hero_of` a entrega à luta (`Hero.weapon`) e `session/combat.rs` trata `UseWeapon`.
- **Divergências e lacunas registradas:** o alcance de arma de martelo e de bastão atinge a área da arma (em cruz ou em linha) e aqui só a casa mirada; a pá e a pedra de alma não têm golpe especial;
  a tabela de fatores cobre as classes 1 a 10 e 12 e põe 90 nas outras.
- Testes (escritos antes, vistos **falhar** com o golpe devolvendo `ActionRefused`: 10 de 11 vermelhos; depois verdes): linhas do texto, ordem 303 / 100 / 102 e PA gasto, recusa sem PA e fora do alcance,
  fora do turno, falha crítica (305, turno acaba, nada aplicado), crítico (301 depois de 303, bônus somado), a agilidade sobe a taxa, classe e maestria escalam o dano, a característica do elemento, casa vazia e punho.
  Na sessão, `the_weapon_worn_strikes_with_ga303_and_the_fight_ends_when_the_last_foe_falls` e `a_model_without_a_weapon_sheet_strikes_with_the_fist_spell`.
- O jogador de luta dos testes (`play_fight_for`) conta a arma vestida entre as magias (`weapon_as_spell`, PA e alcance da folha, dano das linhas do objeto vezes o fator da classe) e golpeia (`C::UseWeapon`)
  quando ela rende mais por PA do que as magias.

**Arma comprada pelo grupo (soquetes, só caminho jogável, kamas dos próprios personagens).** Teste novo `saved_party_buys_and_wears_a_weapon_of_a_shop_over_sockets`
(`PARTY_STATE` e `PARTY_GEAR_STATE`): cópia do `checkpoint-L40-geared.redb`, os quatro andam de 7411 até o mapa 7511 (pelas saídas reais), compram do NPC 482 (loja de `lojas.txt`) o **martelo 493**
a 150 kamas cada (600 no total; sobraram 161 567, 190 490, 258 351 e 318 501), vestem na posição 1 (`OM`) e voltam ao 7411; o estado vai para `checkpoint-L40-weapon.redb` e o teste confere a arma
vestida de cada um no estado salvo. **Por que esse e não outro:** as lojas do saguão (NPC 816, mapa 10122) só vendem armas do nível 107 para cima (`itens.txt`), que o nível 40 não veste
(a recusa de nível já existe em `move_item`); as lojas ao alcance vendem, até o nível 40, só os martelos e adagas de nível 1 (150 kamas, dano 2 a 4 neutro, 4 PA, alcance 1) e um martelo de nível 10
(NPC 792, sem mapa). O pacote não traz arma melhor ao alcance de quem tem nível 40 no caminho jogável.

**Salas com a arma (mesmo grupo de nível 40, soquetes, `FIGHT_LOG`):** a arma vale 2,85 de dano por 4 PA (martelo a 95 %) contra cerca de 23 da melhor magia, e o jogador de luta, que pesa o
dano por PA, **nunca a usa** (o golpe está testado nas unidades e na sessão; nas salas ele não entra). Resultado igual ao do T227: ramo direto vence 8541, 8542, 8545 e **perde a 8547**; ramo por 8543 vence
até 8543 e **perde a 8544**. Dano por rodada na 8547 (vida dos monstros 2510): de 2510 para cerca de 2160 em 5 rodadas (cerca de 70 por rodada, 20 a 35 por turno de personagem); o grupo, com 1609 de vida,
cai na 5a rodada (a estimativa de risco dava 43 a 57 rodadas e 8786 a 14 934 de dano levado). Na 8544 o resultado se repetiu (6 a 7 monstros, o grupo cai primeiro).
- Lacuna para a próxima volta: o golpe de arma só passa a pesar com arma de nível alto, e as armas de nível 100 ou mais custam de 25 000 a 334 000 kamas (loja 816) mas exigem nível; o que muda a 8547 é
  nível (pontos de característica e de magia) ou equipamento de conjunto, não a arma. A área do martelo e do bastão no golpe continua não portada.

## T229 (os pontos do grupo: o que estava gasto, o que faltava no motor, a construção por força e o que ainda separa o grupo das salas 8547 e 8544)

**1. O grupo já gastava os pontos.** Lido do estado salvo (`saved_party_build_is_read_from_the_store_rows`, no `checkpoint-L40-weapon.redb`): os quatro, nível 40, classe 8,
tinham **127 pontos de vitalidade e 39 de inteligência** comprados e as magias 146, 154 e 150 no grau 5, todos iguais; o `PartyGrind::spend` já gastava a cada nível. O que faltava
não era gastar, era **como**: (a) a regra antiga limitava o elemento ao nível do personagem (`base < nível`, 39 de 195 pontos) e punha o resto na vitalidade; (b) o elemento saía da soma das
médias das três melhores magias, sem os PA delas nem o custo dos pontos: a inteligência (custo 1 até 19, 2 até 39, 3, 4...) alcançava só 78 de base com os 195 pontos, e a força da classe 8 (custo 1 até 99, 2 depois)
chega a 147.

**2. Motor.** Os pacotes `AB` (custo e ganho por faixa, por classe e atributo) e `SB` (grau, pontos iguais ao grau, nível exigido de `feiticos-nivel.txt`) já estavam portados e cobertos
(`boost_stat`, `boost_spell`, spec 46 §6.21). **Lacuna achada e portada:** os pontos **ainda não gastos** (`capital` e `spell_points`) não eram guardados: o personagem carregava com zero e perdia o que sobrava ao
sair do jogo. Registro do personagem passa à versão 7 (dois `u32` no fim; versões antigas carregam com zeros). Testes escritos antes e vistos **falhar**:
`unspent_characteristic_and_spell_points_survive_a_save` (`left: (0, 0) right: (195, 39)`) e `a_version_6_character_record_loads_with_no_unspent_points_and_version_7_keeps_them` (a decodificação não lia os campos); depois verdes,
com as cortes dos testes de versões antigas do `store` ajustadas (mais 8 bytes).

**3. Construção (ajudante dos testes, `PartyGrind`).** O elemento sai agora do **dano de um turno de 6 PA** (mochila sobre as magias do elemento no grau 5, pelo PA de cada uma) vezes
`(100 + base alcançada com todo o capital do nível 40) / 100`, planejado sempre para o nível 40 ou mais (todo trecho de uma subida escolhe o mesmo elemento). Para a classe 8: **força** (magias 141 e 143, base 147) vence o
fogo (146, 154, 150, base 78). O elemento recebe o capital enquanto um ponto dele custa o mesmo que um de vitalidade (força até 99) e o resto vai para a vitalidade; `PARTY_ELEMENT_CAP` troca a regra por um teto de base. A magia de ganho de dano (efeito 112, a 144: +6 a 11 por 5 turnos, 3 PA) sobe junto e é lançada no
primeiro turno (`BUFF_SPELL`; as threads de luta em grupo a recebem como as magias). O auxiliar `spend` continua chamado a cada nível e na carga de um estado, então **todas as subidas gastam os pontos conforme sobem**.

**4. Experimento (não é caminho jogável).** Uma subida inteira com a construção nova leva horas (nível 22 após 62 min de relógio, 3809 lutas, num teste lançado e interrompido) e o estado salvo tem a construção antiga.
Para medir o que a construção muda, `saved_party_gets_its_points_back_for_a_new_build` copia o estado do nível 40 (com as três peças vestidas) e **devolve todos os pontos** (traços e magias zerados, 195 de capital e 39 de magia por personagem); o grupo
os gasta pelos soquetes na carga. Isto escreve o registro e **não** vale como jogo: serve só para pesar a construção.

**5. Salas (estado devolvido, soquetes, `FIGHT_LOG`, cópia do estado, nada escrito durante o jogo).**
- Ramo direto: vence 8541, 8542, 8545 e **perde a 8547** (vida dos monstros 2510): 24 turnos de personagem (6 rodadas) tiraram 889, cerca de **148 por rodada** (37 por turno de personagem; antes 70 por rodada, 20 a 35 por turno): **2,1 vezes mais**;
  faltam ainda cerca de 2,8 vezes (o grupo cai na 6a rodada, com 1105 de vida contra 1609 antes: a vitalidade comprada era 127 e agora é cerca de 96 do que sobra acima da força 99).
- Ramo pela 8543: vence 8541, 8542, 8545, **8543** e **perde a 8544** (vida dos monstros 3530): sobrou 1055 de 3530 (70 % do dano dado, 28 turnos, cerca de 88 por turno de personagem; o estado antigo não foi medido em números, só "perde"). Variações de `PARTY_ELEMENT_CAP` (sem teto 1491, 40, 70, 99, 150, e 99 sem e com o buff) deram **1491, 988, 1007, 1072/1062, 1366** de vida sobrando: a construção deixou de ser a diferença,
  os três tetos de 40 a 99 ficam iguais dentro do ruído e o teto de 150 (sem vitalidade) piora.
- Resto da masmorra (`LIST_ROUNDS_MIN=10`): **não jogada**; as salas 8547 e 8544 continuam perdidas.

**Lacuna para a próxima volta.** Falta ao grupo cerca de 1,4 vez o dano na 8544 e 2,8 vezes na 8547 (e o nível 40 não tem o 6º grau das magias, que pede o nível 101). Opções que sobram: (a) a subida jogada de verdade com a construção nova (nível 22 em 62 min; chegar ao 40 leva horas),
(b) equipamento de nível 40 com força ou dano (as lojas ao alcance só vendem as três peças já vestidas), (c) o jogador de luta passar a escolher alvo e posição para ficar fora do alcance dos monstros (hoje ele só pesa dano por PA).


## T230 (o jogador de luta de teste: onde os turnos se perdiam, foco do grupo, buff de vida e a linha do feitiço lançado em si mesmo)

Estado usado: `respec40.redb` da T229 §4 (estado reescrito por experimento, com os pontos devolvidos e gastos pela construção por força). **Não é caminho jogável**: serve só para pesar o jogador. Medido com `FIGHT_LOG`, que agora imprime por turno de personagem
`TURN n: ap a->b mp m->k cell c->d casts [...] refused [...] foe life taken x` (o `ap` inclui o custo dos buffs lançados no começo do turno).

**1. Onde os turnos se perdiam (sala 8547, antes).** Os PA **não** se perdiam: 6 de 6 gastos em quase todo turno, nenhum lançamento recusado (nem por alcance, visão, PA, espera ou limite). O que faltava era a **ordem dos alvos e a soma dos efeitos**:
(a) cada personagem batia no que estava ao alcance, então os dois monstros 600 (ameaça por rodada 171 cada; o feitiço 596 rouba vida e o 598 cura) levavam dano repartido e se curavam: o 600 que começa na casa 152 caía de 750 a 266 em 7 rodadas e o da casa 221 ficava em 850 a 900;
(b) o jogador só andava quando nada alcançava, e então ia para o inimigo mais perto a pé e mais fraco, mesmo sendo uma pequena criatura 123 do outro lado do mapa (turnos 4 e 5 de um personagem perdidos, 6 PA parados);
(c) o primeiro buff (144) era lançado, mas **o buff de vida da classe (155, 4 PA, +81 a +90 de vida por 20 turnos no grau 1) nunca era usado**;
(d) com 3 PM sobrando todo turno, nenhuma regra de uso (o único uso útil, fugir, não existe: um monstro 600 tem 3 PM e alcance 1, e deixar uma casa ao lado de inimigo arrisca a retenção, que corta o passo e tira PA; ver `tackled`).
Medida da sala 8547 (24 turnos de personagem, 8 rodadas): **1449 de vida tirada, 181 por rodada, 60 por turno**, restavam 1621 de 2510. A rodada contada aqui é a de um personagem (cada turno de um deles), não o total do grupo.

**2. O jogador (ajudante de teste, `play_fight_for`).** Continua determinístico e com a mesma troca de mensagens; muda a decisão do turno:
- *Plano por casa*: para cada casa que os PM alcançam, simula-se o turno (guloso, a vida dos alvos caindo, os limites do nível respeitados) e escolhe-se a casa de maior valor; o valor de um lançamento é a fração da vida do alvo que ele tira (mais um por morte) vezes a ameaça do alvo por rodada (lida das fichas dos monstros e dos feitiços, `FOE_THREAT`), por PA; um alvo longe demais de qualquer aliado (mais de 4 casas) vale 0,3.
- *Retenção*: andar de uma casa ao lado de inimigo custa, em valor esperado, a metade do plano (probabilidade 0,5, 40 % do valor perdido); sem nada para lançar ali, anda de qualquer jeito.
- *Foco do grupo*: as quatro threads de uma luta compartilham o alvo (o mais perigoso que está a 5 casas de algum aliado, mantido até cair) e o valor dele é multiplicado por 1,5 (`FOCUS_WEIGHT`; 1 a 1,5 dão o mesmo, 2 a 10 pioram 8547 por poucos pontos).
- *Aproximação*: sem alvo ao alcance de lugar nenhum e com PA, anda para o inimigo cuja distância a pé menos a ameaça/20 é menor (as criaturas fracas distantes deixam de atrair o personagem).
- *Buff de vida*: o feitiço de ganho de vida duradouro da classe (efeito 125 com 10 turnos ou mais; o 155) é lançado em si uma vez por luta, do 2º turno em diante, quando há PA.
Variações medidas (sala 8547, vida tirada): sem o buff de dano 1036 (com ele 1586); sem o foco 1449 a 1586; fugir com os PM que sobram 1618 (pior que 1918: o personagem sai do combate); `KILL_BONUS` 0, 0,3 e 1 dão o mesmo.

**3. Motor: lacuna portada, com teste visto falhar.** O 155 era recusado com `Im1173` quando lançado no próprio personagem: o feitiço marca `line` e a casa do lançador não está nas quatro diagonais. No jogo de referência a verificação de linha dá **verdadeiro para duas casas iguais** (a mesma casa), então um feitiço de linha lança em si. `direction_rules` (`fight/effects.rs`) passa a aceitar `from == cell`. Teste escrito antes e visto **falhar** (`a_line_spell_cast_on_the_casters_own_cell_is_not_refused`:
`[Info { code: "1173" ...}]`), depois verde. Vale também para os monstros (o 598, de cura em si, é de linha e agora é lançado), então as salas ficaram um pouco mais duras e mesmo assim melhoraram com o jogador novo.
Os outros limites que o jogador respeita (alcance, visão, espera, por turno, por alvo) o servidor já aplicava como a referência; nenhum lançamento foi recusado depois.

**4. Resultado (estado `respec40`, copiado, soquetes, três a quatro execuções por ponto; o desvio entre execuções é pequeno: 1709 ou 1918 de vida tirada na 8547 conforme a ordem das threads).**
| sala | antes | depois |
|---|---|---|
| 8544 (ramo pela 8543) | perde, 8 rodadas de personagem, 1064 tirados de 3530, 133 por rodada, restavam 1055 | **vence**, 14 rodadas, 1884 tirados, 135 por rodada (o ganho é de sobrevivência e de dano que não se desperdiça nos monstros que curam) |
| 8547 | perde, 1449 tirados (181 por rodada), restavam 1621 | perde, 1918 tirados (160 por rodada, mais rodadas vivas: 12 contra 8), restam cerca de 940; **um dos dois 600 cai e o outro chega perto (restam cerca de 190), sobram as seis criaturas 123 fracas (860 de vida)** |
Salas vencidas pelo ramo pela 8543: 8541, 8542, 8545, 8543, **8544**, 8546, 8545 (2ª visita): 7 de 10; pelo ramo direto: 3 de 6 (8541, 8542, 8545). A 8547 ainda falta cerca de 1,3 vez o que o grupo faz; as salas 8548 e 8549 não foram jogadas.
Sobra para a próxima volta: o 155 no grau 5 (+151 a 180 de vida; pede pontos de magia, hoje nos três feitiços de dano e no buff 144), a fuga de personagens com pouca vida (as criaturas fracas fogem do combate e se curam, os 600 não), e a posição de partida (o líder escolhe a casa mais longe do inimigo; os companheiros ficam onde o servidor os põe).

## T231 (a subida de verdade com pontos de salvamento, a posição de partida, o 155 com pontos de magia e a fuga: o que mediu e o que ficou)

**1. A subida real do nível 1 (parte A).** Teste novo `four_newborns_climb_with_checkpoints_over_sockets` (ignorado): quatro personagens de nível 1 nascidos em Incarnam, só lutas de verdade, a regra de construção da T229 (força até a base 99, o resto em vitalidade, buff), pontos de salvamento a cada 5 níveis em `PARTY_CHECKPOINT_DIR` (`checkpoint-L<nível>.redb`), retomada com `PARTY_RESUME`. O teto de 75 minutos agora se muda com `CLIMB_LIMIT_MIN` (a subida real passa de uma hora). Rodou em segundo plano durante toda a volta, com log próprio; os níveis e o tempo por nível estão no relatório da volta. A subida só é boa com a máquina livre: cada medição de sala em paralelo a atrasa.

**2. A posição de partida: o que estava errado na T230.** Na T230 escrevi que o líder escolhia a casa mais longe do inimigo. **Não escolhia nunca:** na hora da colocação o estado do cliente ainda não tinha lutadores (o `GP` chega antes do `GM` e do `GIC`, e o teste só esperava o `GP`), então `foe` era vazio e nenhum personagem mandava o pacote de colocação; todos ficavam nas primeiras casas livres da lista do servidor. Agora `settle_join` espera também o `GIC` e cada personagem, o líder primeiro e cada companheiro depois de entrar, pode mandar o seu `Gp` (`member_start_cell`, casas livres da equipe que o grupo ainda não tomou). **O servidor aceita a colocação de qualquer companheiro como a referência** (a troca de casa vale para quem está na luta, na equipe, antes de pronto, em casa livre da lista): não houve recusa, então não há porte de motor nem teste de motor visto falhar. Medido na sala 8547 pelo ramo direto (vida tirada, restante; o resultado é determinístico por configuração, repetido duas vezes onde conta):
| política de partida | sala 8547 | resultado |
|---|---|---|
| casas da lista do servidor (sem pacote) | 1918 tiradas, restam 937 | perde |
| a mais perto do inimigo mais próximo (`PLACE_MODE=near`) | 1640, restam 1322 | perde |
| a mais longe (`far`) ou a mais perto fora do alcance de 4 casas (`edge`) | a sala 8545 trava: o grupo parte a 8 a 21 casas e **nenhum caminho a pé liga as casas dele aos monstros** (`find_path` vazio), 78 turnos sem andar | perde a 8545 |
Nenhuma política vence a das casas da lista, então o teste de sala **não manda colocação por padrão** (`PLACE_MODE=near|far|edge` liga). A capacidade fica provada pelos soquetes (quatro casas diferentes aceitas pelo servidor). Dado para a próxima volta: antes de escolher casa o jogador precisaria de um alcance a pé (caminho existe), não do ar.

**3. O 155 com os pontos de magia (parte B.3).** O estado jogável (`respec40`) já tinha 9 pontos de magia sobrando por personagem depois dos grau 5 nos três feitiços (141, 143, 144); a construção passou a gastá-los no feitiço de vida duradoura da classe (`life_spell`, efeito 125 de 10 turnos ou mais, escolhido pela vida por PA, e **antes do buff de dano 144**). O 155 sobe do grau 1 ao 5 (exige o nível 36, o estado é de 40), o 144 cai ao grau 4. Sem reescrever estado: são os pontos que o personagem ganhou por nível.
| construção | sala 8547 |
|---|---|
| T230 (155 no grau 1, 144 no 5) | 1918 tiradas, restam 937 |
| 155 no grau 4 com os pontos que sobravam (depois do 144) | 1962 tiradas, restam 877 |
| **155 no grau 5, 144 no grau 4 (adotada)** | **2077 tiradas, 16 rodadas de personagem vivas (contra 12), restam 750** |

**4. A fuga do personagem ferido (parte B.2): medida e não adotada.** Implementada em `play_fight_for`: ao fim do turno, sem nada para lançar, o personagem cuja vida é menor ou igual ao que os monstros a 4 casas tiram numa rodada (a ameaça das fichas) e que não termina nenhum monstro de lugar nenhum que alcance, anda para a casa de menor exposição (`RETREAT=1` liga; `RETREAT_SURVIVE=1` exige que ele sobreviva à exposição da casa nova). Resultado na 8547: **pior em todos os casos**: fuga sozinha 1439 tiradas (restam 1533), com o 155 no grau 4 1749 (restam 1154), com a exigência de sobreviver o mesmo 1749. O personagem que sai deixa de bater (o monstro 600 tem 3 PM e alcance 1: andar três casas de quem está ao lado deixa a 4 casas, ainda ao alcance) e os que ficam apanham o que ele apanharia. Fica desligada.

**5. Resultado e salas.** Sala 8547 pelo ramo direto com o jogador final: **2077 de vida tirada (130 por rodada, 16 rodadas de personagem), restam 750 de 2510** (T230: 1918 tiradas, restavam 937); pelo ramo da 8543: 2082 tiradas, restam 750. O resultado é o mesmo em execuções repetidas desta configuração. Salas vencidas pelo ramo da 8543: 8541, 8542, 8545, 8543, 8544, 8546, 8545 (2ª visita): **7 de 10, como na T230**; pelo ramo direto: 3 de 6. **A 8547 continua perdida** (um dos 600 cai, restam as criaturas 123 e o outro 600 com pouca vida), a falta é de cerca de um terço do que o grupo faz; por isso a continuação até a 8549 com `LIST_ROUNDS_MIN=10` (parte C) não foi tentada.

**6. Para a próxima volta.** (a) O jogador de partida precisa de uma distância a pé (caminho existe e é curto) antes de escolher casa; só então vale medir de novo `far`/`edge`. (b) O que falta ao grupo de nível 40 na 8547 é dano e vida, não posição nem fuga: o estado vem de um experimento; a subida real (parte A) mostra o que o jogo dá de verdade. (c) Com o estado real, repetir a 8547 e só então mexer em pontos (o 155 no grau 5 tem de custar menos que um feitiço de dano no grau 6, que pede nível mais alto).

## T232 (por que a subida real estava 20 vezes mais lenta: uma espera de 5 s por turno, e o ponto de controle a cada nível)

**1. Medida.** Com a máquina só para a subida (a partir do `checkpoint-L5` da T231, a mesma construção, o mesmo planejador por casa, o seletor de mapas da T226), o gasto era o seguinte, olhando o log da T231 (792 lutas, 4313 s): a mediana de uma luta era 0,85 s, mas 316 das 792 lutas tinham um intervalo de 5,9 s ou de 21,4 s antes da seguinte, e essas lutas somavam quase todo o tempo (cerca de 3900 s de 4313). O tempo de CPU do processo inteiro (servidor, quatro clientes e planejador) ficou em 13% de um núcleo ao longo da subida (1 min 40 s de CPU em 14 min de relógio): **o planejador por casa não é o gargalo**. O seletor de mapas ficou em 10295 todo o tempo, nos dois casos, e as lutas por nível foram parecidas (a T231 precisou de 97, 236 e 445 lutas para os níveis 6, 7 e 8 contando desde o nível 5; a execução corrigida, 85, 219 e 437); a diferença está só nos segundos por luta.

**2. Causa.** O feitiço de bônus de dano da classe (144) dura 5 turnos mas só se lança de novo a cada 6 (espera do grau). A rotina do jogador de luta o relançava ao primeiro turno em que o bônus acabava (turno 6); o servidor recusa um lançamento dentro da espera **sem resposta nenhuma** (como a referência), e o teste esperava `TIMEOUT` (5 s) por uma resposta que não vinha. Como a tentativa que falha não marcava o turno, ela se repetia **a cada turno**; os quatro personagens esperam em paralelo, então cada turno de uma luta de 6 turnos ou mais custava 5 s (lutas de 5,9 s, de 21,4 s com quatro turnos assim). Não é falha do motor: a recusa silenciosa é o comportamento documentado do servidor, e o teste de unidade do motor que cobre a espera já existe; o erro era do auxiliar do teste. A T221 (`4 recém-nascidos do nível 1 ao 30 em 2340 a 2466 s, 3859 lutas`, 0,6 s por luta) subia sem esse bônus de dano; a T229 o trouxe junto da construção de força.

**3. Correção (só o auxiliar do teste).** `BUFF_SPELL` passou a levar também a espera do feitiço, lida de `feiticos-nivel` no grau que o personagem tem; o bônus só se relança quando acabou **e** a espera passou (`turn_no >= último + max(duração, espera)`), e um lançamento recusado marca o turno, para não repetir a cada turno. Nenhum efeito no jogo: antes, o lançamento do turno 6 falhava e o do turno 7 valia; agora o do turno 7 é o primeiro.
| medida | antes (T231) | depois (T232) |
|---|---|---|
| nível 5 a 6 | 135 s | 76 s |
| nível 6 a 7 | 868 s | 123 s |
| nível 7 a 8 | 1188 s | 193 s |
| sala de lista, ramo da 8543, nove rodadas | 379 s | 29 s |

**4. Salas conferidas.** O ramo da 8543 sobre o `respec40` (a cópia de `t229/respec40.redb`) ganhou as mesmas 7 de 10 salas na T231 e na T232: 8541, 8542, 8545, 8543, **8544**, 8546 e 8545 de novo vencidas, a 8547 perdida na rodada 7; os ganhos do jogador da T230 ficam. O tempo do teste de salas caiu de 379 s para 29 s.

**5. Ponto de controle a cada nível.** `PARTY_CHECKPOINT_EVERY=<n>` (padrão 5; 1 salva a cada nível) em `grow_in_stretches`; `CHECKPOINT_EVERY` segue sendo o tamanho de um trecho modelado, não cronometrado.

**6. A subida de verdade com a correção** (a partir do nível 5, só lutas reais, mapa 10295 todo o tempo, ponto de controle em cada nível em `scratchpad/t232/cp/checkpoint-L<nível>.redb`): nível 6 em 76 s (85 lutas), 7 em 123 s, 8 em 193 s, 9 em 262 s, 10 em 369 s, 11 em 444 s, 12 em 568 s (2505 lutas desde o nível 5; parada logo depois do ponto de controle do nível 12). O custo por nível sobe cerca de 1,3 vez por nível, com 0,6 a 0,8 s por luta, mas cada luta paga só 5 a 11 pontos de experiência para a faixa (monstros 972, 973, 974, 982), de modo que o número de lutas por nível cresce com a experiência exigida.

**7. Para a próxima volta.** (a) O seletor de mapas não sai do 10295 (`STAY_FACTOR` 12): ligar `GRIND_RANK=1` na retomada de um ponto de controle para ver o que o mapa 7411 e as vizinhas valem a partir do nível 8, e testar um fator menor; é o que faz o número de lutas por nível crescer acima do 8 (cerca de 600 a 760 lutas por nível a partir do 10). (b) Retomar do `checkpoint-L12` com `PARTY_RESUME` e `PARTY_CHECKPOINT_EVERY=1`.

## T233 (por que a subida real ficava no mapa 10295: o fator de permanência 12; o grupo de quatro chega ao nível 40 por lutas de verdade)

**1. Medida.** Com `GRIND_RANK=1` a partir de uma cópia do `checkpoint-L12` (a T232), o seletor de mapas listava, no nível 12: o mapa 10295 rendia 2 a 19 de experiência por segundo (a taxa medida na própria execução, 5 a 11 por luta) e os melhores candidatos eram os mapas 8612 e 8613 com 24 a 81 (estimativa ainda sem medida), depois 10346 e 10287 com 10 a 33. A razão entre o melhor e o mapa atual ficava em 4 a 5, e a regra de permanência (`h * STAY_FACTOR >= b`, `STAY_FACTOR` 12) mandava ficar sempre: o fator 12 foi posto na T210 para o caso de um mapa que rendia 500 por segundo contra 15 de uma caminhada, e não valia mais quando as taxas são da mesma ordem.

**2. Correção (só o auxiliar do teste).** `STAY_FACTOR` passou de 12 para 3; o ambiente `STAY_FACTOR` o substitui para medir (função `stay_factor`). Nenhuma mudança no motor nem no servidor; o resto da estimativa de risco (`beatable`, `cap_sum`) ficou como estava, e os mapas escolhidos só têm grupos que o grupo vence. Resultado do nível 12 ao 14: 29 s e 10 lutas (antes, 124 s só para o nível 11 ao 12 no mapa 10295, e crescendo).

**3. A subida de verdade** (a partir do `checkpoint-L12` copiado, só lutas reais, ponto de controle em cada nível em `scratchpad/t233/cp/checkpoint-L<nível>.redb`; o `L40` é o estado final salvo):
| nível | s (a partir do anterior) | lutas acumuladas (desde o 12) | mapa |
|---|---|---|---|
| 13 | 20 | 5 | 7856 |
| 14 | 11 | 10 | 7454 |
| 15 | 14 | 18 | 7454 |
| 16 | 14 | 25 | 7454 |
| 17 a 19 | 24 a 25 | 42, 56, 72 | 7454 |
| 20 a 24 | 39 a 46* | 98, 123, 152, 185, 221 | 7454 |
| 25 a 28 | 59, 66, 77*, 105* | 265, 319, 355, 447 | 7454 |
| 29 | 104 | 89 (contagem recomeçada no 28) | 7454 |
| 30 | 122 | 187 | 7454 |
| 31 | 135 | 287 | 7454 |
| 32 | 128 | 390 | 7454 |
| 33 | 185 | 546 | 7454 |
| 34 | 157 | 672 | 7454 |
| 35 | 230 | 846 | 7454 |
| 36 | 256 | 1057 | 7454 |
| 37 | 400 | 1324 | 7454 |
| 38 | 615 | 1749 | 7454 |
| 39 | 610 | 2174 | 7454 |
| 40 | 718 | 2653 | 7454 |
(* dos níveis 20 a 28 os segundos estão inflados: por engano três execuções correram ao mesmo tempo sobre o mesmo diretório de pontos de controle; os estados são válidos, as lutas contadas são as da execução original. Do 29 ao 40 foi uma execução só, `finished in 3665 s`, a partir do `checkpoint-L28`; as lutas dessa parte contam desde o nível 28.)
Do nível 12 ao 40: cerca de 3100 lutas, quase todas no mapa 7454 (o seletor passou pelo 7856 uma vez e pelos 8580 e 8612 em visitas curtas); de 12 a 30 menos de 20 minutos, de 30 a 40 cerca de 50 minutos. O custo por nível cresce porque a experiência por luta no mapa 7454 se mantém e a necessária por nível sobe; a partir do 36 são 6 a 12 minutos por nível.

**4. Para a próxima volta.** (a) Com o `checkpoint-L40` (cópia), jogar de novo as salas da lista (8541 a 8549) pelo teste de salas e ver se a 8547 cai: o grupo agora chega com cerca de 1,78 milhão de experiência, cada personagem no nível 40, mas a construção (pontos de característica e feitiços) é a da regra da T229 aplicada a cada nível. (b) Do nível 36 em diante o mapa 7454 paga pouco; ligar `GRIND_RANK=1` ali para ver o que os mapas vizinhos valem e se um `STAY_FACTOR` menor ainda ajuda. (c) Rodar uma execução só por vez sobre o diretório de pontos de controle.

## T234 (o grupo do nível 40 de verdade nas salas da lista: o relógio dos familiares, o familiar de vitalidade e a sala 8547 ainda perdida por 170 de vida)

Estado de partida: `checkpoint-L40.redb` da T233, copiado (`scratchpad/t234/l40.redb`); nada do original foi tocado.

**1. O estado de nível 40 conferido** (`saved_party_build_is_read_from_the_store_rows`, que agora imprime também o capital, os pontos de magia, as kamas e, com `BAG=1`, a mochila). Os quatro personagens estão no nível 40 (classe 8), com 100 de força comprada e 90 de vitalidade, as magias 141, 143 e 144 no grau 5 e a 155 no grau 4, e **5 pontos de característica e 3 de magia por gastar** (os da última subida; a 155 no grau 5 pede 4 pontos, então os 3 ficam). Kamas: 593 027, 595 067, 602 749 e 631 902; a mochila traz o saque da subida (pesa mais que os 10 000 de capacidade e o servidor não recusa por isso). Na carga, `PartyGrind::spend` gasta pelos soquetes o que sobra (força até a base 100, o resto em vitalidade: 100 e 95; capital 0). O estado **não traz equipamento**: o `respec40` das voltas T230 a T232 trazia o chapéu, a capa e o martelo.

**2. Sem equipamento, o grupo real vence 5 salas** (8541, 8542, 8545, 8543, 8544) e perde a 8546 (3640 de vida dos monstros, restam 174; o ramo da 8543). Com o chapéu de classe 8619 (10 000 kamas), a capa 958 (200 000 cada, a melhor de 3 por força; o teste antes comprava três e a terceira passava das kamas: agora o último pedido recusado encerra a compra e o custo é o das compradas) e o martelo 493 (150 kamas): **7 de 10 salas** (as sete da T231), perde a 8547 (2510 de vida, restam 750, cinco criaturas 123; ambos os 600 caem).

**3. O familiar da loja do NPC 812 (1 kama) dá características com refeições, e a refeição pedia o relógio de verdade.** O objeto novo não traz característica (spec 52 §6); alimentando o familiar vestido (`OM<comida>|8`) a característica sobe uma `ganho` por refeição, com o intervalo da linha dele (5 a 72 horas). O servidor media o intervalo pelo **relógio do sistema** e não pelo relógio do servidor (`Clock`, o que os testes avançam para o grupo sentar e curar): a segunda refeição, mesmo "seis horas depois", contava como cedo demais (aviso 027, corpulência 2, um ponto de vida do familiar a menos). Corrigido em `session/pet.rs` (`pet::now(world)`, o `clock_ms` do servidor, que em produção é o relógio do sistema mais o avanço): a entrada no jogo, a refeição, a luta perdida e as almas usam essa hora. Teste escrito antes e **visto falhar** (`the_meal_interval_runs_on_the_server_clock`: aviso `027`, vida 9), depois verde; o teste de envelhecimento na entrada passou a pôr o relógio do servidor na hora real (a base do relógio dos testes de unidade é 0). Os montarias e os cercados seguem no relógio do sistema (não mexidos).
Teste novo `saved_party_feeds_its_pets_over_sockets` (`PARTY_STATE` e `PARTY_GEAR_STATE`): cada membro compra o familiar no teste de equipamento (`PET_MODEL`, padrão 7518), os quatro comem do saque da mochila (modelo 366, do tipo 47 que a linha do familiar nomeia) a cada 5 horas e 1 minuto do relógio do servidor (o relógio avança, como no descanso do grupo; é o único trecho em que o tempo passa por ajuda do teste) dez vezes: vitalidade do familiar 15, 30, ... **150**. O familiar de força 7712 (comida: modelos 287, 288 e 300; 8 refeições, 80) também foi medido (`PET_MODEL=7712 PET_FOODS=287,288,300 PET_KEY=118 PET_MEALS=8`).
Só há um lugar de familiar. Sala 8547, mesmo grupo, mesmas regras (vida dos monstros que restou ao perder; a regra do jogador igual à T231):
| equipamento | restam | personagens que sobraram vivos | turnos de personagem |
|---|---|---|---|
| chapéu, capa e martelo | 750 (5 criaturas) | os quatro caem | 40 |
| mais o familiar de força (+80 de força) | 640 | caem | 48 |
| mais o familiar de vitalidade (+150 de vida) | 470 (3 criaturas) | caem | 61 |
O de vitalidade vale mais (cada ponto de força soma cerca de 0,4 % de dano, a vida do grupo sobe 30 %).

**4. A fuga do personagem ferido, descartada na T231, agora compensa.** Com a vida do familiar a regra `RETREAT` (o personagem com menos vida que a exposição da casa, sem como terminar um monstro, sai do alcance) deixa a 8547 em **170 de vida dos monstros (uma criatura 123 de 170)**: 80 turnos de personagem; com o familiar de força piora (750); a posição de partida `near` somada a ela trava a sala 8545 (10 000 turnos, derrota por tempo). Os botões `FOCUS_WEIGHT`, `KILL_BONUS` e `RETREAT_SURVIVE` não mudam o resultado. A fuga passou a ser padrão nas salas da lista (`RETREAT_ON`, `NO_RETREAT` a desliga); nas subidas segue desligada como era.
**A sorte da capa manda:** as capas rolam cada característica de 0 a 50 ao serem compradas e o desvio entre cadeias é grande. A cadeia completa de ponta a ponta com as regras finais (estado de nível 40, martelo, chapéu e capa, familiar de vitalidade, dez refeições, salas) deu **552** de vida restando na 8547 (capas de força 41, 46, 21 e 24) e a cadeia anterior, **170** (força 25 a 48). O estado de 170 ficou como melhor ponto de controle.

**5. As salas, ramo da 8543, melhor estado (força de capa 15 a 48, familiar de vitalidade, fuga):** 8541 vencida (10 rodadas), 8542 vencida (22), 8545 vencida (26), 8543 vencida (15), 8544 vencida (11), 8546 vencida (18), 8545 na segunda visita vencida (17), **8547 perdida na rodada 22** (restam 170 de 2510); 8548 e 8549 não jogadas. Ramo direto: 8541, 8542, 8545 vencidas (10, 22, 20 rodadas), 8547 perdida (552 na cadeia final). A "rodada" é a do maior turno que um personagem jogou.

**6. Para a próxima volta.** (a) Falta pouco na 8547 (de 7 % a 22 % da vida dos monstros): o que tira o grupo da luta é o fim, em que a última criatura 123 foge com o grupo a 10 a 100 de vida por personagem. (b) Alavancas reais ainda não usadas: a terceira capa para os que vendem o saque (cerca de 23 000 kamas na mochila, o suficiente para a terceira capa de três dos quatro), e **subir de nível**: o nível 48 abre a magia 153 (bônus de 20 a 70 por cento de dano por 3 a 5 turnos, 5 PA no grau 5) e o 54 a 149 (40 por cento de dano mais dano fixo); pela curva da T233 chegar ao nível 48 custa cerca de 3,5 horas de subida (840 s no 41, 2540 s no 48). (c) Receitas: nenhuma com peças vestíveis é feita só com o que a mochila traz.

## T235 (a regressão do teste da missão 44 e a sala 8547 outra vez: o que o grupo de nível 40 não alcança)

**1. A missão 44 voltou a ser verde: o teste de farm descansava pouco, e a bissecção enganou por um motivo de compilação.** `character_plays_quest_44_to_the_end_over_sockets` (com o pacote de dados) falhava com "o grupo [(118, 2), ... (118, 2)] foi vencido: terminou, vivo não, monstros caídos não". Bissecção por commit, cada um construído em uma árvore de trabalho separada sobre o **mesmo** `CARGO_TARGET_DIR`: `24aea84` e `f452f53` passam, `53e93b7` (T230) e todos os seguintes falham. **Armadilha medida:** com o diretório de compilação compartilhado, o cargo reaproveita o binário de teste mais novo quando os arquivos-fonte da outra árvore são mais antigos que o arquivo de dependências (o binário de teste fica em `target/release/build/server/<hash>/out/`, sem o caminho no hash). Rodando o teste na árvore principal logo depois de uma bissecção, ele "passava" (105 testes filtrados, o binário do `f452f53`) e o resultado só era confiável depois de tocar o arquivo ou rodar na mesma árvore. Os resultados em que "o teste passa sozinho" das voltas T230 a T234 podem ter vindo disso.
**Causa.** Com o jogador de luta da T230 (planejador por casa, foco do grupo) o mesmo grupo de oito monstros 118 do mapa 1051 já não é vencido a partir da vida em que o teste o encontrava: a luta anterior termina com o personagem a 330 de 1740, e `farm_item` descansava **uma** vez (a hora e meia que o relógio avança dá cerca de mil de vida), então a luta seguinte, justamente a do grupo de oito, começava com 1229 de 1740 e o personagem caía na rodada 9. Nenhum bug de motor (o servidor deu a cura que a regra dá). **Correção** (só no teste, `farm_item`): descansa três vezes (três meias horas) depois de cada luta, e o personagem começa cada luta com a vida cheia, como um jogador que se senta até curar. O filtro de grupos (`max_members`, `SAFE_GROUP_LIFE`) ficou como estava: uma troca para escolher pelo produto vida×membros ainda deixava o grupo de oito como único que sobrava no fim do farm. Medido: a missão 44 fecha em 52 s.

**2. Sala 8547 com o grupo de nível 40 (estado `e-pets`, mesmas regras da T234): nada do que foi tentado a vence, e a 8548 e a 8549 estão muito acima do grupo.** Salas pelo ramo da 8543: 8541, 8542, 8545, 8543, 8544, 8546 e 8545 (2ª visita) vencidas, **8547 perdida (restam 170 de 2510, uma criatura 123)**, 8548 e 8549 não jogadas; pelo ramo direto: 8541, 8542, 8545 vencidas, 8547 perdida (restam 400). O resultado de uma configuração se repete, mas **qualquer mudança mínima de rota ou de regra move a sobra de 170 a 650** (as lutas são determinísticas pela ordem das lutas, não pela regra): não há como julgar uma mudança de tática por uma só execução.
Por que a 8547 pede mais do que o grupo tem: os dois monstros 600 do grupo (900 e 750 de vida) **se curam** (o feitiço 596 rouba 71 a 100 de vida a cada golpe e o 598 cura 71 a 100 em si), então o dano líquido do grupo neles é de uns 110 por rodada, não de 280; as criaturas 123 (feitiço 312: 4 PA, alcance de 1 a 6, **sem linha de visão**, 11 a 15 de dano de ar) acertam de 6 casas e andam 3, ou seja, alcançam de 9 casas: nem o recuo nem a perseguição (3 PM e alcance 2 de cada personagem, 5 casas) as pegam; o grupo gasta cerca de um terço dos turnos de personagem andando sem lançar. A vida do grupo (4 x cerca de 600) acaba antes de a última criatura cair.
**Medido, tudo sobre o estado `e-pets` (ramo direto, sobra de vida dos monstros; linha de base 400):**
| mudança | sobra | leitura |
|---|---|---|
| familiar de dano percentual 7522 (10 por refeição, dez refeições: +100 por cento; comida 301, 366, 367) no lugar do de vitalidade | 750 | pior: a vida do familiar vale mais que o dano |
| capa de 1 PM (953, 3075 kamas) no lugar da capa de seis características | 1736 | muito pior: perde força e vida; o PM a mais não alcança as criaturas |
| alcance de exposição dos monstros pelo alcance dos feitiços deles (123: 9 casas, não 4) no recuo e na exposição | 630 e 658 (ramo da 8543 e direto; antes 170 e 400) | pior, e reordena o foco das salas anteriores; descartado |
| `PLACE_MODE=near`, `NO_RETREAT=1`, `FOCUS_WEIGHT=0,5` | 618, 555, 400 | sem ganho |
Equipamento que as lojas **do mundo do pacote** oferecem a um personagem de nível 40: os anéis de dano fixo (modelo 2420, mais 4 a 5 de dano), as botas de dano percentual (2422), o amuleto de força (2425) e o cinto vêm dos vendedores 792 e 794, **que nenhum mapa do pacote traz** (`npcs.txt` não tem NPC com esses modelos); os escudos do vendedor 816 só dão resistência contra personagens (efeitos 250 a 264); as armas boas (1934 a 1943) são ferramentas de ofício de vendedores fora do caminho; sobram as capas de 1158 e o chapéu de classe, que o grupo já usa. O grupo tem 21 000 a 192 000 kamas e cerca de 4 700 de venda do saque por personagem: nenhuma capa a mais (200 000 cada). Pontos: 3 de magia (a 155 no grau 5 pede 4) e nenhum de característica.
**Subir ao nível 48 não foi feito, e a conta mostra que não resolve:** a magia 153 soma 20 a 70 por cento de dano (efeito 138) por 3 a 5 turnos, o que sobre um golpe de 10 de base vale uns 7 de dano a mais, o mesmo que a 144 (soma fixa de 6 a 11) faz por 3 PA, e a 153 custa 5 PA; oito níveis dão cerca de 40 de vida e 40 de força a cada um (algo como 10 por cento de dano e 7 por cento de vida): menos que o necessário para a 8547 e longe do necessário para as salas seguintes. (A conta da T234, "20 a 70 por cento do dano total", estava errada: o bônus soma à característica, não multiplica o dano.)
**A 8548 e a 8549 estão fora do alcance de quatro personagens de nível 40:** vida somada dos grupos fixos (média dos graus, `grupos-fixos.txt` e `monstros-fichas.txt`): 8541, 750; 8542, 1800; 8545, 1530 a 1740; **8547, 2500 e 3150; 8548, 4070 e 4430; 8549, 6520** (o chefe 113 com os 600 e os 601 e 603); o modelo de risco do teste dá 38 a 51 rodadas para a 8547 e o grupo de nível 40 faz cerca de 65 de dano líquido por rodada nos monstros 600. Esses grupos pedem oito jogadores de nível 60 (a masmorra é de oito). O que falta para a 8549 pelo caminho real é a **subida de verdade de mais personagens** (oito no grupo: o teste do grupo tem quatro contas fixas, `party_accounts`, e a subida inteira de oito leva mais de duas horas por parte) ou nível 60 (de 40 a 60, dezenas de horas de luta pelo seletor de mapas), e não uma tática.
**Estado e ferramentas.** Melhor ponto de controle: `scratchpad/t234/e-pets.redb` (copiado a `scratchpad/t235/p-base.redb`; a sobra de 170 no ramo da 8543, de 400 no direto). Dois botões novos do teste de equipamento (o estado do grupo não é refeito, as capas, que são sorteio, ficam): `PET_ONLY=1` troca só o familiar (`PET_MODEL`) e `CAPE_ONLY=<modelo>` troca só a capa por um modelo do mesmo vendedor.

## T236 (a masmorra em lista com oito personagens de nível 40: sete das nove salas vencidas até a 8548, a 8549 perdida por 433 de vida)

**1. O que a T235 pedia.** A masmorra em lista (salas 8541 a 8549) é feita para oito jogadores; quatro de nível 40 perdiam a 8547 e não chegavam à 8548 nem à 8549. O maior grupo do jogo é de oito (`TEAM_MAX`). Esta volta põe oito de nível 40 no mesmo armazém.

**2. Ferramentas do teste (só `crates/server/tests/incarnam_birth.rs`; nenhum motor mexido).** (a) `party_accounts` dá oito contas; `PARTY_FIRST=5` numera os quatro recém-nascidos de uma subida como 5 a 8 (contas `acct5` a `acct8`, nomes `Grupo5` a `Grupo8`), sem tocar nos quatro primeiros. (b) O grupo carregado de um armazém salvo passa a ser **todos os personagens do estado, por número** (quatro ou oito): contas, experiência, graus de magia, nomes e kamas vêm das linhas do armazém (`kamas_of_members`), e o auxiliar da arma lê o último membro, não o nome fixo `Grupo4`; os testes de equipamento e de familiar valem para oito. (c) `eight_characters_form_one_party_over_sockets`: o primeiro convida os outros sete pelo nome, cada um aceita (`PI`, `PA`), cada recém-chegado recebe o painel com todos os membros até então, e o nono convite é recusado com o código `f` (grupo cheio). A entrada na luta já era para qualquer tamanho (`JoinFight` do líder e dos companheiros, `Gp` de cada um); com oito, as casas de colocação dos mapas da masmorra bastam e o servidor aceitou os oito. (d) `two_saved_parties_are_merged_into_one_store` (`PARTY_MERGE_A`, `PARTY_MERGE_B`, `PARTY_MERGE_OUT`): às linhas de uma cópia do primeiro armazém somam-se as do segundo (personagens, mochilas, familiares, zaaps, ofícios, montarias), **sem mudar nenhuma característica**; só os números dos objetos do segundo são levantados acima dos do primeiro (o número do objeto é a chave do familiar, e dois armazéns contam objetos separadamente). Recusa se números ou nomes se repetirem. (e) O jogador de sala imprime por sala `ROOM <sala>: won|lost after <rodadas> rounds, foe life left <vida>, <vivos> of <n> characters alive` (`MateOutcome` ganhou `turns` e `foe_left`).

**3. A subida dos quatro novos** (`four_newborns_climb_with_checkpoints_over_sockets`, `PARTY_FIRST=5`, `PARTY_CHECKPOINT_EVERY=1`, `STAY_FACTOR` 3, só lutas reais, uma execução só, **4321 s e 2473 lutas** do nível 1 ao 40; mesma classe 8 e mesma regra de construção, que vale sem mudança). Segundos por nível (a partir do anterior) e lutas acumuladas:
| nível | s | lutas | mapa |
|---|---|---|---|
| 2 a 5 | 1, 3, 11, 37 | 1, 4, 15, 54 | 10295 |
| 6, 7, 8 | 13, 17, 12 | 70, 88, 101 | 10333 |
| 9 | 48 | 144 | 7422 |
| 10 a 16 | 3, 7, 11, 17, 7, 5, 9 | 145, 147, 150, 157, 160, 162, 167 | 7438 |
| 17 a 20 | 24, 26, 34, 19 | 179, 193, 210, 218 | 7438 |
| 21 a 25 | 33, 36, 55, 51, 53 | 234, 252, 278, 309, 342 | 7438 |
| 26 a 30 | 54, 68, 90, 80, 148 | 372, 413, 464, 508, 597 | 7438 |
| 31 a 35 | 97, 163, 175, 256, 226 | 655, 754, 855, 1009, 1142 | 7438 |
| 36 | 252 | 1292 | 7438 |
| 37 | 381 | 1494 | 7438 |
| 38 | 553 | 1793 | 7438 |
| 39 | 542 | 2086 | 7438 |
| 40 | 702 | 2473 | 7438 |
Os quatro chegam com 1 781 289 de experiência cada. O seletor escolheu o mapa 7438 do nível 10 ao 40 (a T233 ficou no 7454: grupos de sorteio diferentes por sessão), e a subida toda cabe em pouco mais de uma hora. Pontos de controle a cada nível em `scratchpad/t236/cp/checkpoint-L<nível>.redb` (2 a 40; o 40 é o estado final, `scratchpad/t236/new4-l40.redb`). Pontos gastos pela regra pelos soquetes: força 100, vitalidade 95, magias 141, 143, 144 no grau 5 e 155 no grau 4, 3 pontos de magia sobrando, como os quatro primeiros.

**4. O equipamento dos quatro novos, pelos mesmos testes da T234** sobre a cópia do estado de nível 40, com as kamas reais deles: martelo 493 da loja de 150 kamas, chapéu de classe 8619 e capa 958 (a melhor de três por força) e o familiar de vitalidade 7518 (10 refeições com o saque da mochila, uma a cada 5 h e 1 min do relógio do servidor). Kamas que sobraram: 177 985, 194 212, 137 233 e 176 026.

**5. A fusão.** `p-base.redb` (os quatro da T235, estado `e-pets`) e o estado equipado dos novos viraram uma cópia só, `scratchpad/t236/e8.redb`: oito personagens de nível 40 no mesmo armazém; os originais não foram tocados.

**6. As salas com oito** (cada ramo com um armazém copiado; uma configuração se repete, como na T235):
| sala | ramo da 8543 | rodadas | vida dos monstros que sobrou | vivos |
|---|---|---|---|---|
| 8541 | vencida | 4 | 0 | 8 |
| 8542 | vencida | 20 | 0 | 8 |
| 8545 (1ª) | vencida | 14 | 0 | 8 |
| 8543 | vencida | 6 | 0 | 8 |
| 8544 | vencida | 8 | 0 | 8 |
| 8546 | vencida | 12 | 0 | 7 |
| 8545 (2ª) | vencida | 10 | 0 | 8 |
| **8547** | **vencida** | 11 | 0 | 7 |
| **8548** | **vencida** | 17 | 0 | 8 |
| 8549 | **perdida** | 43 | **433** | 1 |
Ramo direto: 8541, 8542, 8545 (10 rodadas), 8547 (11, 7 vivos) e 8548 (17, 7 vivos) vencidas; **8549 perdida** em 36 rodadas com **625** de vida dos monstros restando e 2 vivos. A 8547, perdida por quatro por 170 a 650 de vida, cai em 11 rodadas com oito; a 8548 (4070 a 4430 de vida de grupo) também. A 8549 (cerca de 6520 de vida, o monstro 113 com 600, 601 e 603) é o que falta: o grupo tira cerca de 85 a 90 por cento dela. 

**7. Para a próxima volta.** (a) A 8549 pede um pouco mais: a terceira capa, a magia 153 (nível 48), ou dois personagens de classe diferente com cura/escudo para os oito; o desvio entre execuções (433 e 625 em dois ramos) é o da sorte das capas e da ordem das lutas. (b) Subir ao nível 48 custa cerca de 3,5 h por parte.

## T237 (a sala 8549 vencida: o buff de vida recarregado a cada 5 turnos, e o fim da masmorra em lista)

Estado de partida: `e8.redb` da T236 (oito personagens de nível 40, copiado; nada do original foi tocado). **Todas as salas da lista são vencidas pelo caminho real, nos dois ramos da 8545, e o grupo sai da masmorra pelo guardião.**

**1. A sala 8549 (levantamento com o registro novo `CAST_LOG`).** Grupos fixos (grau sorteado): o monstro 113 (2250 a 2650 de vida) com os 600 (700 a 900, curam), os 601 (700 a 900), os 603 (300 a 420, invocados) e um 123; cerca de 6700 de vida. Quem lança o quê numa luta perdida (40 rodadas, 8 personagens, vida do grupo 4255):
| lançador | feitiço | lançamentos | vida tirada ao grupo | vida dada aos monstros |
|---|---|---|---|---|
| 601 | 593 (4 PA, alcance 1 a 6, **círculo de raio 2**) | 23 | **2377** (cerca de 103 por lançamento: acerta vários personagens juntos) | 0 |
| 113 | 229 (roubo de terra e empurrão) | 66 | 1446 | 0 |
| 600 | 596 (rouba vida) e 598 (cura em si) | 12 e 7 | 934 | 457 e 260 |
| 123 | 312 | 11 | 144 | 0 |
Os 603 nunca lançam. O grupo dá cerca de 4,6 lançamentos do 141 por rodada contra os 16 que os 6 PA de oito personagens dariam (os de trás ficam parados quando os da frente ocupam as casas junto aos monstros); a corrida é por pouco: **a luta perdida tirava 6700 de vida dos monstros e curava 700 em 40 rodadas, enquanto o grupo perdia 4900 de vida: o mesmo número que a vida dele (4255 mais o buff).** Qualquer mudança mínima (um personagem que lança o buff de dano um turno depois, `JITTER`) vira o resultado: a linha de base ganha **3 de 8**, e por isso uma tática só vale se mexe a conta, não se ganha numa execução.

**2. Ferramentas de teste (só `crates/server/tests/incarnam_birth.rs`).** `ROOM_SAVE_AT=<sala>` e `ROOM_SAVE_TO=<arquivo>` copiam o armazém quando o grupo, que chegou pelas salas anteriores do caminho real, está na sala; `saved_party_replays_one_room_of_the_list_dungeon_over_sockets` (`ROOM_NO`, `ROOM_FROM`, `ROOM_NEXT`, `ROOM_RESTS`) volta a jogar só essa sala em cerca de 7 s (os personagens recarregam a vida com descansos, porque a cópia traz a vida da linha gravada no fim da luta anterior). `CAST_LOG=1` imprime ao fim de cada luta os lançamentos por lançador e feitiço, a vida tirada ao grupo e a dada aos monstros (`log_casts`, o primeiro lutador do grupo só). `JITTER=k` atrasa um turno o buff de dano do membro de número k módulo 8, para ter outra luta da mesma força. A repetição determinística: o sorteio da luta é fixo, repetir a mesma configuração dá o mesmo resultado (3 execuções com 3, 4 ou 5 descansos deram a mesma sobra).

**3. O que foi medido na 8549 (8 execuções por linha, `JITTER` 0 a 7, a partir do estado salvo na sala).**
| tática | vitórias de 8 | leitura |
|---|---|---|
| linha de base (buff de vida uma vez por luta) | 3 | |
| ameaça dos feitiços de círculo multiplicada pelo raio | 2 | sem ganho; descartada |
| o personagem sem alvo a pé escolhe a casa de flanco pela distância em linha reta | 2 | sem ganho; descartada |
| matar os 601 primeiro (ameaça ×4) | 0 | pior: os 600 curam enquanto o grupo anda até os 601 |
| matar os 600 primeiro (ameaça ×3) | 3 | igual à base, com sobras menores |
| os 601 por último (ameaça ×0,3) | 0 | pior |
| **o buff de vida 155 a cada vez que a espera passa (5 turnos)** | **7** | **adotada** |

**4. A causa do ganho: o buff 155 se soma.** O feitiço 155 (4 PA, grau 5) dá +151 a 180 de vitalidade (efeito 125) por 20 turnos, com **espera de 5 turnos** (`feiticos-alvos.txt`, coluna da recarga). O jogador o lançava **uma vez por luta** (T230). A lista de buffs do jogo só acrescenta (`add_buff` não troca o buff do mesmo feitiço: o servidor em Rust já fazia assim, lido da função de buff, spec 43 grupo 4), então cada lançamento soma a vida máxima e a atual do lançador: a vida máxima de um personagem passa de 660 a mais de 1000 no meio da luta. O custo é 4 de 6 PA a cada 6 turnos (cerca de 11 % dos PA); o ganho cobre o dano que a 593 e a 229 tiram, e os personagens ficam vivos por tempo bastante para o dano deles fechar a conta. Não há bug de motor aqui: o servidor aplicou o que o jogo aplica, e nenhum efeito saiu diferente da referência. O jogador de salas (`LIFE_RECAST`, 5 turnos, ligado por `play_list_dungeon_rounds`; `NO_LIFE_RECAST=1` volta ao uso único) relança o buff quando a espera acaba; as subidas continuam usando-o uma vez, como era.

**5. A cadeia inteira, jogada do começo e sem estado intermediário** (o grupo de oito de `e8.redb`, o jogador final, execução única; as lutas são determinísticas pela configuração):
| sala | ramo da 8543 | rodadas | vivos | ramo direto | rodadas | vivos |
|---|---|---|---|---|---|---|
| 8541 | vencida | 4 | 8 | vencida | 4 | 8 |
| 8542 | vencida | 22 | 8 | vencida | 22 | 8 |
| 8545 (1ª) | vencida | 16 | 8 | vencida | 11 | 8 |
| 8543 | vencida | 6 | 8 | | | |
| 8544 | vencida | 9 | 8 | | | |
| 8546 | vencida | 12 | 8 | | | |
| 8545 (2ª) | vencida | 11 | 8 | | | |
| 8547 | vencida | 12 | 8 | vencida | 12 | 8 |
| 8548 | vencida | 18 | 8 | vencida | 19 | 7 |
| **8549** | **vencida** | 42 | 6 | **vencida** | 42 | 7 |
Dez salas de dez pelo ramo da 8543 e seis de seis pelo ramo direto (antes: 9 de 10 e 5 de 6). Os oito saem de nível 44 (3 024 245 e 3 025 176 de experiência pelas salas, contra 1 781 289 na entrada): não foi preciso subir de nível para fechar a 8549.

**6. O fim da masmorra, verificado.** O destino de vitória da 8549 é `S8549:9989:422` (`masmorras.txt`): o fim da luta leva os vencedores à **sala do tesouro, mapa 9989, casa 422**, como em qualquer sala da tabela. Nesse mapa está o guardião (NPC 784, casa 284); o roteiro dele (`roteiros-masmorra.txt`: `784|map:9989|0|ask:3231:2855` e `784|map:9989|2855|tp:9397:90`) pergunta 3231 com a única resposta 2855, que leva o personagem **ao mapa 9397, casa 90** (a sala de entrada do labirinto, de onde a masmorra começou; a saída da tabela de saídas do 9989, `404>9397:90`, é a mesma). O teste `leave_the_list_dungeon` faz o diálogo com os oito (`DialogStart`, `DQ` 3231 com a resposta 2855, `DialogAnswer`, `GDM` do 9397, casa 90): verde nos dois ramos. **Recompensa:** não há baú nem tabela de fim de masmorra no pacote (`baus.txt` não traz o mapa 9989); o que o grupo recebe é o da última luta: experiência (nível 44 no fim da cadeia) e o saque sorteado (nessa execução, o modelo 10741 para um membro e os modelos 901 e 8391 para outro). Chaves já foram gastas na entrada (`take:7511` e `take:8320` na 9395).

**7. Estado e comandos.** O armazém salvo na entrada da 8549 (a cadeia da T236 jogada pelo caminho real): `scratchpad/t237/best-at8549.redb`; o de partida, `scratchpad/t237/base.redb` (cópia do `e8.redb`). Rodar a sala: `PARTY_STATE=<cópia> DOFUS_RETRO_DADOS=~/DofusDados cargo test --release -p server --test incarnam_birth saved_party_replays_one_room -- --ignored --nocapture`. A tática é um comportamento do jogo de teste, não do servidor.

## T238 (a regra de soma do buff de vida conferida na referência: o servidor em Rust está certo; e o próximo passo do caminho jogável)

**1. Quando o mesmo lançador relança um feitiço de buff cujo buff anterior ainda vale, o novo buff SOMA: não substitui e não tem teto.** Conferido na referência (sala suja, só leitura de comportamento; nada copiado):
- A função que põe um buff só acrescenta um item novo à lista de buffs do combatente; não procura nem troca o buff do mesmo feitiço, do mesmo efeito ou do mesmo lançador. A única limpeza da lista é a do fim do combatente.
- A vitalidade (efeito 125) não é guardada como número: a vida máxima é a base mais **a soma de todos os buffs de efeito 125** menos a erosão, e a vida atual é a vida crua mais essa mesma soma. Duas vezes +170 valem, portanto, +340 enquanto os dois valerem; quando o primeiro acaba, sai só o valor dele. O servidor em Rust guarda a soma na vida e na vida máxima ao pôr o buff e a tira ao acabar (`drop_buffs`): o resultado visível é o mesmo.
- O limite do relançamento é do **feitiço**, não do buff: o 155 tem recarga de 5 turnos e nenhum limite por turno nem por alvo (`feiticos-alvos.txt`, linhas 932 a 937, todos os graus: `PaPa:0:1:0:0:0:5:0`, isto é, por turno 0, por alvo 0, recarga 5). Os feitiços 141, 143 e 144 não são buffs de vitalidade (143 e 144 são ataques com soma de dano por turno; 141, ataque de alcance com recarga 0). Nenhum campo da tabela de feitiços dá teto de soma por feitiço; não existe regra por efeito que o faça para o 125.
- Conclusão: a vida máxima de mais de 1000 no meio da luta da 8549 é o que o jogo dá a quem relança o 155 a cada 5 turnos (4 PA, 20 turnos de duração: no máximo quatro buffs juntos, cerca de 4 x 165 de vitalidade). A vitória de 7 em 8 da T237 **não** depende de um erro do motor. Nenhum motor foi mexido; o desfecho de 8 execuções da 8549 não muda e não foi refeito.

**2. Teste que fixa a regra** (nenhum existia): `a_vitality_buff_cast_again_by_the_same_spell_adds_to_the_first_and_each_goes_with_its_own_turns` (`crates/game-server/src/fight/buffs/tests.rs`): dois buffs 125 do mesmo feitiço (155) no mesmo combatente ficam os dois na lista, vida e vida máxima sobem a soma (50), e depois de dois fins de turno só o primeiro (1 turno, mais 1 do lançador em si mesmo) saiu: sobram 30.

**3. O que falta no caminho jogável (spec 31 §3 e T225 a T237) e o próximo passo.**
- **Provado, em pedaços:** (a) o recém-nascido da classe 8 faz as missões de Incarnam 172 a 193 pelos soquetes, uma por teste e em cadeia (`a_newborn_character_chains_the_first_eleven_incarnam_quests`), recebe a chave 8545 e entra na primeira sala (mapa 10360) no nível 3; (b) a saída a Astrub (`newborn_breed_8_walks_the_real_exits_from_incarnam_to_astrub_7411_over_sockets`); (c) a subida de quatro personagens do nível 1 ao 40 por lutas reais, 4321 s e 2473 lutas (T236); (d) as nove salas da lista, 8541 a 8549, vencidas por oito personagens de nível 40 pelos dois ramos da 8545, e a saída pelo guardião 784 ao mapa 9397 casa 90 (T237).
- **Não provado: a ligação (a) até (d) numa só execução.** A masmorra foi vencida a partir de armazéns salvos (`e8.redb`), montados à mão por quatro peças separadas (subida de quatro, os outros quatro da T235, equipamento e familiar comprados nos testes de T234 e T236, fusão `two_saved_parties_are_merged_into_one_store`). Nenhum teste faz o caminho inteiro (recém-nascido, 11 missões, chave, subida, equipamento, grupo de oito, nove salas); os testes que fazem a subida e as salas são `#[ignore]` e pedem `PARTY_STATE`. A masmorra é de oito, e o jogo tem de oito contas jogando por vez: o servidor aceita (`eight_characters_form_one_party_over_sockets`), mas o jogador de teste que dirige oito é de teste, não do jogo.
- **Faltas conhecidas no meio do caminho (de Incarnam a Astrub):** a 189 só fecha com amigo de uma segunda conta (teste de duas contas existe); a 198 é vazia na referência. Em Astrub, de 65 missões levantadas só **2** (43 e 53) começam e fecham de verdade pela referência; 11 são barradas pela condição `QE!=` (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151), 4 começam e não fecham (4, 44, 45, 152) e 11 são do quadro de procurados 606 (T215). O nível 30 a 44 vem, no jogo de teste, da subida em farm no mapa 7438, não de missões.
- **Faltas depois da masmorra:** (i) a recompensa de fim de masmorra não existe no pacote (`baus.txt` não traz o mapa 9989): o grupo só recebe o que a última luta dá (experiência até o nível 44, saque); é preciso decidir se a referência não paga nada ali ou se o pacote perdeu a tabela; (ii) o pacote tem 26 entradas de masmorra e 317 salas em `masmorras.txt`; só a lista 8541 a 8549 foi vencida de ponta a ponta; (iii) as chaves das outras masmorras (origem de cada uma em `drops.txt` e `lojas.txt`) não foram levantadas.
- **Próximo passo (T239), o mais curto que fecha a lacuna principal:** um único teste `#[ignore]` de ponta a ponta com ponto de controle, `newborn_party_climbs_and_clears_the_list_dungeon_over_sockets`: oito contas recém-criadas fazem as 11 missões e a chave 8545 (sem estado salvo), sobem ao nível 40 com a regra de construção da T233 (cerca de 2 h 20 min para oito, 4321 s por quatro), equipam-se pelas lojas do saguão da T224 e vencem 8541 a 8549 com o jogador de salas da T237 (7 de 8 execuções com `JITTER` 0 a 7); o resultado a medir é o número de vitórias de 8 com o grupo feito do zero, não de um armazém conhecido. Em seguida (T240) escolher a segunda masmorra pela menor lista de `masmorras.txt` cuja chave tenha fonte no pacote, e resolver a recompensa de fim de masmorra (item i).

## T239 (o caminho inteiro numa cadeia só: oito personagens novos, de Incarnam à sala 8549)

- Teste novo, ignorado por ser longo: `newborn_party_climbs_and_clears_the_list_dungeon_over_sockets` (`crates/server/tests/incarnam_birth.rs`). Roda pelos soquetes, com o pacote de dados, numa execução só:
  1. oito personagens nascem no nível 1 e fazem as missões de Incarnam; cada um toma a missão 193 e guarda a chave 8545;
  2. sobem ao nível 40 em dois grupos de quatro, com ponto de retomada a cada nível (grupo A: 3526 s e 5861 lutas; grupo B: 2873 s e 4371 lutas, no mapa 10340);
  3. compram o equipamento (8619, a capa 958 e o mascote 7518) com as kamas ganhas na subida;
  4. formam um grupo de oito e jogam as salas 8541 a 8549.
- Resultado: passou em 6457 s. Todas as salas foram vencidas; a 8547 e a 8548 com os oito vivos, a 8549 em 46 rodadas com seis de oito vivos.
- Fica provado o caminho jogável de ponta a ponta até o fim da primeira masmorra, sem estado salvo de antes.
- A medição da taxa de vitória da 8549 com variação (JITTER) não foi refeita nesta volta; vale a de T237 (7/8).
- Próximo (T240): a segunda masmorra e a recompensa do fim de masmorra; as missões de Astrub que ainda não começam.

## T240 (a masmorra seguinte: a do guardião 780, sete salas vencidas por três personagens; e o fim de masmorra na referência)

**1. Levantamento.** `masmorras.txt` tem 26 entradas `E` (uma por modelo de guardião) e 317 salas `S`. Para cada uma, a cadeia de salas, o nível dos monstros do primeiro grupo fixo (`grupos-fixos.txt` com `monstros-fichas.txt`), a origem da chave (`lojas.txt`: o NPC 786, do saguão 10121, vende a maioria das chaves; `drops.txt` só traz a chave 8545 da primeira masmorra) e a distância de saídas de Astrub (7411) até o mapa do guardião:
| guardião | chave | salas na tabela | níveis dos monstros (primeira sala, mínimo a máximo) | saídas desde 7411 | nota |
|---|---|---|---|---|---|
| 174 | 1568 | 11 | 1 a 3 (a última sala chega a 21) | 19 | **já jogada** (missão 151, T208) |
| 780 | 8143 | 8 (7 lutas) | 2 a 6 (a última, 9 a 14) | **9** | cadeia linear e completa |
| 777 | 7918 | 4 | 2 | 23 | a cadeia da tabela para na sala 9525 (sem linha `S`; é uma sala de buraco, de script maior): só 3 salas alcançáveis pela tabela |
| 798 | 8437 | 10 | 2 a 6 | 18 | a chave não tem fonte no pacote (nem em `lojas.txt` nem em `drops.txt`) |
| 775, 772, 781, 797 | 8135, 7927, 8139, 7557 | 4, 9, 2, 3 | 17 a 50 | 28, 7, 39 e sem rota | 797 sem rota por saídas desde 7411 |
| os outros | | | acima de 40 ou sem chave | | |
**Escolha: o guardião 780** (modelo de NPC no mapa 7453, casa 187): é a de menor nível com cadeia completa e chave comprável, a 9 saídas de Astrub. A linha da tabela é `E780:3178:8143:2802:6602:9768:306:1`: pergunta 3178, chave 8143, resposta 2802 (chave) e 6602 (chaveiro), destino sala 9768, casa 306; forma padrão (a primeira pergunta do NPC já é a da masmorra). Salas: `S9768:9769:415`, `S9769:9770:308`, `S9770:9771:293`, `S9771:9772:394`, `S9772:9773:289`, `S9773:9774:276`, `S9774:9786:276`; um grupo fixo por sala (casas 199, 266, 241, 270, 179, 240 e 215, de 3, 4, 5, 4, 6, 6 e 8 monstros) e a sala 9786 sem grupo, de onde a casa 260 é a saída real `9786:260>7452:292`. A chave 8143 custa **500 kamas** (loja do NPC 786, mapa 10121).

**2. O servidor já fazia tudo.** Entrada (pergunta, resposta, gasto da chave e aviso `022`), salas encadeadas, saída pela casa 260 e a compra da chave pela loja do saguão estão cobertos pelas regras gerais das seções 2 e 3: **nenhuma mudança de motor foi preciso**, nem de pacote de dados. Achado de dados: as casas de largada do time 0 (`posicoes-luta.txt`) são **9** em 9768, 9 em 9769, **3 em 9770**, 8 em 9771, **4 em 9772**, 10 em 9773 e 9 em 9774. Uma luta não leva mais personagens do que casas de largada (a referência faz o mesmo): um grupo de oito **não entra** na luta da 9770 (o sétimo `JoinFight` não recebe `GJK`, e a masmorra não é jogável por oito). A masmorra é, portanto, de grupo de até três.

**3. Teste de soquetes** (`crates/server/tests/incarnam_birth.rs`, `#[ignore]`): `saved_party_buys_the_key_and_plays_the_rooms_of_dungeon_780_over_sockets`. Lê o armazém salvo `PARTY_STATE` (usado: o `chain-fed.redb` da T239, oito personagens de nível 40 ou mais, equipados), toma os `PARTY_SIZE` (padrão 3) primeiros, e faz tudo pelos soquetes: vai de Astrub ao saguão pelas saídas e pelo zaap, compra uma chave 8143 por membro na loja do NPC 786 (conferido o preço 500 e as kamas depois da compra), volta pelo zaap a Astrub, anda pelas saídas reais até o mapa 7453, responde 3178/2802 ao guardião 780 (aviso `022` da chave, chegada na casa 306 da sala 9768), forma grupo, joga as sete salas (`DUNGEON_780_ROUNDS`, o jogador de salas da T237) e sai pela casa 260 do 9786 ao mapa 7452, casa 292. Comando: `PARTY_STATE=<armazém> DOFUS_RETRO_DADOS=~/DofusDados cargo test --release -p server --test incarnam_birth saved_party_buys_the_key_and_plays -- --ignored --nocapture`.

**4. Resultado** (grupo de três, vida do grupo 1596; duas execuções iguais, 12 s cada): **sete salas de sete vencidas, três de três vivos em todas.** Rodadas: 9768, 3; 9769, 5; 9770, 9; 9771, 9; 9772, 13; 9773, 5; 9774 (o grupo de oito monstros, com o 799), 21. Todos saem no mapa 7452, casa 292. A experiência total de cada membro ao fim é 1 813 412. (A primeira tentativa, com os oito, parou na 9770 pelo limite de casas de largada acima.)

**5. O fim de masmorra na referência.** Os scripts da referência (só leitura) não têm baú, tabela nem ação de fim de masmorra: o script de mapa da última sala (9774) não tem gancho de fim de luta, e a sala de saída (9786) só tem o teleporte da casa 260 (`onMovementEnd`). A recompensa é a do **saque dos monstros da última luta**: o chefe 799 tem `12762` com chance 100 em `drops.txt` (todos os três membros o receberam: `12762` na lista final de cada um, mais `519`, `2269`, `2270`, `6818` e outros sorteados, como `8126` com chance 25). Nas masmorras em que há baú (a de chave 1569, sala 2163, um grupo com um só monstro 252 como última luta) o baú **é um monstro** e o saque dele é a recompensa; na masmorra em lista (8541 a 8549) não há baú, e o saque do chefe é tudo, como a T237 e a T238 concluíram. **Não falta nada para portar**: o servidor em Rust já paga o saque da última luta a cada vencedor.

**6. Falta e próximo passo (T241).** (i) As outras masmorras de cadeia completa e chave comprável (775, 772 e 781; níveis 20 a 50) pedem o mesmo teste com `DUNGEON_780_ROUNDS` trocado; o jogador de salas e a compra da chave já servem. (ii) A masmorra 777 tem sala de buraco que a tabela não liga (sem linha `S` além da 9525): é preciso que o importador leia a sala de buraco antes. (iii) Na masmorra 798 a chave não tem fonte no pacote. (iv) As missões de Astrub que ainda não começam (T238). (v) O grupo de oito não cabe nas salas de três a quatro casas: o jogo de teste de oito só vale para a masmorra em lista; a masmorra 780 é jogada por três.

## T241 (as condições de missão já estavam portadas; as missões 10 e 13 de Astrub jogadas de ponta a ponta por soquetes)

**Achado.** A premissa da T238 («o servidor não avalia `QE!=`») está desatualizada: o avaliador de condições (`conditions.rs`) lê `QE`, `QT`, `Qa` e `QEt` desde a T217, e o resultado é o da tabela do §26 da spec 41. Conferido de novo na referência (sala suja, só leitura): `QE` devolve «igual» sem a missão e «concluída» com ela; `QT` e `Qa` devolvem a negação sem a missão e «não concluída» com ela; `QEt` só vale com `==` e a missão na etapa. O porte deixa `QE!=n` valer só para quem nunca teve a missão (decisão da T217, que os testes já fixam). Os outros operadores da referência (`NPC`, `Ce`, `TiT`, `Ti`, `RA`, `RO`, `Mph`, `PN`, `DV`, `PX`, `PR`, `SI`, `MA`, `PB`, `CF`, `CM`, `PW`, `PSB`) **não aparecem** em nenhuma pergunta de diálogo das missões de Astrub: no `dialogos.txt` do pacote só `NPC` (2 perguntas) e `Ce` (1) restam fora do avaliador, e são perguntas de outras zonas (a referência faz `NPC` valer só em duas casas fixas de dois mapas). Nenhum operador novo foi portado; um fato sem leitor continua tornando a condição falsa.

**O que de fato barrava as missões.** Não eram as condições, e sim os objetivos genéricos (`later`) sem substituto escrito, que a tabela de missões do pacote não resolve. O padrão das missões 3, 9, 12 e 27 serve: uma regra de NPC de teste confirma o objetivo (`obj:<missão>:<objetivo>`), a tabela começa a missão e o resto é do motor.

**Feito.**
- Missão **10** (NPC 463 em 7546; perguntas 1903, respostas 1648 e 1641 `M10`, a condição `QE!=10` vale): quatro entregas do item 6788 (NPC 464, 482, 467, 453), a fala, o objetivo genérico 59 (regra), a entrega do 6787 e a última do 6788 ao 477; paga 1000, 2000 mais 500 kamas, 2000 mais 250 kamas e 5000 XP, e termina (056). Teste `character_plays_quest_10_to_the_end_over_sockets`, 14 s em debug.
- Missão **13** (NPC 468 em 7391; pergunta 1895, resposta 1642 `M13`, a condição `QE!=13` vale): objetivo genérico 65 (regra), a fala, o objetivo 67 e a entrega do 6862 ao 497 (7545) e a última fala; paga 750, 3000, 3000 e 9000 mais 2500 kamas, e termina. O objetivo 67 («descobrir o covil da criatura») ganhou substituto em `quests.rs`: o mapa 7323, o único grupo fixo do monstro 453 (o mesmo que dá o 6862 com chance 100 em `drops.txt`). Teste de motor `the_lair_objective_of_quest_13_reads_the_map_of_its_fixed_group`; de soquete `character_plays_quest_13_to_the_end_over_sockets`, 14 s.
- Substitutos dos dois testes: o objetivo genérico (59 e 65), as regras de entrega e de passagem de etapa dos NPC (nenhum roteiro do pacote os lê) e os itens na mochila (6787 e 6788 sem fonte no pacote; o 6862 cai do monstro 453). Passos reais: início pela tabela, saídas e grades reais, notas 054, 055, 056, 08, 045.
- Achado de passagem: quando a fala da etapa seguinte já é marcada na própria abertura do diálogo (objetivo de fala), a etapa seguinte aparece com a fala marcada (`62,1`) e o pagamento da etapa anterior sai na mesma fala.

**Missões de Astrub que de fato começam e fecham por soquetes agora** (além das já listadas na T215 a T220): 10 e 13. **Ainda barradas:** a 24 (três objetivos de descobrir caminhos 127, 128 e 129 e o 132, «achar o baú», sem mapa no pacote, e a luta do monstro 470; 7555, 7553), a 3 e a 4 (objetivos genéricos 32, 148, 315, 35, 39, 41 sem ação conhecida; a 3 só descobre a área), a 152 (a fala com o NPC 813, sem mapa) e as 11 do quadro 606.

## T242 (missões 24, 152 e 4 de Astrub jogadas de ponta a ponta por soquetes; a 3 até a fala com o NPC 488)

**Achado.** Sala suja e pacote de dados conferidos. Os objetivos 127, 128 e 129 (missão 24) são do tipo 4 do arquivo de idioma: só um texto («caminho para a borda da floresta, norte de Astrub», «para a entrada da caverna, nordeste» e «a sudeste»); o 132 é um genérico («encontrar o baú»). Nenhum dump nem tabela de objetivos da referência traz mapa para eles. O NPC 813 só existe como modelo (pergunta 3379, sem respostas) e em nenhuma casa da referência: a única ficha dele está em «não testados» e nenhum mapa o põe. O NPC 488 (missão 3) não tem mapa nem pergunta inicial no pacote (o modelo da referência traz `-1`). Os genéricos 35, 39 e 41 (missão 4), 32, 148 e 315 (missão 3) têm só texto, e a referência não faz nada por eles (os roteiros dos NPCs 449 e 457 só trazem a marca «ligado à missão»). Os nomes dos quatro lugares da missão 4 (objetivos 36, 37, 38 e 40) também são só texto.

**Feito (substitutos documentados, spec 41 §26).**
- `quests.rs`: 127 = as 44 mapas da subárea 97 (floresta) com saída; 128 e 132 = as 11 mapas das minas (subárea 96); 129 = as mapas 7432, 7433, 7448, 7449, 7464 e 7612 (a sudeste da cidade); 2 (missão 3) = o mapa 7396 do NPC 449; 36, 37, 38 e 40 (missão 4) = os mapas 7410, 7412, 7395 e o mapa do zaap 7411; os genéricos 35, 41 e 39 = abrir o diálogo com os NPCs 502, 457 e 464; o 32 (missão 3) = abrir o diálogo com o 449. Teste de motor `the_text_only_objectives_of_quests_3_4_and_24_read_their_stand_ins`.
- `npcs.rs`: tabela de NPCs substitutos (`STAND_INS`): o NPC 813 fica na casa 371 do mapa 7429, ao lado do 811 que começa a missão 152, e só entra quando a tabela do pacote não o põe em lugar nenhum (`with_stand_ins`, ligada no servidor e no binário só quando há tabela de NPCs). Teste de motor `stand_in_npcs_are_placed_only_when_the_table_has_no_such_model`.

**Missões que agora começam e fecham por soquetes** (além das já listadas até a T241):
- **24** (`character_plays_quest_24_to_the_end_over_sockets`, 17 s): começa pelas respostas reais 1638 e 1639 (`M24`) do NPC 454 em 7553; a fala com o 455 e a entrega de 2 do item 6818 (regra do NPC 454; itens na mochila) pagam 1500 XP e 500 kamas; a fala com o 454 marca o objetivo 131 na mesma abertura, os três caminhos pagam 1500 XP e 250 kamas, o mapa seguinte das minas (132) com um grupo de um monstro 470 escrito no teste (o monstro 470 não está em nenhum grupo do pacote) paga 4000 XP, e a última fala paga 5000 XP e termina (056).
- **152** (o teste `character_plays_quest_152_first_step_over_sockets`, 20 s, passou a jogar a etapa 281): depois das três lutas, de volta ao mapa 7429, a fala com o NPC 813 (pergunta 3379) paga 10000 XP e termina a missão.
- **4** (`character_plays_quest_4_to_the_end_over_sockets`, 14 s): começa pelas respostas reais 1602 e 1724 (`M4`); entrega do item 6765 (regra do 457; 1220 XP), diálogo com o 502 (1220 XP), os quatro mapas e o diálogo com o 457 (1500 XP) e o diálogo com o 464 (3060 XP, termina).
- **3, parcial** (`character_plays_quest_3_up_to_the_talk_of_npc_488_over_sockets`, 13 s): começa pela resposta real 1637 (`M3`), cumpre as etapas 2, 3 e 4 (3000, 6000, 6500 XP e 500 kamas) e para na etapa 5.

**Ainda barradas e por quê.** A **3**: a etapa 5 pede a fala com o NPC 488, que não tem mapa nem pergunta no pacote (pôr um estaria inventando o texto da pergunta), e a etapa 32 pede os genéricos 148 e 315 (semear e esperar crescer, sem ação conhecida) e a luta do monstro 482, que não está em nenhum grupo (daria um teste de luta como o da 24). As **11 do quadro 606** seguem como na T241. Os substitutos desta volta (lugares do passeio da missão 4, caminho da missão 24, genéricos por abertura de diálogo) são estimativas e trocam-se quando houver fonte.

## T243 (quadro 606: seis das onze missões jogadas de ponta a ponta por soquetes)

**Achado.** A premissa «as 11 do quadro 606 seguem barradas» estava desatualizada. Na referência (sala suja, só leitura) o quadro é o NPC 606 (mapa 7601, pergunta 2450) mais as placas do mapa 7460, objetos interativos sem perícia: terminar a caminhada sobre a casa abre o documento (`dCK`), o link do documento manda `GA034<missão>` e a missão só começa se o documento a lista e o nível mínimo vale. Tudo isso já estava portado desde a T171 (`documentos.txt`, `DocumentOpen`, `DocumentQuest`, `DocumentClose`) e a entrega do troféu, desde a T164 (`roteiros-npc.txt`, passo `ask:...:held`); as condições, desde a T217. O motor tem teste de sessão para as onze (`the_wanted_board_of_606_starts_takes_the_trophy_and_pays_each_of_the_eleven_quests`) e as de soquete eram só 34 e 30 (mais a recusa da 118 por nível). Não foi preciso mexer no motor.

**Feito.** O ajudante de teste `wanted_at_606` ganhou o par (monstro, nível): o procurado vence o personagem de nível 80 que lança só o feitiço 141, então os mais fortes usam o personagem montado como jogador (`real_leveled_session`, nível 200). Passos reais: saídas e grades reais de 7411 a 7601, luta forçada contra o procurado (a única coisa substituta, porque nenhum grupo do pacote o traz e o drop de troféu é de ação 4), o troféu do drop, a leitura da placa de 7460 com o link que começa a missão (`Im054`), a pergunta 2450 só com a resposta do troféu na bolsa, a entrega, o pagamento em kamas (nenhuma experiência) e o fim da missão (055, 056, 045). Testes novos, 13 a 17 s cada: 115 (monstro 550, resposta 2550, troféu 7351, 6000 kamas, placa 299), 33 (464, 2112, 6874, 33600, placa 179), 32 (481, 2111, 6873, 19200, placa 150) e 35 (462, 2114, 6876, 32000, placa 180).

**Missões do quadro que agora começam e fecham por soquetes:** 34, 30, 115, 33, 32 e 35 (seis de onze).

**Ainda barradas.** A 119 (monstro 446): o procurado vence até o personagem de nível 200 do teste (o personagem morre em 25 s), é preciso um jogador de luta melhor, não motor. As 117, 116, 29 e 118 (monstros 554, 552, 555 e 459 a 464 conforme a ordem, níveis 50, 61, 81 e 91) não foram tentadas e têm de passar do nível 80 e da força do procurado; o motor delas vale pelo teste de sessão. O drop do troféu continua sem ser sorteado (ação 4), e o grupo do procurado não existe no pacote.

## T244 (os procurados do quadro 606 existem no mundo; as onze missões do quadro jogadas de ponta a ponta por soquetes)

**Achado (sala suja, só leitura).** Não há regra de aparição para os procurados: nenhum grupo aleatório ou fixo da tabela de mapas e de `mobgroups_fix` traz os monstros 463, 460, 550, 464, 481, 462, 554, 552, 555, 459 e 446, e nenhum roteiro os faz nascer (o roteiro do quadro só cria as onze missões e troca a fala do guarda). Os modelos de NPC 510 a 516 e 685 a 689 são só os rostos dos cartazes. O troféu, ao contrário, já é regra real: a linha de drop de ação 4 com a condição `QE=<missão>` o dá sem sorteio ao fim da luta ganha, enquanto a missão nunca foi tida ou já terminou (o drop vale antes de ler a placa, não com a missão aberta); a referência o lê depois no espaço de roleplay do equipamento (`gearAt`), aqui ele fica na bolsa. O código de aparição e o de fim de luta já estavam portados (`items_for` com `quest_holds`); o que faltava era haver um procurado para lutar.

**Feito.** `monsters.rs`: tabela de substitutos `WANTED_STAND_INS` (monstro, mapa, casa) e `Table::with_wanted_stand_ins`, ligada ao `Table::load`: cada procurado que nenhum grupo da tabela traz (e que tem ficha de grau 1) ganha um grupo fixo de um só monstro, de grau 1, num mapa de campo de Astrub (463 em 7444, 460 em 7445, 550 em 7461, 464 em 7463, 481 em 7457, 462 em 7458, 554 em 7609, 552 em 7610, 555 em 7608, 459 em 7474 e 446 em 7464), em casa livre que o personagem alcança da entrada do mapa, e volta 600 s depois de vencido (`WANTED_RESPAWN_MS`). Como a conta do jogo manda um mapa com grupo fixo perder os grupos aleatórios, o procurado fica sozinho no mapa. Testes de motor: `a_wanted_monster_in_no_group_stands_alone_on_its_map_and_comes_back` e `a_wanted_monster_already_in_a_group_or_with_no_sheet_gets_no_stand_in`. Substitutos (spec 41 §26): mapas, casas e tempo de volta (a referência não os dá); grau 1 (os cinco graus têm a mesma ficha).

**Testes por soquetes.** `wanted_at_606` não força mais a luta: o personagem anda pelas saídas reais de 7411 até o mapa do procurado, vence o grupo, o troféu cai pelo drop de ação 4, lê a placa de 7460 (a missão começa), vai ao guarda 606 e entrega. Ganha o terceiro número de `(procurado, nível, grupo)`: um personagem sozinho (nível 80 com o feitiço 141, ou nível 200 montado como jogador) vence 463, 460, 550, 464, 481, 462 e 554; os procurados 552, 459, 555 e 446 resistem a um só (sobra vida: 776 de 800, 778 de 3000, 519 de 1000 e 1438 de 2000 quando o personagem cai) e são vencidos por um grupo de quatro personagens de nível 200 (`fight_group_together`, o líder segue sozinho até o guarda; um companheiro caído conta como vencedor se alguém fica de pé, como na referência).

**Missões do quadro que agora começam e fecham por soquetes:** as onze (34, 30, 115, 33, 32, 35, 117, 116, 29, 118 e 119), cada uma em 13 a 26 s, todas sem `#[ignore]`.

**Ainda substituto.** Onde moram os procurados e quando voltam; a luta do 552, 459, 555 e 446 por um grupo de quatro, não por um personagem só (melhor jogador de luta ou feitiços melhores resolveriam, não o motor); o troféu na bolsa e não no espaço de roleplay do equipamento.

## T245 (a missão 3 de Astrub jogada de ponta a ponta por soquetes)

**Achado (sala suja e pacote, só leitura, de novo).** O NPC 488 (a etapa 5 da missão 3 pede a fala com ele) só aparece no pacote como alvo do objetivo 26: nenhuma linha de `npcs.txt` o põe num mapa (a linha que começa por 488 é do mapa 488, outro modelo), não há `N488` em `dialogos.txt` (a única ocorrência é um número solto numa pergunta de outra zona) e nenhum roteiro o cita. Os objetivos genéricos 148 e 315 (etapa 32: semear e esperar crescer) são só texto na referência, sem ação nem mapa; o monstro 482 tem ficha de grau 1 mas nenhum grupo, fixo ou aleatório, o traz (o mesmo achado da T244 para os procurados). Nada disso mudou desde a T242.

**Feito (substitutos documentados, spec 41 §26).**
- `npcs.rs`: o NPC 488 entra na tabela `STAND_INS` no mapa 2060 (casa 198), um campo do caminho que a mesma etapa pede até a prisão (o mapa não tem outro NPC; o ator é -1). Só entra quando o pacote não o põe em lugar nenhum.
- `dialogs.rs`: `STAND_IN_DIALOGS` e `Dialogs::with_stand_ins`: o modelo 488 ganha a pergunta 90488, sem resposta nem condição (só abre o diálogo, que basta para marcar a fala). Ligada no servidor e no binário só quando há tabela de diálogos, como a dos NPC. Teste de motor `the_stand_in_dialog_opens_for_a_model_with_no_question_and_leaves_a_real_one`.
- `quests.rs`: 148 e 315 = abrir o diálogo com o NPC 449 (a fala que vem logo depois da entrega da etapa 5, que marca os dois na mesma abertura); teste de motor `the_text_only_objectives_of_quests_3_4_and_24_read_their_stand_ins` estendido.
- `monsters.rs`: o monstro 482 entra em `WANTED_STAND_INS` (agora 12 linhas) como grupo fixo de um só monstro de grau 1 no mapa 7402 (campo de Astrub que o personagem já cruza na etapa 4, casa 397), com a mesma volta de 600 s. Teste de motor `the_monster_of_quest_3_step_32_stands_alone_on_its_fields_map`.

**Missão 3 por soquetes, do começo ao fim** (`character_plays_quest_3_to_the_end_over_sockets`, 17 s, sem `#[ignore]`; substitui o teste que parava na etapa 5): começa pela resposta real 1637 (`M3`); etapas 2, 3 e 4 como na T242 (3000, 6000 e 6500 XP mais 500 kamas); etapa 5: fala com o 488 em 2060, a caminhada real de 24 trocas de mapa até a prisão (a área 3, objetivo 284, só é marcada em 1048), volta a 7396 e a entrega do item 6864 ao 449 (12500 XP); etapa 32: os objetivos 148, 315 e 314 saem marcados na própria entrega, o personagem de nível 120 vence o monstro 482 sozinho em 7402 e a missão paga 15000 XP e 2500 kamas e termina (056). Passos reais: início pela tabela de diálogos, saídas e grades reais, notas 054, 055, 056, 08, 045, 022. Substitutos do teste: as regras de entrega do NPC 449 e os itens 306 e 6864 na mochila.

**Missões de Astrub que de fato começam e fecham por soquetes agora:** a 3 junta-se às das T241 a T244. **Ainda substituto:** o mapa e a pergunta do NPC 488, o que cumpre 148 e 315 (nenhuma semente nem crescimento existe no servidor), o mapa, a casa e a volta do monstro 482. Em Astrub não resta missão barrada nas voltas T241 a T245; o que resta são os substitutos listados nelas.

## T246 (as outras masmorras de chave comprável jogadas por soquetes; o buraco da 777 era o NPC 778, não a cadeia de salas)

**Achado da 777.** A cadeia da tabela «parar na sala 9525» não era falha do importador de salas: a 9525 é uma sala de passagem, e a continuação vem das saídas por casa (a casa 67 leva à sala 9527, as demais casas levam à 9526, que volta), que a tabela de saídas já traz. O buraco de verdade estava no NPC 778 da sala 9527: o script dele é de forma plana (sem tabela de mapas) e monta as respostas com `table.insert`, forma que nenhum conversor lia, então o pacote não tinha regra para ele. O conversor da sala suja (`gerar_roteiros_masmorra.py`) ganhou o ramo `converte_guarda_plano_de_chave` (teste `test_guarda_plano_de_chave_oferece_duas_salas_com_a_chave_e_a_terceira_sem_ela`): a chave 8142 abre uma de duas salas (9528 e 9529), a resposta 2800 sem chave leva à sala 9530; o ramo do chaveiro fica fora, como nos outros guardas. A tabela `roteiros-masmorra.txt` regenerada (cinco regras novas, 292 para 297 linhas) foi instalada no pacote. No Rust, o teste de motor `a_gate_with_two_key_rooms_and_a_keyless_way_picks_by_the_key_held` fixa a escolha das regras pela chave na mochila.

**Ajudante e testes.** O teste da 780 virou `play_dungeon_over_sockets` (chave comprada do NPC 786, entrada com a pergunta própria do guardião quando existe, estágios de salas, de caminhada pelas saídas reais e de resposta de NPC, e saída); a 780 repete os 7 de 7 da T240. A caminhada até o guardião não luta com grupos de mais de três vezes o tamanho do grupo (espera que saiam e contorna a saída barrada). Testes novos, todos `#[ignore]`: 775, 772, 781 e 777, com o armazém `PARTY_STATE` da T239 e o tamanho do grupo dado pelas casas de largada (`posicoes-luta.txt`).

| masmorra | chave (preço) | grupo | salas de luta | resultado |
|---|---|---|---|---|
| 775 | 8135 (NPC 786) | 8 | 8 | **8 de 8**, fim na sala 9767 casa 403; 6 a 8 vivos de 8 |
| 777 | 7918 (NPC 786) | 8 | 7 (a sala 9525 é só passagem) | **7 de 7**, pela resposta 2800 do NPC 778, saída no mapa 524 casa 360; 8 de 8 vivos |
| 781 | 8139 (NPC 786) | 8 | 7 | 6 de 7 (as salas 9775, 9778 a 9782 ganhas); **perdida a 9784 (chefe)**: 60 rodadas, vida dos inimigos que restou 2577, 0 de 8 vivos |
| 772 | 7927 (1000 kamas) | 2 | 9 | 3 de 9; **perdida a 9583**: 49 rodadas, vida que restou 1784, 1 de 2 vivo |
Tempos de teste: 775, 40 s; 777, 38 s; 781, 48 s; 772, 26 s (versão `--release`).

**Falta.** (i) 781 e 772: o grupo salvo de nível 40 perde o chefe da 781 e a sala 9583 da 772; a 772 só aceita dois personagens na sala 9586 (duas casas de largada), por isso é a mais difícil. (ii) A 777 pelo outro caminho (chave 8142, salas 9528 e 9529) e a 778 com chaveiro. (iii) A 798 (chave sem fonte no pacote) e a 797 (sem rota).

## T247 (a sala 9784 da 781 vencida: o jogador de teste não sabia as resistências das invocações; a 772 segue perdida na 9583)

**1. Conferência na referência (só leitura de comportamento).** As fichas do chefe (monstro 797: vida 1500 a 1900, 8 PA, 3 PM, resistências de 20 a 24 %), dos monstros 194, 198, 240, 241 e 795 e dos feitiços 786 a 790 e 368 no pacote batem com as da referência. A IA 3 da referência (monstros 795 e 797) ataca e depois **foge** (`moveFarIfPossible` no turno de movimento); o servidor em Rust já faz o mesmo (spec 44), e o chefe de fato corre pela sala. O feitiço 790 invoca uma criatura 798 por lançamento (as cinco linhas 181 são grau 1 a 5), de 150 de vida; **cada grau do 798 é imune (100 %) a um elemento** (grau 1 terra, 2 fogo, 3 água, 4 ar, 5 neutro) e os monstros 194, 198, 240 e 241 também (100 % em um elemento, -50 % no oposto). Não há erro do servidor.

**2. A causa da derrota era do jogador de teste.** Os personagens são de terra (141 é terra, 143 é neutro, alcance 1). O jogador lia as resistências só das linhas de ator do mapa (`note_monsters`, tipo -2); a invocação chega na ação 181 do invocador e nunca entrava na tabela, então o jogador tinha as resistências da invocação como zero e lançava o 141 sem parar nas três invocações de grau 1 (imunes a terra), 0 de vida tirada (59 lançamentos seguidos nas rodadas 21 a 50 do registro), até os 8 morrerem com 2577 de vida dos inimigos. Correções, só em `crates/server/tests/incarnam_birth.rs`: (a) `note_monsters` lê também a ação 181 (campos: invocador, célula com sinal, 1, 0, id, monstro, -2, aparência, grau); (b) um lançamento que tira 0 de vida não é mais escolhido (`usable`); (c) quem não pode ferir um inimigo (nenhum feitiço tira vida dele) não é o alvo comum do grupo nem o alvo da caminhada enquanto houver inimigo que pode ser ferido.

**3. Resultado da 781** (grupo de oito do `chain-fed.redb`, de nível 41 a 42, `JITTER` 0 a 7): **8 de 8 masmorras completas**, 7 de 7 salas, saída no mapa 1298 casa 148; a sala 9784 em 35 a 82 rodadas (53 sem variação), 7 a 8 de 8 vivos. A sala 9784 isolada (estado salvo, 8 de 8 vivos, 53 rodadas) confirma. A suíte do crate `server` (104 testes) passa.

**4. A 772 continua perdida na 9583** (3 de 9 salas; 0 de 4 execuções com `JITTER` 0 a 3; vida que restou 1747 a 1794, 0 a 1 de 2 vivos). As duas casas de largada da 9586 estão certas: o campo de lugares do mapa na tabela de mapas da referência traz 2 casas para a equipe 0 e 8 para a 1 (dados do pacote iguais aos da referência), então a sala exige grupo de 2. O motivo da perda é o bloqueio de PA e PM: os monstros 293 (feitiços 206 e 470, efeito 101 com 1 a 2 PA por 1 a 4 turnos) deixam os dois personagens com 0 a 1 PA e 0 PM por dezenas de turnos, e eles tiram só 20 a 30 de vida por lançamento; as variáveis `NO_RETREAT`, `RETREAT_SURVIVE` e `NO_LIFE_RECAST` não mudam o resultado da 9583 (a última piora a 9578). Um grupo de 3 não chega à masmorra: a caminhada da entrada enfrenta um grupo de 8 no mapa 2060 (limite de 3 vezes o grupo) e perde.

**5. Falta.** 772: personagens de nível maior (a subida com ponto de retomada de dois personagens) ou equipamento com esquiva de PA e PM; as kamas (cerca de 600 000 cada) já foram quase todas nas capas. As outras masmorras da T246 (775, 777, 780) não foram refeitas com o jogador novo.

## T248 (a 772 com dois personagens: a sabedoria vence a sala 9583; volta parada cedo)

**Achado.** Os monstros 293 lançam o feitiço 470 (perda de 1 a 2 PA por 4 turnos, em todo o mapa, espera de 5 turnos); a chance de perder cada ponto é (PA totais / PA máximos) × esquiva do lançador / esquiva do alvo × 50 %. Com sabedoria 4 a esquiva do alvo é 1 e a perda é certa (PA de início de turno 2 a 3 de 6). Nenhum objeto do pacote dá esquiva de PA ou PM; só há capas com +1 PA ou +1 PM (a de +1 PA no lugar da capa 958 piora: 0 de 9 salas). O NPC 794 (chapéu +1 PA, nível 45) não está no mundo.

**Experimento** (estado com pontos devolvidos, como na T229, não é caminho jogável; nível 48 dado nas linhas; personagens 2 e 3, todos da mesma classe 8): sabedoria base 0, 30, 45: 3 de 9 salas (9583 perdida, 1789 a 1904 de vida restante); **55, 60, 65: 6 de 9 salas, 9583 vencida**, 9586 perdida com 756, 891 e 585 de vida restante; 75 e 100: pior (força baixa demais). Subir nível sem mudar a construção (nível 48): 9583 perdida com 1870.

**Ferramentas** (só `incarnam_birth.rs`): `PARTY_PICK` (personagens por número), `PARTY_WISDOM` (pontos primeiro em sabedoria), `PARTY_PLAN` (nível do plano de construção), a ameaça do jogador conta a perda de PA (`AP_WORTH`), e o teste de experimento `saved_party_is_given_the_experience_of_a_level_for_a_trial`. A subida do par com sabedoria 60 rendeu cerca de 760 de experiência por segundo (nível 41 em cerca de 5 min); foi parada no nível 41 por ordem de prioridade.

**Falta.** Vencer a 9586 e as salas 9587, 9588 e a 9580; subir o par de verdade (nível 45 a 48) com a construção de sabedoria desde o início.

## 8. As 26 masmorras provadas por dados (T267, 18/12/2026)

**O que o servidor serve.** Cada uma das 26 linhas `E` de `masmorras.txt` (guardião por modelo de NPC) abre uma masmorra: a regra de entrada da §2 (chave, chaveiro, forma direta ou com abertura), a cadeia de salas da §3 (`S` e `R`, grupo fixo por sala em `grupos-fixos.txt`), a volta de quem perde da §4 (regra comum de luta) e a saída pelos mapas de saída, pelas células com roteiro e pelas conversas de `roteiros-masmorra.txt`.

**A prova (sem soquete, sem luta).** O teste `the_real_pack_serves_each_dungeon_from_the_door_to_the_way_out` (`crates/game-server/src/dungeons.rs`, roda com `DOFUS_RETRO_DADOS`; sem o pacote sai calado) confere, por guardião: o guardião está num mapa; a chave é item do catálogo; a conversa abre (forma direta, roteiro ou início de diálogo); o mapa e a célula de chegada existem na grelha; todo mapa alcançável dentro da masmorra (vitórias, saídas, células que teleportam, conversas que teleportam; o conjunto das salas vem de `mapas-masmorra.txt`) que é sala tem grupo fixo cuja célula está na grelha e cujos monstros têm ficha em ao menos um grau; cada destino de vitória é um mapa do pacote com a célula na grelha; cada regra `R` dispara com algum grupo da sala; e a masmorra tem saída (algum mapa da cadeia leva para fora). Resultado: 26 de 26 portas e 198 salas com grupo.

**Regras `R` por monstro derrotado (nova).** A masmorra de 16 salas cujo script escolhe o caminho pelo monstro vencido (um monstro leva para baixo, outro para a direita, o chefe para a sala do tesouro) não tem destino `S` por sala. O importador lê a tabela de salas (`down`, `right`), os três modelos (`downMobId`, `rightMobId`, `bossMobId`), o destino do chefe e a quantidade de cada modelo na lista de grupo que o contém, e escreve três linhas `R<mapa>:<monstro>:<quantidade>:<mapa>:<célula>` por sala (48 linhas). O servidor já aplicava `R` (T223): com exatamente essa quantidade do modelo derrotada, os vencedores vão ao destino. O NPC posto dentro das salas ganha, no conversor, a abertura da pergunta e uma resposta que só fecha (a dica depende de onde o chefe está, estado que o servidor não tem), e o NPC da sala do tesouro dá o item e leva à entrada.

**Conversas de saída (conversor, sala suja).** `gerar_roteiros_masmorra.py` lê agora as conversas planas dos NPCs de saída (ramos `answer == N` com pergunta, item e teleporte, inclusive perguntas encadeadas e duas respostas no mesmo ramo) e as dadas por `p:mapID()`. Aprender feitiço ou gesto não existe no servidor: o ramo vale sem esse passo (quem já sabe o feitiço não existe no pacote, vale o ramo de quem não sabe). O arquivo `roteiros-masmorra.txt` do pacote que veio de uma versão do conversor fora do repositório, com um estado `spell:` que o servidor recusa ao carregar, foi trocado pela saída do conversor (cópia `.bak-t267`).

**Fichas de monstro.** 85 fichas de grau e 5 modelos que o importador gera e o pacote não tinha entraram (o monstro 607 era de uma sala da masmorra do guardião 706 e não tinha ficha em grau nenhum).

**Lacunas que o teste congela por número (estado depois da T295, §9).** P-M7: o 1162 (a sala do tesouro só tem um NPC que fala; a referência não leva o jogador a lugar nenhum), a única masmorra sem saída, e a 707 sem sala; as outras três saídas (758, 783, 797) e o chefe sorteado da 774 (P-M8) fecharam na §9.

## 9. O resto das masmorras (T295, 18/12/2026)

**Resultado.** 26 de 26 masmorras servidas pelo teste de dados (`the_real_pack_serves_each_dungeon_from_the_door_to_the_way_out`, 212 salas com grupo): a porta, a cadeia de salas, o destino de cada vitória e a saída. A 707 é porta e primeiro mapa (a referência não lista salas para ela) e a 1162 termina numa sala em que o único NPC só fala (a referência não move o jogador; o teste a lista em `NO_WAY_OUT_IN_REFERENCE`, a única).

**O chefe da 774 (P-M8, fechada).** O script da masmorra põe o grupo do chefe numa sala sorteada da lista de 16 ao ligar o servidor e de novo toda vez que uma luta contra ele começa. No pacote: o conversor (`gerar_tabelas_dados.py`, tabela `masmorras`) escreve o registro `B<monstro,grau,grau|...>:<sala>,<sala>...` (os membros do grupo do chefe e as salas da lista, na ordem do script; no máximo um por arquivo) e as 48 linhas `R` por sala (descer, direita, chefe) que antes vinham de uma versão do conversor fora do repositório. No servidor: o chefe é um grupo fixo **dormente** (casa `-3`, `monsters::BOSS_CELL`) em cada sala da lista, o último dos fixos da sala e sem tirar lugar dos grupos sorteados, como o grupo dos bandidos (`-2`); o estado `dungeons::RoamingBoss` o acorda numa sala sorteada (`mix(contagem de sorteios)` pela lista, a mesma sequência a cada partida) na primeira volta do relógio e, depois, **logo que a luta contra ele é vencida** (a referência o põe de novo quando a luta contra ele começa; aqui o próximo nasce ao fim da luta vencida, para não existir o chefe duas vezes se o grupo perder e voltar à sala). Nenhum chefe com a luta em andamento sai da sala. A casa do grupo é sorteada entre as livres na hora (`respawn_cell`). A dica do NPC dentro das salas (onde está o chefe) depende da sala onde o chefe está: a sala do chefe já está em `Presence::boss` (`active()`), e a pergunta da dica agora é ligada ao NPC, mostrando o diálogo da sala do chefe com a resposta 7655 para encerrar.

**As saídas (P-M7, três das quatro fechadas).** O conversor (`gerar_roteiros_masmorra.py`, função `conversas_lidas`) leva as conversas que os scripts escrevem com condições de itens e de sala, lidas uma a uma (só o comportamento): 760 (a saída da masmorra de quatro broches pede os quatro broches e a chave, gasta os cinco e dá o item 8072) e 759 (o portão da sala do chefe, só abre com os quatro broches); 783 (a entrada do labirinto pede a chave do labirinto sem gastá-la, a sala das lajes, as 24 salas do labirinto, a sala central com as relíquias, a saída do labirinto e a da masmorra, que gasta a chave 8307); 797 (a entrada com a pergunta de abertura, que não tinha conversa nenhuma na tabela de diálogos, a sala das lajes que só abre de pé na casa 142 e a entrada da segunda masmorra com a chave 8436); e 1277 (a despedida do 1162, que só fala). O ramo do chaveiro dessas conversas fica fora: o formato de regras não tem estado de chaveiro; vale a chave de verdade (a regra da §2 continua valendo na entrada comum).

**Estado de casa (`cell:N`).** Novo no formato de regras (`scripts::State::OnCell`, lido do lugar vivo do personagem como `map:`): a sala das lajes do 797 só fala a quem está na casa 142. A referência pede também a direção do personagem (7); o servidor não guarda a direção, então a casa basta (substituto escrito aqui).

**P-M1 a P-M6, um a um.**

- **P-M1 (fechada).** Todo guardião de forma com abertura (772, 797) fala em cada mapa onde está: por uma regra do mapa (`map:` no estado, resposta 0) ou pela tabela de diálogos. O teste confere isso mapa a mapa; o 797 não tinha conversa no mapa 9127, e agora tem (a pergunta de abertura, depois a da masmorra com a resposta da chave só para quem a leva).
- **P-M2 (já fechada, T184).** Portas e alavancas: `portas.txt` e a máquina de `doors.rs`.
- **P-M3 (fechada pelo que a referência faz).** As salas de transformação do 797 e a do 748 trazem no script a anotação de transformação como pendente: a referência só teletransporta, sem transformar nem restaurar o personagem; o servidor em Rust faz o mesmo (regras de teletransporte). Os teletransportes que só conferem o item (labirinto do 783) não gastam a chave: as regras novas não têm `take`.
- **P-M4 (fechada, T186) e o reinício do mapa.** O tempo de volta vem do dump; a referência não tem gancho que reinicie o mapa de masmorra quando todos saem, então o servidor também não.
- **P-M5 (fechada pelo que a referência faz).** Os scripts atuais não mandam mensagem de "sem chave" nem de "mapa errado": a resposta só não é oferecida (ou a conversa acaba). As regras novas fazem assim.
- **P-M6 (fechada).** O conversor lê os arquivos em ordem de nome e o mapa que dois scripts dão como sala fica com o do último, com aviso (DragonPig na 8545, OtomaiArk e TynrilLab na 11235); o servidor recusa a tabela com sala repetida, então o resultado é o mesmo toda vez.

**Salas perdidas.** A 781 foi vencida inteira na T247 (8 de 8 masmorras completas por soquete, a sala 9784 era do jogador de teste). A 772 continua perdida na sala 9583 para o grupo de dois que o teste monta (sabedoria, T248): é equilíbrio de jogo, não regra ausente, e fica para a fase de jogar (lista de pendentes do `PORTE.md`).

**Dados.** `roteiros-masmorra.txt` passou de 383 para 483 linhas e `masmorras.txt` de 392 para 393 (nenhuma linha perdida; cópias `.bak-t295` no pacote).

## T304 (os substitutos 1 a 6 de missão contra a referência)

Cada substituto da lista (b) 1 a 6 do `PORTE.md` foi procurado nas tabelas do dump (`quest_objective`, `npcs`, `npc_template`) e em todos os scripts de dados da referência (mapas, NPCs, missões, quadro de procurados). Resultado, item por item:

1. **NPC 813 e grupos dos procurados: sem dado.** O dump não põe o 813 (nem o 488) em mapa nenhum e nenhum script de mapa o lista; o script dele está numa pasta de scripts não testados, sem posição. Os doze monstros do quadro também não têm posição: o quadro só troca o troféu por recompensa (o personagem veste o troféu no encaixe de disfarce e responde ao guarda 606). Continuam como substitutos marcados (`STAND_INS`, `WANTED_STAND_INS`).
2. **Descobrir mapa: só dois objetivos têm mapa na referência, e os dois já estão no servidor.** O 264 (missão 45, mapa 7571) e o 750 (missão 173, mapa 10307, no pacote como coordenada). Os demais objetivos de tipo 4 só trazem um nome de lugar no dump; sem dado, seguem como substitutos.
3. **NPC dos objetivos genéricos: sem dado.** O dump traz os 748 objetivos de tipo 0 sem NPC, item, monstro ou condição; os scripts de dados só cumprem objetivos das missões de Incarnam, 43, 45, 230 e do quadro (já traduzidos pelo conversor de roteiros, que marca esses objetivos como com roteiro). O objetivo 940 (missão 230) é cumprido por um roteiro do NPC 928 (resposta 3610 depois de um questionário com sexo, emote e peso carregado) fora das primitivas do conversor; fica adiado, com o substituto.
4. **Duelo (104, 105): a referência não tem condição.** A classe do objetivo de duelo não tem parâmetro (o comentário do script pergunta qual seria) e nenhum gancho a confere; fica "qualquer duelo vencido".
5. **Escolta.** O destino agora vem do dump: o conversor `gerar_missoes.py` escreve `O<objetivo>:escort:<x>:<y>` com a coordenada que a tabela guarda na descrição do objetivo de tipo 10 (14 de 16; os dois sem coordenada, 208 e 339, saem `later:10`), e `parse_table` lê a linha direto, sem depender da dica do idioma (que fica só de reserva). Teste: `an_escort_with_a_coordinate_in_the_table_needs_no_language_hint`. O escoltado não tem NPC nos dados (a coluna de NPC do tipo 10 é 0); nas missões do quadro a referência o representa pelo troféu vestido. A aparência de reserva continua marcada.
6. **Regras `avail:<n>` dos testes: sem fonte.** As regras escritas à mão que começam as missões 7, 8, 12, 15, 16, 20, 21, 25, 27, 37, 38, 39, 147 a 150 e 493 repetem o que a referência não define (`quest.npc` e `condition` vazios, nenhuma resposta traz `M`); as dos NPCs de Incarnam repetem os roteiros gerados. Trocar as regras dos testes de soquete exige rodá-los, o que o porte não faz agora (PENDENTES-DE-JOGO).

**Pacote.** Regenerar `missoes.txt` (sem apagar a cópia): `python3 ~/Documents/dev/dofus-codigo/dofus-retro-descompilado/ferramentas/servidor/gerar_missoes.py --saida ~/DofusDados/servidor/missoes.txt`. Enquanto não for regenerado, o servidor usa a dica do idioma, como antes.

## 10. As 14 masmorras sem guardião de lista (21/12/2026)

Wabbit, Castelo do Wa Wabbit, Ratos do Castelo de Amakna, Dreggon, Tynril, Otomai, Gruta Hesque, Goulet do Rasboul,
Kimbo, Koolich, Blop Real e as três de Nowel não têm registro `E` no `masmorras.txt`: a porta delas é uma conversa
própria do NPC (scripts Lua com respostas montadas por item, conjunto vestido ou casa e direção) ou uma casa do mapa
que pede chaves. As salas (`S`) já estavam no pacote; faltava a entrada.

1. **Regras de NPC** (`roteiros-masmorra.txt`, +84 linhas, gerador `gerar_entradas_masmorra.py`): 943, 942, 945, 946
   e 941 (a resposta da chave só com a chave; a entrada não a gasta; o guardião da sala do tesouro a gasta, dá os
   itens e leva de volta), 754 (casa 213, gasta a chave 7908), 1034 no 11891 (gasta 9254), 818 no 9638 (gasta 8476 e
   8477), 147 (capacete 969, capa 971 e cajado 970 vestidos: estado novo `wear:<modelo>`) e 795 (9946: 4613 livre,
   4614 com 9460, 4615 com 9459; e a conversa de 9468/9979).
2. **Casas** (`acoes-celula.txt`, +3 linhas): 822:356 leva a 1767:394 com 961, 962 e 963 (não gasta); 9788:110 e 125
   levam a 10098 com 8342 e 8343 (gasta as duas). Efeitos novos: `need:<modelo>` (sem o item a ação para) e
   `take:<modelo>:<n>` (sem a quantia a ação para).
3. **O servidor passa a ler `acoes-celula.txt`** (antes só um teste o lia): 86 das 1.003 casas não estavam em
   `saidas.txt` e nunca rodavam. A saída do mapa continua decidida antes da ação da casa.

**Desvios conscientes.** Otomai e Gruta Hesque mandam para 10360:364 no Lua (a masmorra de Incarnam, erro de cópia);
vale o destino da ação 15 do dump (11067:245 e 10814:436). O chaveiro fica fora. O guardião do Koolich também pede a
direção 5, que o servidor não guarda (§9).

**Testes.** `the_real_pack_opens_the_fourteen_dungeons_without_a_keeper_record` (pacote real: cada porta leva à
primeira sala), `a_door_with_keys_lets_in_only_who_holds_them_and_takes_them` e
`a_wear_rule_holds_only_for_an_item_the_character_wears`.
