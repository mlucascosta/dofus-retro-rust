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
- **P-M1.** Guardiões com pergunta de abertura (forma com abertura): a primeira pergunta e a passagem para a da masmorra
  vêm da tabela de diálogos do dump; não conferimos se o dump as tem.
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
- **P-M4.** O tempo de volta do grupo fixo de uma sala depois de vencido vem do dump; se o jogo reinicia o mapa quando
  todos saem, isso não está feito.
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
