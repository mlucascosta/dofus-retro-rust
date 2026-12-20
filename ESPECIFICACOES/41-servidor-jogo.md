# 41 — Servidor de jogo: primeira e segunda parte (S2), entrada no mapa (começo do S3) e andar (S4, primeira parte)

Crate `crates/game-server`: biblioteca com a máquina de estados por conexão e um binário que escuta só em
`127.0.0.1` (porta padrão 5555). Escrito a partir do protocolo que o nosso cliente já fala (`retro-protocol` e
`headless-client`).

Esta parte vai da escolha do personagem (`AS`, resposta `ASK`) até o personagem parado na célula dele, no mapa: o
cliente fica na tela de jogo. Criação e remoção de personagem (§3b) estão feitas nesta parte. Andar entra nesta parte
(§4c). Os demais sistemas ficam para as próximas voltas do S2.

## 1. O que faz

- Recebe o bilhete que o login entregou (`AT`) e aceita só se ele existir, for deste servidor e ainda não tiver sido
  usado. Recusa com `ATE` e fecha a conexão.
- Responde a versão regional (`AV`) e a lista de personagens da conta (`ALK`).
- Escolhe um personagem da conta (`AS<id>`): responde `ASK` com os dados do personagem. Escolha de personagem de outra
  conta responde `ASE`.
- Cria (`AA`) e apaga (`AD`) personagem da conta (§3b): responde a lista nova, ou `AAE` / `ADE` com o motivo.
- Entra no jogo com o personagem escolhido (`GC1`, `GI`): manda o mapa com data e chave e põe o personagem nele
  (§4b).
- Anda: confere o caminho no mapa e guarda a casa final quando o cliente termina (§4c).

Antes do bilhete aceito, nenhuma linha recebe resposta.

## 2. Bilhete compartilhado (crate `server-common`)

- O bilhete é um `TicketStore` em memória (`server-common::tickets`), o mesmo tipo que o login usa desde o S1.
- Quando login e jogo rodam no mesmo processo, os dois recebem o mesmo `SharedTickets` (`Arc<Mutex<TicketStore>>`,
  `server_common::new_shared_tickets()`): o login põe o bilhete, o jogo tira. Não há arquivo, rede nem banco entre eles.
- `take` tira o bilhete do mapa, então ele vale uma vez, mesmo que a conexão recusada depois.
- Escolhido por ser o mais simples que funciona: os dois servidores estão no mesmo processo nesta fase. Se virarem
  processos separados, o bilhete passa a ser um registro com validade e a troca vai para um canal (fase posterior).

Para rodar os dois juntos: `crates/server` (binário `server`), com `--store ARQUIVO` (obrigatório, spec 49), `--server`,
`--login-port` (450) e `--game-port` (5555). Para trazer os textos antigos para o banco, uma vez: `--import-text DIR`
(spec 49, §7). O `game-server` sozinho aceita a porta e `--store`, mas sem login nenhum a lista de bilhetes fica vazia e
todo bilhete é recusado.

## 3. Personagens

Os personagens ficam no banco embutido (`--store`, tabela `character`, spec 49). Só o `--import-text` lê o texto antigo
(`characters.txt`), uma linha por personagem:

`conta:nome:classe:sexo:nivel:cor1:cor2:cor3`, ou com o lugar no fim: `conta:nome:classe:sexo:nivel:cor1:cor2:cor3:mapa:casa`
(sem o lugar, vale `--start MAPA:CASA`; padrão `10295:300`). Linha com nove ou onze campos é recusada.

- Classe é o número da classe (`BreedId`). Sexo `0` ou `1`. Nível de 1 para cima. Cores em decimal, `-1` é sem cor.
- Nomes não repetem em nenhuma conta. Linhas vazias e as que começam com `#` são ignoradas no texto antigo.
- O id do personagem é o número dele no banco (spec 49, §3), que segue a posição na lista. Na importação, é o número da
  linha (a partir de 1).
- A aparência (figura) sai da classe e do sexo: classe vezes dez, mais um para a mulher (regra do próprio cliente, na
  tela de criação). Ver §3c.
- Equipamento e inventário vêm do banco (tabela `item`, spec 49), não do texto antigo (`inventarios.txt`).

### 3c. Aparência e ficha (volta 88)

- Figura: `classe * 10 + sexo` (classe 1 homem = 10, classe 2 mulher = 21). Vai em `ALK` (lista), em `ASK` (escolha)
  e no ator do mapa (`GM|+`, campo da figura com tamanho `^100`). Antes a figura era a classe, e o pacote não tem
  figura de número 1 a 9: o boneco não aparecia (volta 87).
- Cores: as três escolhidas na criação, nos três lugares acima.
- Ficha: depois do ator, `As` com vida, PA, PM e as características zeradas, para o cliente mostrar a barra e os
  pontos. Valores nossos, a conferir com o servidor real: vida 50, PA 6, PM 3, mesmos para as doze classes
  por enquanto (ainda não confirmados; o nível 1 e a ficha por classe ficam para a volta seguinte).
- ASK não tem campo de ficha no protocolo: a ficha vem só com `As` ao entrar no mapa.
- Prova visual (volta 88): cliente gráfico com `--script saida:25:434:675` criou a personagem Prova (classe 1, homem)
  e o quadro mostra o boneco com o nome e a barra de vida 50 no mapa 25. A caminhada até a saída não aconteceu nessa
  rodada (o cliente não mandou `GA`); ver o registro da volta 88.

### 3b. Criar e apagar (S2, segunda parte)

Criar (`AA<nome>|<classe>|<sexo>|<cor1>|<cor2>|<cor3>`, cores em decimal, `-1` sem cor):

- Recusas, na ordem: nome já usado em qualquer conta, sem diferença de maiúscula (`AAEa`); nome ou classe inválidos,
  ou conta sem nome (`AAEF`); conta com `MAX_PER_ACCOUNT` (5) personagens (`AAEf`). Sexo fora de 0 e 1 e cor que não
  é número não leem: também `AAEF`, para o cliente não ficar esperando.
- Nome: de 3 a 20 letras sem acento e hífens, no máximo seis hífens, sem três letras iguais seguidas e sem as palavras
  proibidas da lista do código. Classe de 1 a 12.
- Aceito: o personagem novo entra no banco (nível 1, sem lugar; começa no `--start`), numa transação que grava só a
  linha nova (spec 49, §6), e o servidor responde `AAK` seguido da lista (`ALK`).
- Recusado enquanto um personagem está escolhido nesta conexão (`AAEF`): a criação é da tela de lista, antes da
  escolha.

Apagar (`AD<id>|<resposta>`):

- Só personagem da própria conta. De nível 20 em diante a resposta secreta tem de ser igual à que a conta guarda no
  banco (formato 14, spec 49 §16; os espaços chegam como `%20`); conta sem resposta guardada recusa (`ADE`) o nível 20 ou mais. Id desconhecido, de outra conta, ou personagem
  escolhido nesta conexão: `ADE`.
- Aceito: o personagem sai do banco e os ids depois dele descem um (spec 49, §3). A mesma transação renumera
  `character`, `jobs` e `zaaps`, e os lugares e zaaps guardados na memória descem junto. Responde a lista (`ALK`); não
  há mensagem de confirmação própria.
- Falta: saber se o personagem está ligado em outra conexão (o servidor ainda não tem registro de conexões); hoje
  apagar um personagem ligado em outra conexão é aceito.

## 4. Sequência

| # | Cliente manda | Servidor responde | Observação |
|---|---|---|---|
| 1 | (conexão) | `HG` | |
| 2 | `AT<bilhete>` | `ATK0` ou `ATE` (e fecha) | bilhete inválido, usado, de outro servidor ou segundo bilhete na mesma conexão |
| 3 | `AV` | `AV0` | versão regional fixa |
| 4 | `AL` | `ALK0\|<n>\|<personagem>...` | só os personagens da conta do bilhete |
| 5 | `AS<id>` | `ASK...` ou `ASE` | `ASE` se o id não for da conta |
| 6 | `AA<nome>\|...` | `AAK` e `ALK` (lista nova), ou `AAE` com o motivo | §3b |
| 6b | `AD<id>\|<resposta>` | `ALK` (lista nova), ou `ADE` | §3b |
| 7 | `GC1` | `GCK|1|<nome>` e `GDM|<mapa>|<data>|<chave>` | só depois de `ASK`; mapa fora do pacote: nada |
| 8 | `GI` | `GM|+<personagem>` (com os atores do mapa, §4d) e `GDK` | o próprio personagem na casa dele, depois os que já estão no mapa |
| 9 | `GA001<caminho>` | `GA<ação>;1;<id>;<caminho>` ou `GA;0` | só depois de entrar; §4c |
| 10 | `GKK<ação>` | nada | fecha o andar pendente com a mesma ação; a casa final vira a do personagem |
| 11 | qualquer outra linha depois de entrar | nada | lida e ignorada; a conexão continua aberta |

### 4b. Entrada no mapa (S3, começo)

- O cliente manda `GC1` logo depois do `ASK` (é o que a tela de jogo faz). `GCK` vem com o estado `1` e o nome.
- `GDM` leva o número do mapa, a data e a chave. O cliente acha o mapa no pacote pelo número e pela data (no pacote
  que ele lê já decifrado, a chave não é usada).
- De onde o servidor tira a data e a chave:
  - **Data**: do nome do arquivo `mapas/<mapa>_<data>.txt` do pacote (`--pack DIR`). Só isso: o pacote não tem chave.
  - **Chave**: `--map-keys ARQUIVO`, uma linha `mapa:chave` (hexadecimal), fora do repositório. Sem ela a chave vai
    vazia. As chaves reais são do servidor de origem e não entram no repositório.
  - Sem `--pack`, nenhum mapa é mandado: `GC1` não recebe `GDM`. Com `--pack`, o mapa inicial (`--start`) precisa
    estar no pacote, senão o servidor não sobe.
- `GI` põe o personagem como ator (`GM|+...`), na célula do lugar dele, e depois `GDK`. Os outros jogadores do mapa
  entram na mesma lista (§4d). Nenhuma saída de mapa, nenhum objeto, nenhum monstro: ainda não.

Linhas desconhecidas ou fora de ordem não têm resposta. Dois minutos sem dado derrubam a conexão. Ainda não há
limite de tamanho de linha: fica para quando houver conexão de fora do teste.

### 4c. Andar (S4, primeira parte)

- O cliente manda `GA001<caminho>`: as casas do caminho com a direção de cada trecho, codificadas por `retro-protocol`
  (`MovePath`). Não há código novo de codificação.
- A conferência é `retro_game::pathfinding::check` (o mesmo critério da spec 12, do lado do servidor),
  no grid do mapa: cada trecho é reto e anda por casas andáveis, até 64 casas. Sem saídas e sem outros atores nesta
  parte, então a lista de casas que param fica vazia.
- Caminho inteiro aceito: `GA<ação>;1;<id>;<caminho>`. O caminho da resposta começa na casa de saída, com direção 0 (como o jogo escreve). Caminho que para no meio (casa não andável no trecho) responde só o trecho andado.
- Recusado com `GA;0`: casa final não andável, trecho que não chega à casa em linha reta, nada andável no começo, ou
  outro andar ainda pendente.
- `GKK<ação>` só fecha o andar pendente com o mesmo número; outro número não move nada. A casa final vira a casa da
  sessão e a casa guardada do personagem.
- Casa guardada: `Places` (no `Shared`, por personagem). Uma conexão nova, com o mesmo personagem, entra na última casa
  (`GC1`/`GI`). Cada `GKK` que muda a casa grava a casa no banco (spec 49, §2: a transação da ação, na linha de
  `character`), feita sob a mesma trava da casa. Sem `--store` (personagens só em memória, como nos testes) nada é
  gravado. Erro de escrita sai no stderr e não derruba a conexão.
  Teste: `saved_places_go_to_the_store_and_the_other_characters_stay` (`characters.rs`).
- Grid: lido do arquivo do pacote do mapa em `GC1`, a cada conexão. Mapa sem arquivo legível: nada anda (`GA;0`).
- Falta: ações de célula (S4 segunda parte; a troca de mapa pelas saídas está em §4e); a sonda de passo comparada com o servidor real. Os outros jogadores do mapa já veem o andar (§4d).

### 4d. Outros jogadores no mapa (volta 84)

- Registro de conexões (`Presence`, `crates/game-server/src/presence.rs`, no `Shared`, com trava como a dos
  personagens): uma entrada por conexão aberta, com a caixa por onde as outras conexões lhe mandam mensagens e, se
  estiver no jogo, o personagem e o ator dele (com a casa e a direção do último andar). Abre ao conectar, fecha ao
  cair a conexão.
- Entrar (`GI`): a resposta leva numa só lista `GM|` o próprio ator e os atores que já estão no mapa (por id); os
  outros do mapa recebem `GM|+<ator do novo>`.
- Andar (`GA001` aceito): a mesma `GA<ação>;1;<id>;<caminho>` que vai a quem andou vai aos outros do mapa, com o mesmo
  número de ação. No `GKK`, a casa guardada no registro é trocada, para quem entrar depois.
- Sair (conexão fechada): os outros do mapa recebem `GM|-<id>`. Troca de mapa ainda não existe (não há saídas); quando
  houver (§4e), a conexão sai do mapa antigo (mesma mensagem) e entra no novo como no `GI`.
- Apagar (`AD`): personagem que está no jogo em alguma conexão aberta é recusado com `ADE`, inclusive de outra conexão
  da mesma conta. "No jogo" quer dizer depois do `GI`; só ter escolhido (`AS`) não conta.
- Conexão sem caixa (sessão de teste, `Session::new`) não ouve nem fala com ninguém. A conexão do TCP escreve o que
  recebe da caixa entre duas leituras (espera de 50 ms), e segue caindo após 120 s sem nada do cliente.
- Testes: unidade em `presence.rs` (entrar vê e é visto; outro mapa não ouve; fechar avisa o mapa; andar chega só
  aos do mapa; quem entra depois vê a última casa; trocar de mapa sai do antigo e entra no novo); integração em
  `crates/server/tests/presence.rs` (§5c).

### 4e. Saídas de mapa (volta 85)

- **Como o cliente pede a troca** (lido no cliente em Rust, `crates/headless-client`, e no protocolo): anda com `GA001`,
  recebe `GA` com o caminho, avisa `GKK` ao acabar o passo e espera `GDM`. Com `GDM` do mapa novo, pede o conteúdo
  (`GI`) e espera `GDK`. Não há mensagem própria de "saída": a troca é o `GDM` depois do `GKK`.
- **Onde estão as saídas**: o pacote não traz saídas. O arquivo de mapa (`mapas/<mapa>_<data>.txt`) só tem as
  variáveis `id`, `width`, `height`, `ambianceId`, `bOutdoor`, `backgroundNum`, `capabilities`, `musicId` e `mapData`
  (a grade cifrada); nenhum vizinho, nenhuma coordenada do mapa e nenhuma casa de gatilho. Por isso as saídas vêm de
  `--exits FILE`, fora do repositório, com o formato abaixo. O mesmo vale para os vizinhos (cima, baixo, esquerda,
  direita): o arquivo diz o lado, porque o pacote não tem coordenadas para calcular.
- **Formato do arquivo de saídas** (`maps::parse_exits`): uma saída por linha,
  `mapa:casa>mapa:casa-de-chegada [top|bottom|left|right]`. A primeira dupla é a casa de saída no mapa de origem; a
  segunda, o mapa de destino e a casa em que o personagem chega. O lado é opcional e diz para que lado do mapa de
  origem a saída fica. Linhas vazias e `#` são ignoradas. Duas saídas na mesma casa, casa negativa ou lado desconhecido
  são recusados com o número da linha. Com `--pack`, toda saída tem origem e destino no pacote (`MapIndex::with_exits`):
  mapa fora do pacote é recusado na carga, como o critério da S3 pede. Sem `--pack`, `--exits` é recusado.
- **Como o jogo faz**:  a saída é uma casa do mapa com ação de fim de
  movimento, definida no script de cada mapa; ao chegar nela, o script manda o personagem para outro mapa e casa
  (`teleport`), e o cliente recebe o `GDM` do mapa novo. Nosso servidor não roda scripts: a tabela vem de fora.
- **Troca** (`GKK` de um passo que termina em saída, `session/movement.rs`, `change_map`): o personagem sai do mapa antigo
  (quem está nele recebe `GM|-`), a casa e o mapa dele passam para a chegada (na memória e no banco,
  como em §4c) e a resposta é o `GDM` do mapa novo, com a data e a chave dele. Ainda não entra no mapa novo: quando o
  cliente pede `GI`, a conexão entra no mapa novo (`GM|+` aos de lá, como em §4d) e chega o `GDK`. Caminho que para
  antes da saída não troca. Uma conexão nova do personagem começa na casa de chegada do mapa novo.
- **Limites**: a casa de chegada não é conferida contra a grade do mapa de destino (só a casa de saída o é, pelo
  passo); o mapa de destino sem arquivo legível responde `GDM` mas não deixa andar (`GA;0`). Nada de transição por
  cena, de mapa sem saída para outro mapa, nem de gatilho que não seja casa de borda: quando houver, entram aqui.
- **Testes**: unidade em `maps.rs` (formato das saídas, linhas recusadas, saída só para mapa do pacote, vizinhos) e em
  `session/` (`walk_onto_an_exit_answers_the_new_map_and_the_arrival_cell_is_kept`); integração em
  `crates/server/tests/exits.rs` (§5d). Os mapas são sintéticos (`retro_game::synthetic`), e o arquivo de saídas do
  teste é escrito a partir das saídas deles.

### 4f. Chat: mapa e privado (volta 91)

- **Como o cliente fala** (`retro-protocol`, `ClientMessage::Speak` e `Whisper`): `BM*|<texto>|` é o canal do mapa;
  `BM<nome>|<texto>|` é mensagem privada para o personagem com esse nome (nome de dois caracteres ou mais; nome de um
  caractere é lido como canal, não como privado). Os outros canais estão em "Chat completo" abaixo.
- **Mapa**: quem está no mapa recebe a linha `cMK` com canal vazio, nome e id de quem falou, e o texto. Quem falou
  recebe a própria linha de volta (é a resposta da mensagem); os outros do mapa recebem pelo registro de conexões
  (§4d). Quem está em outro mapa não recebe nada.
- **Privado**: o destinatário tem de estar no jogo em alguma conexão aberta, em qualquer mapa. Ele recebe `cMKF` com o
  nome e o id de quem escreveu; quem escreveu recebe `cMKT` com o nome do destinatário (o eco). Sem personagem ligado
  com esse nome, quem escreveu recebe `cMEf<nome>`. Nome sem diferença de maiúscula.
- **Conferido** com o comportamento do jogo: o canal `*` é o do
  mapa; o privado usa `cMKT`/`cMKF` e a recusa `cMEf`; o mapa manda a linha a todos do mapa, quem falou incluído. Não
  foi rodado contra o servidor real.
- **Regras nossas**:
  - texto vazio ou só de espaços não é dito e não tem resposta;
  - texto com mais de 200 caracteres é cortado nos primeiros 200 (não é recusado).
- **Chat completo (S5b, 18/12)**: o estado e os números ficam em `crate::chat` (canais de cada personagem, esperas, silêncio,
  ausente e invisível); os tratadores em `session/chat.rs`. Ordem das checagens em `BM<canal>|<texto>|`: silêncio da conta
  (`Im117;<conta>~<minutos>`) e do mapa (aviso; quem é da equipe fala), `<` e `>` saem do texto, texto vazio não fala, linha de
  ponto (comandos de jogador, spec 51) não conta como fala, espera do canal, o canal está ligado, condições, alcance.
  - **Os 9 canais** e o alcance: `*` mapa (na luta, a todos da luta); `#` equipe (só na luta, aos lutadores); `$` grupo (§4w);
    `%` guilda (membros no jogo); `!` alinhamento (mesmo alinhamento, precisa de alinhamento e sem desonra, `Im183`);
    `?` recrutamento e `:` comércio (todos no jogo, nível 6 ou mais, senão aviso e `BN`); `^` Incarnam (quem está nos mapas
    da área 45, sem ligar nem desligar); `@` administração (só quem tem grupo de administração, só eles ouvem).
  - **Esperas** por personagem e canal: mapa 500 ms (`M10`); Incarnam e alinhamento 30 s; recrutamento 40 s; comércio 50 s
    (quem é da equipe não espera em comércio e recrutamento). O aviso é `Im0115;<segundos que faltam, inteiros, mais 1>`.
  - **Canais ligados**: ao entrar o servidor manda `cC+<canais>^` (e `@` à equipe), depois das profissões e antes da guilda;
    padrão `i*#$p%?!:`. `cC+<c>` liga (sem resposta se já estava ligado) e `cC-<c>` desliga; a resposta repete a mudança.
  - **Privado** (`BM<nome>|`): sem personagem no jogo, ou invisível para quem não é da equipe: `cMEf`; ausente, inimigo da conta, ou
    invisível para quem não é amigo: `Im114;<nome>`; conta do destinatário em silêncio: a mensagem vai e quem escreveu recebe
    `Im0168;<nome>~<minutos>`. Conta em silêncio não fala em canal nenhum nem no privado.
  - **Estados** `BYA` e `BYI` alternam ausente e invisível (`Im037`/`Im038`, `Im050`/`Im051`); `BD` responde `BD<ano>|<mês de 0 a
    11>|<dia>` e `BT<ms + 1 h>`; `BW<nome>` responde `BWK<apelido>|1|<nome>|<área>` (área só para si mesmo e para amigos,
    senão -1; nome sem personagem: `PIEn<nome>`); `BS<n>` mostra o sorriso `n` ao mapa ou à luta (`cS<id>|<n>`).
  - **Console**: `MUTE <nome> <minutos>`, `UNMUTE <nome>` e `MUTEMAP` (alterna o silêncio do mapa de quem usa).
  - **Standins** (sem dado no pacote): a área 45 é a faixa de mapas 10250 a 10370; alinhamento e desonra valem 0 até o S17;
    plano de assinatura, prisão e mapa sem canal não existem; o jogo tem uma checagem de texto repetido que nunca dispara
    (a variável é local), então não a copiamos; os canais não são gravados na ficha.
- **Fora desta volta** (anotado, a fazer): palavras proibidas; tradução de idioma de item; gravar os canais.
- **Testes**: unidade em `presence.rs` (achar pelo nome sem maiúscula; privado chega só ao destinatário); integração
  em `crates/server/tests/chat.rs` (Arco e Brisa no mapa sintético 1, Caio no mapa 2: fala no mapa chega a Brisa e
  não a Caio, o próprio recebe a linha; texto vazio não é dito, texto de 250 vira 200; privado chega só a Brisa com
  `cMKF`, o eco é `cMKT`; nome sem personagem ligado recebe `cMEf`). Os mapas e o pacote são sintéticos.

### 4g. NPCs no mapa (volta 92)

Tabela de `--npcs FILE` (no `server` e no `game-server`), fora do repositório. O gerador fora do repositório grava uma linha por
NPC posto num mapa: `mapa:casa:direção:modelo:figura:tamanho:sexo:cor1:cor2:cor3:acessórios:extraClip`. Cor em
hexadecimal (`-1` = sem cor); acessório em hexadecimal, separado por vírgula (vazio = nenhum); `extraClip` `-1` = nenhum.
Linha que não lê (campos, número, direção fora de 0 a 7, sexo que não é 0 ou 1, cor ou acessório que não é hexadecimal)
é recusada com o número dela. Na carga, as linhas de mapa fora do pacote saem e são contadas.

Ao entrar no mapa (`GI`), a resposta é `GM` com o próprio personagem, depois os outros jogadores do mapa e depois os NPCs
do mapa, todos como entradas (`ActorChange::Enter`). Cada NPC é um ator de tipo -4 com id negativo (`-1`, `-2`, ... pela
ordem da tabela naquele mapa, como no Retro), figura `figura^tamanho`, sexo, três cores, acessórios e clipe extra, na
ordem de campos do protocolo. A coluna `isMovable` do dump não entra: todo NPC fica parado. Mapa sem NPC recebe só os
jogadores; NPC não responde a nada do cliente (diálogo é S14).

Testes: `crates/game-server/src/npcs.rs` (tabela inventada: ids negativos por mapa, mapa sem NPC, linhas ruins recusadas,
mapa fora do pacote sai) e `session/` (`the_npcs_of_the_map_come_after_the_character_as_actors`). Prova com o pacote
real e o cliente sem janela (volta 92, registro da volta): num mapa de início com seis NPCs, o cliente desenha as seis
figuras; sem `--npcs`, o mesmo mapa vem sem elas. Posição de cada NPC na tela não conferida pelo quadro.

### 4h. Diálogos com NPCs (volta 94)

Tabela de `--dialogs FILE` (no `server` e no `game-server`), fora do repositório. O gerador fora do repositório a grava como
`dialogos.txt` a partir do dump, só com números: a pergunta, as respostas e os parâmetros. O texto fica no pacote do
cliente. Três tipos de linha: `N<modelo>:<pergunta>` (pergunta inicial do modelo de NPC, que é o nome do ator no mapa);
`Q<pergunta>:<parâmetros>:<respostas>` (respostas separadas por `;`; vazio = só se pode sair); `R<resposta>:<ação>`, com
`P<pergunta>` (mostra outra pergunta), `F` (fecha) ou `X` (ação complexa: fecha, ainda não feita). Resposta sem linha
fecha. Linha que não lê é recusada com o número dela.

Fluxo, pelas mensagens já existentes do protocolo. `DC<ator>` abre o diálogo: resposta `DCK<ator>` e a pergunta inicial
(`DQ`). Ator que não está no mapa do personagem, modelo sem pergunta na tabela ou diálogo já aberto recebe `DCE`.
`DR<pergunta>|<resposta>`: se a pergunta é a que está na tela, a resposta é oferecida por ela e a ação é `P`, o servidor
mostra a próxima `DQ`; qualquer outro caso recebe `DV` e o diálogo fecha. `DV` vindo do cliente encerra o diálogo sem
resposta do servidor. Ficam fora, anotados: ações complexas (dar item, teleporte, avançar missão) e NPC que anda. As condições `cond` e
`ifFalse` das perguntas estão no parágrafo seguinte. O livro em si (estado, `QL` e `QS`)
está na §26. A volta qst-5 começa a missão por `M<missão>` (§26). A volta qst-11 avança a etapa por `A<missão>` (§26).

**Condição da pergunta.** A linha `Q` pode terminar em `:<ifFalse>:<condição>`. Sem esses dois campos, a pergunta vale
para todo personagem, como antes. Os dois vêm juntos: um só recusa a linha com o número dela. `ifFalse` é o número de
outra pergunta, ou vazio (o campo fica: `Q9500::::PG=8`). `condição` é o texto da spec 48 §3 e pode ter `:`; vazia sempre vale. Ao abrir o diálogo
(`DC`) e ao mostrar a pergunta de uma resposta (`P`), o servidor mostra esta pergunta quando a condição vale para o
personagem. Quando não vale, mostra a `ifFalse`, e segue assim. A pergunta que fica na tela é essa, e é a que o `DR`
responde. Sem `ifFalse`, ou quando a cadeia repete, o `DC` recebe `DCE` e a resposta recebe `DV`. Uma pergunta que a
tabela não tem continua igual (o porteiro da masmorra). O teste de sessão usa números inventados: a primeira pede
`PG=1` e senão a que pede `PG=8`, e senão a comum. A classe 8 vê a do `PG=8`. Outra classe vê a comum; a resposta dela
que pede uma pergunta `PG=8` mostra a pergunta seguinte dessa. Uma pergunta `PG=8` sem outra é recusada para essa classe.

Gerador (volta 94, a partir do dump): 618 modelos com pergunta inicial, 964 perguntas, 472 respostas que abrem outra
pergunta, 27 respostas sem ação (fecham), 363 ações complexas (fecham), 145 modelos sem pergunta válida e 10 perguntas
com parâmetro de texto (parâmetros ficam de fora). O tipo 1 da ação, com pergunta de destino, foi lido pela forma das
linhas do dump; não foi confrontado com o comportamento do jogo (pendente).

Testes: `crates/game-server/src/dialogs.rs` (tabela inventada: leitura, resposta sem linha, modelo cuja pergunta não
está na tabela, linhas ruins) e `session/dialog.rs` (`dialog_opens_on_the_first_question_and_answers_lead_to_the_next_ones`,
`answer_that_closes_is_complex_or_is_not_offered_ends_the_dialog`,
`npc_without_dialog_unknown_npc_or_a_dialog_already_open_is_refused`). Prova com o pacote real (volta 94): servidor nas
portas de teste com `--npcs` e `--dialogs`, personagem começando em Incarnam (10294), cliente sem janela com o roteiro do
tutorial: cinco saídas, depois `DC-2` no NPC 843 (`DCK-2`, `DQ3540|3135;3124`), resposta, segunda pergunta
(`DQ3557|3120`) e `DV`. O quadro `0031-game-mapa10295-pergunta3540.png` mostra a caixa do diálogo com o texto da
pergunta e as duas respostas. Não conferido: posição e fonte da caixa contra o jogo oficial.

### 4h2. Roteiros de NPC (volta T058)

Nas missões de Incarnam a fala de um NPC não sai da tabela de perguntas e respostas (§4h) e sim de um roteiro pequeno por NPC, lido de `roteiros-npc.txt` (`--scripts FILE`, formato na spec 46 §27). O arquivo é opcional: sem ele, ou sem regras para o modelo do NPC, vale a tabela de §4h, sem mudança.

- **Regras em ordem, a primeira que casa decide.** Cada regra tem um estado de missão, uma resposta e passos. Casa quando o estado (ou todos os estados juntos) vale para o personagem e a resposta clicada é a da regra (ou a regra aceita qualquer). A resposta 0 é a conversa recém-aberta (`DC`); as outras vêm de `DR<pergunta>|<resposta>`.
- **Estados.** `avail:Q`: o servidor começaria a missão agora (`QuestBooks::available`): o catálogo a conhece, ela tem primeira etapa, o personagem não a tem em andamento nem concluída e a missão que ela exige (`requires`), se houver, está concluída. `open:Q`: em andamento. `done:Q`: concluída. `-`: qualquer.
- **Passos.** `ask`: mostra a pergunta com a lista de respostas dada (pode ser vazia, e então o diálogo fica sem botões) e para; só essas respostas são aceitas, qualquer outra encerra o diálogo (`DV`). `quest`: começa a missão como a ação `M` (`Im054`). `bring`: tenta entregar a este NPC os objetivos de trazer item da etapa atual da missão, pelo mesmo código da entrega ao abrir o diálogo (`Im022`, objetivo marcado, recompensa e `Im056` se for a última etapa); dá certo quando, depois da tentativa, nenhum objetivo de entrega da missão neste NPC fica aberto, e falha quando não havia objetivo aberto ou faltou item (nada é tirado). Os passos depois de `else` rodam só quando um `bring` ou `take` falhou. `end`: encerra o diálogo. Acabar os passos sem `ask` também encerra.
- **Condições extras (T061).** Uma regra pode juntar várias condições por `+`, cada uma com `!` opcional na frente; todas precisam valer. `todo:Q:O`: a missão está em andamento e o objetivo `O` está na etapa atual e ainda aberto (`QuestBooks::objective_is`). `has:Q:O`: em andamento e o objetivo está na etapa atual e já feito. `step:Q:E`: em andamento e a etapa atual é `E`. `breed:C`: o personagem é da classe `C`. Ao abrir a conversa a regra é escolhida antes de marcar o objetivo de falar com o NPC, para que `todo` ainda veja aberto o objetivo de falar na primeira visita.
- **Passos extras (T061).** `obj:Q:O` completa o objetivo `O` da etapa atual de qualquer tipo (`QuestBooks::complete`): marca, devolve a recompensa da etapa quando ela fecha (pelos mesmos avisos `Im055`, `Im056` e pagamento), conclui a missão na última etapa e passa a missão à etapa seguinte nas outras; não faz nada se o objetivo não está aberto. `take:M:N` tira exatamente `N` do modelo `M` da bolsa (`Im022`); com menos, ou modelo sem linha na tabela de itens, nada sai e a execução segue depois do `else`. `xp:N` dá `N` pontos de experiência como a recompensa de etapa (`Im08`, níveis, ficha). `tp:M:C` encerra o diálogo (`DV`) e muda o personagem de mapa como a resposta de teletransporte (§4h; nada se move em luta, mapa desconhecido ou célula fora da grade) e para a execução. Classe por tabela fica para depois.
- **Primitivas da volta T062.** `item:M` (estado): a bolsa tem ao menos um item do modelo `M`; com `!` serve de trava para dar o item uma vez só. `give:M:N`: põe `N` do modelo `M` na bolsa, com os mesmos pacotes da recompensa de etapa (`OAKO`, `Ow`, `Im021`); modelo sem linha na tabela de itens, ou quantidade zero, não dá nada. `compass:X:Y`: envia `IC<X>|<Y>` (bússola do cliente apontando para essas coordenadas do mundo, sem mudar nada no servidor); a posição de um mapa não existe no servidor, então o roteiro já traz as coordenadas. `fight:M:G`: encerra o diálogo (`DV`) e começa uma luta de colocação contra um monstro `M` de grau `G` (a ficha vem de `monstros-fichas.txt`; sem ficha, grau sem linha, personagem já em luta ou sem lugar: só o `DV`), com a casa do monstro a mais distante do personagem entre as casas de colocação do mapa; a resposta é a entrada (`GJK`), as casas (`GP`) e as posições (`GIC`) como ao encontrar um grupo, e a execução para. Nenhum grupo sai do mapa e nenhum volta se a luta for perdida (`Fight::scripted`); a vitória, porém, conta para objetivos de vencer o monstro (`QuestBooks::defeat`) e para as almas do bichinho, e não leva à sala seguinte de masmorra. `ask:Q:R,...:name`: a pergunta sai com o nome do personagem como parâmetro (`DQ<Q>;<nome>|<respostas>`); `ask:Q::name` fica sem respostas. Testes: `a_script_gives_an_item_once_points_the_compass_and_asks_with_the_name` e `a_script_fight_step_ends_the_dialog_starts_the_fight_and_a_win_marks_the_defeat_objective`.
- **Ao abrir.** Se nenhuma regra casa com a resposta 0, o diálogo abre pela tabela de §4h. Marcar "falar com este NPC" (objetivo de conversa) continua como antes. A entrega automática de itens ao abrir a conversa, própria da tabela, não roda para NPC com roteiro: só o passo `bring` entrega.
- **Avisos.** `Im055`, `Im056` e a recompensa saem junto da resposta, antes do `DV` quando o diálogo acaba e depois da pergunta quando ela é mostrada.
- **Teste.** `an_npc_script_completes_objectives_takes_items_and_gives_experience` e `a_script_teleport_step_ends_the_dialog_and_moves_the_character` (T061); `an_npc_script_drives_quest_185_through_its_four_states`, em `crates/game-server/src/session/quests.rs` (NPC 870, missão 185: oferta 3718 com 3258 e 3257; 3258 começa a 185; sem itens 3720; com itens 3719 e a missão conclui; concluída 3721). Leitor: `scripts::Scripts::parse`, com testes próprios.

### 4i. Grupos de monstros no mapa (volta 95)

Tabelas de `--monsters DIR` (no `server` e no `game-server`), fora do repositório: `monstros.txt` e `grupos-mapas.txt`,
geradas pelo gerador fora do repositório. Em `monstros.txt`, uma linha por monstro e grau:
`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível`. Em `grupos-mapas.txt`, uma linha por mapa:
`mapa:grupos:tamanhoMínimo:tamanhoFixo:tamanhoMáximo:monstro,grau|monstro,grau`. Campos vazios, texto no lugar de número,
grau fora de 1 a 12, nível menor que 1, candidato sem linha em `monstros.txt` ou lista vazia: a linha é recusada com o
número dela. Mapa fora do pacote sai, como nos NPCs.

O segundo número da lista do mapa no dump é o nível do monstro, não o grau: o gerador troca cada par pelo grau de mesmo
nível do monstro (par sem grau de mesmo nível fica de fora e é contado). Tamanho fixo 100, porque o dump não tem tamanho.

Sorteio do grupo (regra nossa): na carga, cada mapa com candidatos e grade em
memória recebe um grupo só. A semente é fixa por mapa (o número do mapa com uma constante), sem relógio, então a mesma
tabela dá sempre o mesmo grupo. Com ela: de 1 a 3 monstros, cada um sorteado da lista do mapa; uma casa andável
sorteada entre as casas da grade (fora da borda, sem saída e sem NPC); uma direção sorteada entre as oito. A casa sai
com o estado de movimento da grade (1 ou mais).

Ao entrar no mapa (`GI`), depois dos NPCs, o grupo vai como ator de tipo -3, id `-1000` (negativo e abaixo dos NPCs, que
começam em `-1`), lista de monstros, figuras `figura^tamanho`, graus e cores, na ordem de campos do protocolo. Um
mapa com mais de 999 NPCs não recebe grupo. Não há luta: clicar no grupo é ignorado.

Testes: `crates/game-server/src/monsters.rs` (tabela inventada: um grupo por mapa, de 1 a 3 monstros em casa andável,
mesmo grupo a cada carga, campos do ator, mapa sem monstro, mapa sem grade, linhas ruins recusadas com o número).
Prova com o pacote real (volta 95, registro da volta): mapa 25, casa de início 433; o grupo sai no servidor, mas o
quadro lido não mostra a figura dele na tela (ver registro).

### 4j. Luta contra um grupo: início e posicionamento (volta 99)

Como o jogo começa uma luta contra um grupo de monstros, com palavras próprias:
quando o andar do personagem termina e um grupo do mapa está ao alcance de atração, a luta é criada; o grupo sai do
mapa (`GM|-` para todos), o personagem também sai para os outros, e ele recebe a entrada na luta, as casas de
posicionamento dos dois times, as posições dos lutadores e a fase de posicionamento. Só quando o personagem fica
pronto a luta começa (`GS`), com a ordem dos turnos e o primeiro turno.

Nosso, no servidor em Rust (`crates/game-server/src/fight/`, `session/`, `presence.rs`):

- **Gatilho**: o andar termina numa casa dentro do alcance de agressão de um grupo do mapa; o primeiro grupo na ordem dos
  ids que alcança a casa luta (alcance zero é só a casa do grupo). Um andar que termina numa saída não luta: troca de mapa,
  como antes. O alcance e a parada no meio do caminho estão no §27.
- **Saída do grupo**: `GM|-` do grupo (`-1000`) para os outros do mapa e para o próprio personagem, pela resposta; o
  grupo não volta a aparecer nesse mapa (sem reaparecimento ainda; a luta não termina aqui). O personagem sai do mapa
  para os outros (`GM|-` dele) e não recebe mais o grupo quando entra no mapa (`GI`).
- **Mensagens de entrada**: `GJK2|1|0|0|45000|4` (fase de posicionamento, botão de cancelar, sem duelo, sem
  espectador, 45 s, luta contra monstros); `GP` com as casas dos dois times e o time do personagem (0); `GIC` com a
  casa de cada lutador (o personagem e os monstros).
- **Casas de posicionamento (nossas)**: o pacote não traz casas de luta. Time 0: a casa do personagem e as 6 casas
  livres mais perto dela. Time 1: as 7 casas livres mais perto da casa do grupo, sem repetir as do time 0. Casa livre:
  ativa, andável, fora da borda, sem saída e sem PNJ. Sem sorteio: a casa é a mesma em toda volta.
- **Lutadores (nossos)**: o personagem com 50 de vida, 6 PA e 3 PM; cada monstro com 20 de vida mais 10 por nível do
  grau, 6 PA e 3 PM (a tabela `monstros.txt` não traz vida, PA nem PM). Monstros com ids negativos a partir de `-2000`.
  A tabela do grupo traz o monstro, o grau e o nível (`Monsters::members`).
- **Posicionamento**: `Gp<casa>` só na fase de posicionamento, numa casa do time do personagem e livre; qualquer outra
  coisa não tem resposta. Responde `GIC` com a nova casa.
- **Pronto**: `GR1` marca o personagem como pronto e, nessa mesma volta, começa a luta: `GR1<id>`, `GIC`, `GS`, a ordem
  dos turnos (`GTL`, o personagem primeiro, depois os monstros pela ordem do grupo), o estado dos lutadores (`GTM`,
  vida, PA, PM e casa) e o começo do primeiro turno (`GTS`, 30 s, nosso). `GR0` antes do início só desmarca. Depois do
  início, nada responde a `GR`, `Gp` nem `GA` (andar é recusado com `GA;0`).
- **Fora desta volta**: turnos, feitiços, passar o turno, morte, fim (`GE`), ganhos e reaparecimento do grupo; a
  luta fica aberta no servidor até lá.

Testes: `fight/` (casas, vida dos monstros, sem grupo ou sem casa, troca de casa, pronto uma vez só) e
`session/` (`walking_onto_the_group_starts_the_fight_and_the_others_stop_seeing_the_group`: o outro jogador do mapa
recebe a saída do personagem e do grupo; quem entra depois não vê o grupo; andar e casa de monstro recusados na luta;
`GR1` com `GTL` e `GTS`). Teste de sockets e prova com o pacote real: não feitos nesta volta.

- **Documentos e placas (volta T171).** Na referência as placas do mapa 7460 (e a do zaap de Astrub, mapa 7411, casa 230) são objetos interativos de gráfico 1531, 1985, 1986 ou 1988, que não têm perícia (perícia 0): ao terminar uma caminhada sobre a casa do objeto, o servidor abre o documento da placa (`map.onObjectUse` do script do mapa, `openDocument(id, data)`). O cliente recebe `dCK<documento>_<data>`; o link do documento manda `GA034<missão>`, e o servidor só começa a missão se o documento aberto a lista (`startFromDocHref` de cada missão dos procurados) e se ela está disponível (nível mínimo, sem mensagem abaixo dele); começar manda `Im054;<missão>`. O link fecha a leitura (a referência põe a ação de troca em nulo); `dV` do cliente fecha o documento e é respondido com `dV` (a referência, por um teste invertido, deixa a leitura aberta depois do `dV`; aqui ela termina). `documentos.txt` (spec 46 §29, gerado dos scripts por `gerar_tabelas_servidor.py`: 14 placas, 11 missões) vai para `MapIndex::documents`; as placas valem só se a casa é interativa de um dos cinco gráficos. Pacotes: servidor `dCK<id>_<data>` e `dV` (`ServerMessage::DocumentOpen`, `DocumentClosed`), cliente `GA034<missão>` e `dV` (`ClientMessage::DocumentQuest`, `DocumentClose`). O quadro do 606 deixou de ter a regra escrita à mão que começava a missão pela resposta: as missões 34, 30 e 118 do teste de socket leem a placa. Testes: `a_walk_ending_on_a_sign_opens_its_document_and_the_link_starts_the_quest` e companheiros (sessão), `character_reads_the_wanted_signs_of_the_real_map_7460_over_sockets` (mapa real) e as três de procurados. Continua substituto: o texto do documento é do cliente (pacote `documentos/`); as placas do mapa 7460 sem missão (a do documento 65, e o aviso, 71) só abrem o documento; a leitura não é recusada por estar a caminho de um diálogo ou de um comércio além do que o servidor já tinha (ocupado: luta, diálogo, loja, bancada).
- **Casas de colocação do mapa (T170).** O servidor de referência põe cada time nas casas `positions` do mapa (duas listas, uma por time; o grupo tem no máximo 8, o `mobGroupsMaxSize` mais alto dos scripts). `posicoes-luta.txt` (`mapa:casas-do-time-0:casas-do-time-1`, 9008 mapas, gerado do script de cada mapa e, na falta dele, da coluna `places` do dump) vai para `MapIndex::fight_places`; `Fight::new_on` põe o personagem na casa do time 0 mais próxima de onde parou e o grupo nas casas do time 1, na ordem. Mapa sem linha (e a luta contra o coletor) segue a regra nossa: as casas mais próximas, com no máximo 8 para o grupo. Testes: `the_cells_of_the_map_place_both_teams_when_it_has_them` e `fights_use_the_placement_cells_of_the_real_map`.
- **Mapas reais nos testes de Astrub (T180).** As missões de Astrub, as lutas de derrota e vitória, o sapateiro, a troca e os zaapis rodam em `real_astrub_session`/`real_server` (o estado do servidor real: toda tabela e todo mapa do pacote), pelos mapas reais; o que segue de apoio é só o descrito em cada teste (roteiros do NPC, grupos filtrados, itens na bolsa). Diferenças reais achadas: (1) várias saídas de `saidas.txt` não se alcançam a pé da casa de chegada (os mapas 2056, 2060 e 7365 são cortados em duas partes), então os trajetos longos vêm de `real_route` (busca sobre as grades reais, com as saídas dentro do mesmo mapa); (2) um mapa real tem vários grupos e o grupo ao lado da casa de parada vencia o grupo sobre a casa: `meet_group` agora prefere o grupo que está na casa em que a caminhada termina e só então o vizinho; (3) o teste do procurado 30 pede a magia 141 do jogador de luta, como as demais lutas.

### 4k. Luta contra um grupo: turnos, IA mínima, ataque, morte e fim (volta 101)

Como o jogo conduz a luta depois do primeiro turno, com palavras próprias: cada
lutador joga na sua vez; quem joga anda (com o PM), lança ou passa (`Gt`); o turno acaba com `GTF`, o próximo começa
com `GTS` e o estado de todos vai em `GTM` com os PA e PM de volta ao valor cheio. O fim vem em `GE`. No jogo, a morte chega pelo estado do lutador e o fim pelo cabeçalho `GE<tempo>|<personagem>|0|` seguido das listas dos times,
que não são enviadas aqui.

Nosso, no servidor em Rust (`crates/game-server/src/fight/`, `session/`):

- **Andar (`GA001<caminho>`)**: só no meu turno. O caminho é lido nas direções de luta (diagonais; `expand` com o modo
  de luta), não pode passar nem parar numa casa com outro lutador vivo, nem numa casa não andável; custa um PM por
  casa e é recusado se faltar PM (`GA;0`). Resposta: `GA<n>;1;<personagem>;<caminho>` (com a casa de saída) e
  `GA;129;<personagem>;<personagem>,-<passos>`. O fim da animação do cliente (`GKK`) não muda nada.
- **Passar (`Gt`)**: só no meu turno. Respostas: `GTF<meu>`; depois, cada lutador vivo na ordem da luta: o PA e o PM
  voltam ao valor cheio (6 e 3 do personagem, 6 e 3 dos monstros, nossos), `GTM`, `GTS<id>|30000`. Um monstro joga
  na sua vez na hora e termina com `GTF<id>`. Volta para o meu turno com `GTS<meu>|30000`.
- **IA dos monstros (nossa, determinística)**: se um vizinho (diagonal) do personagem está ao alcance, bate: `GA<n>;100;<monstro>;<personagem>,-5`
  (5 de vida fixos, sem custo de PA). Se não, anda pelo caminho mais curto que não passa por outros lutadores (busca
  de `retro_game::pathfinding::find_path`), até o PM acabar ou até ficar vizinho; o passo é `GA<n>;1;...` com `GA;129`
  do PM gasto, e, se ficou vizinho, bate na mesma ação. Ação em `GAS<id>` e `GAF<n>|<id>`, depois `GTM` e `GTF`. Sem
  escolha de alvo: só há um personagem.
- **Feitiço (`GA300<feitiço>;<casa>`)**: só no meu turno; a casa tem de ter um monstro vivo a uma distância de 1 a 6
  casas (distância de grade) e o personagem de 3 PA. Nosso: custa 3 PA, tira 10 de vida, qualquer número de feitiço é
  aceito (a tabela de feitiços não entra aqui). Resposta: `GAS<meu>`, `GA<n>;300;<meu>;<feitiço>,<casa>,0,1,`, `GA<n>;100`
  (-10), `GA<n>;102` (-3 PA), `GTM`, `GAF<n>|<meu>`. Ataque corpo a corpo é o mesmo feitiço à distância 1.
- **Morte**: vida zero ou menos. Não há ação de morte: a morte chega pelo `GTM` com `<id>;1` (o jogo também a manda pelo estado; o número de ação 103 não foi confirmado e não é usado). O lutador morto sai
  da ordem.
- **Fim**: quando um time não tem lutador vivo, a luta acaba: `GE<tempo>|<personagem>|0|` (tempo = 1 s por ação de
  luta, nosso), o personagem volta ao mapa com `GDM` (o cliente pede o conteúdo com `GI` como depois de uma saída). O
  grupo de monstros não volta (reaparecimento fica para depois). Não há ganho nem XP. A vida do personagem **não é
  guardada**: ao voltar ao mapa, a ficha volta ao que estava antes da luta (regra mais simples; a ficha não muda na
  luta).
- **Recusas**: andar, passar e lançar fora do meu turno, fora da luta ou sem recursos não têm efeito ou respondem
  `GA;0`; nada fica pendente.

Testes: `fight/` (andar gasta PM e recusa sem PM; monstro vizinho bate e o turno volta com PA e PM cheios; monstro
longe anda na direção do personagem; feitiço gasta PA, mata e termina a luta; feitiço recusado sem monstro ou sem PA;
personagem morre e os monstros vencem, sem turno depois do fim) e `session/`
(`walking_onto_the_group_starts_the_fight_and_the_others_stop_seeing_the_group`: `Gt` com `GTF` e volta ao turno do
personagem; feitiço que mata o último monstro dá `GE` seguido de `GDM` e a luta sai da sessão). Sem prova contra o servidor real nesta volta.


### 4l. Feitiços: tabela, SL na entrada e custo, alcance e dano na luta (volta 103)

- **Tabelas fora do repositório** (`~/DofusDados/servidor/`, geradas por um gerador fora do repositório): `feiticos.txt` (uma linha por feitiço e nível: `feitico:nivel:PA:alcance-min:alcance-max:LDV:efeito,min,max|...`)
  e `feiticos-classe.txt` (`classe:feitico:nivel:posicao`, os feitiços iniciais). Fontes: a tabela `sorts` do dump e os
  patches 05 a 09 (`UPDATE`); os feitiços iniciais e as posições saem da lista de posições iniciais do jogo, por classe
  (classes 1 a 12; o conjunto confere com a lista de feitiços iniciais). Nada disso entra no repositório.
  Os feitiços aprendidos por nível (18 por classe, dos níveis 3 a 200, grau 1) entram no mesmo arquivo como linhas de
  cinco campos `classe:feitico:1:126:nivel` (T125); o servidor os ensina ao subir de nível e reenvia o `SL`.
- **Classe 1, nível 1:** `feiticos-classe.txt` `1:3:1:1`, `1:6:1:2`, `1:17:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `3:1:5:1:6:1:99,2,6` (5 PA, alcance 1 a 6, 2 a 6 de dano de fogo — o feitiço de dano da classe),
  `6:1:2:0:0:0:265,9,-1` (2 PA, efeito 265) e `17:1:3:1:3:0:401,1503,1` (3 PA, alcance 1 a 3, efeito 401). Fontes: as duas
  tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 1 nasce, anda pela grade da luta
  até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 3, sem reescrever a vida
  (spec 31 §3, §52; teste `the_breed_one_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 2, nível 1:** `feiticos-classe.txt` `2:34:1:1`, `2:21:1:2`, `2:23:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `21:1:5:1:5:1:99,4,7` (5 PA, alcance 1 a 5, 4 a 7 de dano de fogo — o feitiço de dano da classe),
  `34:1:5:1:1:1:181,43,1` (5 PA, alcance 1, efeito 181) e `23:1:3:1:4:1:112,3,4|112,3,-1` (3 PA, alcance 1 a 4, efeito 112).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 2 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 21, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_two_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 3, nível 1:** `feiticos-classe.txt` `3:51:1:1`, `3:43:1:2`, `3:41:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `43:1:4:1:4:1:97,2,5` (4 PA, alcance 1 a 4, 2 a 5 de dano de terra — o feitiço de dano da classe),
  `51:1:2:0:8:1:96,1,2` (2 PA, alcance 0 a 8, 1 a 2 de dano de água) e `41:1:3:1:1:0:181,237,1` (3 PA, alcance 1, efeito 181).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 3 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 43, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_three_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 4, nível 1:** `feiticos-classe.txt` `4:61:1:1`, `4:72:1:2`, `4:65:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `61:1:4:1:3:1:97,2,4` (4 PA, alcance 1 a 3, 2 a 4 de dano de terra — o feitiço de dano da classe),
  `72:1:2:0:0:1:150,-1,-1|128,1,-1` (2 PA, efeitos 150 e 128) e `65:1:2:1:3:0:400,2007,1` (2 PA, alcance 1 a 3, efeito 400).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 4 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 61, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_four_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 5, nível 1:** `feiticos-classe.txt` `5:82:1:1`, `5:81:1:2`, `5:83:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `83:1:6:1:5:1:99,4,8|666,-1,-1|120,1,-1` (6 PA, alcance 1 a 5, 4 a 8 de dano de fogo — o feitiço de dano da classe),
  `82:1:2:0:1:1:107,3,-1|666,-1,-1|120,1,-1` (2 PA, alcance 0 a 1, efeito 107) e `81:1:1:3:4:1:101,1,-1|666,-1,-1|120,1,-1` (1 PA, alcance 3 a 4, efeito 101).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 5 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 83, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_five_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 6, nível 1:** `feiticos-classe.txt` `6:102:1:1`, `6:103:1:2`, `6:105:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `102:1:3:0:5:1:97,4,11|108,1,7` (3 PA, alcance 0 a 5, 4 a 11 de dano de terra mais um 108 de cura — o feitiço de dano da classe),
  `103:1:2:0:1:1:79,2,1` (2 PA, alcance 0 a 1, efeito 79) e `105:1:2:1:1:1:4,1,-1` (2 PA, alcance 1, efeito 4).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 6 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 102, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_six_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 7, nível 1:** `feiticos-classe.txt` `7:125:1:1`, `7:128:1:2`, `7:121:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `125:1:6:1:4:1:99,3,8` (6 PA, alcance 1 a 4, 3 a 8 de dano de fogo — o feitiço de dano da classe),
  `128:1:3:1:1:1:5,1,-1` (3 PA, alcance 1, efeito 5) e `121:1:6:0:0:0:108,5,11` (6 PA, alcance 0, 108 de cura).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 7 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 125, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_seven_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 8, feitiço 143, subida ao nível 2 (`SB143`):** `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (nível 1: 4 PA, alcance 1,
  1 a 2 de dano neutro) e `143:2:4:1:1:1:100,2,3|5,2,-1` (nível 2: os mesmos 4 PA e alcance, 2 a 3 de dano neutro). Fonte: a
  tabela do pacote (`~/DofusDados/servidor/`). Custo e mensagem: spec 17 §1 (subir do nível *n* custa *n* pontos, aqui 1; aceito
  é `SUK143~2` e uma `As` com um ponto de feitiço a menos; sem os pontos, ou com o nível do personagem abaixo do que o próximo grau pede em `feiticos-nivel.txt`, `SUE`, sem texto). O personagem ganha o ponto ao chegar ao
  nível 2 (spec 42 §3). O nível novo vale na lista `SL` e no lançamento em luta (teste
  `boosting_spell_143_to_level_two_spends_one_point_and_uses_the_new_line`) e é gravado no registro do personagem: o
  registro passa à versão 5 do `store`, com a lista (feitiço, nível) ao fim; um registro de versão 4 ou menor lê sem
  nenhum nível subido. Numa luta real contra a ficha do 973, o 143 de nível 2 tira 2 a 3 de vida por lançamento (teste
  `the_level_two_spell_143_is_cast_in_a_real_fight_against_the_973_sheet`).
- **Classe 9, nível 1:** `feiticos-classe.txt` `9:161:1:1`, `9:169:1:2`, `9:164:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `161:1:4:1:7:1:99,9,11|320,1,-1` (4 PA, alcance 1 a 7, 9 a 11 de dano de fogo — o feitiço de dano da classe),
  `169:1:4:1:3:1:98,11,14|5,3,-1` (4 PA, alcance 1 a 3, 11 a 14 de dano de ar e um efeito 5) e `164:1:4:2:5:1:100,2,3` (4 PA, alcance 2 a 5, 2 a 3 de dano neutro).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 9 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 161, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_nine_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 10, nível 1:** `feiticos-classe.txt` `10:183:1:1`, `10:200:1:2`, `10:193:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `183:1:5:1:6:1:97,4,6` (5 PA, alcance 1 a 6, 4 a 6 de dano de terra — o feitiço de dano da classe),
  `200:1:3:1:2:1:131,1,1` (3 PA, alcance 1 a 2, efeito 131) e `193:1:6:1:1:0:181,115,1` (6 PA, alcance 1, efeito 181).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`). Num teste de sessão um personagem de breed 10 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 183, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_ten_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 11, nível 1:** `feiticos-classe.txt` `11:432:1:1`, `11:431:1:2`, `11:434:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `432:1:4:1:1:1:97,5,9|268,5,-1` (4 PA, alcance 1, 5 a 9 de dano de terra — o feitiço de dano da classe),
  `431:1:3:0:0:0:788,118,60|776,5,-1` (3 PA, alcance 0, efeitos 788 e 776) e `434:1:3:2:9:1:6,2,-1` (3 PA, alcance 2 a 9, efeito 6).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`); o nome é o da spec 44 (classe 11, feitiços 432 e 434). Num teste de sessão um personagem de breed 11 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 432, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_eleven_newborn_walks_to_the_real_973_and_wins_172`).
- **Classe 12, nível 1:** `feiticos-classe.txt` `12:686:1:1`, `12:692:1:2`, `12:687:1:3` (os três feitiços iniciais, posições 1 a 3);
  `feiticos.txt` `687:1:5:1:1:1:99,7,11` (5 PA, alcance 1, 7 a 11 de dano de fogo — o feitiço de dano da classe),
  `692:1:6:1:1:1:97,7,11` (6 PA, alcance 1, 7 a 11 de dano de terra) e `686:1:5:0:0:1:169,1,-1|212,5,-1|211,5,-1|213,5,-1|214,5,-1|210,5,-1|149,1,-1|950,-1,-1` (5 PA, alcance 0, efeitos 169, 212, 211, 213, 214, 210, 149 e 950).
  Fontes: as duas tabelas do pacote (`~/DofusDados/servidor/`); o nome é o da spec 44 §91 (classe 12, feitiço 687). Num teste de sessão um personagem de breed 12 nasce, anda pela
  grade da luta até o 973 da ficha (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; §4m) e o derruba com o 687, sem
  reescrever a vida (spec 31 §3, §52; teste `the_breed_twelve_newborn_walks_to_the_real_973_and_wins_172`).
- **Servidor**: `--spells DIR` (no `game-server` e no `server`) lê as duas tabelas (`crates/game-server/src/spells.rs`);
  sem a pasta, as tabelas ficam vazias e vale a regra antiga (§4k). Ao entrar no mapa (`GI`) o servidor manda `SL` com
  os feitiços iniciais da classe, nível 1 e posição na barra em hexadecimal (`id~nível~posição`).
- **Luta (`GA300`)**: o feitiço tem de estar na lista do personagem e ter nível na tabela; o custo em PA e o alcance
  (mínimo a máximo) vêm do nível; o primeiro efeito de dano direto (ids 96 a 100: água, terra, ar, fogo e neutro) tira
  vida, sorteado entre o mínimo e o máximo com semente fixa (`spells::draw`: mesma jogada, mesmo valor). Efeito que
  não é dano direto (roubo de vida, percentual, PA, teleporte etc.) é lido e ignorado; o custo e o alcance são aplicados.
  Recusa sem PA, fora de alcance, feitiço não conhecido ou sem nível na tabela.
- **Não feito**: linha de visão (o campo LDV é lido e não é conferido no servidor), o ataque crítico e a falha
  (taxas CC e EC), resistências, outros efeitos, e o efeito de dano aplicado ao lançador.
- **Testes**: `spells.rs` (leitura de `feiticos.txt` e de `feiticos-classe.txt`, linha ruim recusada com o número,
  sorteio entre os limites), `fight/` (custo, dano e alcance de um feitiço conhecido; recusas por feitiço não
  conhecido, fora de alcance e sem PA), `session/` (`SL` da classe ao entrar). Tabelas sintéticas; sem id real.

### 4m. Fichas reais: monstros, personagem e vida guardada (volta 105)

- **Tabela de fichas** (`~/DofusDados/servidor/monstros-fichas.txt`, gerada por um gerador fora do repositório):
  uma linha por monstro e grau, `monstro:grau:nivel:vida:PA:PM:iniciativa:r1,...,r7:feitico@nivel,...`. Fontes: colunas
  `pdvs`, `points`, `inits`, `grades` (nível e as sete resistências, ainda sem uso) e `spells` (feitiço@nível por grau) da
  tabela `monsters` do dump. Grau sem ficha completa fica de fora. Lida por `monsters::Table::with_sheets`; sem o
  arquivo, `--monsters` recusa o pacote.
- **Monstro na luta**: vida, PA, PM e iniciativa da ficha (não mais 20 + 10 por nível). Os feitiços do grau com dano
  direto (ids 96 a 100) são o ataque: o monstro anda com os PM até o alcance do feitiço, lança se tiver os PA (mesma regra
  de dano do §4l) e pode lançar um por turno. Sem feitiço com dano, ou sem PA para lançar, bate por corpo a corpo com 5
  de vida (reserva nossa), se estiver ao lado. A ordem dos monstros segue a iniciativa (maior primeiro); o personagem joga
  primeiro (a iniciativa dele não é conhecida).
- **Personagem**: vida do nível = 50 + 5 por nível acima de 1, PA 6 (7 a partir do nível 100), PM 3. Conferido com o comportamento do jogo: vida máxima = (nível - 1) * 5 + 50, PA 6 e PM 3 no novo personagem, +1 PA no nível 100. O jogo não tem vida base por classe; as 12 classes têm a mesma regra. (Há uma regra antiga com base 55; não foi usada.) A ficha vai no `As` ao entrar.
- **Vida guardada**: a vida do personagem fica na memória do servidor (`Character::life`) depois de cada luta; ao entrar
  de novo no mapa, a ficha mostra essa vida. Morrer na luta deixa 1 de vida (regra nossa; a morte não foi conferida no servidor real). Vai para o banco com o personagem (spec 49, campo vida), então sobrevive ao reinício.
- **Não feito**: resistências, linha de visão do monstro, iniciativa do personagem, e vencer com o nível 1 da prova (ver
  registro da volta 105).
- **Testes**: sintéticos (tabelas inventadas, sem id real): ficha lida e recusa de linha ruim (`monsters.rs`); monstro que
  anda até o alcance e lança, e monstro sem feitiço que bate por 5 (`fight/`); ficha do personagem por nível e vida
  guardada (`session/`).

### 4n. Ganhos da luta: experiência, nível, kamas e arquivo (volta 106)

- Tabela: `monstros-recompensas.txt` (`monstro:grau:experiencia:kamas-min:kamas-max`, gerado por um gerador fora do repositório
  das colunas `exps`, `minKamas` e `maxKamas` do dump; a faixa de kamas é por monstro, repetida em cada grau). Tabela de
  níveis: `experiencia.txt` (`nível:experiência acumulada`, 200 níveis). Sem o arquivo
  o monstro dá zero e o nível não sobe.
  Níveis 1 a 20 (`~/DofusDados/servidor/experiencia.txt`, linhas 2 a 21, a linha 1 é o comentário):
  1:0, 2:110, 3:650, 4:1500, 5:2800, 6:4800, 7:7300, 8:10500, 9:14500, 10:19200, 11:25200, 12:32600, 13:41000, 14:50500, 15:61000,
  16:75000, 17:91000, 18:115000, 19:142000, 20:171000. Os testes de sessão que afirmam nível, subida de nível ou número de lutas usam estes níveis 1 a 20 (ajudante de teste `real_levels_1_to_20`): do piso de 650 do nível 3 aos 1500 do nível 4 são 850 XP, 48 lutas de 18 XP contra o 973 (47 dão 1496 e ainda é nível 3; T195: o fator do grupo é 1/3 porque o 973 é nível 1 contra nível 3); a cadeia das onze missões de Incarnam termina com 2005 XP, no nível 4.
- Só vence a luta do personagem (time 0). Experiência para um personagem sozinho, em palavras nossas: (1 + sabedoria/100)
  x (bônus + 0,6) x fator do grupo x soma da experiência dos monstros que lutaram. Sabedoria = nível / 2 (o personagem não
  tem atributo de sabedoria ainda). Fator do grupo (T195, conferido): a razão entre a maior e a menor das somas de níveis
  (perdedores contra vencedores); 1 se for menor que 3, senão o inverso dela. 0,6 é a parte de um só vencedor. Bônus
  (T195, conferido): conta os personagens vencedores de nível acima de um terço do maior nível (no máximo 8) e vale
  0,5; 0,5; 2,1; 3,2; 4,3; 5,4; 6,5; 7,8 ou 9 para 0 a 8 deles. **A conferir**: o fator de desafio e de estrelas
  (zero aqui) e se a conta é arredondada para baixo (usamos piso).
- Kamas: um sorteio por monstro dentro da faixa, determinístico pela luta (mesma luta, mesmo valor). **A conferir**: a
  regra de kamas do Retro (pode ser por grau, não por monstro).
- Fim (`GE`): formato da volta 107 (§4o). Depois do `GE`: `AN<nível>` para cada nível ganho, e a ficha (`As`) com o nível
  e os kamas novos. A volta 107 põe o `GE` no formato do jogo.
- Texto antigo de personagens (`--import-text`): linhas de 8 campos (antigas) e de 10 (com `:mapa:célula`) continuam
  lidas. Linha com ganhos de luta tem 13: `...:mapa:célula:xp:kamas:vida` (vida `-1` = cheia). A gravação no banco leva
  nível, cores e lugar (spec 49). XP sem linha: começa no piso do nível. O nível nunca desce.
- Fora desta volta: drops de itens (depois).

### 4o. Fim da luta no formato do Retro e na tela (volta 107)

- Formato do `GE` (conferido no jogo; o cliente em Rust lê pelo `retro_protocol::fight::read_fight_end`):
  cabeçalho `<tempo>|<personagem>|<tipo>|` (tipo 0 nas nossas lutas) e uma entrada por personagem, terminada em `|`:
  `2;<id>;<nome>;<nível>;<figura>;<morto 1/0>;<xp mínimo do nível>;<xp agora>;<xp máximo do nível>;<xp ganho>;<guilda>;<montaria>;<itens>;<kamas>`.
  A figura só vem na forma longa (14 campos); a curta (13) também é lida. Campos vazios valem zero.
- Nosso servidor escreve a forma longa, com a figura do personagem; a barra de experiência é a do nível que ele tem depois do
  ganho (`xp mínimo` = piso do nível, `xp máximo` = piso do nível seguinte). Guilda, montaria e itens ficam vazios.
- Cliente: lê a entrada do personagem e põe no registro da luta a linha `XP +<ganho>  (nível: <mínimo> / <agora> / <máximo>)`
  e `Kamas +<kamas>`, também no registro de mensagens (a luta sai do mapa na mesma hora). Texto nosso, em português.
- Prova real (volta 107): luta contra o grau 4 do monstro 491, vitória, `GE7000|1|0|2;1;Prova107;5;20;0;2800;3013;4800;213;;;;27|`
  (ganho de 213 de experiência, 27 kamas); linha gravada `...:25:33:3013:27:64`. Sem subida de nível nessa prova; a subida
  (`AN6`, depois `As`, depois o mapa) fica no teste de sessão.
- O `server` agora carrega `experiencia.txt` (`--monsters`), como o `game-server` já fazia; sem ele o nível não subia na prova.

### 4p. Vários grupos por mapa, reaparecimento e luta com qualquer grupo (volta 108)

- Cada mapa do pacote ganha os grupos que o dump dá (coluna de grupos do mapa; sem valor, um grupo). Cada grupo tem o
  seu id: `-1000`, `-1001`, ... (até 50 grupos; abaixo dos ids de PNJ). O número de monstros de um grupo sai da faixa do
  dump (mínimo a máximo; fixo quando o dump dá tamanho fixo; sem nada, de 1 a 3). Quando o dump não tem nada, o mapa
  sai com um grupo de 1 a 3, como antes.
- Sorteio determinístico por (mapa, geração): a mesma geração sempre dá os mesmos grupos, em casas andáveis distintas
  (sem casa de PNJ, sem saída, sem borda). Os grupos são gerados em ordem, e cada um tira a sua casa das que sobram.
- Reaparecimento: quando a luta contra um grupo é vencida, o grupo sai do mapa e volta depois de uma espera entre 120 e
  300 segundos, numa geração nova (composição nova). A espera é sorteada uma vez por grupo e geração, de modo fixo: a
  mesma geração sempre espera o mesmo tempo (`respawn_delay` em `monsters.rs`). Quem está no mapa recebe `GM|+` do grupo
  que volta. A regra é a do jogo: ali o tempo
  é uma constante do código, sorteada de 120 000 a 300 000 ms e conferida a cada 30 s. Não é configuração, então o
  servidor também não tem opção para ele. Aqui a espera conta desde a vitória, e a derrota devolve só o grupo, sem agendar outro.
  O relógio é o do servidor, lido uma vez por segundo por uma thread própria; os testes passam o tempo à mão.
- Luta: o clique num grupo (a casa dele ou vizinha) começa a luta com esse grupo, não só com o primeiro.
- Derrota: o grupo volta ao mapa na mesma casa, com a mesma geração (o mesmo grupo de antes), e quem está no mapa recebe `GM|+`.
- Testes sintéticos (ids e valores inventados, nenhum dado do pacote): grupos sem casa repetida; luta com o segundo grupo;
  grupo vencido sai e volta depois do tempo com relógio falso, com a composição nova e `GM|+` para quem está no mapa;
  derrota devolve o grupo (no nível da presença).
- Volta 109: a derrota tem teste na sessão (`a_lost_fight_puts_the_same_group_back_on_its_map_and_the_others_there_are_told`).
  Prova real com servidor release 4510/4511 e cliente headless: o mapa 25 recebe os 3 grupos do pacote (`-1000`, `-1001`,
  `-1002`; conferido com um rastro temporário no servidor, que não foi commitado). A luta com o grupo `-1000` (6 monstros)
  foi perdida: o personagem morreu (`GE` com o campo de morto em 1) e o grupo voltou ao mapa na mesma casa, com `GM|+` no
  mapa. A vitória e o reaparecimento não aconteceram nessa prova; o reaparecimento depois da vitória continua só nos testes.
  O log do cliente pareceu cortar a linha em 130 caracteres, por isso a contagem de grupos não saiu dele.

### 4q. Inventário no servidor (volta 110)

- Modelos de item: `itens.txt` na pasta de dados, fora do repositório, gerado por um gerador fora do repositório do
  dump (`item_template`, mais as `UPDATE` do `05-`). Uma linha por modelo: `modelo:tipo:nivel:peso:preco:posicoes:efeitos`.
  As posições saem do tipo (spec 17 §3); o nome não entra. Opção `--items FILE` (os dois servidores).
- Objetos dos personagens: tabela `item` do banco (spec 49). Uma linha por objeto, com o dono (o nome do personagem, ou
  `@<conta>` para o banco da conta), o número do objeto, modelo, quantidade, posição (vazia na bolsa) e efeitos. Cada
  ação grava numa transação só, junto com o resto do estado. O texto antigo (`inventarios.txt`, `personagem:objeto:
  modelo:quantidade:posicao:efeitos`, decimal) só é lido pelo `--import-text`.
- `ASK`: o campo de objetos sai da tabela `item`, no formato da spec 17 §3 (`id~modelo~quantidade~posição~efeitos`, em
  hexadecimal, `;` depois de cada um).
- `OM<objeto>|<posição>` (cliente): vestir numa posição ou `-1` para tirar. Aceito quando o tipo do modelo tem a posição e
  o nível do personagem chega ao do modelo. Recusado: o servidor responde `OM<objeto>|<posição atual>` (o protocolo não tem
  mensagem de recusa para isso; a resposta corrige o cliente). Em luta, recusado. O que vestia a posição vai para a bolsa e o
  servidor avisa com o `OM` dele. A quantidade do cliente não é usada. Forma dos ids (conferida na volta 111 contra o servidor real): o `OM` leva o id em decimal nos dois sentidos (o jogo escreve o id com concatenação e lê com conversão de inteiro); a lista de objetos do `ASK` leva o id em
  hexadecimal, como a spec 17. Os dois lados do Rust seguem isso: `crates/retro-protocol/tests/character.rs`
  prova o id 26 (`1a` na lista, `OM26` no movimento) e a sessão do servidor prova `OM` decimal de ponta a ponta.
- Roteiros do cliente (volta 111): `--script inventario` abre a janela de inventário pelo botão da barra (`_btnInventory`);
  `--script vestir:MODELO:POSICAO` manda o `OM` do objeto da bolsa com esse modelo; os dois juntos com `+`
  (`inventario+vestir:MODELO:6`), nessa ordem.
- Não feito na volta 110 (feito na volta 114, §4s): efeitos na ficha, `As` depois de vestir. Feito na volta 118 (§4u): `Ow` e `Od`. Ainda não feito: `OU`, largar no chão.
- `--give PERSONAGEM:MODELO:QUANTIDADE` (repetível, nos dois servidores): só para prova; o modelo precisa estar em `--items`,
  e o objeto vai para a bolsa com o próximo id, gravado no banco antes de subir.
- Prova real (volta 110): servidor release 4510/4511 com `--items` e três `--give` (um chapéu, uma espada e três poções,
  modelos da tabela real), conta sintética `sint110`, personagem `Prova110`; o cliente headless entrou no mapa 25 (`Game`, 63
  quadros em `~/quadros/volta110`). O cliente não tem janela de inventário no modo headless nem passo de roteiro para abri-la:
  o quadro não mostra os objetos. A lista do `ASK` com os objetos está provada só nos testes de sessão.
- Prova real (volta 111): servidor release 4510/4511 com `--items` e os três `--give` da volta 110 (`Prova111`, conta `sint111`);
  cliente `--headless 90 --enter --script 'inventario+vestir:MODELO:6' --record ~/quadros/volta111`. Roteiro: `ok Inventory`, depois
  `OM1|6` enviado e confirmado pelo servidor (`ok Equip { model: MODELO, position: 6 }`). `inventarios.txt` saiu com o chapéu
  na posição 6 (`Prova111:1:MODELO:1:6:`). Quadro `0005`: a bolsa mostra chapéu, espada e poção, com ícones. Quadro `0007`:
  o chapéu aparece no slot de equipamento da coluna da direita, no alto (posição 6), e a bolsa perdeu o chapéu. Ícones
  dos três modelos saem do pacote (`itens/16/20`, `itens/6`, `itens/12`, pelo tipo de cada modelo); nenhum faltou. Não conferido: o número `3` da
  pilha da poção não se lê no quadro (a legenda da pilha existe no código, `character.rs`).

### 4r. Drops no fim da luta (voltas 112 e 113)

- Tabela `drops.txt` (pasta de dados, fora do repositório), gerada por um gerador fora do repositório a partir da
  tabela `drops` do dump e dos patches `05` a `09`. Uma linha por monstro e objeto: `monstro:objeto:acao:condicao:teto:chance-grau1,...,chance-grau5`,
  chance em porcento. Drop do monstro 0 (global) sai copiado para cada monstro; objeto sem modelo fica de fora. Grau acima de 5 não tem chance.
- Correção da volta 113: a volta 112 leu o patch 08 como verdade. O patch 08 refaz a tabela inteira e, nela, saem com ação 1
  e nível 0 os drops normais do dump (3 165 de ação -1, 148 de ação -2 e as com condição), além de 438 drops novos com a
  mesma marca. Caçador de verdade tem nível de caçador 1 ou mais (carnes, graxas, viandas: `Chair de Larve`, nível 1 a 91),
  então ação 1 com nível 0 não é caçador. O gerador agora devolve a ação e a condição de antes do patch 08 (3 366 linhas);
  drop novo com essa marca vira normal (-1) (438 linhas). Ação 1 com nível acima de 0 fica como está.
- Números da volta 113: 3 987 linhas no dump e nos patches (as 14 globais e as 3 973 do próprio monstro); arquivo com 23 403
  linhas (3 971 do próprio monstro e 19 432 cópias das globais). Ações do arquivo: -1 (10 541), -2 (12 640), 1 (169, caçador
  com nível que não rola aqui), 2 a 5 e 7 a 9 (com condição, não rolam aqui). Os drops normais voltam a valer: as linhas -1 passam a rolar.
- Regra do servidor (não mudou na volta 113): cada monstro da luta vencida rola, para cada drop do seu grau, a chance
  em porcento vezes `max(prospecção, 100) / 100` vezes a taxa de drop configurada (`--drop-rate`, padrão 1, como
  `system.server.game.rate.drop` da referência; o limiar da configuração é 1).
- Regra do jogo, com palavras próprias: não rola drop cujo teto passa da prospecção do personagem. Só as ações -1 e -2 rolam (as outras pedem profissão ou
  condição). Ação -2 vale uma vez por luta. Ganho de luta perdida: nenhum.
- Prospecção do personagem: 100 (`PROSPECTION` em `fight/`, base do Retro; o personagem ainda não tem atributo de
  prospecção). Sorteio determinístico: semente da luta (personagem e casa do grupo, `roll`), uma rolagem por drop
  sorteável, em milésimos de porcento (0 a 99,999).
- Itens ganhos vão para a bolsa do personagem (`Inventories::add`): modelo sem efeitos empilha no objeto da bolsa de mesmo
  modelo sem efeitos; modelo com efeitos vira um objeto por unidade, com os efeitos base do modelo (`itens.txt`). Gravados no
  banco na hora do fim (spec 49).
- Depois do `GE` (e dos `AN` e da ficha `As`), cada item ganho é anunciado ao personagem como na colheita (spec 45 §13.1): `OQ<objeto>|<total>` quando empilhou numa pilha da bolsa, ou `OAKO<objeto>` quando é objeto novo; só então vem o peso (`Ow`).
- GE: o campo de itens (depois da guilda e da montaria, 12º campo da entrada do personagem) sai como `modelo~quantidade`
  separado por `,`, como o jogo escreve. O cliente lê com `retro_protocol::fight::read_items` e escreve no
  registro: `Objetos ganhos: <nome> x<quantidade>` (nome do pacote de idioma, ou `objeto <modelo>`).
- Testes sintéticos (modelos 9101 a 9105 e monstros 9001 e 9002, inventados): sorteio determinístico, teto, ação de profissão
  fora, ação -2 uma vez, 0 % nunca cai, empilhar e não empilhar, GE com itens, carregador de `drops.txt` com linha ruim.
- Prova real (volta 112): servidor release 4510/4511, tabelas de `~/DofusDados/servidor` com o `drops.txt` real,
  `--start 25:48`; conta `sint112`, personagem `Prova112`. Nível 5 perdeu para o grupo 491 (seis monstros; GE com morto).
  O nível do personagem foi subido para 20 no arquivo de personagens antes de subir o servidor (linha de oito campos). Vitória:
  XP 228, kamas 202, GE `...;;;;;202|` com o campo de itens vazio (nenhum drop real caiu, como a chance pede).
- Caminho dos itens na prova: cópia das tabelas no scratchpad (não no repositório nem em `~/DofusDados`) com drop de 100 % para
  todo monstro, o modelo 51 (com efeitos) e o 40 (ação -2). Vitória com GE `...;40~1,51~6;202|`; `inventarios.txt` com o
  objeto 40 e seis objetos 51 de uma unidade cada; quadro final com a linha `Objetos ganhos` no registro.
- Drops do monstro 973 (volta de Incarnam, ficha de `31-tutorial.md` §3/§15): linhas reais de `drops.txt` (`~/DofusDados/servidor`),
  grau 1 em primeiro lugar: `973:385:-1::0:19,20,21,22,25`, `973:884:-1::0:60,65,70,75,80`, `973:885:-1::0:70,71,72,73,74`,
  `973:2428:-1::100:0.5,...`, `973:2460:-1::200:1,...`, `973:8545:-1::0:1,...` (mais 678 e 679 a 0,001 %). Teste de sessão
  (`session::dungeon::room_tests::the_first_dungeon_room_fight_is_played_against_the_real_973_sheet`): o personagem anda até o
  grupo fixo da sala, vence o 973 com a semente fixa da luta e a bolsa fica só com o objeto 884 (60 %); o 2460 não rola
  (teto 200 acima da prospecção 100) e os demais erram o sorteio dessa semente.
- Drops de ação 4 (volta T162, troféus de procurados e itens de missão; a coluna de condição é o número da missão): a referência
  junta o drop na lista da luta se o teto cabe na prospecção e, no sorteio, dá o item sempre que a condição `QE==<missão>` vale
  (sem rolar a chance); fora isso a ação 4 não dá nada. Pela tabela do §26, `QE==` vale para quem nunca teve a missão ou já a
  concluiu, e NÃO vale com a missão em andamento (leitura literal da referência, estranha para um troféu de missão, mantida).
  Cada vencedor é conferido com as suas próprias missões (`quest_books.states`). Teste de rede `character_plays_quest_34_...` (e a 30):
  bolsa vazia, vence o procurado antes de começar a missão, recebe o troféu pelo drop, depois começa e entrega. Em `drops.txt` há 19
  linhas de ação 4 (condições 29 a 35, 115 a 119, 231 e 999, esta última de missão que não existe: cai sempre).
- Drops por profissão (ação 1, feito em 18/12): o caçador (ofício 41) com nível igual ou maior que o da `condition` da linha; `Fight::items_for_hunter`. O importador ainda precisa escrever o nível (coluna `level` do dump) na `condition`; vazio vale 0.
- Taxa de drop do servidor (T321): `--drop-rate` (padrão 1) multiplica a chance de cada drop rolado; a ação 4 e a parte
  do coletor não a recebem, como a referência não as multiplica. Teste de unidade em `fight` com taxa 1 e 2.
- Não feito: drops com condição (ações 2, 3 e 5 a 9),
  prospecção por atributo, semente com o id do grupo do mapa.

### 4s. Efeitos de característica na ficha (volta 114)

- Texto de efeitos do objeto (campo `efeitos` da tabela `item` e de `itens.txt`): entradas separadas por `,`; cada uma `id#a#b#c#d` em
  hexadecimal. Lido assim: o valor é o quarto campo quando não é zero
  (valor já fixado no objeto); senão, o segundo (mínimo do jato `1d5+10`). Entrada com número que não lê, ou id que não é
  de característica, não soma. Código: `items::Bonus::of_effects`.
- Ids de característica (`items::effect`, ids do jogo): vida 110, PA 111, PM 128,
  força 118, agilidade 119, sorte 123, sabedoria 124, vitalidade 125, inteligência 126, iniciativa 174, prospecção 176,
  alcance 117. Os ids de PA e PM de segunda linha (120, 78) ficam de fora por enquanto.
- Soma só dos objetos **vestidos** (posição 0 a 15, `CarriedItem::worn`). A ficha (`session::hero_of`, `session::sheet`):
  vida máxima mais a vida do objeto e a vitalidade (o jogo soma a vitalidade à vida máxima no lutador;
  nosso valor igual); PA e PM do turno mais os dos objetos; prospecção base 100 mais a do objeto; no `As`,
  PA e PM mostram base, equipamento e total; iniciativa e prospecção saem como base mais equipamento; cada característica
  mostra o equipamento na sua parte. Ordem das características no `As`: força, vitalidade, sabedoria, sorte, agilidade,
  inteligência (`Stats::traits`).
- `As` nova depois de `OM` aceito (vestir ou tirar), logo depois do `OM` do objeto. Em luta, `OM` é recusado e não há `As`.
  A ficha que entra no mapa, a que sai da luta (vitória) e a da luta levam o bônus dos objetos vestidos.
- Prospecção do objeto na luta: `Fight` guarda a prospecção do personagem (`Hero::prospecting`); o drop rola com ela no
  lugar da fixa de 100 (chance vezes `max(prospecção, 100)/100`; teto acima da prospecção não rola). `PROSPECTION` ficou
  como base.
- Prova real (volta 114): servidor release 4510/4511 com as tabelas de `~/DofusDados/servidor` (`--items`, `--start 25:48`),
  `--give Prova114:82:1` (amuleto 82, posição 0, vitalidade 4 pelo modelo); conta `sint114`, personagem `Prova114` nível 5.
  Antes de vestir: `As` com vida 70 de 70 e quadro com o coração em 70 (`~/quadros/volta114-antes2/0060-game-mapa25.png`).
  Cliente `--script 'inventario+vestir:82:0'`: `OM1|0` confirmado, e logo depois `As` com `74,74`. Quadro final
  (`~/quadros/volta114-depois2/0007-game-mapa25-janela-inventory-fim.png`): coração em 74 e o amuleto no espaço de
  equipamento, bolsa vazia. Achado da prova: `--give` ia sem os efeitos do modelo (a ficha não mudava); corrigido.
- Não feito: alcance do objeto não entra em nenhum campo da ficha (o `As` não tem campo de alcance; a luta usa
  `SPELL_RANGE` fixo); efeitos fora de característica (dano, resistência, etc.) não mudam nada; carga `Ow` (o cliente em
  Rust não lê; não enviada); os jatos saem no mínimo, não sorteados.
- `--give` (prova) põe o objeto com os efeitos base do modelo, como um item ganho na luta; antes ia sem efeitos e a ficha não
  mudava (achado da prova da volta 114).
- Testes sintéticos (efeitos inventados com as constantes, nenhum id real de modelo): leitura do texto e valor do quarto
  campo, soma e acúmulo, `As` depois de vestir e de tirar (vida máxima, PA, força), prospecção maior que o teto de um drop
  (`fight::tests::the_prospection_of_the_worn_objects_lets_a_higher_ceil_drop`), PA e PM do turno da luta vindos da ficha
  (`fight::tests::the_ap_and_mp_of_the_worn_objects_are_the_ones_of_the_turn`), `As` com a parte de equipamento
  (`retro-protocol/tests/map.rs`).

### 4t. Loja de NPC: comprar e vender (volta 115)

- Tabela `lojas.txt` (`--shops`, na pasta de dados, fora do repositório; um gerador fora do repositório a grava
  do dump, coluna `ventes` do `npc_template`, mais as listas de venda condicionais dos scripts de NPC, das quais só o
  NPC 564 depende do comprador). Uma linha por modelo de NPC que vende:
  `modelo_npc:modelo_item,modelo_item,...`, na ordem do arquivo; repetido sai uma vez. Modelo sem linha não vende.
  Duas linhas com o mesmo NPC são recusadas. Código: `shops::Shops`.
- Preço: o preço do modelo em `itens.txt` (`items::ItemTable`). Item sem linha na tabela de itens não entra na loja
  (nem preço, nem oferta). A oferta pode ter condições por comprador (spec 48 §3), em blocos separados por `|`:
  `modelo@preço@moeda@condição|...`; vale o primeiro bloco cuja condição é satisfeita, e a oferta cuja condição falha
  fica oculta. O NPC 564 tem ofertas liberadas pelo nível do ofício 41 (itens 1934, 1936, 1938/1941/1942/1943, 1939 e
  1940, nos níveis 1, 10, 30, 50 e 70), todas pelo preço da tabela; na referência não existe preço por jogador.
- `ER0|<ator>` (tipo 0 é a loja): abre a loja do NPC do mapa do personagem. Recusado (`ERE`) se: não há personagem
  escolhido ou mapa, há luta, diálogo ou outra loja aberta, o ator não é NPC do mapa, o modelo não vende nada com preço.
  Aberto: `ECK0|<ator>`, depois as ofertas (`EL`) visíveis para o comprador (pode ser nenhuma), com o preço e a moeda do
  bloco aplicável.
- `EB<modelo>|<quantidade>` (compra): quantidade maior que zero, modelo na loja e oferta visível para o comprador, preço
  conhecido; total = preço vezes quantidade; kamas do personagem têm de cobrir. Comprado: kamas descontadas, objeto no saco (`OAKO` com o objeto,
  `inventories.add`, empilha quando o modelo não tem efeito), ficha (`As`) e `EBK`. Sem kamas ou fora da loja: `EBE`, e
  nada muda. Sem loja aberta: nada é respondido.
- `ES<objeto>|<quantidade>` (venda): objeto do saco (não vestido) e quantidade maior que zero; cada unidade dá o preço
  do modelo na tabela dividido por dez (inteiro), vezes a quantidade: segue a regra de venda do jogo.
  Vendido: sai o `OR` (saco zerado) ou `OQ` (sobra), kamas somadas, ficha (`As`) e `ESK`. Recusado (`ESE`): objeto que não
  está no saco, sem preço, quantidade zero. Qualquer modelo com preço pode ser vendido (a loja não recusa por tipo).
- `EV` fecha: `EV` de volta, sem nada depois. Sem loja aberta, nada é respondido.
- Gravação: a cada compra ou venda, inventário e personagens (kamas) vão para o banco numa transação só (spec 49, §2);
  falha de gravação sai no terminal e a resposta fica.
- Testes sintéticos (tabela inventada, ids de modelo de 9101 a 9103 e NPC 7001, nenhum id real): abrir com ofertas com
  preço, outro NPC e segunda loja recusados, comprar com kamas (cobra e põe no saco), sem kamas ou sem preço (recusa e nada
  muda), vender (preço/10 por unidade, objeto some ou perde unidades), vestido e quantidade zero recusados, fechar.
- Não feito: prova real com o cliente. O roteiro do cliente headless (`--script`) só tem passos de item
  (`inventario`, `vestir`); falta um passo de loja para a prova. Também não feito: vender só o que a loja aceita, moeda
  em pontos de conta (T270, abaixo).
- **Preço e moeda por oferta (T270).** Uma entrada de `lojas.txt` pode ser `modelo@preço` ou `modelo@preço@moeda`
  (moeda positiva = modelo de item pago da bolsa, nunca o vestido; -1 kamas; -2 pontos da conta; preço vazio = o da tabela).
  O `EL` mostra o preço e a moeda de item da oferta; `EB` cobra do mesmo jeito. Item como moeda sem quantidade bastante na
  bolsa: `EBE` e nada sai. Pontos (T294): os pontos ficam na conta do banco (formato 14, spec 49 §16); `EB` cobra deles na hora e recusa (`EBE`, nada sai) quando faltam. Ofertas condicionais pelo comprador (T333): o bloco pode ter condição no fim (`item@@@JL41>29`); condição falsa oculta a oferta (`EL` e `EB`), e a referência não tem preço por jogador, só as ofertas do NPC 564 pelo nível do ofício 41 (tabela `lojas.txt` regenerada `gerar_tabelas_servidor.py --saida <pasta>`).
  Quantidade acima de 100000: sem resposta (como o jogo). Mascote (tipo 18) em quantidade maior que 1: aviso
  `texts::PET_ONE_ONLY` e nada muda. Testes em `session/shop.rs` e `shops.rs`.

### 4v. Troca entre jogadores (volta 119)

- Quem: dois personagens da mesma conexão de jogo ou de conexões diferentes, no mesmo mapa (ambos na lista do mapa, sem
  luta nem diálogo nem loja). Código: `trades::Trades` (estado: convites e trocas abertas, só de quem está no mapa) e
  `session::trade_*` (regra e troca). O estado vive em `Presence`, que já liga as conexões.
- `ER1|<personagem>`: pede a troca. Recusado (`ERE`) se o próprio personagem está ocupado (luta, diálogo, loja,
  convite ou troca aberta), se o outro não está no mapa, se está ocupado ou se é o próprio. Aceito: `ERK<pede>|<outro>|1`
  para os dois.
- `EA`: aceita o convite (só quem recebeu). Abre a troca para os dois: `ECK1|<o outro>`, cada um com o id do outro.
- `EMO+<objeto>|<quantidade>` e `EMO-<objeto>|<quantidade>`: põe ou tira objetos da bolsa na oferta. A quantidade é o total
  da oferta daquele objeto. Recusado em silêncio: objeto vestido ou de outra bolsa, quantidade zero, mais do que a bolsa
  tem, tirar o que não está na oferta. Aceito: `EMKO+` (ou `EMKO-`) para quem põe, `EmKO` para o outro (com modelo e
  efeitos do objeto).
- `EMG<kamas>`: a oferta de kamas deste lado (valor, não soma). Recusado em silêncio acima das kamas do personagem ou
  negativo. Aceito: `EMKG` e `EmKG`.
- Qualquer mudança de oferta (objeto ou kamas) tira o pronto dos dois: `EK0<personagem>` para os dois lados de quem
  estava pronto.
- `EK`: liga e desliga o pronto deste lado (`EK1<personagem>` ou `EK0<personagem>` para os dois). Com os dois prontos, a
  troca acontece de uma vez (`swap`): cada objeto muda de bolsa (empilha quando o modelo não tem efeito, como na
  recompensa de luta), as kamas trocam, a ficha (`As`) e o peso (`Ow`) saem para os dois, `OR`/`OQ` para quem perdeu e
  `OAKO` para quem ganhou, e a troca acaba (`EV` para os dois). Inventário e personagens são gravados.
- Se a conferência do momento da troca falha (objeto que sumiu, kamas que faltam), nada muda e a troca acaba com `EV`.
- `EV` com troca ou convite aberto: acaba para os dois, nada muda. Sem troca, `EV` segue o que já fazia (fecha a loja).
- Quem sai do mapa (troca de mapa, entrada numa luta ou desconexão) tem a troca ou o convite encerrados e o outro
  recebe `EV`: a saída do mapa passa por `Presence::leave`.
- Andar com a troca aberta é recusado (`GA` de recusa).
- Testes sintéticos (`session::tests::a_trade_*`, `leaving_the_trade_*`, `changing_the_offer_*`,
  `cancelling_before_*`, `refusals_*`, `a_player_who_left_*`; `trades::tests`): troca completa de objeto e kamas nos dois
  sentidos; sair no meio; mudar a oferta depois de pronto tira o pronto e não troca; recusas. Personagens e objetos
  inventados (nenhum id real).
- Não feito: prova real com dois clientes; teste de integração em `crates/server/tests/` com duas conexões de rede;
  recusa com mensagem própria (o protocolo não tem; o cliente fica como está); troca de objeto com efeitos mistos no
  mesmo lado (sai uma unidade por objeto, como `add`); troca com o banco e com o mercado.

### 4w. Grupo de jogadores (volta 122)

- **Estado**: `parties::Parties`, no `Presence` (campo `parties`), com um grupo = líder (personagem) e membros (conexão
  e personagem, até 8). Regra das sessões em `session::party_*`. O grupo não depende do mapa: trocar de mapa não tira
  ninguém; fechar a conexão tira (`Presence::close`, com os mesmos avisos da saída).
- **Convidar** (`PI<nome>`): o personagem de nome igual (sem diferença de maiúscula) precisa estar no jogo, em qualquer
  mapa. Os dois recebem `PIK<quem convidou>|<convidado>`. Recusa por `PIE<código>`, só a quem convidou: `n` (não está no
  jogo, ou é ele mesmo), `a` (o convidado já está num grupo ou tem convite aberto), `f` (o grupo de quem convida já tem 8).
  Quem convida sem grupo faz o grupo com os dois, quando o convite é aceito.
- **Aceitar** (`PA`, de quem recebeu): grupo novo: os dois recebem `PCK<líder>`, `PL<líder>` e `PM+` com os dois membros.
  Entrada em grupo: quem entra recebe `PCK`, `PL` e `PM+` com todos; os outros recebem `PM+` só com quem entrou. Quem
  convidou recebe `PR` (convite fechado). Se o grupo encheu depois do convite: quem convidou recebe `PIE f` e `PR`, e quem
  recebeu também recebe `PR`.
- **Recusar ou cancelar** (`PR`): de quem recebeu, recusa; de quem convidou, cancela. Os dois recebem `PR`.
- **Sair** (`PV`, sem número): quem sai recebe `PV` vazio; os que ficam recebem `PM-<quem saiu>` e, se o líder saiu, `PL`
  com o novo líder (o primeiro que sobrou). Se sobra um só, o grupo acaba: esse recebe `PV` vazio, sem `PM-`.
- **Expulsar** (`PV<personagem>`, só o líder): o expulso recebe `PV<id do líder>` (a expulsão, como `PV<quem>`); os
  outros, como na saída. Quem não é líder, ou o expulso que não está no grupo, não faz nada.
- **Desconexão**: sai do grupo como na saída (avisos iguais) e os convites dela são cancelados com `PR` ao outro lado.
- **Chat do grupo** (`BM$|<texto>|`): os membros recebem `cMK` com o canal `$`; quem falou recebe a própria linha de
  volta, como no mapa. Fora de grupo, nada. Texto vazio e corte de 200 caracteres, como no mapa (§4f).
- **Ficha do membro** (`PM`): id, nome, figura, as três cores (-1 para nenhuma), itens (vazio), vida e máximo, nível, e
  depois 100, 100 e 0 (iniciativa e prospecção, lado). O máximo é a base mais 5 por nível, sem o bônus de equipamento.
- **Conferido** com o comportamento do jogo: os formatos `PIK`,
  `PIE`, `PCK`, `PL`, `PM+`, `PM-`, `PV`; o líder passa para o primeiro que sobra quando sai; grupo que fica com um só
  acaba com `PV`; aceitar manda `PR` a quem convidou; grupo novo sai com `PCK`, `PL` e `PM+`.
- **Regras nossas**: limite de 8 membros (pedido da volta); `n` para convidar a si mesmo.
  Não conferido: as recusas `a` e `f` no jogo e a ficha do membro (a vida máxima sem equipamento).
- **Fora desta volta** (anotado): partilha de XP em luta de grupo e luta conjunta; `PM~` (mudança de vida ou nível do
  membro ao vivo: hoje a ficha sai só na entrada no grupo); seguir um membro; convite com condição de mapa ou de luta.
- **Testes**: unidade em `parties.rs` (formar grupo; entrar até 8 e o nono recusado; ocupado, convite aberto e a própria
  pessoa; recusa e cancelamento; só o líder expulsa; líder que sai passa a liderança; desconexão cancela e tira) e em
  `presence.rs` (fechar a conexão avisa o grupo); integração `crates/server/tests/party.rs` com três contas sintéticas
  (Arco convida Brisa, que aceita; Arco convida Caio, que recusa; `PIE n` para nome que não está no jogo; chat do grupo
  chega a Brisa e não a Caio; Brisa sai e Arco recebe `PV`).
- **Não feito**: prova real com dois clientes (roteiro `grupo:NOME` e `entrar-grupo`), que fica para a próxima volta.

### 4x. Luta em grupo: regras puras (volta 123)

- **Escopo desta volta**: as regras de luta em grupo como funções puras em `fight/`, com teste. A ligação no servidor
  (a luta guardada por mapa e não por conexão, o `GA903` que entra numa luta, a ordem de turnos com vários personagens
  e a partilha do `GE`) **não foi feita**: a `Fight` ainda é de um personagem só (`me`), guardada em `Session`.
- **Entrada numa luta já começada** (`join_refusal`): ordem das recusas, nossa: outro mapa, luta já começada (pronto),
  time cheio (`TEAM_MAX` = 8 na equipe 0). Conferido com o comportamento do jogo: o pedido é `GA903;<id do lutador>` (o alvo é o personagem que já está na luta); o jogo recusa quem
  está ausente, quem está morto e a luta com estado acima de 2 (depois do posicionamento). O código de erro do `GA903`
  não foi conferido, então não é codificado aqui.
- **Ordem de turnos** (`turn_order`): iniciativa do maior para o menor; empate: personagem antes do monstro; entre
  iguais, a ordem das listas (personagens, depois monstros). Regra nossa, não conferida no jogo.
- **Partilha de XP** (`share_xp`): regra do jogo, com palavras próprias. Cada vencedor
  recebe `(1 + sabedoria/100) * (bônus + rapport) * fator do grupo * xp do grupo / n`, com sabedoria = nível / 2 (sem
  atributo de sabedoria ainda), bônus pela contagem de personagens (§4n, T195), `n` = vencedores (até 8). Rapport = 0,6 sozinho; com
  mais de um, a razão entre os níveis dos perdedores e dos vencedores: 1 entre 0,9 e 1,1, o inverso acima de 1, no
  mínimo 0,01. Sem nível de perdedor, ninguém ganha. Com um vencedor, a conta é a mesma de `Fight::gain`.
- **Não feito**: drops por personagem com a prospecção de cada um; `GE` com uma entrada por personagem; volta de todos
  ao mapa; teste de integração com duas contas; prova com dois clientes.
- **Testes**: unidade em `fight/` (`group_rules_tests`): recusas e a ordem delas; turnos por iniciativa e empate;
  partilha de um e de dois vencedores; sem perdedor, nada.

### 4y. Luta guardada no servidor (volta 124)

- **Estrutura, sem comportamento novo**: a luta sai da `Session` e vai para `Fights` (`fights.rs`), no estado do servidor
  (`Shared.fights`, um `Mutex`, como a presença). A sessão guarda só o id da luta (`FightId`). A `Fight` tem `heroes`
  (lista de personagens da equipe 0; um por enquanto) no lugar de `me`, e cada ação diz o personagem que a faz (`hero`).
- **Ordem de turnos**: sai de `turn_order` (da volta 123). Os heróis entram com iniciativa máxima, porque ainda não têm
  iniciativa própria; assim o personagem joga primeiro, como antes, e a ordem dos monstros não muda.
- **Quem recebe**: `Presence::join_fight` liga o personagem à conexão da luta e `send_to_character` envia por personagem.
  As mensagens de uma ação vão à conexão de quem agiu (como antes) e aos outros personagens da luta, sem `GA;0`. Com um
  personagem não há outros: a rede fica igual, byte a byte.
- **Testes**: todos os testes existentes de `game-server` e `server` seguem com o mesmo esperado (nas chamadas de
  `fight/` entrou só o argumento do personagem). Novo: `a_fight_is_found_by_its_id_from_another_connection` (cria pelo
  registro, acha pelo id a partir de outra conexão, envia por personagem, sai do registro no fim).
- **Não feito (volta 124, feito na volta 125, §4z)**: `GA903`, partilha de XP no `GE`, drops por personagem, `GE` com
  uma entrada por personagem, volta de cada um ao mapa.

### 4z. Luta em grupo no servidor (volta 125)

- **Entrada, `GA903;<id>`** (`Session::join_fight`, `ClientMessage::JoinFight`): o personagem entra na luta do personagem
  `<id>` durante o posicionamento. Recusas por `join_refusal` (ordem: outro mapa, luta começada, time cheio de 8), e
  também alvo ausente ou morto (nosso). Recusa: `GA;0` (`ActionRefused`), a mesma resposta de um andar recusado; o código
  de erro próprio do `GA903` do jogo não foi conferido (a escolha está documentada aqui). Ao entrar, quem entra
  recebe `GJK`, `GP` e `GIC`; os outros da luta recebem `GIC` com a casa do novo; o mapa recebe `GM|-` do novo. Casa
  do novo: a primeira livre da equipe 0 (nossa regra).
- **Pronto**: a luta começa quando **todos** os personagens da equipe 0 estão prontos (`GR1`); `GR0` tira o pronto antes
  do começo (`Fight::set_ready`). Com um personagem, nada muda.
- **Turnos**: a ordem é a de `turn_order`, com os personagens na ordem em que entraram (todos com iniciativa máxima, como
  antes; `Fight::join_hero` põe o novo depois dos que já estão). Cada personagem joga o seu turno (`GA001`, `GA300`,
  `Gt`) e os outros o recebem por `send_to_character`. O monstro mira o **primeiro personagem vivo** da equipe (nossa
  regra; o mais perto não foi feito).
- **Fim** (`Session::after_fight`): cada personagem da equipe 0 é vencedor numa vitória (os mortos entram com
  `dead = 1`). A partilha de XP é `share_xp` por personagem (`Fight::gains`, com a soma dos níveis dos monstros como
  nível dos perdedores); kamas, uma rolagem por monstro com a semente do personagem. Drops por personagem com a
  prospecção de cada um (`Fight::items_for`; o primeiro usa a semente da luta, os outros uma semente derivada). `GE` com
  **uma entrada por personagem**, e cada um recebe o `GE` com o cabeçalho do próprio id. Cada um recebe `GDM` (`MapData`)
  e volta à casa em que lutava (`world.places`); o grupo de uma luta vencida sai do mapa, o de uma derrota volta, como
  antes. Derrota: todos voltam pelo mesmo caminho.
- **Sessões dos outros**: ficam ligadas à luta até ela acabar. Quando a luta acaba em outra conexão, a sessão de cada
  personagem solta a luta e pega o lugar de `world.places` no próximo pedido (`Session::handle`); o cliente pede `GI`
  para entrar no mapa, como depois de uma saída.
- **Campos novos da `Fight`**: `map` e `group` (o mapa e o grupo de monstros da luta, ajustados por `meet_group`; saem
  da `Session`), `ready` (quem disse pronto) e `prospects` (a prospecção de cada personagem).
- **Testes**: `a_second_character_joins_the_placement_and_the_fight_starts_when_all_are_ready` (`session/`): dois
  personagens entram no posicionamento, a recusa para o terceiro depois do começo, pronto só de um não começa, turnos
  alternados (o outro não passa na vez de um), `GE` com duas entradas (`me` de cada um), XP igual e positivo para os dois,
  e volta de ambos ao mapa. `group_rules_tests` seguem valendo.
- **Integração por rede** (volta 126, `crates/server/tests/group_fight.rs`): duas contas sintéticas no mapa sintético com
  um grupo de dois monstros fracos (tabelas no diretório temporário; monstros sem PM e de vida 1). Arco ataca o grupo,
  Brisa manda `GA903;<Arco>` e entra, os dois ficam prontos, turnos (lançar e passar) até vencer; cada um recebe `GE`
  com duas entradas, volta ao mapa (`GDM`) e o banco guarda o XP e as kamas de cada um. Em outro teste,
  com duas contas, `GA903` depois do começo é recusado (`GA;0`) e Brisa segue no mapa.
- **Não feito**: prova com dois clientes (passo `juntar:NOME` no cliente não escrito); código de erro do `GA903` no jogo; monstro que mira o mais perto.

## 5. Testes

- Unidade, `crates/game-server/src/session/`: saudação; nada antes do bilhete; lista só da conta; escolha própria
  aceita e alheia recusada; bilhete inválido, usado, de outro servidor e segundo bilhete recusados; criação aceita
  com a lista; recusas de criação com o motivo (nome repetido sem maiúscula, classe 0 e 13, cor inválida, conta
  cheia, personagem já escolhido); apagar aceito com ids e lugares remanejados; apagar recusado (nível 20, outra
  conta, id inexistente, linha inválida).
- Unidade, `crates/game-server/src/characters.rs`: leitura do texto antigo (linhas, ids, cores, erros com número da
  linha); criação grava a linha nova no banco e mantém as outras; recusas de nome, classe e conta cheia; apagar tira o
  personagem do banco, desce os ids e os lugares.
- Unidade, `crates/game-server/src/session/` (entrada): `GC1` só depois de escolher; o mapa e a data vêm do índice;
  o personagem é o ator na casa dele; mapa do próprio lugar vence o inicial; mapa fora do pacote não tem resposta.
- Unidade, `crates/game-server/src/session/` (andar): caminho válido respondido, casa final só depois do `GKK` e
  nova conexão na casa nova; casa não andável e trecho fora da linha recusados (`GA;0`); segundo andar espera o
  primeiro; `GKK` de outra ação não move ninguém.
- Integração, `crates/game-server/tests/flow.rs` (`walk_is_checked_by_the_server...`): com o pacote sintético, o
  `headless-client` anda até uma casa vizinha; uma casa de parede mandada sem conferência é recusada; uma conexão nova
  acha o personagem na casa do andar.
- Unidade, `crates/game-server/src/maps.rs`: nome do arquivo, arquivo de chaves, `--start`, índice a partir de uma
  pasta de pacote (com mapa em dobro recusado).
- Integração, `crates/game-server/tests/flow.rs`: login e jogo no mesmo processo, em portas livres, com o
  `headless-client` (biblioteca): login até o endereço e bilhete, depois a lista, a escolha e a confirmação. Conta
  alheia recusada na escolha. Bilhete inválido e bilhete reusado recusados. Entrada: `probe` com o pacote sintético
  termina no mapa configurado, com o personagem na casa configurada.
- `server-common`: bilhete de uso único (no `tickets`) e gerador.

### 4u. Destruir objeto e peso (volta 118)

- `Od<objeto>|<quantidade>` (cliente): tira a quantidade da bolsa; o objeto sai quando não sobra nenhum, e quantidade acima do que há tira tudo (como o jogo). Recusado com `OdE` quando o objeto não é do personagem, está vestido (posição 0 a 15), a quantidade é 0, o personagem está em luta ou o objeto não existe. Aceito: `OR<objeto>` (saiu) ou `OQ<objeto>|<restante>`, depois `As` e `Ow`. Gravado em `inventarios.txt`. Código: `session::destroy_item`.
- Peso (`Ow<usado>|<máximo>`): usado = soma, sobre os objetos da bolsa e os vestidos, do peso do modelo (`itens.txt`) vezes a quantidade. Máximo = 1000 mais 5 por ponto de força dos objetos vestidos, nunca abaixo de 1000, mais 9000, como o jogo soma. Constantes `POD_BASE` e `POD_EXTRA` em `session/`; código `session::pods_of`. Ainda fora da conta: força base (o servidor não guarda a característica base), PODS dos objetos e ofícios.
- `Ow` sai ao entrar no mapa (`GI`, depois de `As`) e depois de cada mudança do inventário: `OM` (vestir e tirar), compra, venda, destruição e a luta vencida que põe itens na bolsa (o peso, depois do `GE`).
- Cliente: o `Ow` já era lido (`S::Pods`, `state.rs`) e a barra de carga já era preenchida. A janela de inventário escreve `usado/máximo` no rótulo do peso (`Label#2`, `ui_roles::text::PODS`). O rótulo fixo "Peso" saiu da janela: ele pintava por cima do número (prova real: a primeira volta mostrou "Pods" e nenhum número; sem o rótulo, `4/10000`). A palavra Pods não aparece mais no rótulo.
- Testes sintéticos: `session::tests::destroying_takes_the_quantity_and_refuses_worn_or_strangers_and_pods_follow_weight_and_strength` (quantidade, objeto inteiro, as recusas, peso e força do cinto de 3 de força); os testes de compra, venda, entrada e movimento passaram a aceitar o `Ow` novo; `ui_roles::tests::the_inventory_window_writes_the_pods_number_on_the_weight_label` prova o rótulo; `session::combat::tests::a_won_fight_that_gives_an_item_sends_the_new_weight` prova o `Ow` da luta vencida.
- Não feito: `OU`, largar no chão, força base e PODS na conta do máximo.

## 5b. Prova ponta a ponta (volta 83)

Teste `crates/server/tests/end_to_end.rs` (`create_enter_walk_reconnect_and_delete`): sobe o login e o jogo em portas
livres do próprio processo, como o binário `server`, com um banco temporário (`--store`) e um pacote
sintético (dados inventados, feitos no teste). Dirige a conversa com o `headless-client` (biblioteca, para o login e
os tipos) e com as mensagens do `retro-protocol`. Roteiro coberto, nesta ordem:

1. Login e escolha do servidor; lista vazia (`AL` → `ALK` sem personagem).
2. Criação (`AA` → `AAK`) e lista com o personagem (`ALK`); o personagem entra no banco.
3. Escolha (`AS` → `ASK`), entrada (`GC1` → `GDM`, `GI` → `GDK`) e personagem na célula de partida.
4. Um passo (`GA001` → `GA`), confirmado pelo servidor e enviado com `GKK`; a célula final fica gravada no banco,
   no mesmo personagem. A conferência é um `GI` depois do `GKK`, que só responde depois do fim do passo.
5. Nova conexão (novo bilhete): entra na célula guardada.
6. Apagar (`AD` → `ALK` vazia) de conexão que não escolheu o personagem; o personagem sai do banco; apagar de novo
   responde `ADE`.

Não coberto: resposta secreta e saídas de mapa (os outros jogadores e o apagar de personagem ligado estão no §5c).

## 5c. Dois jogadores no mesmo mapa (volta 84)

Teste `crates/server/tests/presence.rs` (`players_on_the_same_map_see_each_other_and_a_character_in_the_game_is_kept`):
duas contas sintéticas (`alfa`, `bravo`) no mesmo mapa sintético, e uma terceira conexão da conta `alfa`. Roteiro:

1. `alfa` entra com Arco e fica sozinho no mapa (a resposta só traz ele).
2. `bravo` entra com Brisa: a resposta traz Brisa e Arco; `alfa` recebe `GM|+` de Brisa.
3. Brisa anda; `alfa` recebe a mesma ação (`GA`) que Brisa recebeu.
4. Brisa sai (conexão fechada); `alfa` recebe `GM|-` de Brisa.
5. A terceira conexão de `alfa` apaga Arco, que está no jogo: `ADE`. Depois que `alfa` cai, o apagar passa; a
   repetição é curta porque o fechamento da conexão é visto um pouco depois, e a lista de `alfa` fica só com Dani.

## 5d. Troca de mapa por saída (volta 85)

Teste `crates/server/tests/exits.rs` (`walking_onto_an_exit_changes_the_map`): dois mapas sintéticos ligados (o primeiro
tem uma saída, para a direita, no mapa seguinte), arquivo de saídas escrito a partir das saídas dos mapas sintéticos e
duas contas. Roteiro:

1. `alfa` cria Arco, que entra no primeiro mapa na casa vizinha à saída (casa inicial do teste); `bravo` cria Brisa,
   entra na mesma casa e vê Arco.
2. Arco anda até a casa de saída e o cliente acaba o passo (`GKK`): a resposta é o `GDM` do mapa de destino.
3. Brisa recebe `GM|-` de Arco.
4. Arco pede o conteúdo (`GI`): está na casa de chegada do mapa de destino.
5. Nova conexão de `alfa`: entra no mapa de destino, na casa de chegada; o banco tem o mapa e a casa com esses valores.

## 6. O que falta do S2

- Apagar com resposta secreta (nível 20 ou mais): depende de guardar a resposta no banco (a tabela `character` não a tem, spec 49 §3). (O registro de
  conexões e a recusa de apagar personagem ligado estão feitos, §4d.)
- Criação com aparência, equipamento e nome de classe reais (S5).
- Mensagens depois de entrar: tudo que o cliente manda na tela de jogo (`GI` de novo, `BD`, pedidos de informação)
  é ignorado sem resposta. Ações de célula (S4), outros atores (os NPCs já entram, §4g) e objetos (S3, S5). Saídas de mapa feitas (§4e), mas
  só com a tabela de `--exits`; nenhuma carga de saídas do pacote, porque o pacote não as traz.
- Personagens com equipamento e aparência real (S5).
- Gravação no banco: o lugar (§4c), a criação e a remoção (§3b) já gravam (spec 49, §6). A gravação ainda é feita com a
  lista travada (`Shared.characters`), uma conexão por vez; não há mais de um processo gravando (o redb trava o arquivo).

## 7. Desconexão numa luta

Quando o jogador de um lutador cai no meio da luta, o jogo não tira o lutador da luta. O que o jogo faz (regra do código
de referência; a pesquisa em fontes da comunidade não trouxe uma regra concreta sobre isso, então não há divergência
a anotar):

1. A luta segue. O lutador continua no mesmo lugar, com a vida e os buffs que tinha.
2. Marca: o lutador fica desconectado com 20 turnos de contagem, e a luta recebe o aviso de desconexão (`Im1182`, com o
   nome do personagem e `~20`). Só o primeiro aviso conta: uma segunda marca sem reconexão não manda aviso de novo.
3. Se a vez era dele, o turno passa na hora, como se ele tivesse passado.
4. Nas vezes seguintes, quando a vez dele começa, a contagem desce uma. Se ainda sobra turno, a luta recebe o aviso
   `Im0162` com o nome e o que falta. A vez dura o tempo de turno do jogo mais 2 segundos (30 s e 2 s por padrão, ou
   seja, 32 s), e depois passa sozinha, sem ação do lutador.
5. Quando a contagem chega a zero na vez dele (a vigésima vez que a vez começa, cerca de 10 minutos com o tempo padrão),
   o jogo tira o lutador da luta: ele morre, a equipe pode perder, e o personagem sai do jogo. Não portado (§9).
6. Cinco desconexões na mesma luta fazem o lutador abandonar a luta (a saída é a de abandono, com a mensagem `1182`
   para a luta). No modo heroico essa regra não vale. Não portado (§9).
7. Se a desconexão acontece na colocação (a luta ainda não começou), o jogo só marca o lutador e avisa; não há vez para
   passar. Quando a luta começa, a contagem vale como nas vezes acima.

O que o servidor faz nesta rodada:

- Itens 1 a 4 e 7: a marca, o aviso `Im1182` e a passagem da vez (`Fight::disconnect`); o aviso `Im0162` e o tempo de 32 s
  da vez de um lutador desconectado, com o passe da vez pela luta (`Fight::away_tick`, chamado pelo relógio do servidor
  a cada segundo). Os demais lutadores recebem os avisos pela ligação que cada um joga (`Presence::send_to_character`).
- A ligação do personagem que cai é fechada. A luta não é encerrada e o personagem deixa de ouvir a luta
  (`Presence::close` tira a ligação da luta), mas continua na luta até a reconexão (§8).

## 8. Reconexão numa luta em andamento

Quando o personagem entra de novo no jogo e ainda está numa luta, o jogo não manda o mapa comum. Manda a luta, só para
ele, nesta ordem (regra do código de referência):

1. O mapa está pronto (`GDK`, aqui `MapComplete`).
2. O aviso de reconexão para a luta (`Im1184`, com o nome do personagem). Os outros lutadores recebem; ele não.
3. O estado da luta: `GJK` com o estado 3 (luta ativa), ou com o estado 2 se a luta ainda está na colocação (aí vêm os
   lugares, `GP`, e as posições, `GIC`).
4. A ficha do personagem (`Stats`).
5. Os lutadores (`GM` da luta, aqui `MapActors` com as linhas dos lutadores, com vida, célula e time).
6. Na luta ativa: o início (`GS`, aqui `FightStarted`), a ordem dos turnos (`GTL`, aqui `TurnOrder`) e a vez de quem
   joga agora (`GAMETURNSTART`, aqui `TurnStarted`).
7. Os estados de cada lutador (`GA7;950` com `,1`, pelo helper `Fight::resent_states`, §12 de 47). A ordem é a dos times:
   primeiro o time 1, depois o time 0.
8. Os buffs de cada lutador: primeiro os dos personagens (time 0), depois os dos monstros (time 1); dentro de cada time, a
   ordem dos lutadores e a dos buffs. Para cada buff sai, antes, o `GIE108` do aviso de chatiment (788 com o argumento
   125), quando ele existe, e depois o `GIE` do buff com os turnos guardados (999 quando o buff dura a luta toda).

A reconexão zera a contagem de desconexão do lutador e o tira da situação de desconectado: a partir daí a vez dele é
dele de novo. A entrada de um personagem novo numa luta começada continua recusada (regra nossa, §12 de 47); só a
reconexão é que volta à luta.

O que o servidor faz nesta rodada: `Fight::rejoin` (os pacotes da luta, com `resent_states` e `resent_buffs`) e
`Session::rejoin` (ligada ao `GI`, sem mandar o mapa comum nem pôr o personagem no mapa). O mapa comum não é mandado,
porque o jogo também não o manda nesse caso.

## 9. Pendências de desconexão e reconexão

1. Remoção no zero (§7 item 5): o servidor não tira o lutador da luta. Quando a contagem chega a zero, a vez continua
   passando pelo tempo de 32 s, sem fim. Falta: morte, perda da equipe e a saída do personagem do jogo.
2. Cinco desconexões (§7 item 6): não portado; pede a saída de abandono, que ainda não existe no servidor sem o fim
   da luta.
3. Fim da luta causado por um passe de desconexão ou do relógio: o servidor não distribui o `GE` de fim (ganho, ficha,
   itens). Hoje o fim distribuído só sai de uma ação de jogador. A luta fica encerrada no registro, sem o `GE`.
4. Tempo de turno para os lutadores conectados: o servidor não tem tempo de turno para quem joga (o `GT` só vem do
   jogador). Só o lutador desconectado tem o relógio de 32 s.
5. Tempo no `GAMETURNSTART` da reconexão: resolvido na §18 (o servidor manda o tempo que resta da vez).
6. Pacote de time do personagem (`Gt<líder>|+<id>;<nome>;<nível>`, `Fight::team_packet`): portado. Sai logo depois do `GJK`,
   antes da ficha; o líder é o primeiro personagem da luta. Formato lido do código de referência, não confirmado com um
   cliente real.
7. Colocação com estados de porte: portado (`Fight::placement_states`). Na reconexão durante a colocação, todos os
   lutadores recebem `GA;950;<id>;<id>,8,0` e `GA;950;<id>;<id>,3,0` (carregado e carregador, desligados).
8. Buffs 149 e 150 na reconexão: portado em `Fight::resent_buffs`. Antes do `GIE` de um buff 149 sai
   `GA;149;<lançador>;<alvo>,<figura>,<valor>,<turnos>` (figura de origem do lutador) e antes do de um buff 150 sai
   `GA;150;<lançador>;<alvo>,<turnos>`. O servidor ainda não põe buff 149 por nenhum feitiço; só o ramo existe.
9. Armadilhas e glifos: o servidor não tem nenhum, então a reconexão não manda nada deles.
10. Desconectado não confirmado com um cliente real: o aviso `Im0162`, o tempo de 32 s e a ordem dos pacotes da reconexão
    vêm do código de referência. Confirmar com um cliente real.

## 10. Testes desta rodada

Em `crates/game-server/src/fight/`:

- a marca de desconexão de quem tem a vez passa a vez, e o aviso `Im1182` vai para a luta;
- a contagem desce uma a cada vez do lutador desconectado; o aviso `Im0162` sai com o que falta;
- o passe por relógio só vem depois de 32 s da vez, e não antes;
- `resent_buffs` manda, por lutador, os buffs dos personagens antes dos monstros, com o `GIE108` antes do `GIE`;
- `rejoin` numa luta ativa manda o estado 3, a ficha da luta, o início, a ordem, a vez e os estados; limpa a marca.

Em `crates/game-server/src/session/`, com dois clientes sintéticos (dois personagens numa luta):

- o cliente que cai deixa a luta marcada, o outro recebe o `Im1182`, e a luta segue;
- o personagem que volta recebe os pacotes da luta na ordem da §8, e não recebe o mapa comum.

## 11. Saída do personagem quando a contagem chega a zero (volta 126)

Esta seção fecha o item 1 da §9 (a remoção no zero). Regra do código de referência, sem fonte da comunidade que a confirme
ou a desminta (duas buscas em francês não acharam nada sobre isso):

1. A contagem desce a cada vez que a vez do lutador começa (§7 item 4). Quando ela chega a zero nessa vez (a vigésima), o
   jogo não manda o aviso `Im0162` com zero: ele tira o lutador da luta.
2. O lutador morre: a vida vai a zero, e as invocações dele morrem com ele.
3. Se a vez era dele, a vez passa, como no abandono da §12 (os monstros jogam, se for o caso).
4. Se a luta acaba (uma equipe sem lutador vivo), a luta termina na forma da §13.
5. O personagem sai do jogo: a conta é desligada depois da luta. Ao voltar, ele não entra mais na luta (a reconexão da §8
   não o acha), e o servidor não o põe mais na luta.

O que o servidor faz nesta volta: `Fight::leave` mata o lutador, passa a vez se era dele, marca-o como saído e tira a
contagem; `Fight::away_clock` devolve um `AwayTick` com a marca `gone` quando a contagem chegou a zero, e o relógio chama
`Fight::leave_away` (que usa `leave`) no lugar do passe por tempo. A luta que não acaba continua, e os demais lutadores
recebem o estado dos lutadores (`GTM`, com o morto), ou a passagem da vez.

Pendências desta seção:

- A morte é mandada só pelo estado dos lutadores (`GTM`), como nas outras mortes: o pacote de ação de morte (`GA` 103) não
  foi achado na tabela de ações, e não é mandado.
- O personagem que sai recebe, no fim, a mesma ficha e o mesmo ganho que um lutador vencedor ou perdedor recebe (§4n,
  §4r): o jogo não foi conferido nesse ponto com um cliente real.
- Efeitos de perda de luta do jogo (energia gasta, desgaste de arma com a estatística de resistência, mascote e familiar)
  são aplicados pelo jogo a todo perdedor, inclusive a quem caiu. Não portados: a energia não existe no servidor ainda.
- O mapa de fim de luta (uma ação de fim de luta do mapa, por exemplo a de certos mapas de masmorra) não é aplicado.

## 12. Abandono por desconexões na mesma luta (volta 126)

Esta seção fecha o item 2 da §9. Regra do código de referência:

1. O jogo conta as desconexões de cada personagem numa luta. Cada marca da §7 soma uma; a reconexão não tira a conta.
2. Quando o personagem cai de novo e já tem cinco desconexões, o jogo não o marca: ele abandona a luta. A saída é a da §11
   (ele morre, a vez passa se era dele, a luta acaba se for o caso, e a conta sai do jogo). Não há aviso `Im1182` nem
   `Im0162` nessa vez.
3. Assim, a sexta desconexão é a que faz o abandono. O texto que o jogo manda aos lutadores fala em "mais de 5 vezes", o
   que bate com isso.
4. O modo heroico do jogo tira essa regra. O servidor não tem modo heroico, então a regra vale sempre.

O que o servidor faz nesta volta: `Fight::disconnect` conta as marcas (`disconnections`), e na sexta chama `Fight::leave`
numa luta começada. Na colocação a regra não é portada (§12 pendência 1).

Pendências desta seção:

1. Abandono na colocação: o jogo tira o personagem da colocação por outro caminho (com o pacote de saída da colocação, que o
   servidor ainda não tem). Não portado: na colocação, a sexta desconexão só marca como as outras.
2. O texto do aviso que o jogo manda aos lutadores no abandono (uma mensagem de conversa, não um código `Im`) não é
   portado: o texto não foi conferido com um cliente real.
3. As buscas na comunidade não confirmaram nem desmentiram o número de cinco (ou seis) desconexões. Seguimos o código.

## 13. Fim da luta sem ação de jogador (volta 126)

Esta seção fecha o item 3 da §9. Quando a luta acaba por um passe de desconexão, por um passe do relógio, pelo abandono
(§12) ou pela saída no zero (§11), o jogo termina a luta do mesmo jeito que ao fim de uma ação de jogador. Cada personagem
conectado recebe o seu `GE` (o cabeçalho traz o nome de quem recebe, como na §4o), com o ganho, a ficha, os itens, e os
pacotes de nível e de ficha, e depois o mapa para voltar. O personagem que está fora do jogo não recebe pacote, mas o ganho
e a posição dele são guardados, como nas outras lutas.

O que o servidor faz nesta volta: a parte de fim da luta de `Session::after_fight` foi tirada para uma função que serve aos
dois casos (`conclude`). Um fim sem ação de jogador passa por `end_without_action`, que manda o `GE` a cada personagem
conectado da luta (`Presence::send_to_character`). O relógio de `net.rs` passa a rodar com todas as travas do servidor (a
mesma ordem de `with_world`), porque o fim precisa de personagens, inventários e mapas.

Pendências desta seção:

1. Colocação: a luta que acaba na colocação não é encerrada por este caminho (o jogo acaba a colocação por outro caminho).
2. O `GE` com o tipo de perdedor ou vencedor (`getGE(1)` ou `getGE(2)` do código de referência) não é separado: o servidor
   manda o mesmo formato a todos, como já fazia.

## 14. Testes desta rodada (volta 126)

Em `crates/game-server/src/fight/`:

- a saída no zero: o lutador morre, a vez passa se era dele, e a luta segue sem ele (`find_by_hero` não o acha mais);
- o abandono na sexta desconexão: a quinta ainda marca, a sexta tira o lutador da luta; a contagem da sexta não manda
  aviso;
- a contagem chega a zero só na vigésima vez que a vez começa (a décima nona ainda manda `Im0162` com 1).

Em `crates/game-server/src/session/`, com clientes sintéticos:

- a contagem de um personagem que cai chega a zero: ele sai da luta, o outro lutador recebe a passagem da vez, a luta segue,
  e o personagem que volta não entra na luta (recebe o mapa comum);
- o relógio que acaba a luta manda o `GE` ao personagem conectado;
- a sexta desconexão que acaba a luta manda o `GE` ao personagem conectado, e a luta sai do registro.

## 14b. Contagem e tamanho dos grupos do mapa (volta grp-2)

Esta seção muda a regra de §4i e §4p nos dois pontos abaixo. Ela segue o formato de `grupos-mapas.txt` de
`46-formato-de-dados.md` §6.16. Fecha **P-G2** e **P-G3** daquela seção.

**Contagem (P-G2, fechada).** O número de grupos aleatórios de um mapa é o campo `grupos` da linha. Zero ou menos (o
`-1` que o dump antigo dava) quer dizer nenhum grupo: o mapa não recebe grupo, e não entra na lista de mapas com grupo.
Um mapa sem candidato também não recebe grupo, porque o sorteio só tira monstro da lista de candidatos. Até 50 grupos,
como antes. A regra antiga (sem valor ou menor que um, um grupo) sai. O jogo não cria grupo com número zero ou menor.

**Tamanho (P-G3, fechada).** O tamanho de cada grupo aleatório é sorteado entre o `tamanhoMín` e o `tamanhoMáx` da
linha, com a mesma chance para cada número do intervalo (os dois inclusive). O campo `tamanhoFixo` não entra nesse
sorteio: grupo aleatório não tem tamanho fixo no jogo, e o campo sai `-1` no arquivo dos scripts. O servidor lê o campo
para manter o formato, e não o usa.

Quando o sorteio não cai de 1 a 8 (o intervalo vazio, com mínimo maior que máximo, dá zero; um máximo acima de 8 dá
números de 9 para cima), o jogo não usa esse número. Ele sorteia o tamanho de outra forma: uma curva normal (média zero,
desvio um) cortada entre -4 e 4 por novo sorteio, e o tamanho é o arredondamento de 5 mais esse valor, que sai de 1 a 9.
O servidor faz o mesmo. Os scripts reais dão intervalos de 1 a 8, então essa curva não aparece nos dados atuais; ela
fica para quando um dado a pedir.

**Grupo fixo (parte do servidor, pendente).** O arquivo já traz os grupos fixos de cada mapa (campo opcional de
`46-formato-de-dados.md` §6.16), e o servidor os lê e guarda. Ainda não os põe no mapa: a colocação (casa dada ou
sorteada, um grau sorteado por monstro, e o tempo de reaparecimento) fica para a próxima volta do servidor.

**Pendências desta volta**
- **Alinhamento (pendente).** O jogo só sorteia, para grupo aleatório, monstro de alinhamento neutro, e um grupo sem
  candidato neutro sai vazio. `monstros.txt` não traz o alinhamento; o servidor ainda sorteia qualquer candidato.
- **Grupo fixo no limite (pendente).** O jogo soma os grupos fixos duas vezes ao conferir o limite de grupos do mapa.
  O servidor ainda não tem grupo fixo no mapa, então nada disso se aplica.
- **Monstros extras (P-G5, pendente).** Continuam fora, como em §4i.

**Testes sintéticos** (ids e valores inventados): contagem zero e -1 não põe grupo; o tamanho fica no intervalo, e o
campo de tamanho fixo não muda o sorteio; intervalo vazio cai na curva e fica entre 1 e 9; linha com grupo fixo e sem
candidato, e linha com grupo fixo depois dos candidatos, são lidas com a célula e os graus.

## 15. Energia do personagem (volta nrg)

Esta seção porta a energia, que a §11 deixou de fora (lá ela aparece só como pendência). Regras do código de referência.
Uma busca na comunidade (um guia de combate em francês) confirmou duas delas: a energia cai a cada luta perdida, e a zero o
personagem vira fantasma. Onde a comunidade fala de outro fator (o nível de alinhamento), seguimos o código de referência
e anotamos a diferença nas pendências.

1. Campo. O personagem tem energia de 0 a 10000. Personagem novo começa com 10000. Linha do texto antigo sem energia (8,
   10 ou 13 campos) vale 10000. Na ficha (`As`), a energia sai como `atual,máximo`, com o máximo 10000; uma
   energia de morto (abaixo) sai como ela é guardada.
2. Perda numa luta perdida. Cada personagem da equipe que perdeu perde `10 × nível` de energia, com o nível que tem antes
   do fim. Quem saiu da luta morto (§11) também perde, e a perda é a mesma; o servidor ainda faz essa perda no fim da luta,
   não na hora da saída (pendência 6). Nas lutas que o servidor tem (contra grupo de monstros) não há outro cálculo: o
   jogo tem um multiplicador de agressão e um bônus fixo de 3000 para a luta de percepteur, que não se aplicam aqui. (O código de referência
   calcula o multiplicador de agressão com divisão inteira, o que dá 1: nada muda.)
3. Limite. A energia não desce de zero: a perda maior que a energia que resta deixa zero.
4. Aviso. O jogo manda `Im034` com o valor da perda, cheio, mesmo quando ela leva a energia a zero. O aviso vai antes do
   pacote de fim da luta (`GE`), só para o personagem conectado.
5. Vida. O personagem que perdeu e ainda tem energia fica com 1 de vida (a vida que o jogo guarda depois da luta). Quem
   ficou sem energia não muda de vida aqui.
6. Zero. Quando a perda deixa a energia em zero, o jogo põe o personagem no estado de morto: a energia guardada vira `-1`,
   que é o valor do código de referência para esse estado. O servidor guarda o `-1`, e nada mais do estado (pendência 1).
7. Ficha. Cada fim de luta manda a ficha de cada personagem (`As`, como já mandava) com a energia nova.
8. Gravação. Com o ganho da luta, a energia vai para o banco (tabela `character`, spec 49 §3). No texto antigo ela era o
   14º campo, `:xp:kamas:vida:energia`; linhas de 8, 10 e 13 campos (texto antigo) continuam valendo, com energia máxima. A energia só muda no fim de
   uma luta, e esse fim sempre grava o `xp`, então a energia nunca precisa de uma linha sem `xp`.

O que o servidor faz nesta volta: o módulo `energy` tem as regras puras (valor máximo, perda por nível, o que a perda deixa,
o valor de morto). `Character` ganha o campo `energy`; `characters.rs` lê e grava o 14º campo; `conclude` aplica a perda a
cada personagem da luta quando o grupo venceu (equipe 0 sem lutador vivo) ou quando ele saiu morto, manda o `Im034` e põe a
vida em 1 quando ainda há energia; a ficha (`sheet`) sai com a energia. Em `retro-protocol`, `Stats::with_energy` põe a
energia no par do `As`.

Pendências desta seção:

1. Estado de morto (energia `-1`): o servidor guarda o valor e não faz o resto do estado do jogo: o pacote de morte
   (`M112`), a aparência de morto (a classe com o 3 no lugar do sexo), o fim de bloqueio na luta e a ressurreição. A
   ressurreição do jogo vem de uma estátua de fênix ou de um sacerdote, e o servidor não tem nenhum dos dois.
2. Fantasma (energia zero ao entrar): o jogo põe o estado de fantasma (aparência 8004, lentidão, sem agressão) quando um
   personagem com energia zero entra no jogo ou é carregado. O servidor nunca guarda zero (vira `-1` no fim da luta), então
   esse caminho não existe ainda. Quando existir, a lentidão de fantasma (-40) precisa de conferência com um cliente real.
3. Ponto de salvamento: o perdedor com energia volta ao ponto de salvamento (o jogo o manda para lá, com a vida em 1). O
   servidor ainda não guarda ponto de salvamento. O personagem fica na célula da luta, no mapa da luta, como na §13.
4. Desgaste da arma: o jogo tira 1 de resistência da arma (estatística de resistência, código 812 no código de referência)
   a cada luta perdida, e a arma com zero some (aviso `Im160`). O servidor faz isso na arma vestida (tipos 1 a 8) quando a
   luta é perdida: o texto de resistência (spec 48 §9, `32c#0#0#0#valor` ou `32c#valor#0#0#0#valor`) desce um; em 1 ou
   menos a arma sai (`OR`) e vai `Im160`. Arma sem esse texto, objeto na bolsa e luta ganha não mudam. O aviso sai depois
   do `GE`, com os outros avisos do objeto.
5. Mascote e familiar: o jogo tira o mascote do personagem que perde e manda o familiar para o `looseFight`. O servidor não
   tem mascote nem familiar.
6. Saída no meio da luta: a perda de quem sai (§11) é feita no fim da luta, não na hora da saída. Com o mesmo valor, mas a
   energia muda mais tarde; não há ação do jogo que dependa disso antes do fim.
7. Recuperação: o jogo recupera energia de duas formas. Na taverna, o personagem ganha 1 de energia por segundo passado no
   mapa de taverna (o cálculo é feito ao sair dele, até o máximo). Com itens de energia (efeito 139 e a ação de energia de
   script), a energia sobe pelo valor do efeito. Não portado: o servidor não tem a lista de mapas de taverna nem os efeitos
   de energia dos objetos.
8. Diferença entre fontes: a comunidade diz que a perda cresce com o nível de combate e com o nível de alinhamento; o código
   de referência só usa o nível. Seguimos o código: o alinhamento não existe no servidor ainda.
9. Honra: o jogo tira honra em luta contra outro personagem. As lutas do servidor são contra grupo, então nada se aplica.

Estado em 18/12 (volta T268): as pendências 1 a 9 estão fechadas pelas §22, §23 e §36 (morto e fantasma, ponto de salvamento,
desgaste da arma, mascote pelo `pet_loses_fight`, recuperação na taverna e por objeto, honra pela §29); a pendência 6 fica
como escolha nossa (a perda no fim da luta, sem regra que dependa do instante) e a 8 como diferença entre fontes (seguimos o código).

Testes desta seção:

- `energy.rs`: a perda é `10 × nível`; a energia não passa de zero; a perda que leva a zero vira `-1`; a energia máxima é
  10000.
- `characters.rs`: linha de 8, 10 e 13 campos lê energia máxima; a linha de 14 campos lê a energia; energia fora de
  `-1..=10000` é recusada; a gravação escreve a energia (no texto antigo, o 14º campo) e lê de volta igual.
- `retro-protocol`: `Stats::with_energy` põe a energia e o máximo no par do `As`.
- `session/`, com clientes sintéticos: a luta perdida manda `Im034` com a perda antes do `GE`, o personagem perdedor com
  energia fica com 1 de vida na ficha, a energia nova vai para a ficha e para o banco, e a perda que leva a zero deixa a
  energia em `-1`. A arma vestida com texto de resistência desce um (`OCO`); em zero sai (`OR` e `Im160`); a da bolsa fica.

## 15b. Vida fora da luta (volta vida)

Regra do jogo, tirada do código de referência (só os números): fora da luta o personagem recupera **1 ponto de vida a cada
2000 ms em pé** e **1 ponto a cada 1000 ms sentado**, sem passar da vida máxima. O aviso de intervalo é `ILS<ms>`
(2000 em pé, 1000 sentado) e o de pontos ganhos é `ILF<pontos>`; o jogo manda `ILS2000` na entrada e `ILF0` na luta. O
emote 1 (`eU1`) senta o personagem e, repetido, o levanta. Ao sentar ou levantar, o jogo conta antes o que o jeito antigo
rendeu (se rendeu ao menos 1 ponto, manda `ILF` com ele) e depois manda `ILS` com o novo intervalo. A contagem recomeça a cada
leitura: o pedaço de intervalo que não completou se perde. Em luta não há recuperação.

O servidor faz assim: o fim da luta (e o retorno de um fantasma, com vida 1) começa a contagem em pé no relógio do servidor
(em milissegundos); a vida é posta em dia antes de a ficha do personagem entrar numa luta (grupo de monstros ou coletor)
e ao sentar ou levantar (`eU1`, fora de luta; a resposta é `ILF` se houve ganho, `ILS` e `eUK<id>|1` ao sentar ou
`eUK<id>|0` ao levantar). Personagem que nunca lutou tem vida cheia e nada recupera. O eco `eUK<id>|<emote>` também vai aos outros do mapa. Não portado: o aviso `ILF` fora do
sentar.

**Ordem da entrada no jogo (lida no código de referência, escolha do personagem).** Depois da escolha, o jogo manda nesta
ordem: o pacote da montaria (se há), `Rx` (porcentagem da montaria), `ASK` (ficha do personagem), os pacotes de conjuntos
de equipamento, de ofícios, alinhamento, canais, guilda, atalhos, emotes, restrições, `Ow`, amigos, lista de feitiços e
a presença, os avisos `Im` de boas-vindas e a mensagem de início; e **por último** `ILS2000` (ou `ILF0` se o personagem
volta numa luta). O servidor manda hoje, entre `ASK` e o fim: os conjuntos de equipamento usados (`OS`), os ofícios (`JS`, `JX`, `JO`), a guilda
(`gS`), o estado de fantasma ou morto (`AR`), `Ow` e `SL`; e por último `ILS2000`, ou `ILF0` quando o personagem volta numa
luta em andamento. Esses pacotes saíram da resposta ao pedido do conteúdo do mapa (`GI`), que agora traz só os atores, a ficha
(`As`) e `GDK`. Ainda não mandados (sem dados): alinhamento, canais, atalhos, emotes, amigos e os avisos `Im` de boas-vindas.
Testes da lista exata: `login.rs`, `mount.rs`, `jobs.rs`, `movement.rs` e `combat/tests.rs` (o `ILF0`).

Testes desta seção: `login.rs`, o teste de vida que volta com o relógio (4 s em pé dão 2 pontos, 5 s sentado dão 5, o resto de
intervalo se perde, nunca passa da vida máxima); `quests.rs`, o nível mínimo do 10295 (spec 31 §15) com a vida recuperada
entre as lutas.

## 16. Alinhamento no sorteio dos grupos (volta grp2, parte 1)

Esta seção segue `46-formato-de-dados.md` §6.18. Ela acrescenta a regra de alinhamento ao sorteio de §11, que não a
tinha. Fecha a pendência de alinhamento de §11.

**Alinhamento (fechado para o sorteio aleatório).** Cada candidato de `grupos-mapas.txt` tem o alinhamento do monstro,
lido de `monstros.txt` (décimo campo, ou `-1` quando o campo não existe). O sorteio de um grupo aleatório só considera os
candidatos de alinhamento `-1` (neutro), com a mesma chance para cada um. Se o mapa não tem candidato neutro, ele não
recebe grupo aleatório, e a contagem de grupos do mapa fica zero para esse caso. O tamanho do grupo é sorteado como antes
(§11). O sorteio continua com a mesma semente por mapa e geração.

**Pendências desta parte**
- **P-A1, P-A2 e P-A3** estão em `46-formato-de-dados.md` §6.18.
- O grupo fixo não muda com esta parte: ele ainda não está no mapa (fica na parte 2 desta volta).

**Testes sintéticos** (ids e valores inventados): candidato sem o campo de alinhamento conta como neutro; mapa com só
candidato não neutro não tem grupo; mapa com candidato neutro e outro não neutro sorteia só o neutro; linha com oito e
nove campos continua lida.

## 17. Grupos fixos no mapa e limite de grupos (volta grp2, parte 2)

Esta seção segue `46-formato-de-dados.md` §6.19 e fecha **P-G1** do servidor (colocação, limite e volta).

**Colocação.** Um grupo fixo do mapa (sétimo campo de `grupos-mapas.txt`) é posto no mapa com a casa dada ou, para a
casa `-1`, uma casa livre sorteada. Cada monstro sai com um grau sorteado entre os seus graus, com a mesma chance. Um
monstro sem ficha, ou um grupo sem monstro, não entra. A colocação é feita antes dos grupos aleatórios do mesmo mapa.

**Limite.** O número de grupos do mapa é `F` grupos fixos colocados mais os aleatórios. O aleatório só entra se `2F` é
menor que o número de grupos da linha (o jogo soma os fixos duas vezes, §6.19); então entram `N` aleatórios, até 50.
Um mapa com só grupos fixos (sem candidato neutro) fica com os fixos.

**Volta.** Vencido um grupo fixo, ele volta depois do seu tempo (o de §6.19: o do dump, ou 30 s), em outra composição.
O grupo aleatório segue §4p, com a espera de 120 a 300 s. A espera é do mapa e do grupo, e não muda pela luta.

**Parte do servidor que muda.** O grupo fixo é um grupo do mapa como os outros: o cliente o vê, a luta é a mesma, e o
identificador segue a ordem de §11 (os aleatórios primeiro, depois os fixos). A chamada da volta na luta passa a pedir
a espera ao conjunto de grupos do mapa, que sabe qual é fixo.

**Pendências desta parte**
- **P-G1b e P-G1c** (tempo de célula sorteada e de célula sem linha no dump): em `46-formato-de-dados.md` §6.19.
- **P-G7** (orientação dos aleatórios): em §6.19.
- **Drops e tipo de grupo fixo** (o jogo dá o item do grupo fixo por casa, em outra tabela): fora desta parte.

**Testes sintéticos** (ids e valores inventados): grupo fixo na casa dada com grau sorteado por monstro (os dois graus
aparecem em gerações diferentes); casa `-1` cai numa casa livre e a espera é o padrão; limite com `2F < N` e `2F >= N`;
os aleatórios não usam a casa de um grupo fixo; linha antiga sem tempo usa 30 s; tempo que não é número é erro.
## 18. Relógio do turno para todo lutador (volta tt-1)

Esta seção fecha o item 4 da §9 (tempo de turno para quem joga) e o item 5 (tempo no `GAMETURNSTART` da reconexão). Regra
do código de referência; a pesquisa na comunidade (duas buscas e duas páginas de artigos sobre o Dofus 1.29) não trouxe
os números do tempo de turno nem o que acontece quando ele acaba, então nada aqui foi confirmado por fonte da comunidade.

1. Tempo de turno: 30 s (o padrão de configuração do jogo). O início da vez manda esse tempo cheio (30000 ms), para
   qualquer lutador: personagem conectado, personagem desconectado ou monstro.
2. Passagem por tempo: a vez de um lutador passa sozinha quando passam 30 s mais 2 s (32 s) desde o início dela, sem ação
   do lutador. Vale para o personagem conectado, como já valia para o desconectado (§7 item 4). Para o monstro, a vez
   também tem esse limite no jogo; o servidor já joga a vez do monstro de imediato, então o limite não chega a ser usado
   (pendência 3).
3. Ação depois do tempo: no código de referência, um movimento, um corpo a corpo ou um feitiço do personagem feito depois
   de 30 s de vez (sem os 2 s) não é executado: a vez acaba no lugar da ação.
4. Reconexão: o `GAMETURNSTART` que vai ao personagem que volta leva o tempo que ainda resta da vez, e não o tempo cheio.
   O código de referência manda o tempo já passado, calculado a partir de uma hora de início da luta que o próprio jogo
   zera ao começar a luta; o número que sai dali não é um tempo limpo. Por pedido do autor, o servidor manda o tempo que
   resta (30 s menos o que já passou da vez, nunca menos que zero). Pendência 1.
5. Colocação e início da luta: o relógio da colocação está na §19. Quando a luta começa, a primeira vez começa no mesmo
   instante, e o relógio dela vale como nas demais.

O que o servidor faz nesta volta:

- `Fight` guarda quando começou a vez de cada lutador (o id do lutador e o instante em milissegundos), e a marca passa a
  ser feita pela ligação do servidor depois de cada ação da luta e pelo relógio a cada segundo (`Fight::mark_clock`).
- Com a vez de qualquer lutador acabada (32 s, `Fight::turn_over`), a vez passa (`Fight::pass_on_time`), com o mesmo
  pacote de `Gt` (a vez do lutador termina e as dos demais correm). O relógio da luta (`session::connected_ticks`) chama
  isso a cada segundo, depois da passagem do lutador desconectado (`away_ticks`).
- A reconexão manda o `GAMETURNSTART` com `turn_time_left`, e não o tempo cheio (`Fight::rejoin` recebe o instante).
- A ação de um personagem depois de 30 s de vez (item 3) passa a vez em vez de agir (`Fight::turn_expired`, usado pela
  ligação antes de movimento e de feitiço; o corpo a corpo ainda não existe no servidor).

Pendências desta seção:

1. Tempo na reconexão (item 4): o jogo manda o tempo já passado, calculado a partir de uma hora que o próprio jogo zera
   ao começar a luta; o servidor manda o tempo que resta. Não confirmado com um cliente real. Se o cliente conta
   para trás a partir do valor recebido, o valor certo é o que resta; se não, o item 4 muda.
2. Ação depois dos 30 s (item 3): a regra vem do código de referência; a comunidade não a confirmou. O corte é o de
   30 s sem os 2 s da passagem, como no código de referência.
3. Monstros: o servidor joga a vez do monstro de imediato; o jogo joga com atraso, e a vez do monstro também tem o
   limite de 32 s. Não portado o atraso: não há como confirmar a ordem dos pacotes desse atraso sem um cliente real.
4. Abandono e saída de quem está desconectado (§11, §12) seguem como estavam; esta volta só põe o relógio no lutador
   conectado.

## 19. Tempo de colocação (volta tt-2)

Regra do código de referência (a comunidade não confirmou o número nem o início automático; ver a nota da §18):

1. A colocação dura 45 s (o tempo que o jogo manda no pacote de entrada da luta, `GJK`). A contagem começa quando a luta
   começa a existir (quando o grupo de monstros é tocado).
2. Quando o tempo acaba e a luta ainda não começou, a luta começa sozinha, sem ação de nenhum jogador: as posições, o
   início, a ordem dos turnos, os estados e a primeira vez, como quando todos estão prontos (§4z). Quem não se
   posicionou fica na célula em que estava.
3. Se a luta já começou (todos prontos antes do tempo), o relógio não faz nada.

O que o servidor faz nesta volta: `Fight::start_placement` (chamado quando a luta é criada, com o instante), e
`Fight::placement_over`. O relógio (`session::connected_ticks`) chama `Fight::start_on_time` quando o tempo acaba, e
manda os pacotes de início aos personagens da luta. O início comum (todos prontos) e o início pelo relógio usam a
mesma parte do `Fight` (`Fight::start_messages`).

Pendências desta seção:

1. Reconexão na colocação: o servidor manda o `GJK` com os 45 s cheios; o jogo pode mandar o tempo que resta. Não
   confirmado; fica como está.
2. O tempo da colocação em luta de vários personagens conta a partir da criação da luta, como no código de referência;
   não confirmado com um cliente real.

## 20. Testes desta rodada (volta tt-1 e tt-2)

Em `crates/game-server/src/fight/`:

- a vez de um personagem conectado passa sozinha 32 s depois de começar, e não antes; a vez de quem tem a vez passa com o
  mesmo pacote de `Gt`;
- a vez que começa com a ação de movimento depois de 30 s não executa a ação (`turn_expired`);
- a reconexão manda o tempo que resta da vez (`rejoin` com o instante);
- a colocação começa sozinha aos 45 s, e não antes; a luta começada não passa pelo relógio da colocação.

Em `crates/game-server/src/session/`, com o relógio falso:

- dois personagens numa luta; o que não age tem a vez passada aos 32 s, e o outro recebe a passagem;
- uma luta com a colocação em aberto começa sozinha aos 45 s, e os dois personagens recebem os pacotes de início.

## 21. Grupos fixos sem tempo, orientação e casas (volta grp3)

Esta seção fecha **P-G1b**, **P-G1c** e **P-G7** de `46-formato-de-dados.md` §6.19 e confere, contra o jogo, a regra de
casas distintas de §4i e §17. Ela troca o padrão de 30 000 ms de §6.19 por uma regra do jogo.

**Grupo fixo sem tempo não volta (P-G1b e P-G1c, fechados).** Quando um grupo fixo é vencido, o jogo o guarda numa
lista de espera e confere, a cada ciclo, se a casa do grupo tem uma linha na tabela de grupos fixos do mapa com o tempo
de reaparecimento. Se a linha existe, o grupo volta depois desse tempo. Se não existe, o jogo não tira o grupo da lista
de espera e ele nunca volta. Os dois casos sem tempo são:
- grupo de casa sorteada (casa `-1`): o jogo procura o tempo pela casa em que o grupo ficou, que é a casa sorteada; essa
  casa não tem linha, então o grupo não volta;
- grupo de casa dada sem linha na tabela (o caso dos scripts de mapa que não têm par no dump): não volta.

O servidor segue a mesma regra. Um grupo fixo sem tempo fica vencido até o servidor reiniciar (o estado de presença
vive na memória, e ao reiniciar o mapa volta ao começo, como no jogo). O padrão de 30 000 ms sai do servidor.

Regras para o formato (`46-formato-de-dados.md` §6.19, a ser corrigido pelo importador):
- `!tempo` só é escrito quando o dump tem linha para (mapa, casa). O importador não escreve padrão.
- Linha sem `!tempo` é um grupo sem tempo: não volta. Isso vale também para linha antiga, sem `!`.
- Casa `-1` não volta, mesmo que a linha traga `!tempo`: o jogo procura o tempo pela casa sorteada, e o servidor não
  tem a tabela inteira do dump para saber se essa casa tem linha (ver P-G1d).

**Orientação dos grupos aleatórios (P-G7, fechado).** O jogo dá ao grupo aleatório só orientação ímpar (1, 3, 5 ou 7),
cada uma com a mesma chance, como o grupo fixo. No mapa 11095 a orientação é 3 para todo grupo, aleatório ou fixo. Antes
desta volta, o servidor sorteava de 0 a 7 para os aleatórios.

**Casas distintas (conferido).** No carregamento do mapa, o jogo primeiro cria os grupos fixos, cada um na casa dada ou
numa casa livre sorteada. Depois sorteia os aleatórios, cada um numa casa livre sorteada, e uma casa livre é uma casa sem
grupo, sem NPC, sem jogador e sem objeto. Um grupo de casa dada não é conferido: o jogo o põe mesmo que outro grupo esteja
ali. O servidor segue isso na colocação de volta 0:
- os grupos fixos de casa dada entram primeiro, e as suas casas saem do sorteio;
- os grupos de casa sorteada e os aleatórios sorteiam numa casa livre, e cada casa usada sai do sorteio seguinte;
- dois grupos fixos dados à mesma casa ficam os dois, como no jogo.

Diferença que ficava (P-G8, fechada em §25): quando um grupo aleatório vencido volta, o jogo sorteia agora uma casa livre, sem casa de
grupo que esteja no mapa. O servidor refaz a geração inteira (todos os grupos do mapa, na nova composição) e usa a casa
desse sorteio, sem olhar a casa dos grupos que estão no mapa neste momento. Por isso o grupo que volta pode cair sobre
um grupo que já está lá. Corrigir pede guardar a casa de cada grupo que volta no estado de presença, que não é desta
área; fica para decisão do dono.

**Pendências desta volta**
- **P-G1d (tempo de um grupo fixo de casa real; fechada na volta T081).** O jogo procura o tempo pela casa real do
  grupo. As linhas de `mobgroups_fix` agora chegam inteiras em `grupos-fixos.txt` (`46-formato-de-dados.md` §6.20): cada
  grupo fica na casa real da linha e volta depois do tempo dela, com a composição dela. O pacote atual não tem grupo de
  casa `-1` nos scripts, então o caso do grupo sorteado cair numa casa com linha não aparece; se aparecer, o grupo sem
  linha na casa sorteada continua sem voltar. Teste de sessão: `a_won_fixed_group_from_the_pack_comes_back_on_its_own_cell_after_its_own_time`.
- **P-G8 (casa de grupo que volta).** Descrita acima; fechada em §25.
- **P-G9 (casas livres).** O sorteio de casa livre do jogo exclui jogador, objeto e casa com ação ao entrar; nosso
  servidor exclui também a borda e as saídas, e não confere objeto. O jogo não mostra borda e saída como exclusão nas
  regras que vimos. Fica para conferir.
- **Importador (fora do repositório).** Deve parar de escrever o padrão e escrever `!tempo` só quando há linha. O dono
  decide quando.

**Testes sintéticos** (ids e valores inventados): grupo fixo de casa `-1` e grupo fixo sem linha não voltam, mesmo com
`!` na linha, nem com linha antiga sem `!`; grupo fixo com linha volta depois do tempo dela; orientação de todo grupo
aleatório é ímpar, e no mapa 11095 é 3; dois grupos fixos dados à mesma casa ficam os dois, e os aleatórios fogem dessa
casa.

## 22. Ponto de salvamento e volta do perdedor (volta sv)

Cada personagem tem um ponto de salvamento: um mapa e uma célula. O personagem novo ganha o ponto de início do servidor
(`--start`). Regras do jogo de referência, conferidas no código de referência (leitura):

1. Campo. O ponto é guardado no próprio personagem (banco, spec 49 §3). No texto antigo ele vinha depois da energia, em dois campos:
   `...:vida:energia:mapa_salvo:célula_salva`. Uma linha com 16 campos (sem contar a lista de ofícios, que vem no fim)
   tem o ponto. Uma linha sem esses dois campos (formato antigo, de 8, 10, 13 ou 14 campos) não tem ponto gravado, e
   vale o ponto de início do servidor (`--start`), o mesmo que o personagem novo ganha. Um ponto só é gravado quando
   existe; a gravação de um ponto exige a linha com xp, vida e energia, que a linha que tem ponto já traz.
2. Como o jogo muda o ponto. No jogo, o ponto muda ao usar o zaap de um mapa (a habilidade de gravar ponto, que põe o
   ponto na célula do zaap do mapa), ao usar a estátua de classe do Incarnam (que leva ao mapa da classe e grava o
   ponto ali) e por uma ação de script que leva ao mapa e grava. Nenhum desses caminhos está portado: o servidor não
   tem objetos interativos de zaap nem a lista de zaps por mapa (pendência 1).
3. Volta do perdedor. Quando o grupo do personagem perde e ele ainda tem energia depois da perda (§15), ele volta ao
   ponto: o servidor põe o personagem no mapa e na célula do ponto, com vida 1 (§15, item 5). O ponto não muda. O
   jogo faz isso com o pacote de mudança de mapa, que o servidor manda como `GDM` (data e chave do mapa do ponto); o
   personagem pede o conteúdo do mapa (`GI`) e entra na célula do ponto, como numa saída de mapa (§4e).
4. Quem ficou sem energia não volta: a perda que o leva a morto (§15, item 6) deixa o personagem na célula da luta.
5. Quem saiu da luta e perdeu (§11) volta também: o ponto fica na tabela de lugares e o personagem entra nele quando
   conecta. Quem saiu de uma luta ganha fica na célula da luta, como antes.
6. Os outros personagens da luta que voltam ouvem o `GDM` pelo canal da luta. Ao pedirem o conteúdo (`GI`), entram no
   mapa e na célula que estão na tabela de lugares, então o servidor copia o lugar da tabela para a sessão antes de
   entrar (a sessão de quem não ganhou nem perdeu com a própria ação não sabe do novo mapa sem isso).
7. Mapa sem dados (o servidor não tem o mapa do ponto): o personagem fica na célula da luta. É uma escolha nossa para o
   caso de ponto gravado de um mapa que não existe; o jogo não tem esse caso.

O que o servidor faz nesta volta: `Character` ganha `save_point: Option<(u32, i32)>` (None para linha sem ponto);
`characters.rs` lê e grava os dois campos e tem `set_save_point` (para o zaap e a estátua, quando existirem) e
`save_point` (com o ponto de início quando a linha não tem). `conclude` põe o perdedor com energia no ponto, manda o
`GDM` do mapa do ponto e tira o personagem do canal do mapa da luta. A sessão do personagem que ganhou a ação atualiza
o próprio lugar depois do fim; a sessão dos outros atualiza o lugar ao pedir o conteúdo (`GI`).

Pendências desta seção:

1. Zaap e estátua de classe: o jogo grava o ponto pelo zaap (habilidade de gravar ponto na célula do zaap do mapa) e pela
   estátua de classe do Incarnam. O servidor não tem os zaps por mapa (a célula de zaap de cada mapa é dado do pacote de
   mapas do jogo, que o servidor ainda não lê) nem a estátua. O ponto fica como o de início até lá. Quando o pacote de
   mapas trouxer o zaap, a ação de gravar entra junto com esta tabela.
2. Ação de script que grava ponto: não portada (o servidor não roda scripts do jogo).
3. Ponto de início por classe: o jogo dá a cada classe o seu mapa de início; o servidor dá o `--start` a todas (é o que
   o texto de personagens já fazia com a posição de início).
4. Ordem dos pacotes de entrada: o jogo manda a mudança de mapa como ação de fim de luta, depois do `GE`; o servidor
   manda o `GDM` no mesmo pacote de fim de luta, depois do `GE`. Diferença de tempo pequena, não observada com cliente
   real ainda.
5. Diferença entre fontes: a comunidade fala em voltar ao zaap ou ao último ponto de cura; o código de referência volta
   ao ponto gravado (§22, item 3). Seguimos o código.

Testes desta seção:

- `characters.rs`: linha de 14 campos não tem ponto (`None`), linha de 16 campos tem (`Some`), a gravação escreve os dois
  campos e lê de volta igual, `save_point` com o ponto de início para linha sem ponto.
- `session/`, com clientes sintéticos: o perdedor com energia recebe o `GDM` do mapa do ponto e, depois do `GI`, entra
  nele na célula do ponto; o que ganhou fica na célula da luta; o perdedor sem energia fica na célula da luta; o
  ponto gravado sobrevive a um novo servidor que reabre o banco.

## 23. Morte por energia, fantasma e volta à vida (volta gh)

Regras do jogo de referência, conferidas no código de referência (leitura). Quando a energia (§15) chega a zero numa luta
perdida, o personagem morre; depois ele pode virar fantasma e voltar à vida por uma estátua de fênix.

1. Morte. Uma perda (§15) que deixa a energia em zero põe o personagem em estado de morto: a energia guardada é `-1`
   (`energy::DEAD`), a aparência vira a da classe com o 3 no lugar do sexo (figura `classe × 10 + 3`), o jogo manda o
   pacote de morte (`M112`) e o bloqueio de orientação (`AR3K`) para o personagem. O personagem fica na célula da luta
   (não volta ao ponto de salvamento, §22, item 4). Os outros do mapa veem a aparência nova (`GM|~`).
   Diferença: o jogo faz isso um segundo depois do fim da luta; o servidor faz no próprio fim da luta, no mesmo pacote de
   fim (o atraso de um segundo não tem efeito de regra e não há relógio para ele aqui).
2. Fantasma. O personagem morto pede para virar fantasma com o pacote `F` do cliente. Com energia acima de zero o pedido
   é ignorado; com zero ou `-1` vira fantasma: energia `0`, aparência `8004`, bloqueio de orientação (`AR6bk`) e a
   aparência nova aos outros do mapa. Lentidão de fantasma (-40) e a sua ida ao cemitério da área não entram ainda (pendência 2).
3. Entrar no jogo. Ao entrar no mapa (`GI`), o personagem com energia `-1` recebe o estado de morto (`AR3K` e `M112`) e
   o com energia `0` recebe o de fantasma (`AR6bk` e aparência `8004`). A energia guardada é a que decide; o banco já
   aceita os dois valores (§15).
4. Volta à vida. O fantasma usa a estátua de fênix: no jogo de referência, é o objeto da célula `252` do mapa `8534`, e o
   uso sem habilidade (`GA500` com habilidade `0`) é que a aciona. Se o personagem é fantasma, a energia vai a `1000`
   (o máximo de volta do jogo), a vida a `1`, a aparência volta a ser a normal (`GM|~` aos outros) e a ficha sai com a
   energia nova (`As`), com `AR6bk`. Se não é fantasma, a estátua não faz nada (nenhuma resposta).
5. A energia não volta sozinha com o tempo fora da taverna (§15, item 7): a estátua é a única volta à vida aqui.

O que o servidor faz nesta volta: `figure` (aparência do personagem no mapa e nas listas) sai da energia: fantasma
`8004`, morto `classe × 10 + 3`, vivo a figura de sempre. A luta perdida que zera a energia manda `AR3K` e `M112` ao
personagem e a aparência nova aos outros do mapa (`GM|~`). O pacote `F` pede o fantasma (`ClientMessage::Release`). Ao
entrar no mapa, o personagem recebe o estado que a energia dele pede. A estátua de fênix (mapa `8534`, célula `252`)
devolve a vida: `GA500252;0` com fantasma. `characters.rs` ganha `set_life` (a vida do personagem depois da volta).
`retro-protocol` ganha `ServerMessage::Dead` (`M112`) e `ClientMessage::Release` (`F`).

Pendências desta seção:

1. Mensagem da energia ganha na volta à vida: o jogo mostra uma frase com a energia ganha. O texto é do jogo e não é
   copiado para o repositório; a mensagem não sai. A energia e a aparência saem como descritas.
2. Lentidão de fantasma (-40) e cemitério: o jogo põe o fantasma no cemitério da área (um lugar por área, em uma tabela
   de mais de cem áreas) e a lentidão na ficha. O servidor não conhece as áreas dos mapas (os dados de área não estão no
   pacote de mapas que o servidor lê) e a ficha não carrega a lentidão. O fantasma fica onde morreu até lá.
3. Lista de fênix (`IH`): o jogo manda aos fantasmas e a quem volta à vida a lista das estátuas de fênix (a lista é dado
   do jogo). Não portada.
4. Fantasma e luta: o jogo não deixa o fantasma começar nem entrar numa luta. Não conferido no código de referência para
   a entrada numa luta contra grupo; fica para a volta seguinte, com a conferência.
5. Fantasma e movimento: o jogo tira a aparência de ausente ao andar, exceto para o fantasma. O servidor não tem o estado
   de ausente no protocolo que ele manda (pendência).
6. Estátua em outro mapa: só a estátua do mapa `8534` está portada, a do código de referência. Outros mapas com
   estátuas não entram.
7. Diferença entre fontes: a comunidade diz que o fantasma recupera energia com o tempo e pelo cemitério; o código de
   referência dá a energia `1000` na estátua e nada com o tempo (§15, item 7 para a taverna). Seguimos o código.

Esta seção resolve as pendências 1 e 2 da §15 (estado de morto e fantasma ao entrar); a pendência 3 da §15 (ponto de
salvamento) está na §22.

Testes desta seção:

- `session/`, com clientes sintéticos: a luta que zera a energia manda `AR3K` e `M112` ao personagem, deixa a energia
  em `-1` e põe a aparência `classe × 10 + 3`; o pacote `F` com energia zero põe a energia em `0`, a aparência `8004` e
  manda `AR6bk`; `F` com energia acima de zero não faz nada; entrar no mapa com energia `-1` ou `0` manda o estado certo.
- `session/`: a estátua com fantasma põe a energia em `1000` e a vida em `1`, manda `AR6bk` e a ficha nova; a estátua
  com personagem vivo, ou outra célula, não responde.
- `characters.rs`: `set_life` guarda a vida e lê de volta.

## 24. Zaap: lista, viagem e ponto de salvamento (volta zp)

Regras do jogo de referência, conferidas no código de referência (leitura). O zaap é um objeto interativo do mapa, com
duas habilidades: gravar o zaap (44) e usar o zaap (114). Os gráficos de zaap são 7000, 7026, 7029 e 4287. Cada mapa
com zaap tem uma célula de zaap (no script do mapa) e as coordenadas e a superárea do mapa, que vêm da tabela de zaaps
(spec 46, §11).

1. Conhecer um zaap. Usar o zaap num mapa põe o mapa na lista de zaaps conhecidos do personagem, se ainda não estava,
   com a mensagem de aprendizado (`Im024`). Os zaaps conhecidos começam vazios. O jogo também conta um mapa com zaap
   como conhecido ao entrar nele, segundo a comunidade; o código de referência só conta ao usar o zaap. Seguimos o
   código (item 5, pendência 4).
2. Gravar o zaap (habilidade 44). O ponto de salvamento vira o mapa atual, na célula de zaap do mapa atual, e o jogo
   manda `Im06`. Num mapa sem célula de zaap, nada muda (pendência 5). O personagem não ganha nada mais.
3. Abrir a lista (habilidade 114). Com o personagem fora de luta, o mapa atual entra nos zaaps conhecidos (item 1) e o
   jogo manda a lista `WC`. A lista começa pelo mapa do ponto de salvamento (ou o mapa atual, se o personagem não tem
   ponto gravado). Depois vêm os zaaps conhecidos da mesma superárea do mapa atual, em `|mapa;custo`. O mapa atual
   entra com custo `0`. Os outros custam `10 × (|dx| + |dy| - 1)`, pelas coordenadas dos mapas (o jogo faz essa conta,
   e não a distância em linha reta que a comunidade descreve; seguimos o código, pendência 4).
   Um zaap conhecido que não está na tabela, ou um zaap de outra superárea, não entra na lista.
4. Fechar a lista. O cliente manda `WV`; o servidor responde `WV` e sai do modo de zaap.
5. Viajar (`WU<mapa>`). A ordem de checagem é a do jogo:
   a. Sem modo de zaap aberto, nada.
   b. Em luta, ou com o mapa atual ou o de destino fora da lista de zaaps conhecidos: o servidor responde `WV` e sai do
      modo de zaap.
   c. Custo calculado como no item 3. Kamas menores que o custo: nada (a lista continua aberta, sem resposta).
   d. Mapa de destino sem linha na tabela de zaaps, ou célula de zaap do destino que não se anda: `WUE`, e a lista
      continua aberta (o jogo não fecha).
   e. Pagou: os kamas descem pelo custo, o personagem vai para o mapa de destino na célula de zaap dele (como uma saída
      de mapa, spec 41 §4e: `GDM`, depois `GI`), o servidor manda a ficha com os kamas novos (`As`) e `WV`, e sai do
      modo de zaap.
   O ponto de salvamento não muda ao viajar. Ele muda só pelo item 2.
6. Abrir a lista em luta não faz nada. Gravar o ponto (item 2) não tem essa checagem no código de referência, e o servidor
   também não a põe. Uma viagem com a lista fechada não faz nada.
7. Ao entrar no mapa de destino, o personagem fica na célula de zaap do mapa (mesma regra do item 5e).

O que o servidor faz nesta volta: a tabela `zaaps.txt` é lida (`game-server/src/zaaps.rs`, spec 46 §11.4) e entra no
estado do servidor. Os zaaps conhecidos ficam numa tabela do processo, por personagem, na ordem em que foram aprendidos
(a lista segue essa ordem). O uso do objeto e a lista (itens 1 a 6) saem com `session/zaap.rs`; a gravação do ponto usa
`set_save_point` (§22) e grava no banco como a viagem de mapa. Os protocolos novos são `WC`, `WV` (dos dois lados),
`WU` e `WUE`, no `retro-protocol`.

Zaapi (volta T148). Transporte dentro de Bonta e Brâkmar, pelos pacotes `Wc` (lista), `Wu<mapa>` (usar) e `Wv` (fechar,
nos dois sentidos), irmãos minúsculos de `WC`, `WU` e `WV`:

1. Tabela. `zaapi.txt`, `mapa:alinhamento` por linha, gravada pelo importador a partir da tabela `zaapi` do banco de
   referência (74 mapas: 38 de Bonta, alinhamento `1`, e 36 de Brâkmar, alinhamento `2`). Fica na pasta de `zaaps.txt` e
   é lida junto com ele. A tabela só diz em que cidade cada mapa está; o destino da viagem é a célula do objeto de
   zaapi do mapa de destino (gráfico 7030 ou 7031) mais 18, a casa abaixo do objeto, que o servidor exige que se ande.
2. Abrir (habilidade 157, no objeto de gráfico 7030 ou 7031). Em luta, ou num mapa que não está na tabela, nada acontece.
   O servidor manda `Wc<mapa atual>|<mapa>;<preço>|...` com todos os mapas de zaapi da cidade do mapa atual (inclusive o
   próprio), todos pelo mesmo preço, e entra no modo de zaapi.
3. Preço fixo: 20 kamas, 10 para o personagem alinhado com a cidade (anjo em Bonta, demônio em Brâkmar). O servidor não
   tem alinhamento: todo personagem é neutro e paga 20.
4. Alinhamento errado. A lista do jogo é por alinhamento: neutro e anjo veem Bonta, neutro e demônio veem Brâkmar. Um
   destino da outra cidade não está na lista; `Wu` para ele é recusado com `WUE`, sem cobrar e sem mover (o código de
   referência cobra e não move; não repetimos essa falha).
5. Usar (`Wu<mapa>`). Sem modo de zaapi, nada. Em luta, ou com o mapa atual fora da tabela: `Wv`. Mapa de destino de outra
   cidade, ou sem célula andável abaixo do objeto: `WUE`, e a lista continua aberta. Kamas menores que o preço: nada, a
   lista continua aberta (o código de referência não confere e deixa os kamas negativos; também não repetimos).
   Pagou: os kamas descem, o personagem vai ao mapa na célula de chegada (`GDM`, `GI`), o servidor manda a ficha (`As`)
   e `Wv`, e sai do modo de zaapi. O ponto de salvamento não muda.
6. Fechar (`Wv` do cliente) só sai do modo de zaapi. O modo conta como ocupação, como o de zaap, para as outras janelas.
7. Pendência: a recusa por desonra (duas ou mais, mensagem `183`) não existe, o servidor não tem honra. O grupo do mestre
   também não viaja junto.

Pendências desta seção:

1. Zaaps conhecidos são gravados no banco (tabela `zaaps`, spec 49, §3 e §6): entram na lista ao serem aprendidos e
   sobrevivem ao reinício do servidor. Nesta volta ficavam só em memória; a gravação entrou depois, sem campo novo no texto.
2. Zaapi (objeto pequeno das duas cidades, gráficos 7030 e 7031, habilidade 157, tabela `zaapi`): portado (volta T148),
   regras na subseção "Zaapi" abaixo.
3. Conta de assinante: o jogo cobra 10 kamas em qualquer distância para a conta assinante. O servidor não tem conta
   assinante; o custo é só o da distância.
4. Diferença entre fontes. A comunidade fala em custo de `10` por unidade de distância em linha reta, e em conhecer um
   zaap ao entrar no mapa. O código de referência cobra pela distância de mapas (`|dx| + |dy| - 1`, vezes 10) e
   conhece o zaap ao usar. Seguimos o código.
   Pela conta do código, dois mapas com zaap nas mesmas coordenadas dão custo `-10`: o jogo deixa o personagem
   ganhar kamas. A viagem para o próprio mapa também dá `-10` (a lista mostra `0`, mas a viagem não usa o zero da
   lista). O servidor faz o mesmo, como o código, e fica como dado a conferir com o dono.
5. Gravar o zaap num mapa sem célula de zaap: o jogo passa a célula vazia à gravação, e o servidor não tem essa
   chamada sem valor. Escolha nossa: nada muda.
6. Honra e mapas com condição (o jogo recusa o zaap com honra três ou mais, com mensagem `183`, e tem dois mapas com
   condição de quest). Não há honra na ficha nem condições no servidor: fica para a volta em que entrarem.
7. Bloqueio de alinhamento: dois destinos não podem ser usados por um dos alinhamentos (o jogo não deixa a viagem).
   A ficha não tem alinhamento; fica para depois. A comunidade fala em vilas de aliança adversária; o código de
   referência só tem esses dois destinos.
8. Mapa atual sem linha na tabela: o jogo calcula o custo pelas coordenadas do mapa atual. Sem a linha, o servidor não
   tem essas coordenadas e a lista não abre (nada é respondido). Escolha nossa, para não inventar coordenadas.
9. Viagem em grupo: o jogo leva junto os seguidores do grupo que estão sem troca aberta. Não portado (o grupo ainda não
   tem esse caminho).
10. Animação do uso: o objeto tem duração de uso no cadastro do jogo (1500 ms para os zaaps). A sequência de uso
    (`GA`, `GKK`) não está portada; a lista abre na hora.

Testes desta seção:

- `zaaps.rs`: linha válida lê a célula, as coordenadas e a superárea; linha com campo a menos, número ruim ou mapa repetido
  recusa o arquivo; sem arquivo, a tabela fica vazia.
- `session/zaap.rs`, com clientes sintéticos e tabelas sintéticas: gravar põe o ponto na célula de zaap e responde
  `Im06`; o objeto que não é zaap, ou a habilidade que não é a dele, não responde pela lista; a primeira abertura
  aprende o mapa (`Im024`) e a segunda não; a lista traz o ponto, o mapa atual com `0`, e os outros com a conta do
  item 3, sem os de outra superárea; viajar com kamas cobra e muda de mapa com a ficha nova e `WV`; kamas insuficientes
  não respondem; destino não aprendido fecha com `WV`; destino sem linha, ou célula de zaap que não se anda, manda
  `WUE` e a lista continua aberta; `WV` do cliente fecha; luta não abre a lista; a conta do custo (incluindo `-10`).

## 25. Casa do grupo aleatório que volta (volta fix, fecha P-G8)

Esta seção fecha **P-G8** de §21. Quando um grupo aleatório vencido volta, o jogo faz o seguinte, e o servidor passa a
fazer o mesmo:
- cria um grupo novo, com uma composição nova sorteada na hora (isso o servidor já fazia, por geração);
- sorteia a casa **naquele momento**, entre as casas livres do mapa, com a mesma chance para cada uma; uma casa livre é
  uma casa andável, sem grupo que esteja no mapa agora, sem NPC, sem jogador e sem casa com ação ao entrar;
- o grupo vencido de outro lugar e os que estão em luta não estão no mapa, então as casas deles não saem do sorteio.

Para o servidor isto quer dizer:
- o sorteio da casa usa a semente do mapa, do grupo e da geração (uma fonte com semente, que o dono aceita); o resultado
  é guardado no estado de presença junto com o grupo, e vale até o grupo ser vencido de novo;
- as casas excluídas são as dos NPCs e as dos grupos que estão no mapa agora, cada um na casa em que está hoje (a casa
  guardada, quando o grupo já voltou uma vez); entram nesse conjunto os grupos fixos e os aleatórios, e o próprio grupo
  que volta não conta;
- só o grupo aleatório e o fixo de casa `-1` (casa deixada ao sorteio) sorteiam casa; o grupo fixo de casa dada volta
  na casa dele, como antes;
- a casa de cada personagem que está no mapa também sai do sorteio: o grupo nunca volta em cima de um personagem (regra
  do jogo para casa livre, §25 acima: "sem jogador"; antes o servidor não olhava os personagens);
- a composição, o tamanho, a orientação e o tempo de espera seguem como estavam (a geração decide); só a casa muda de
  regra;
- o grupo que perde a luta de volta volta ao mesmo lugar em que estava, com a casa guardada.

**Pendências desta volta**
- **P-G10 (mapa cheio).** Se não há casa livre, o jogo devolve `-1` e o grupo fica numa casa sem sentido. O servidor
  usa a casa que a geração dá, sem conferir se está ocupada. Fica para conferir.
- **P-G11 (limite do mapa).** O jogo não cria o grupo se o mapa já tem o número máximo de grupos; o servidor não conta
  isso na volta. Fica para conferir.
- **P-G9** continua como em §21 só para a casa com ação ao entrar; a casa dos jogadores já sai do sorteio da volta.

**Testes sintéticos** (ids e valores inventados): num mapa com três grupos aleatórios e poucas casas, um grupo que volta
nunca cai na casa de um grupo presente, em muitas gerações; o grupo que está em luta ou vencido não ocupa a casa; a
casa sorteada é a mesma ao pedir de novo; um grupo que volta nunca cai na casa de um personagem do mapa (sessão, 20 voltas
em cada uma das duas casas livres); o 10295 do nível 4 ao 8 vence (sessão); dois pedidos com as mesmas casas ocupadas dão a mesma casa; o grupo fixo volta
na casa dele; a presença guarda a casa, e o ator anunciado traz essa casa.

## 26. Missões

O livro de missões no servidor de jogo. As mensagens são as da spec 19 §1, já lidas pelo protocolo. A volta qst-1 fixou
o estado do personagem e a forma da tabela, sem código. A volta qst-2 põe os tipos e a tabela em memória
(`crates/game-server/src/quests.rs`). A volta qst-3 guarda esse progresso e responde `QL` e `QS`. A volta qst-4 grava o
progresso no registro do personagem. A volta qst-5 começa a missão por uma resposta de diálogo. A volta qst-6 cumpre o
objetivo de falar com um NPC. A volta qst-7 entrega o item que o objetivo pede. A volta qst-8 cumpre o objetivo de
vencer um monstro sozinho. A volta qst-9 cumpre o objetivo de descobrir um mapa. A volta T074 cumpre também o de descobrir por coordenadas do mundo (`DiscoverAt`, spec 46 §28): a troca de mapa chama `QuestBooks::arrive(personagem, mapa, origem)`. A volta qst-10 entrega a recompensa
da etapa e faz a missão que exige outra esperar. A volta qst-11 avança a etapa por uma resposta de diálogo.

**Estado por personagem.** Cada missão que o personagem tem guarda a etapa em que está, quais objetivos dessa etapa já
foram feitos e se a missão está concluída. `concluída` e `feito` são 0 ou 1. Personagem novo não tem missão. `QL` lista
só as que ele tem; a lista vazia é `QL+`. `QS` só responde para missão que ele tem (spec 19 §1); missão que ele não tem
fica sem resposta. O progresso fica no personagem mesmo quando a tabela marca a missão como da conta.

**Condição de estado da missão.** Três códigos, escritos com operador de dois caracteres e o número da missão: `QE==179`,
`QT!=179` (nem `=` nem `!` sozinhos: esses não leem). Os operadores não são a negação um do outro; a tabela abaixo é
exata (V = a condição vale, F = não vale):

| Código | Operador | Nunca teve | Em andamento | Concluída |
|---|---|---|---|---|
| `QE` | `==` | V | F | V |
| `QE` | `!=` | V | F | F |
| `QT` | `==` | F | V | F |
| `QT` | `!=` | V | V | F |
| `Qa` | `==` | F | V | F |
| `Qa` | `!=` | V | V | V |

Em palavras: `QE==` vale para quem nunca teve a missão e para quem a concluiu; `QE!=` vale só para quem NUNCA a teve (nem em
andamento, nem concluída; leitura da volta T217, abaixo); `QT` sem a missão
vale só com `!=`, e com ela vale quando NÃO concluída; `Qa` sem a missão vale só com `!=`, e com ela vale se não
concluída ou se o operador é `!=`. Para "mostrar a pergunta A antes de concluir a 179 e a B depois", a condição da A é
`QT!=179`. Valem na condição de uma pergunta de diálogo (`Q<pergunta>:<parâmetros>:<respostas>:<seFalso>:<condição>`)
e nas condições de item, e se combinam com `&` e `|`.

**Conferência contra a referência (volta T216) e decisão de porte (volta T217).** O avaliador de condições do servidor de
referência devolve, para `QE` sem a missão, «o operador contém `==`» (então `QE!=n` não vale a quem nunca a teve); com a missão,
vale só se concluída. Mas os NPCs da referência, nesta versão, falam por roteiro de NPC que mostra a pergunta pedida sem avaliar
a condição da tabela, e nos roteiros dos NPCs das missões 3, 5, 9, 10, 11, 13, 14, 24, 128, 131 e 151 nenhuma resposta começa a
missão (o da 14 termina na pergunta 2133). A resposta `M<n>` só existe na tabela de diálogo do pacote, que vem dos dados do
cliente original, e a referência a ignora. O NPC 196 (missão 18, resposta 685) é o único roteiro da referência que
começa uma missão, mas nenhum mapa do pacote o põe (a linha `7388:196:1:564` de `npcs.txt` é o NPC 564, na célula 196): na
prática a referência não começa missão nenhuma de Astrub por roteiro.

**Decisão (T217).** Quando o roteiro da referência não começa a missão, o motor segue a tabela de diálogo do cliente original
(respostas `M<n>` e as condições das perguntas), e lê `QE!=n` como «a missão n não está em andamento nem concluída». Razão: só
essa leitura torna coerente a tabela do jogo original. A pergunta que oferece o começo traz `QE!=n` e, como pergunta alternativa
(`seFalso`), a de «missão já feita» (14: 1856 oferece 1612/1613, 2133 é a fala de quem já a tem); com a leitura da referência
(`QE!=n` falso para quem nunca teve a missão) a oferta nunca apareceria para um personagem novo e a de «já feita» apareceria a
todos, e a resposta que começa seria inalcançável. Para quem já a tem, a condição falha em andamento e concluída (a oferta não
repete), por isso `QE!=` concluída passou de V para F; `QE==` não mudou (o troféu de ação 4 segue valendo para quem nunca
teve a missão ou já a concluiu). O mesmo vale para a pergunta de 878 (194: `QE!=190`), que o jogo original mostra a quem já
tem a 190. Pelo pacote, as 11 missões barradas (3, 5, 9, 10, 11, 13, 14, 24, 128, 131, 151) passam a ter começo na tabela
(teste `the_dialog_table_of_the_pack_starts_the_eleven_astrub_quests_for_a_character_who_never_had_them`); a 151 já começava,
porque o roteiro do 810 só pergunta 3353 e a resposta 2987 cai na tabela. Testes: `quest_state` e
`a_start_answer_gated_on_not_having_the_quest_is_shown_to_a_character_who_never_had_it` (conditions.rs), o de `dialogs.rs`, e o
de socket `saved_level_30_party_plays_quest_14_started_by_the_dialog_table_over_sockets` (spec 50, T217). O teste de socket
`newborn_breed_8_plays_quest_194_to_the_end_over_sockets` fixava a leitura só da referência (a 3788 aparecia a quem nunca teve a
190); passou a começar a 190 pela cadeia real 3786, 3323, 3787, 3325 antes da 3788. Os demais testes de missão seguem iguais;
as regras `avail:<n>` deles continuam sendo substitutos de começo que a tabela agora dispensa (não foram trocadas nesta volta).

**Mensagens**, no formato da spec 19 §1:

- `QL` → `QL+<missão>;<concluída>;<ordem>;<conta>;<repetível>|...`
- `QS<missão>` → `QS<missão>;<conta>;<repetível>|<etapa>|<objetivo>,<feito>;...|<anterior>|<próxima>[|<fala>]`

`ordem` pode vir vazia. `conta` e `repetível` saem da tabela (0 ou 1), não do progresso. `anterior` e `próxima` saem
sempre, vazias quando a etapa não tem vizinha. `fala` (a pergunta de diálogo da etapa) só sai quando a etapa tem uma.

**Tabela em memória.** Missão, etapa, objetivo e recompensa, com números inventados nos testes. Uma missão tem id, se é
da conta, se é repetível e a ordem na lista (vazia quando a tabela não põe). Uma etapa tem id, os objetivos dela (o
idioma não diz isso; spec 19 §2), a etapa anterior, a próxima, a pergunta de diálogo, se houver, e a recompensa. Um
objetivo tem id. A recompensa da etapa é experiência, kamas e itens (modelo e quantidade); vazia não dá nada e não sai
em `QL` nem em `QS`. A tabela não carrega texto: nome e frase ficam no idioma do cliente. Um id repetido, ou uma etapa
vizinha que não é outra etapa da mesma missão, recusa a missão inteira.

Exemplo sintético. Missão 1, não é da conta, não é repetível, ordem vazia. Etapa 10 com os objetivos 100 e 101, sem
anterior, próxima 11, sem pergunta. Etapa 11 com o objetivo 102, anterior 10, sem próxima, pergunta 500. Personagem na
etapa 10 com o 100 feito: `QL+1;0;;0;0` e `QS1;0;0|10|100,1;101,0||11`. Concluída na etapa 11, objetivo feito:
`QL+1;1;;0;0` e `QS1;0;0|11|102,1|10||500`.

O teste da tabela usa o exemplo acima e uma recompensa inventada na etapa 11 (40 de experiência, 10 kamas, um item 700).

**No servidor (volta qst-3).** O progresso fica em memória, por personagem, separado da tabela. Sem personagem escolhido
não há resposta. `QL` lista as missões que ele tem e que a tabela conhece, na ordem do id; uma missão sem linha na
tabela fica de fora. `QS` não responde quando ele não tem a missão ou a etapa não está na tabela. O outro personagem da
mesma conta não vê a missão. O teste de sessão usa o exemplo acima.

**Gravação (volta qst-4).** O progresso vai no registro do personagem (spec 49), versão 4, depois da porcentagem da
montaria: uma lista, na ordem do id da missão, de missão, etapa, objetivos feitos e concluída. `concluída` é 0 ou 1.
Os objetivos feitos são os ids, na ordem crescente. Personagem sem missão grava a lista vazia. Um registro da versão 3,
ou anterior, lê lista vazia. A tabela de missões não é gravada: é dado do servidor. O teste de sessão grava o exemplo
da etapa 10 e, ao ler de novo, `QL` e `QS` respondem como antes.

**Começar (volta qst-5).** Uma resposta de diálogo `M<missão>` (spec 46 §6.17) começa a missão na primeira etapa, a que
não tem anterior. Os objetivos dessa etapa começam por fazer e a missão não está concluída. O servidor manda
`Im054;<missão>` (o aviso da spec 31 §9) e o diálogo fecha (`DV`). Missão que a tabela não tem, etapa sem uma primeira,
ou missão que o personagem já tem: o progresso não muda e não sai `Im054`; o diálogo fecha do mesmo jeito. O progresso
é o mesmo que a volta qst-4 grava. O teste de sessão usa o exemplo acima: a resposta começa a missão 1 na etapa 10,
`QL` responde `QL+1;0;;0;0` e `QS` responde `QS1;0;0|10|100,0;101,0||11`.

**Falar (volta qst-6).** Um objetivo pode ser do tipo 1 (spec 19 §2): falar com um NPC, pelo número do modelo. Os
outros objetivos continuam só com o id; falar não os cumpre. Abrir o diálogo com esse modelo (`DC` aceito: `DCK` e a
pergunta) marca o objetivo da etapa atual como feito e manda `Im055;<missão>` depois da fala, uma vez por missão que
ganhou um objetivo. A etapa não avança, a missão não fica concluída e a recompensa não sai. Diálogo recusado, outro
modelo, objetivo já feito, objetivo de outra etapa ou missão já concluída: o progresso não muda e não sai `Im055`.
O teste de sessão parte do exemplo da etapa 10, com o objetivo 100 pedindo o modelo 7001: depois do `DC` desse NPC,
`QS` responde `QS1;0;0|10|100,1;101,0||11` e `QL` continua `QL+1;0;;0;0`.

**Entregar (volta qst-7).** Um objetivo pode pedir uma quantidade de um modelo de item a um NPC (o número do modelo do
NPC). Os outros objetivos continuam só com o id; abrir o diálogo não os cumpre e não tira item. Abrir o diálogo com
esse NPC (`DC` aceito: `DCK` e a pergunta), quando a bolsa tem pelo menos essa quantidade, tira essa quantidade (a bolsa
muda, `Ow`, `Im022;<quantidade>~<modelo>`) e marca o objetivo da etapa atual como feito. `Im055;<missão>` sai depois
desses avisos, uma vez por missão que ganhou um objetivo. A etapa não avança, a missão não fica concluída e a recompensa
não sai. Diálogo recusado, outro NPC, quantidade a menos (a bolsa não muda), modelo sem linha na tabela de itens,
objetivo já feito, objetivo de outra etapa ou missão já concluída: o progresso não muda e não sai `Im022` nem `Im055`.
O teste de sessão parte do exemplo da etapa 10, com o objetivo 100 pedindo 3 do modelo 9101 ao NPC 7001: com 2 na bolsa
o `DC` não marca; com 3, `QS` responde `QS1;0;0|10|100,1;101,0||11` e `QL` continua `QL+1;0;;0;0`.

**Vencer (volta qst-8).** Um objetivo pode pedir vencer, sozinho, uma quantidade de um modelo de monstro. Os outros
objetivos continuam só com o id; vencer não os cumpre. Uma luta vencida contra um grupo, em que o personagem é o único
da luta e não a abandonou, e em que os monstros do grupo trazem pelo menos essa quantidade desse modelo, marca o
objetivo da etapa atual como feito. `Im055;<missão>` sai depois do `GE` e antes do mapa, uma vez por missão que ganhou
um objetivo. A etapa não avança, a missão não fica concluída e a recompensa não sai. Uma quantidade maior do que a luta
trouxe não marca e não guarda o que faltou para a luta seguinte. Luta perdida, luta sem grupo, luta com outro
personagem, personagem que saiu da luta, quantidade zero, outro modelo, objetivo já feito, objetivo de outra etapa ou
missão já concluída: o progresso não muda e não sai `Im055`. O teste de sessão parte do exemplo da etapa 10, com o
objetivo 100 pedindo 1 do modelo 9001: depois da luta vencida sozinho contra o grupo que tem esse modelo, `QS` responde
`QS1;0;0|10|100,1;101,0||11` e `QL` continua `QL+1;0;;0;0`.

**Descobrir (volta qst-9).** Um objetivo pode pedir descobrir um mapa, pelo número do mapa. Os outros objetivos
continuam só com o id; chegar a um mapa não os cumpre. Uma troca de mapa para esse número (a resposta `GDM` da troca)
marca o objetivo da etapa atual como feito. `Im055;<missão>` sai depois do `GDM`, uma vez por missão que ganhou um
objetivo. A etapa não avança, a missão não fica concluída e a recompensa não sai. Criar o jogo já nesse mapa (`GC1`)
não marca e não sai `Im055`. Outro mapa, objetivo já feito, objetivo de outra etapa ou missão já concluída: o progresso
não muda e não sai `Im055`. O teste de sessão parte do exemplo da etapa 10, com o objetivo 100 pedindo o mapa de onde
o personagem entra: o `GC1` não marca; andar até uma saída que leva a outro mapa também não; ao voltar para o mapa
pedido, `QS` responde `QS1;0;0|10|100,1;101,0||11` e `QL` continua `QL+1;0;;0;0`. Chegar de novo não manda `Im055`.

**Recompensa (volta qst-10).** Enquanto falta objetivo na etapa, continua o que as voltas qst-6 a qst-9 dizem: a etapa
não avança, a missão não fica concluída e a recompensa não sai. Quando a marca deixa todos os objetivos da etapa atual
feitos, a recompensa dessa etapa sai uma vez. Experiência acima de zero soma na do personagem (`Im08;<experiência>`),
o nível sobe pelo que a tabela de experiência alcança, sem nunca descer (`AN<nível>`, uma vez por nível ganho) e a
ficha (`As`) sai. Kamas acima de zero somam (`Im045;<kamas>`), na mesma ficha. Cada item com quantidade acima de zero
e linha na tabela de itens entra na bolsa (`OAKO`), com o peso (`Ow`) e `Im021;<quantidade>~<modelo>`. Quantidade zero,
ou modelo sem linha, não dá nada e não avisa. Recompensa vazia não manda esses avisos. A etapa não avança. Sem etapa
seguinte, a missão fica concluída e `Im056;<missão>` sai depois do `Im055` e antes da recompensa. Com etapa seguinte,
a missão não fica concluída e não sai `Im056`. Objetivo já feito ou missão já concluída: a recompensa não sai de novo.
O teste de sessão usa uma etapa só, objetivo 100 de falar com o NPC 7001, recompensa de 40 de experiência, 10 kamas e
um item 9101 (mais um item de quantidade zero e um modelo sem linha): o `DC` marca e saem `Im055`, `Im056`, `Im08;40`,
`AN`, `Im045;10` e `Im021;1~9101`. `QL` responde `QL+1;1;;0;0` e `QS` responde `QS1;0;0|10|100,1||`. A vida não muda.

**Exige outra (volta qst-10).** Uma missão pode nomear outra que precisa estar concluída no livro desse personagem.
Sem isso, a resposta `M` não começa, não sai `Im054` e o diálogo fecha. O outro personagem da conta não conta. O teste
de sessão tenta a missão 2, que exige a 1, antes dela concluída: `QL` continua `QL+`. Depois da 1 concluída, a mesma
resposta começa a 2 (`Im054;2`) e `QL` responde `QL+1;1;;0;0|2;0;;0;0`.

**Avançar (volta qst-11).** Uma resposta de diálogo `A<missão>` (spec 46 §6.17) passa o personagem da etapa atual para a
seguinte, só quando todos os objetivos da etapa atual já estão feitos e a etapa tem vizinha. Os objetivos da seguinte
começam por fazer. A missão não fica concluída, a recompensa não sai de novo e não sai `Im`. O diálogo fecha (`DV`).
Missão que a tabela não tem, missão que o personagem não tem, objetivo ainda por fazer, etapa sem seguinte ou missão
já concluída: o progresso não muda; o diálogo fecha do mesmo jeito. O outro personagem da conta não avança. O teste
de sessão usa o exemplo, com o objetivo 100 pedindo falar com o NPC 7001 e sem o 101. A resposta `A` está no NPC 7002.
Antes da missão, ela deixa o livro vazio (`QL+`). A resposta `M` começa na etapa 10. Com o 100 ainda por fazer, `A`
deixa `QS` em `QS1;0;0|10|100,0||11`. Abrir o diálogo com o 7001 marca o 100 (`Im055`) e a etapa continua a 10
(`QS1;0;0|10|100,1||11`). A mesma resposta `A` passa para a etapa 11, sem `Im`: `QS` responde
`QS1;0;0|11|102,0|10||500` e `QL` continua `QL+1;0;;0;0`. O objetivo 102 também pede o 7001: abrir o diálogo marca,
conclui (`Im055`, `Im056`) e `QL` responde `QL+1;1;;0;0`. A resposta `A` depois de concluída não muda.

**Catálogo de Incarnam (voltas qst-12 a qst-17).** A tabela não é gravada (é dado do servidor); o servidor semeia a cadeia de
Incarnam da spec 31 §3 no começo. `quests::incarnam()` dá as missões, uma ou duas por volta. A volta qst-12 põe a 172
(uma etapa: vencer a classe sozinho e falar com 843; 105 de experiência) e a 173 (duas etapas: entregar 3 do item 384 a
846 com 120 de experiência e 150 kamas, depois descobrir o mapa 10307 com 25 de experiência). A volta qst-13 acrescenta
a 174 (uma etapa: vencer sozinho 976, 974, 971 e 980; 370 de experiência e o item 8536) e a 179 (uma etapa: falar com
860, 861, 862 e voltar a 855; 230 de experiência). A volta qst-14 acrescenta a 180 (uma etapa: falar com 858, 859, 848 e
voltar a 855; 150 de experiência e o item 8535; exige a 179) e a 181 (uma etapa: falar com 857 e entregar 1 do item 8528 a
858; 50 de experiência e 75 kamas). A volta qst-15 acrescenta a 182 (uma etapa: entregar 1 do item 8529 a 859; 150 de
experiência; exige a 181) e a 183 (uma etapa: falar com 868; 20 de experiência). A volta qst-16 acrescenta a 184 (uma
etapa: entregar 6 do item 289 e 6 do item 421 a 869; 250 de experiência, 2 do item 6897 e 1 do item 8537) e a 185 (uma
etapa: entregar 4 do item 311 a 870; 75 de experiência e 25 kamas). A volta qst-17 acrescenta a 188 (uma etapa: vencer
sozinho 1 do modelo 999 e falar com 876; 25 de experiência), com que a cadeia da spec 31 §3 fica inteira. O id do objetivo
que a spec não registra é um substituto (o cliente só o repete na `QS`). O teste `the_incarnam_catalog_holds_the_first_eleven_quests`
conferiu a tabela; o teste de sessão `the_seeded_incarnam_catalog_starts_172_and_marks_the_talk_objective` começa a 172
por uma resposta e marca o objetivo de falar com 843.

**Fala da etapa (voltas qst-18 a qst-21).** A tabela do §3 da spec 31 registra a pergunta de diálogo com que cada missão abre; a
etapa guarda esse número e a `QS` o repete no campo `fala` (spec 19 §1). A volta qst-18 semeia a fala das duas primeiras
missões: a 172 abre na pergunta 3540 e a 173, na primeira etapa, na 3567 (a segunda etapa, de descobrir o mapa, não tem
fala). A volta qst-19 semeia a fala das duas seguintes: a 174 abre na pergunta 3573 e a 179, na 3636. A volta qst-20
semeia a fala da 180 (pergunta 3637) e da 181 (pergunta 3646). A volta qst-21 semeia a fala das quatro últimas: a 183 abre
na pergunta 3706, a 184 na 3710, a 185 na 3718 e a 188 na 3771. O teste
`the_incarnam_catalog_holds_the_first_eleven_quests` confere as falas; o teste de sessão
`the_seeded_incarnam_catalog_starts_172_and_marks_the_talk_objective` abre o diálogo do 843 na pergunta 3540, começa a 172
e marca o objetivo de falar, com a `QS` a repetir `...|||3540`; o teste `the_seeded_incarnam_catalog_starts_174_with_its_dialogue_question`
abre o diálogo do 847 na pergunta 3573, começa a 174 e a `QS` repete `...|||3573`; o teste
`the_seeded_incarnam_catalog_starts_181_with_its_dialogue_question` abre o diálogo do 856 na pergunta 3646, começa a 181 e a
`QS` repete `...|||3646`; os testes `the_seeded_incarnam_catalog_starts_183_with_its_dialogue_question` e
`the_seeded_incarnam_catalog_starts_184_with_its_dialogue_question` abrem os diálogos do 868 (pergunta 3706) e do 869
(pergunta 3710), começam a 183 e a 184 e a `QS` repete `...|||3706` e `...|||3710`.

**Jogar do começo ao fim (volta qst-22).** Um teste de sessão joga a 172 semeada inteira: começa a missão na primeira etapa, vence a 973 sozinho numa luta vencida (o objetivo de vencer fica feito e sai `Im055`), fala com o 843 (o objetivo de falar fica feito, sai `Im055`, a etapa não tem seguinte e a missão fica concluída com `Im056`) e recebe a recompensa de 105 de experiência (`Im08`), que entra na do personagem. `QL` responde `QL+172;1;;0;0` e `QS` repete a etapa com os dois objetivos feitos. O teste é `the_seeded_incarnam_catalog_plays_172_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-23).** Um teste de sessão joga a 173 semeada inteira: começa a missão no 846 (resposta de aceita, `Im054`), fala de novo com o 846 que toma os 3 do item 384 da bolsa (`Im022`) e cumpre a etapa com a recompensa de 120 de experiência (`Im08`) e 150 kamas (`Im045`), a resposta `A173` passa a etapa para a seguinte (descobrir o 10307) sem concluir a missão, e a chegada ao mapa 10307 numa troca de mapa marca a descoberta (`Im055`), conclui a missão (`Im056`) e dá os 25 de experiência (`Im08`) da última etapa. `QL` responde `QL+173;1;;0;0` e `QS` repete a última etapa com o objetivo feito. O teste é `the_seeded_incarnam_catalog_plays_173_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-24).** Um teste de sessão joga a 174 semeada inteira: começa a missão na primeira etapa e vence sozinho uma luta contra um grupo com os quatro monstros (976, 974, 971 e 980), o que deixa os quatro objetivos de vencer feitos (`Im055`), sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 370 de experiência (`Im08`) e o item 8536, que entra na bolsa (`Im021`). `QL` responde `QL+174;1;;0;0` e `QS` repete a etapa com os quatro objetivos feitos. O teste é `the_seeded_incarnam_catalog_plays_174_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-25).** Um teste de sessão joga a 179 semeada inteira: começa a missão no 855 (resposta de aceita, `Im054`) e fala, um a um, com os três guardas 860, 861 e 862 (cada conversa marca o objetivo de falar e sai `Im055`), e de volta ao 855 o último objetivo de falar fica feito, sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 230 de experiência (`Im08`). `QL` responde `QL+179;1;;0;0` e `QS` repete a etapa com os quatro objetivos feitos. O teste é `the_seeded_incarnam_catalog_plays_179_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-26).** Um teste de sessão joga a 180 semeada inteira: a missão exige a 179 concluída, e a resposta de aceita no 855 só começa a 180 depois dessa (antes, o `DR` só fecha o diálogo e `QL` fica vazio). Com a 179 concluída, começa a missão no 855 (`Im054`) e fala, um a um, com 858, 859 e 848 (cada conversa marca o objetivo de falar e sai `Im055`), e de volta ao 855 o último objetivo de falar fica feito, sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 150 de experiência (`Im08`) e o item 8535, que entra na bolsa (`Im021`). `QL` responde `QL+179;1;;0;0|180;1;;0;0` e `QS` repete a etapa com os quatro objetivos feitos. O teste é `the_seeded_incarnam_catalog_plays_180_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-27).** Um teste de sessão joga a 181 semeada inteira: a resposta de aceita no 856 começa a missão (`Im054`), falar com o 857 marca o objetivo de falar (`Im055`), e falar com o 858 com o item 8528 na bolsa tira o item (`Im022`), fica com os dois objetivos da etapa feitos, sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 50 de experiência (`Im08`) e 75 kamas (`Im045`). `QL` responde `QL+181;1;;0;0` e `QS` repete a etapa com os dois objetivos feitos. O teste é `the_seeded_incarnam_catalog_plays_181_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-28).** Um teste de sessão joga a 182 semeada inteira: a missão exige a 181 concluída, e não começa enquanto a 181 está aberta (`QL` fica vazio e `QS182` não responde). Com a 181 concluída, a 182 começa na primeira etapa (`QL+181;1;;0;0|182;0;;0;0`) e falar com o 859 com o item 8529 na bolsa tira o item (`Im022`), fica com o único objetivo da etapa feito, sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 150 de experiência (`Im08`). `QL` responde `QL+181;1;;0;0|182;1;;0;0` e `QS` repete a etapa com o objetivo feito. O teste é `the_seeded_incarnam_catalog_plays_182_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-29).** Um teste de sessão joga a 183 semeada inteira: a resposta de aceita no 868 começa a missão na primeira etapa (`Im054`) e falar de novo com o 868 marca o único objetivo de falar (`Im055`), sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 20 de experiência (`Im08`). `QL` responde `QL+183;1;;0;0` e `QS` repete a etapa com o objetivo feito. O teste é `the_seeded_incarnam_catalog_plays_183_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-30).** Um teste de sessão joga a 184 semeada inteira: a resposta de aceita no 869 começa a missão na primeira etapa (`Im054`) e falar com o 869 com os dois itens na bolsa (6 de 289 e 6 de 421) tira os dois (`Im022`), fica com os dois objetivos da etapa feitos, sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 250 de experiência (`Im08`) mais 2 de 6897 e 1 de 8537 na bolsa (`Im021`). `QL` responde `QL+184;1;;0;0` e `QS` repete a etapa com os dois objetivos feitos. O teste é `the_seeded_incarnam_catalog_plays_184_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-31).** Um teste de sessão joga a 185 semeada inteira: a resposta de aceita no 870 (pergunta 3718) começa a missão na primeira etapa (`Im054`) e falar com o 870 com os quatro itens 311 na bolsa tira os quatro (`Im022`), fica com o único objetivo da etapa feito, sem etapa seguinte conclui a missão (`Im056`) e paga a recompensa de 75 de experiência (`Im08`) mais 25 de kamas (`Im045`). `QL` responde `QL+185;1;;0;0` e `QS` repete a etapa com o objetivo feito. O teste é `the_seeded_incarnam_catalog_plays_185_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Jogar do começo ao fim (volta qst-32).** Um teste de sessão joga a 188 semeada inteira: começa a missão na primeira etapa, vence sozinho uma luta contra um grupo com o monstro 999 (o único objetivo da etapa, o 778, fica feito e sai `Im055`; a etapa não tem seguinte e a missão fica concluída com `Im056`, sem falar com o 876, como no pacote e na referência) e recebe a recompensa de 25 de experiência (`Im08`), que entra na do personagem. `QL` responde `QL+188;1;;0;0` e `QS` repete a etapa com o objetivo feito. Com esta, as onze missões da cadeia da spec 31 §3 estão jogadas do começo ao fim nesse servidor. O teste é `the_seeded_incarnam_catalog_plays_188_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Colher para a 184 (volta qst-33).** Um teste de sessão joga a 184 semeada do começo ao fim obtendo os dois itens da etapa por colheita, e não pelo console: o personagem aprende o ofício, colhe o item 289 num objeto do mapa e o 421 noutro (`GA500`, a espera, o fim), a bolsa chega a pelo menos seis de cada, e falar com o 869 tira os seis de cada (`Im022`), conclui a missão (`Im056`) e paga 250 de experiência (`Im08`) mais 2 de 6897 e 1 de 8537 (`Im021`). `QL` responde `QL+184;1;;0;0`. É o que a tabela do §3 da spec 31 chama de colheita: os itens saem do mapa, não de uma entrega pronta. O teste é `the_seeded_incarnam_catalog_plays_184_to_the_end_by_gathering`, em `crates/game-server/src/session/quests.rs`.

**Vencer a luta com um feitiço de verdade (volta qst-34).** Um teste de sessão joga a luta da 172 semeada até o fim sem rebaixar a vida do monstro por fora: um único 973 com a vida real da tabela, o personagem lança o feitiço de nível baixo (`GA3007`) no monstro adjacente, a luta acaba (`GE`) e o objetivo de vencer fica feito (`Im055`), como num combate real; falar com o 843 conclui a missão e paga os 105 de experiência (`Im08`). É o primeiro passo para as lutas do caminho jogáveis de verdade, sem o atalho de zerar a vida. O teste é `the_seeded_incarnam_catalog_wins_the_172_fight_with_a_real_spell`, em `crates/game-server/src/session/quests.rs`.

**Vencer a luta com um feitiço de verdade (volta qst-35).** O mesmo teste de sessão, agora para a 188 semeada: um único 999 com a vida real da tabela, o personagem lança o feitiço de nível baixo (`GA3007`) no monstro adjacente, a luta acaba (`GE`) sem rebaixar a vida por fora e o objetivo de vencer fica feito (`Im055`), o que conclui a missão (`Im056`) e paga os 25 de experiência (`Im08`). O teste é `the_seeded_incarnam_catalog_wins_the_188_fight_with_a_real_spell`, em `crates/game-server/src/session/quests.rs`.

**Vencer a luta com um feitiço de verdade (volta qst-36).** O mesmo teste de sessão, agora para a 174 semeada e o seu grupo de quatro monstros (976, 974, 971 e 980), cada um com a vida real (baixa) da tabela: o personagem lança o feitiço de nível baixo (`GA3007`) em dois deles, passa o turno (`Gt`), os monstros jogam, e com mais dois feitiços de verdade derruba os dois últimos, a luta acaba (`GE`) sem rebaixar a vida por fora, os quatro objetivos de vencer ficam feitos (`Im055`), sem etapa seguinte a missão fica concluída (`Im056`) e a recompensa sai (370 de experiência `Im08` e o item 8536 na bolsa, `Im021`). É a primeira luta de grupo do caminho jogável vencida só com feitiços. O teste é `the_seeded_incarnam_catalog_wins_the_174_fight_with_a_real_spell`, em `crates/game-server/src/session/quests.rs`.

**Vencer a luta com o feitiço de classe da tabela (volta qst-37).** As voltas qst-34 a qst-36 lançam o feitiço de nível baixo com a tabela de feitiços vazia, em que o servidor usa os seus próprios valores (`SPELL_DAMAGE` de 10 a 3 PA). Esta volta, um teste de sessão joga a 188 semeada com uma tabela de feitiços de verdade: o feitiço de início da classe do personagem (raça 2, o 7) está na tabela com os valores da spec (3 PA, alcance 1 a 6, 4 de dano neutro), e não os 10 do atalho. Um único 999 com a vida real (6) da tabela sobrevive ao primeiro lançamento com 2 de vida (prova de que o feitiço tirou 4, e não 10), o turno passa (`Gt`), o monstro de IA em branco não faz nada, e o segundo lançamento de verdade derruba o monstro, a luta acaba (`GE`) sem rebaixar a vida por fora e o objetivo de vencer fica feito (`Im055`), o que conclui a missão (`Im056`) e paga os 25 de experiência (`Im08`). É a primeira luta do caminho vencida pelo feitiço de classe lido da tabela, e não pelo atalho de tabela vazia. O teste é `the_seeded_incarnam_catalog_wins_the_188_fight_with_a_class_spell`, em `crates/game-server/src/session/quests.rs`.

**Vencer a luta com o feitiço de classe da tabela (volta qst-38).** O mesmo teste de sessão da volta qst-37, agora para a 172 semeada e o seu monstro de classe 973: com a tabela de feitiços de verdade (o feitiço de início da raça 2, o 7, com 3 PA, alcance 1 a 6 e 4 de dano neutro), um único 973 com a vida real (6) da tabela sobrevive ao primeiro lançamento com 2 de vida (prova de que o feitiço tirou 4, e não os 10 do atalho de tabela vazia), o turno passa (`Gt`), o monstro de IA em branco não faz nada, e o segundo lançamento de verdade derruba o monstro, a luta acaba (`GE`) sem rebaixar a vida por fora e o objetivo de vencer fica feito (`Im055`); falar com o 843 conclui a missão (`Im056`) e paga os 105 de experiência (`Im08`). É a primeira missão do caminho (a 172) vencida pelo feitiço de classe lido da tabela. O teste é `the_seeded_incarnam_catalog_wins_the_172_fight_with_a_class_spell`, em `crates/game-server/src/session/quests.rs`.

**Vencer a luta de grupo com o feitiço de classe da tabela (volta qst-39).** O mesmo teste de sessão da volta qst-36, agora para a 174 semeada e o seu grupo de quatro monstros (976, 974, 971 e 980), cada um com a vida real (6) da tabela e IA em branco: com a tabela de feitiços de verdade (o feitiço de início da raça 2, o 7, com 3 PA, alcance 1 a 6 e 4 de dano neutro), o primeiro lançamento tira 4 dos 6 de vida do 976, que sobrevive com 2 (prova de que o feitiço tirou 4, e não os 10 do atalho de tabela vazia); em quatro turnos de dois lançamentos cada (`Gt` entre eles, 6 PA / 3 PA por feitiço) os quatro monstros caem, a luta acaba (`GE`) sem rebaixar a vida por fora, os quatro objetivos de vencer ficam feitos (`Im055`), sem etapa seguinte a missão fica concluída (`Im056`) e a recompensa sai (370 de experiência `Im08` e o item 8536 na bolsa, `Im021`). É a primeira luta de grupo do caminho vencida pelo feitiço de classe lido da tabela. O teste é `the_seeded_incarnam_catalog_wins_the_174_fight_with_a_class_spell`, em `crates/game-server/src/session/quests.rs`.

**Do primeiro passo do caminho à primeira masmorra (volta qst-44).** Um teste de sessão joga o primeiro trecho do caminho numa só sessão, do recém-nascido à masmorra: um personagem novo (AA) nasce em Incarnam, começa a 172 pelo diálogo de classe, vence o 973 sozinho com o feitiço de classe real (dois lançamentos, sem reescrever a vida), conclui a 172 (`Im056`) e sobe de nível, e, na mesma sessão, fecha o diálogo de classe (`DV`), fala com o guardião da masmorra (modelo 7004), que oferece a resposta da chave, gasta a chave e o manda para a primeira sala (`GDM` do mapa da sala; spec 50 §2). Prova a ligação entre a primeira missão e a entrada na primeira masmorra, que nenhum teste cobria junto. O teste é `a_newborn_character_finishes_the_first_quest_and_enters_the_first_dungeon`, em `crates/game-server/src/session/quests.rs`.

**Vencer a luta de uma sala da masmorra contra um monstro que joga de verdade (volta qst-45).** Um teste de sessão joga a luta de uma sala da primeira masmorra (spec 50 §3) sem rebaixar a vida do monstro por fora: um único monstro com a vida real (6) da tabela e IA de verdade (ia 1) toma o seu turno em vez da IA em branco (0); o personagem de nível baixo lança o feitiço de classe (4 de dano), o monstro sobrevive com 2, joga, o turno volta ao personagem ainda vivo, e o segundo lançamento derruba o monstro, a luta acaba (`GE`) e a vitória leva o personagem para a sala seguinte (`GDM`). É a primeira luta de sala de masmorra vencida de verdade, sem o atalho de reescrever a vida ou a casa do monstro. O teste é `the_first_dungeon_room_fight_is_won_against_a_monster_that_fights_back`, em `crates/game-server/src/session/dungeon.rs`.

**Da entrada da masmorra ao tesouro contra um monstro que joga de verdade (volta qst-46).** Um teste de sessão joga a primeira masmorra inteira (spec 50 §2, §3) do guardião ao tesouro sem rebaixar a vida do monstro por fora: o personagem gasta a chave na resposta do guardião (modelo 7004) e entra na sala (`GDM`), anda até o grupo fixo da sala, posiciona e pronto; um único monstro com a vida real (6) da tabela e IA de verdade (ia 1) toma o seu turno em vez da IA em branco (0); o personagem lança o feitiço de classe (4 de dano), o monstro sobrevive com 2, joga, o turno volta ao personagem ainda vivo, e o segundo lançamento derruba o monstro, a luta acaba (`GE`) e a vitória o leva à sala do tesouro (`GDM`). É a primeira masmorra jogada do começo ao fim contra um monstro que luta de verdade, sem o atalho de reescrever a vida ou a casa do monstro. O teste é `the_first_dungeon_is_played_to_the_treasure_against_a_monster_that_fights_back`, em `crates/game-server/src/session/dungeon.rs`.

**Encadear as sete primeiras missões até o fim (voltas qst-47 a qst-51).** Um teste de sessão joga um personagem novo do começo ao fim das sete primeiras missões de Incarnam (172, 173, 174, 179, 180, 181, 182) numa só sessão: nasce em Incarnam, começa a 172 pelo diálogo de classe, vence o 973 sozinho com o feitiço de classe real (sem reescrever a vida) e conclui a 172 (`Im056`, 105 de experiência); começa a 173 no 846, entrega os 3 do item 384 (`Im022`), recebe 120 de experiência e 150 kamas, passa a etapa com `A173` e descobre o 10307 a pé numa troca de mapa (`Im056`, mais 25 de experiência); com a 173 concluída começa a 174 no 847 e vence o grupo dos quatro monstros (976, 974, 971 e 980) com o feitiço de classe de nível baixo (dois lançamentos por turno, sem reescrever a vida), o que deixa os quatro objetivos de vencer feitos (`Im055`), conclui a missão (`Im056`) e paga 370 de experiência e o item 8536 na bolsa (`Im021`); com a 174 concluída começa a 179 no 855 (pergunta 3636, resposta 3208), fala com os três guardas 860, 861 e 862 (cada um com uma fala sem respostas, `Im055`), volta ao 855, conclui a missão (`Im056`) e paga 230 de experiência; com a 179 concluída começa a 180 no 855 (pergunta 3637, resposta 3240, que exige a 179), fala com 858, 859 e 848 (cada um com uma fala sem respostas, `Im055`), volta ao 855, conclui a missão (`Im056`) e paga 150 de experiência e o item 8535 na bolsa (`Im021`); com a 180 concluída começa a 181 no 856 (pergunta 3646, resposta 9101), fala com o 857 (uma fala sem respostas, `Im055`), entrega 1 do item 8528 ao 858 (`Im022`), conclui a missão (`Im056`) e paga 50 de experiência (`Im08`) e 75 kamas (`Im045`); com a 181 concluída a 182 (que exige a 181) começa sozinha na primeira etapa, o recém-nascido entrega 1 do item 8529 ao 859 (`Im022`), conclui a missão (`Im056`) e paga 150 de experiência (`Im08`). `QL` responde `QL+172;1;;0;0|173;1;;0;0|174;1;;0;0|179;1;;0;0|180;1;;0;0|181;1;;0;0|182;1;;0;0` e o personagem passa do nível 3. É o caminho jogável provado do recém-nascido até a sétima missão concluída, só com feitiços de verdade. O teste é `a_newborn_character_chains_the_first_seven_incarnam_quests`, em `crates/game-server/src/session/quests.rs`.

**Recusar a que exige outra até a exigida ser jogada (volta qst-55).** Um teste de sessão prova, com o catálogo semeado, que a resposta de aceita da 180 (que exige a 179) no 855 só fecha o diálogo e deixa `QL` vazio enquanto a 179 está aberta; depois de a 179 ser jogada até o fim no mesmo NPC (fala com os três guardas, volta ao 855, `Im056` e 230 de experiência), a mesma resposta no 855 começa a 180 (`Im054`) e `QL` responde `QL+179;1;;0;0|180;0;;0;0`. A exigência é cumprida por jogo, sem `set`. O teste é `a_quest_that_requires_another_is_refused_until_the_other_is_played_to_the_end`, em `crates/game-server/src/session/quests.rs`.

**Missões de Astrub (volta T141).** O catálogo `quests::astrub()` traz as três primeiras missões de Astrub sem exigência e só com falar e levar item, com os números reais de missão, etapa e objetivo de `missoes.txt`: a 9 (etapas 23 e 27, NPC 448, mapa 7394), a 12 (etapas 38, 39 e 40, itens para o 449 no mapa 7396 e falas com o 487 no 7397) e a 147 (etapa 263, NPC 807, mapa 7412). Os testes `character_plays_quest_9_to_the_end_over_sockets`, `..._12_...` e `..._147_...` partem de um personagem em 7411 e andam pelas saídas reais de `saidas.txt`. A 9 começa pelo diálogo do pacote (pergunta 1840, resposta 1746, ação `M9+P2069`); a condição `QE!=9` da 1840 não vale para quem nunca teve a missão, por isso a regra da 448 pergunta a 1840 enquanto a missão está disponível e deixa a resposta para a tabela de diálogo. O roteiro de referência dos NPCs de Astrub não recolhe itens nem confirma etapa: as regras escritas nos testes recolhem os itens (`bring`) e confirmam o objetivo de levar (`obj`), o que passa a missão à etapa seguinte. Substitutos: a 12 e a 147 não têm giver nem ação de diálogo no pacote; uma regra do 449 e outra do 807 as começam na primeira fala. Na 12 a fala com o 487 vem antes de cada entrega.

**Descobrir sem coordenada (volta T150).** O pacote tem 46 objetivos `discover` sem campo, que o servidor lia como `Later`; o texto do objetivo no idioma do cliente (`quests_pt`, objetivo `t=4`) só nomeia o lugar. Ao ler `missoes.txt`, `parse_table` troca o objetivo pela tabela substituta abaixo (`discover_stand_in`, antes de virar `Later`); o objetivo que não está nela segue `Later`. `Discover(mapa)` cumpre ao chegar ao mapa; `DiscoverAny(mapas)` ao chegar a qualquer um deles.

| Objetivo | Missão (Astrub) | Lugar que o texto nomeia | Mapas |
|---|---|---|---|
| 178, 286, 287 | 3 (etapa 4) | os campos de Astrub | subárea 98: os 27 mapas de `maps` (7402 a 7406, 7418 a 7422, 7434 a 7438, 7450 a 7455, 7468, 7469, 7471, 7485, 7613, 11996) |
| 264 | 45 (etapa 135) | (fonte real) | 7571: o script da missão 45 na referência fixa o mapa (`DiscoverMapObjective(264, 7571)`) |
| 192 | 11 (etapa 31) | o acampamento dos bandidos | 7386 (único mapa da subárea 174) |
| 198 | 11 (etapa 103) | a casa do Kry bebê | 7424 (mapa do NPC 451) |
| 454 | 128 (etapa 218) | a estátua de classe 5 | o templo de classe 5, subárea 17: 50, 516, 741, 1469, 1517, 1533, 1535 (os que têm saída real) |
| 159 | 27 (etapa 83) | o fundo da mina | as minas de Astrub, subárea 96: 7470, 7486, 7487, 7556, 7599, 7600, 7603, 7604, 7605, 8538, 8572 |
| 460, 462 | 131 (etapa 222) | a torre do castelo, a casa da milícia | o castelo de Amakna, subárea 180 (82 mapas com saída real, de 220 a 10353) |
| 463 | 131 | a prisão | o subsolo do castelo, subárea 181 (25 mapas, de 9620 a 9665) |
| 465 | 131 | a prisão da subárea 34 | a subárea 34: 999 a 1003 e 1048 |
| 466 | 131 | a fonte no porto da subárea 1 | o porto da subárea 1 (64 mapas, de 164 a 9663) |

Os objetivos 459 (4,-7) e 464 (9,-1) da 131 já trazem coordenada e cumprem por `DiscoverAt`. As quatro últimas linhas são aproximações largas: o texto nomeia um lugar de dentro da subárea que não tem mapa próprio no pacote, então qualquer mapa da subárea cumpre.

Reconferido em T189 (os 13 objetivos de descobrir mapa sem campo de Incarnam e Astrub: 178, 286, 287, 264, 192, 198, 454, 159, 460, 462, 463, 465, 466; teste `the_thirteen_discover_objectives_of_the_early_quests_all_have_a_stand_in`). Fechado de verdade: só o 264 (script da missão 45) e o 750 da 173 (coordenada 5,1 do próprio pacote). Seguem substitutos os outros 12, e não há dado a buscar: o servidor de referência só carrega missões com script, e só os scripts das missões 45 e 173 declaram `DiscoverMapObjective`; as linhas de objetivo da tabela do banco dele (tipo 4) trazem só o nome do lugar (e, em alguns, `x`,`y`, que o pacote já usa) e um campo `quest_data` que nenhum código lê; o `maps_pt` do idioma só nomeia áreas e subáreas, nunca um mapa. Nenhum conversor da sala suja gera então um mapa a mais, e a sala suja não mudou. A resposta 9102 do teste da 173 é só do teste: o roteiro real do pacote para o 846 (`bring:173;ask:3571`) já avança a etapa ao entregar a lã, sem resposta de diálogo.

Procurado em T169: a referência cumpre o descobrir de mapa só pelos scripts de missão (`DiscoverMapObjective`), e só dois existem (o 264, acima, e o 750 da missão 173, que o pacote já traz por coordenada); as demais missões de Astrub não têm script, então não há fonte real para as linhas acima (todas seguem substitutas) nem para as de baixo. Ainda `Later`: 2, 36 a 38, 40, 67, 127 a 129, 253, 256, 2980 e os demais de fora de Astrub, porque o texto não leva a um mapa só sem outro dado. Testes de socket das voltas T152, todos com as saídas reais de `saidas.txt` e as posições de `maps_pt.json`: `character_tours_the_castle_of_quest_131_over_sockets` (NPC 747 em 7363 começa pela resposta real 2688; o passeio de 60 trocas de mapa pelo castelo, o subsolo, o porto e a prisão da subárea 34 marca os sete objetivos de descobrir; a fala final com o 747 paga 7000 de experiência e 50 kamas e termina a 131), `character_plays_quest_128_to_the_end_over_sockets` (NPC 732 em 8534 começa pelas respostas reais 2662 e 2663; templo de classe 5, uma fala com o 732, que confirma o 454, abre a etapa 234 e paga o 484, e a fala com o 733 em 8601, que paga 1500, 50 kamas e o item 7934) e `character_plays_quest_27_to_the_end_over_sockets` (53 trocas de mapa; a 27 não tem NPC que a comece no pacote e o NPC 459 não tem mapa, então a regra do 486 a começa na primeira fala e o 459 fica em 7363 com pergunta vazia; as regras tomam os itens e confirmam os objetivos). A volta T153 conferiu a regra: o servidor de referência passa para a etapa seguinte assim que o último objetivo fica cumprido, com recompensa ou sem, então a fala que marca o último objetivo de um roteiro de NPC também passa a etapa (a etapa 82 da 27 passa na primeira fala com o 479, a 234 da 128 na primeira fala com o 732), sem segunda fala.

Testes de socket da volta T153, todos com as saídas reais e a missão começada pelas respostas reais do diálogo: `character_plays_quest_5_to_the_end_over_sockets` (NPC 462 em 7544: 1918 -> 1657, 1921 -> 1658 e `M5`; três entregas de itens pagam as etapas 10 a 12 e a luta contra um monstro 47 paga a 13 e termina a missão; a ficha desse 47 é a do pacote, inteira, e o nível é 80), `character_plays_quest_14_to_the_end_over_sockets` (NPC 467 em 7548: 1856 -> 1613, 1858 -> 1649 e `M14`; três entregas, a segunda pede o item 6800 que a primeira pagou) e `character_plays_quest_53_to_the_end_over_sockets` (NPC 477 em 7551: 1852 -> 1610 e `M53`; o grupo fixo de oito monstros 480 de 7552 cai com o personagem sozinho, nível 50, e a fala final paga a etapa 148). O grupo de monstros de uma luta passou de sete para oito lugares, para o grupo fixo de oito lutar inteiro. Nenhum NPC das três missões tem roteiro no pacote: as regras escritas nos testes perguntam enquanto a missão está disponível, tomam os itens e confirmam o objetivo que passa a etapa.

Testes de socket da volta T154, com as saídas reais e a missão começada pelas respostas reais do diálogo: `character_plays_quest_151_to_the_end_over_sockets` (NPC 810 em 7366: 3353 -> 2987 e `M151`; o monstro 31 cai no grupo real de 7489, a 13 trocas de mapa, e marca o objetivo 566; o 61 não está em nenhum grupo aleatório de Astrub, que só sorteia monstros neutros, e o 104 aparece uma vez só num grupo real, nunca dois, então os pares 61 e 104 são duas lutas forçadas do NPC, pelas respostas 9151 e 9152 escritas no teste, com dois inimigos de grau 1 cada, porque o objetivo conta os monstros de uma luta só; a primeira fala marca o objetivo de falar 569 e a vitória do último par paga 7500 de experiência, 200 kamas e o item 1568 e termina a missão) e `character_plays_quest_152_first_step_over_sockets` (NPC 811 em 7429: 3364 -> 3008, 3365 -> 3009, 3366 -> 3010 e `M152`; nenhum dos monstros 47, 344 e 343 está em grupo real de Astrub, então são três lutas forçadas, pelas respostas 9161 (um 343), 9162 (dois 47) e 9163 (dois 344); a ficha do 47 perde todos os feitiços e a do 343 perde o 632, que o único feitiço do jogador de teste não vence; a vitória da última luta paga 5000 de experiência e a própria vitória passa a missão à etapa 281). A etapa 281 da 152 pede falar com o NPC 813, que não está em `npcs.txt`: fica registrada e não é jogada.

Testes de socket da volta T155, lote de missões só de falar e entregar entre os NPCs 474 a 497, todas com as saídas reais e o início por regra escrita no teste (nenhuma ação de diálogo do pacote começa as quatro, e o pacote não tem roteiro para esses NPCs): `character_plays_quest_15_to_the_end_over_sockets` (a primeira fala ao 489 em 7441 começa a 15 e marca a fala da etapa 45, 600 de experiência; 474 em 7412 e 493 em 7415 marcam os dois objetivos da etapa 49, 1200; 481 em 7442 paga a 51, 1200 e o item 6786, e termina), `character_plays_quest_16_to_the_end_over_sockets` (492 em 7396 começa e paga a etapa 44, 600 e o item 6798; 486 em 7516 recebe o 6798, 1200; 479 em 7361 e 492 recebem o 6803, que o pacote não dá a ninguém e fica na bolsa desde o início, e a etapa 47 paga 1200 e o item 6781), `character_plays_quest_38_to_the_end_over_sockets` (479 começa e paga a etapa 93, 1200 e o item 6849; 485 em 7443 recebe o item; 497 em 7545 paga a 94, 1800 e o item 6785) e `character_plays_quest_39_to_the_end_over_sockets` (484 em 7377 começa; 485 marca a segunda fala e paga a etapa 102, 1200 e o item 6853; 496 em 7395 e a entrega do item a 492 pagam a 104, 1800 e o item 6782). Nenhuma das quatro pede monstro. A volta T156 conferiu que o servidor de referência passa a etapa assim que o último objetivo fica cumprido seja qual for o NPC (a função de completar objetivo do modelo de missão paga e troca de etapa na mesma chamada), então a fala simples (sem roteiro), a entrega a um NPC sem roteiro e a vitória que cumpre o último objetivo também passam a etapa na hora, e os testes não precisam de regra que faça a primeira pergunta.

Testes de socket da volta T156, as quatro missões que sobravam de falar, entregar e derrotar entre os NPCs 473 a 495, com as saídas reais e o início por regra escrita no teste (o pacote não tem resposta nem roteiro que as comece): `character_plays_quest_7_to_the_end_over_sockets` (o NPC 475 não está em nenhum mapa de `npcs.txt`, então fica em 7411, casa 200, com a primeira pergunta 2012 do 473 escrita no teste; a primeira fala começa a 7 e paga a etapa 20, 600; 478 em 7442 paga a 22, 1200; o item 6779, que o pacote não dá a ninguém e fica na bolsa, vai ao 475 e a 24 paga 1200 e o item 6784), `character_plays_quest_20_to_the_end_over_sockets` (482 em 7511 começa; a fala com 484 em 7377 e outra com 482 pagam a etapa 68, 1200; 494 em 7427 paga a 69, 900 e o item 6780; o grupo real de 7607 tem dois monstros 52 e, vencido, marca o objetivo de derrotar; a fala final com o 494 paga a 76, 900, e termina), `character_plays_quest_21_to_the_end_over_sockets` (seis entregas entre 482, 486 e 495; as etapas pagam 600, 1200 e 1200 e os itens ficam na bolsa) e `character_plays_quest_37_to_the_end_over_sockets` (486 começa; 487, 484 e 473 completam as quatro falas da etapa 90, 600; o monstro 31 do grupo real de 7489 paga a 91, 1200; a fala com o 473 paga a 92, 1200, e termina). Nenhuma ficha de monstro foi editada. A volta T156 também fez o servidor passar a etapa na hora quando o último objetivo cai por fala sem roteiro, entrega ou vitória (antes só o NPC com roteiro passava).

Testes de socket da volta T157, o lote de entregas ao NPC 808 em 7314 (7 saídas reais desde o mapa do zaap de Astrub), cada missão de uma etapa e começada por regra escrita no teste (a pergunta 3336 do 808 não tem resposta, ação nem roteiro no pacote): `character_plays_quest_148_to_the_end_over_sockets` (7904 e 7903 duas vezes e 10786 duas vezes; 30000 de experiência e os itens 989 e 281), `character_plays_quest_150_to_the_end_over_sockets` (10789 duas vezes, 10790 e 10791; 350000, 11000 kamas e cinco itens), `character_plays_quest_493_to_the_end_over_sockets` (10787 três vezes, sem recompensa) e `character_plays_quest_149_to_the_end_over_sockets` (2598 e 2599 cinco vezes, 2179 dez vezes e 10788 três; o objetivo 3517 pela posição 4,-22, o mapa 7408, a 8 saídas reais de 7314 e com as posições reais de `maps_pt.json`, paga 120000, 6000 kamas e três itens e termina). Substituto: os itens entram na bolsa desde o início, porque o pacote só os solta de monstros cujos grupos ficam longe de Astrub (ou de nenhum grupo, ou a 5 %), e nenhuma loja os vende.

**Objetivo genérico e descobrir área (volta T158).** O pacote tem 347 objetivos `later:0` (tipo 0, só um texto livre) e um `later:5` (tipo 5, descobrir área, sem o número da área). Ao ler `missoes.txt`, `parse_table` troca o objetivo pela regra por objetivo abaixo (`generic_stand_in`, `area_stand_in`); o que não está nelas segue `Later`. `OnOpen(npc)` cumpre ao abrir o diálogo com o NPC (junto da fala, `Im055`); `OnAnswer(resposta)` cumpre ao escolher a resposta, pelo diálogo da tabela ou por roteiro, com `Im055` antes do `DV`. `DiscoverArea(área)` cumpre ao chegar por troca de mapa a qualquer mapa da área, que é a da subárea do mapa em `maps` (a referência compara a área do mapa de chegada com a do objetivo); o servidor lê as áreas de `--map-positions` (`load_areas`, `set_areas`). Uma resposta, ou uma entrega dentro de um roteiro, que fecha a última pendência da etapa passa a missão à etapa seguinte na hora, como a fala (a chegada a um mapa continua sem passar a etapa).

| Objetivo | Missão | Texto do pacote | Regra substituta |
|---|---|---|---|
| 48 | 8 (etapa 21) | aprender sobre a vida do mestre | a resposta 1973 do 472 |
| 204 | 8 (etapa 25) | aceitar a missão | a resposta 1953 do 486 |
| 155 | 25 (etapa 73) | aceitar guardar a menina | a resposta 176 do 483 |
| 263 | 44 (etapa 134) | trazer de volta onze mechas de cabelo | abrir o diálogo com o 470 com a etapa aberta |
| 284 (tipo 5) | 3 (etapa 5) | descobrir a área 3 | `DiscoverArea(3)`: a prisão da subárea 34 ( mapas 999 a 1003 e 1048) |

Os demais `later:0` (por exemplo 32, 148 e 315 da missão 3) seguem `Later`. Testes de socket, com as saídas reais: `character_plays_quest_44_to_the_end_over_sockets` (470 em 7606 começa pela resposta real 1898; 482 em 7511 recebe 3 do item 312, 2000 de experiência; 470 recebe o 6859, 1750; nova fala ao 470 cumpre o 263, 3000 e 150 kamas, e termina), `character_plays_quest_8_to_the_end_over_sockets` (regra escrita no teste começa a 8 no 472 em 7581, pois nenhuma ação do pacote a começa; a resposta 1973 paga 600; no 486 em 7516 uma resposta escrita luta com o monstro 458, que está em nenhum grupo e solta o 6816 a 100 %; entregas do 6816 e do 6815, este na bolsa porque nada o solta, e a resposta real 1953 pagam 1200; 481 e a última fala ao 472 pagam 1200 e terminam), `character_plays_quest_25_to_the_end_over_sockets` (regra escrita no teste começa a 25 no 480 em 7381 e luta com o 472; resposta real 176 da 483 paga 600 e 50 kamas; a etapa 75 percorre 483, 484, 471, 503 e 480, com o 88 na bolsa, o 384 vindo da luta em 7607 e o 6853 pago pela etapa 102 da missão 39, paga 1200 e o item 6783; o 486 recebe o 6783 e a fala final à 483 paga 1200) e `character_discovers_the_area_of_quest_3_over_sockets` (regras escritas no teste cumprem as etapas 2 a 4 da 3; 24 trocas de mapa até a prisão marcam o 284 só ao chegar ao 1048; a missão 3 não é jogada além da etapa 5).

Teste de socket: personagem de nível 5 anda pelas saídas reais de 7411 até 7424, o NPC 451 começa a missão 11 pela resposta real 1856 (`M11`, pergunta 1910), entrega o item 6852 (objetivo 71) e anda pelas saídas reais até 7386: `GDM`, `Im055` e `Im08` de 2000 de experiência da etapa 31.

Fora destas voltas: NPC que anda. A condição da pergunta de diálogo (`cond`, `ifFalse`) está na §4h.

**Avanço ao chegar num mapa (volta T161).** A referência passa a etapa assim que o último objetivo fica cumprido, e a descoberta de mapa, de coordenada (`DiscoverAt`), de um de vários mapas (`DiscoverAny`) ou de área (`DiscoverArea`) não é exceção, como já valia para fala, entrega e vitória (T156). A troca de mapa que cumpre o último objetivo manda os avisos e a recompensa da etapa e, na mesma chamada, abre a etapa seguinte (`QS` já mostra a próxima etapa com os objetivos zerados). Os testes de socket das missões 11 (etapa 31 passa à 33 ao chegar ao acampamento de 7386) e 128 (a etapa 218 passa à 234 ao chegar ao templo, e a fala no 732 paga a 234 e abre a 219) foram ajustados a isso; as demais (131, 27, 149, 3) já terminavam na chegada e seguem iguais. O limite de §26 "a etapa não avança" vale só para as marcas que deixam objetivo aberto.

**Quadro de procurados do guarda 606 (volta T159).** `quests::wanted()` traz as onze missões do quadro do NPC 606 (mapa 7601), cada uma de uma etapa e um objetivo, com os números da referência: missão, etapa, objetivo, troféu e kamas (nenhuma dá experiência): 34 (etapa 111, objetivo 207, troféu 6875, 200 kamas), 30 (119, 213, 6871, 2000), 115 (201, 421, 7351, 6000), 33 (113, 209, 6874, 33600), 32 (115, 310, 6873, 19200), 119 (206, 431, 7350, 16000), 35 (109, 313, 6876, 32000), 117 (203, 425, 7353, 25000), 116 (202, 423, 7352, 64000), 29 (121, 215, 6870, 72500) e 118 (204, 428, 7354, 112500). Na referência o objetivo é genérico e a resposta do diálogo (2113, 2109, 2550, 2112, 2111, 2554, 2114, 2552, 2551, 2108 e 2553, na ordem acima) tira o troféu da bolsa e o cumpre; aqui ele é uma entrega do troféu ao 606 (`Bring`), a única regra do servidor que tira o item. O início da missão não é mais substituto (volta T171, parágrafo "Documentos e placas" abaixo): vem do link da placa do mapa 7460. Substitutos: o objetivo 425 que a referência dá à 32 é o da 117, então a 32 usa o 310 do pacote; o nível mínimo da referência é imposto pela volta T163 (parágrafo seguinte); o troféu cai do procurado por uma condição de missão (ação 4 de `drops.txt`) que o servidor nunca sorteia e nenhum grupo do pacote tem o procurado, então o troféu já está na bolsa e a luta é forçada (`fight:<monstro>:1`, sem mexer na ficha). Testes: `the_wanted_board_of_606_starts_takes_the_trophy_and_pays_each_of_the_eleven_quests` (sessão, as onze) e, por socket com as saídas reais de 7411 até 7601 (5 trocas de mapa), `character_plays_quest_34_to_the_end_over_sockets` (luta forçada contra o 463) e `character_plays_quest_30_to_the_end_over_sockets` (contra o 460), nível 80.

**Começos e roteiros reais de Astrub (volta T164).** Procurado no código e no dump de referência tudo o que o conversor de `roteiros-npc.txt` ainda deixava de fora para as missões de Astrub já jogadas (5, 7, 8, 12, 14, 15, 16, 20, 21, 25, 27, 37, 38, 39, 44, 53, 147 a 152, 493 e o quadro do 606). Achados:

- **Quadro de procurados do 606: virou regra real.** `data/Wanted.lua` troca o `onTalk` do guarda: a pergunta 2450 mostra só as respostas dos troféus que o personagem tem, e cada resposta tira o troféu (sem ele, o diálogo acaba), cumpre o objetivo da missão se ela está aberta e mostra a pergunta final 2906. O conversor passa a escrever essas doze linhas (`astrub:505,524,606`): `606|-|0|ask:2450:<resposta>=<troféu>,...:held` e, por resposta, `606|-|<resposta>|take:<troféu>:1;obj:<missão>:<objetivo>;ask:2906;else;end`. O passo novo `ask:<pergunta>:<resposta>=<modelo>,...:held` (spec 46 §27, `Step::AskHeld`) mostra só as respostas cujo item a bolsa tem. O objetivo da 32 sai 310 (a referência traz 425, marcado FIXME lá). Sai de substituto: a regra `open:<missão>` do 606 que entregava o troféu (`bring`). Continua substituto: o troféu está na bolsa, e a referência o lê do espaço de roleplay do equipamento (`gearAt`); e o início da missão (abaixo).
- **Início das missões do quadro:** a referência as começa ao ler a placa (`startFromDocHref`, documentos 70, 63, 93, 68, 67, 100, 69, 96, 94, 61 e 98, abertos pelos objetos do mapa 7460: `onObjectUseOpenDocument`, e o clique no endereço da placa chega como ação 34 do jogo). Este servidor não tem documento aberto por objeto nem esse clique, então o início segue por regra escrita no teste (`606|avail:<missão>|<resposta>|quest:<missão>;end`).
- **Os demais NPCs de missão de Astrub (448, 449, 462, 467, 470, 472 a 474, 477 a 487, 489, 492 a 497, 807, 808, 810, 811) não ganharam regra no pacote.** Os scripts deles só perguntam e repetem a árvore da tabela de diálogo (o conversor os lê sem pular); uma regra na resposta 0 desligaria a entrega automática de itens que a tabela faz ao abrir o diálogo (a referência nunca entrega item por script nesses NPCs), e as ações das respostas (`M5`, `M14`, `M44`, `M151`, `M152`..., ofícios `J`) só existem na tabela. As regras escritas à mão nos testes que repetem a primeira pergunta do script (448, 462, 467, 810, 811) ficam como estão.
- **Sem fonte real nenhuma** (dump nem scripts): o NPC que começa as missões 7, 8, 12, 15, 16, 20, 21, 25, 27, 37, 38, 39, 147, 148, 149, 150 e 493 (`quest.npc` e `condition` vêm vazios, nenhuma resposta de diálogo traz `M` para elas), a entrega dos itens e a confirmação dos objetivos de entrega, e as respostas das lutas forçadas das 151 e 152. Etapas e objetivos do dump não trazem condição, validação nem ação (`quest_step.action` vazio).

**Grupos reais no lugar das lutas forçadas (volta T165).** Os grupos fixos dos scripts de mapa e de masmorra (`staticGroups`, 338 grupos) entram em `grupos-fixos.txt` e 71 mapas que só os scripts dão candidatos entram em `grupos-mapas.txt`. A lista de candidatos dos outros mapas continua a do dump: o `allowedMobGrades` dos scripts traz todos os graus de cada monstro e trocar a lista mudaria o sorteio de 4322 mapas e os grupos reais de 7489 e 7607 dos testes. As lutas forçadas dos testes viraram grupos reais, andando pelas saídas reais (`pack_route` acha o caminho mais curto em `saidas.txt`; o sorteio de cada mapa é fixo, então o grupo da geração zero é sempre o mesmo e o teste toma o menor grupo que cumpre o objetivo): a missão 5 vence o 47 no grupo de 4239 (12 trocas); a 151 vence o 31 em 174, os dois 61 em 188 e os dois 104 em 488 (24 trocas; a fala de 569 vem da fala seguinte ao 810); a 152 vence os dois 47 em 2180, o 343 sozinho em 3660 e os dois 344 em 3701 (38 trocas; as fichas dos 47 e do 343 são as do pacote, inteiras). Continuam forçados: o 458 da 8, o 472 da 25 e os procurados 463 e 460 (nenhum grupo de mapa, de masmorra nem de script os traz), o 469 da 43 (luta forçada do próprio script do NPC 524) e o 480 da 53, que só existe no grupo fixo de 7552 da tabela `mobgroups_fix`, que o servidor de referência não lê (o script do mapa 7552 não tem monstro).

**Itens de missão de fonte real (volta T167).** Para cada item que os testes de socket punham na bolsa se procurou a fonte real no pacote (drop de monstro em grupo real, loja, receita, colheita, recompensa de etapa, ação de diálogo; o conversor de diálogos só dá `M`, `P`, `F`, `J`, `X`, nenhuma dá item). Ajudante `farm_item` do teste: vai por `pack_route` ao mapa do grupo, luta o menor grupo real com o monstro que solta o item (até um limite de membros), descansa entre as lutas (`rest`) e, sem grupo à mão, avança o relógio do servidor para o grupo vencido voltar; o teto de lutas vale como no teste da 173. Resultado por item:
- **384** (missões 14 e 25): vem do monstro 101 (60 % no grau 1) nos grupos reais de 7607, 4 trocas de mapa de Astrub. A 25 pega 1 num grupo de quatro; a 14 pega 5 (grupos de até oito). Feito.
- **6853** (missão 25): é a recompensa da etapa 102 da missão 39, que a fala com o 485 em 7443 paga. A 25 passa a começar a 39 na fala com o 484 (regra escrita no teste, como no teste da 39) e a receber o item do 485. Feito.
- **6849** (38) e **6853** (39) já vinham como recompensa de etapa nos próprios testes.
- **6803, 6815, 6859, 6779, 6833, 6835, 6836, 6837, 6838** (missões 16, 8, 44, 7, 21): sem fonte nenhuma no pacote (nem drop, nem loja, nem receita, nem recompensa, nem ação de diálogo). Seguem na bolsa.
- **88** (missão 25): só receita (ofício 13, perícia 15: 4 de 303 e 1 de 420, bancada de graphic 7013); exige aprender o ofício e colher os ingredientes. Não feito, segue na bolsa. T214: o 420 só cai a 0,1 a 0,2 % de seis monstros longe de Astrub (nenhuma colheita, loja ou recompensa), fora do alcance de um teste; e o começo da 25, a luta do 472 e o objetivo 155 não têm comportamento na referência (spec 50, T214).
- **312** (missão 44): drop do 118 a 1 a 5 % em 1051 (11 trocas). Feito na volta T177 com o personagem montado como jogador (abaixo): nível 200, os três grupos da geração zero são de 1, 3 e 5 monstros 118 e os que voltam têm de 5 a 8; o nível 60, 100 e 150 perdem para os de 5 ou mais (o 118 tem 120 a 180 de vida e três deles tiram uns 130 por turno), o 200 com a força toda no elemento dos três melhores feitiços vence e o drop vem em poucas lutas.
- **Personagem de teste montado (volta T177).** O console `LEVEL` passou a pagar os pontos de cada nível (5 de capital e 1 de feitiço, como a referência, que sobe um nível por vez); antes só mudava o nível. O ajudante `leveled_session` semeia o personagem no nível 1 e no grupo de administração, e `grow_character` sobe o nível pelo console, gasta o capital por pacotes `AB` no atributo do elemento dos três melhores feitiços de dano da classe (custos de `custos-capital.txt`; o que sobra vai à vitalidade) e sobe esses feitiços por pacotes `SB` até onde os pontos e `feiticos-nivel.txt` deixam; o jogador de luta do teste passa a lançar esses feitiços nos graus que ganhou e a respeitar os limites do nível do feitiço (por turno, por alvo, espera) e as recusas do servidor (avisos 1170 a 1176; limite sem resposta), no lugar de repetir um lançamento recusado. Vida e ficha nunca são escritas.
- **Diagnóstico da volta T178 (nenhum defeito do motor).** Conferido com números de uma luta: nível 100 do molde classe 8 (classe 8) tem 545 de vida (50 + 5 por nível, como `levelUp` da referência), 7 PA (o ponto extra do nível 100), 500 de capital gasto (5 por nível) e 265 de força (custos 1/2/3 por ponto a cada 100 da `custos-capital.txt`); o golpe do 160 (13d3) rende 87 a 95 contra o 118 (13 a 39 vezes 3,65), o do 158 51 e o do 159 até 280 no nível 200 (força 398); contra o 666 (60 % de resistência de terra) o mesmo 160 cai para uns 52, como a fórmula manda. O 118 grau 2 tira uns 39 por lançamento do 70 (11 a 25 mais a bonificação do 242), duas vezes por turno. Nível 100 vence o 118 sozinho e em grupo de três e o de cinco por pouco (40 de vida no fim); níveis 60 e 80 perdem do grupo de três e do de cinco porque o elemento escolhido é o do fogo (sem os feitiços de terra, que só chegam nos níveis 80 a 100) e o personagem não tem equipamento. O que falta ao personagem de teste não é motor: o `grow_character` põe todo o capital no elemento (a regra de 60 % do comentário não existe no código: o degrau sempre cabe) e nenhuma vitalidade, e o jogador de luta não persegue o monstro que foge (o 200 mantém distância) e gasta turnos. Grupos da 1279 (4 ou 5 monstros, com o 666 grau 3 de 1700 de vida) matam o nível 200 por desgaste. As entregas ao 808 continuam na bolsa. T189: relido o pacote, a única fonte de 100 % de 7903 e 7904 é o monstro 670 (7000 a 8200 de vida, 10 PA), num grupo fixo de sete no mapa 8965 com seis 671, longe de Astrub; as demais fontes são de 2 a 15 % (10786, 10789 a 10791 só a 5 %, dos monstros 748, 785, 755 e 746), e o 2465 e o 2379 (100 % de 10787 e 10788) não estão em nenhum grupo. As quatro missões do 808 também não têm roteiro, resposta nem script na referência. Seguem substitutos (itens na bolsa) por esse motivo, sem mudança.
- **Entregas ao 808 (missões 148, 149, 150, 493)**: 7904, 7903, 10786 (748, a 25 trocas, 5 %, as duas primeiras com teto de prospecção 100), 10789 (785), 10790 (755), 10791 (746), 2598 e 10787 (200), 2599 e 10788 (171), 2179 (171 e 200), de 25 a 44 trocas de Astrub. Os grupos da geração zero com um só monstro desses (171 grau 3, 200 grau 1) já matam o personagem de teste, então a luta não cabe no teste e os itens seguem na bolsa.
- **Troféus do quadro do 606**: o drop é de ação 4 (condição de missão) que o servidor nunca sorteia e nenhum grupo traz o procurado; seguem na bolsa.

**Fichas de monstro sem corte (volta T166).** Os testes das missões 5 e 152 tiravam feitiços dos 47 (214, 241, 585) e do 343 (632) para o personagem vencer. A causa estava na sessão de teste, não no motor: ela carregava `feiticos.txt` só com `feiticos-tipos.txt`, sem `feiticos-alvos.txt`, e o monstro lançava a invocação 214 duas vezes por turno (o limite é uma por turno e espera de 5 turnos), o 585 quatro vezes (uma por turno, espera de 4) e a cura 241 a cada turno (espera de 15), de modo que as invocações se acumulavam e a cura devolvia a vida toda. A sessão passou a ler todos os arquivos de feitiço com `spells::load`, como o servidor. Com isso o limite por turno, o limite por alvo e a espera do motor (`monster_may_launch`) valem nos testes, o 47 cai com as fichas inteiras e o motor não precisou mudar. O 343 do grau 1 é um chefe (força 120, dano 30, 30 %): um cast do 632 tira até 105 e o personagem de teste (força 40, feitiço 141 grau 5) o vence só com a vida cheia; o teste da 152 senta o personagem até o relógio devolver a vida entre as lutas (dois descansos de dez minutos, 600 pontos a 2 s cada). O personagem semeado no nível 120 não traz capital nem pontos de feitiço (a ficha `As` abre com zero), por isso não se compra força nem se sobe o 141.

**Nível mínimo das missões (volta T163).** Na referência o nível fica na condição de disponibilidade da missão (`availableTo`), não no diálogo nem no roteiro: o quadro do 606 dá 1, 7, 20, 30, 32, 32, 41, 50, 61, 81 e 91 às missões 34, 30, 115, 33, 32, 119, 35, 117, 116, 29 e 118, e a única outra missão com nível é a 191 (7); nenhuma condição `PL>` aparece nos diálogos do pacote. Abaixo do nível a missão não começa e a referência não diz nada (nenhuma mensagem, o diálogo só termina). Aqui `quests::min_levels()` lista os níveis, `QuestBooks::set_min_levels` os recebe nos dois binários e nos testes de socket, e `level_ok` vale em dois pontos: a regra `avail:<missão>` do roteiro deixa de valer e `dialog_begin_quest` (ação `M` e passo `quest:`) não começa a missão, sem nenhuma mensagem. A missão fora da lista não tem nível. Testes: `a_quest_below_its_minimum_level_does_not_start_and_says_nothing` (sessão: nível 90 recusa a 118, nível 91 começa e dá `Im054`) e, por socket, `character_below_the_minimum_level_is_refused_a_wanted_quest_over_sockets` (nível 80 diante da 118, de nível 91: a resposta 2553 não começa nada, o diálogo termina e a 118 não entra no livro).

## 27. Agressão dos monstros (volta T190)

**Dado.** Cada monstro tem uma distância de agressão (coluna `aggroDistance` da tabela de monstros do dump; os `UPDATE` dos
patches 05 a 09 podem mudá-la). O conversor da sala suja a grava em `monstros-agressao.txt`, `monstro:distancia`, só para
quem passa de zero (172 monstros: 53 com 1, 92 com 2, 21 com 3, 2 com 4, 2 com 5, 2 com 10). A leitura é opcional
(`Table::with_aggression`, spec 46 §6.10); sem o arquivo nenhum grupo alcança além da própria casa.

**Regra da referência (conferida no código).**
1. O alcance de um grupo é o maior alcance dos seus monstros (grupo aleatório ou fixo).
2. A distância é a da grade, |dx| + |dy| (`Grid::distance`).
3. Durante o andar, cada casa do meio de um trecho reto (não a casa final do trecho, onde a direção muda, nem o destino) em
   que um grupo de alcance maior que zero está ao alcance para o andar nela; o personagem chega a essa casa. A checagem
   fica depois da das saídas e antes da de casa andável; mapa sem casas de colocação (menos de duas) não agride.
4. Ao chegar a uma casa (fim do andar, parado ou não), o primeiro grupo do mapa, na ordem dos ids, cuja distância à casa é
   menor ou igual ao seu alcance começa a luta, sem clique no grupo. Alcance zero é só a casa do grupo; um grupo vizinho sem
   alcance deixa o personagem em paz.

**Nosso.** `Monsters::aggression(group)` dá o alcance; `aggression_cells` (sessão) reúne as casas que um grupo alcança e o
andar as passa a `check` como casas de parada; `picked_group` escolhe o grupo na chegada (`meet_group`). Isto substitui o
gatilho provisório de "casa vizinha". Testes: unidade (`picked_group`) e dois de socket no servidor real
(`incarnam_birth.rs`): o grupo fixo de 7520 na casa 268 (alcance 1) para o andar na primeira casa a uma casa dele, com o
aviso do andar terminando ali, e começa a luta; um andar a duas casas é deixado em paz; o grupo fixo de 7524 na casa 343
(alcance 0) deixa em paz um andar que termina ao lado dele e luta só quando o andar termina na casa do grupo.

**Pendências.** (a) A referência não agride quem tem a bandeira de fim de luta (`afterFight`, até recarregar o mapa) nem
o fantasma; o nosso cliente recarrega o mapa depois da luta, então a bandeira não aparece, e o fantasma ainda não é barrado
no andar. (b) Alinhamento do grupo contra o do personagem (o sorteio aleatório já só traz neutros) e a condição do grupo
não são lidos. (c) O monstro 118 (mineiro) perde o alcance fora das subáreas 29, 31 e 96 na referência (`changeAgro`);
isso não está feito. (d) Chegar a um mapa pela entrada (`GI`) não luta, como na referência; só o andar luta. (e) Na
parada do meio do caminho a parte que sobrou do andar é descartada.

## 28. Alinhamento, honra, patentes, asas e conquista (volta T253)

**Regra da referência (conferida no código).**
1. **Lado.** 0 neutro, 1 e 2 as duas cidades, 3 mercenário. Entrar num lado zera honra e desonra, põe as asas (`wings`) e
   manda `ZC<lado>` mais a ficha (`As`); o mapa vê o personagem de novo (`GM|~`). Sair (lado 0) zera tudo e responde `BN`.
   Os caminhos da referência: ação de resposta de diálogo (a 11 e a 171, com ou sem trocar), o comando `ALIGN`, e a saída
   da guilda de alinhamento (fora do porte).
2. **Honra e patente.** A honra vai de 0 a 18000 e não passa disso (o aviso diz o valor pedido). A patente é o número de
   limiares atingidos entre 0, 500, 1500, 3000, 5000, 7500, 10000, 12500, 15000 e 17500 (de 1 a 10; o neutro tem 0).
   Ganhar manda `Im080;<honra>`, perder `Im081;<honra>`; mudar de patente manda `Im082;<patente>` (subiu) ou
   `Im083;<patente>` (desceu). Neutro não ganha nem perde honra.
3. **Asas (`GP`).** `GP*` pergunta o custo de fechar as asas: `GIP<honra>`, 5% da honra. `GP+` abre, `GP-` fecha e paga o
   custo; os dois mandam o mapa e a ficha de novo. Neutro, ou um tipo que o jogo não conhece, recebe `BN`.
4. **Como os outros veem.** No `GM` do personagem, o campo do alinhamento é `lado,0,patente,nível+número[,1]`: a patente só
   aparece com as asas abertas (senão 0), e o `,1` final é a marca de desonra, só com asas e desonra acima de zero. Na ficha
   (`As`), o grupo 4 é `lado~lado,nível,patente,honra,desonra,asas` (o nível é 1 para quem tem lado). Na luta, a linha do
   lutador leva lado, patente, asas e desonra.
5. **Conquista.** `Cb` responde `Cb<mundo>;<área>`: a fatia do mundo (dez para cada quatro subáreas do lado, arredondada
   para o par) e a da área do mapa (subáreas do lado sobre as da área). `CB` responde o bônus: a fatia do mundo, a da patente
   (`patente/2,5 + 1`, arredondada) e a do mundo de novo, cada uma repetida para experiência, drops e coleta. `CWJ` e `CWV`
   respondem `CW<texto>` uma vez para cada cidade: `áreas do lado|subáreas|subáreas menos as das duas cidades|lista de subáreas
   (número,lado,0,mapa do prisma,1; neutro vira -1)|áreas do lado|áreas|lista de áreas (número,lado,1,prisma)`. `CIJ` responde o
   estado do prisma da subárea do mapa (`-3` sem prisma, `-1` de pé, `-2` em luta); `CFJ` entra na luta do prisma, e sem luta a
   referência não responde nada.
6. **Zaapi.** O preço cai de vinte para dez kamas para o personagem do lado da cidade do zaapi.

**Nosso.** Módulo `alignment` (regras puras: patente, honra, asas, desonra, linha da ficha) e `conquest` (quem tem cada
subárea e as contas acima); `session/alignment.rs` traz os pacotes e as mudanças de lado e de honra. O personagem guarda um
`Standing` (lado, honra, desonra, asas), gravado no registro versão 8 (spec 49 §4); o canal de alinhamento do chat lê dele
(`crate::chat::ALIGNMENT`). `ZS<lado>` vai na entrada só para quem tem lado (o cliente começa neutro). Novo no console:
`ALIGN <lado> [nome]`, `ADDHONOR <pontos> [nome]` (só mercenário, como na referência) e `HONOR <pontos> [nome]` (qualquer lado;
negativo tira). Nova ação de diálogo `Y<lado>[,<trocar>]` (spec 46 §6.17). Desvios: neutro tem fatia 0 (a referência conta as
subáreas neutras); `GP-` com as asas já fechadas não cobra de novo; sair do lado também mostra o personagem de novo ao mapa.
**Stand-in (T253; superado em parte na T284, §35b):** o pacote do servidor não tinha tabela de subáreas nem de prismas, então a conquista
começava vazia (tudo zero) e a subárea do mapa era a área do mapa (`chat::area_of`); `Conquest::hold` põe um lado numa subárea. Hoje a
tabela vem de `subareas.txt` e a subárea do mapa de `mapas-posicao.txt`; a área do mapa só serve quando o dado não tem a subárea.

**Testes.** Unidade: patente e honra, asas, desonra, linha da ficha, as contas da conquista, o texto de `CW`, gravação (a
linha e o registro versão 7 que lê neutro), `ZS`, ação `Y` lida e jogada por socket de sessão, console. Pacotes `GP`, `Cb`,
`CB`, `CW`, `CIJ`, `CFJ`, `ZC`, `GIP` no protocolo; sessão por socket em `crates/server/tests/alignment.rs` (entrar no lado,
o outro personagem vê o `GM`, honra com aviso de patente, custo e troca das asas, bônus e mapa da conquista).

**Pendências.** (a) Feita no §29 (honra de luta e desonra por agredir um neutro). (b) Prisma: colocar, tirar, estado e tabela de subáreas feitos no §35b; atacar, defender, `CFJ`, `CIJ` com luta e as listas `Cp` e
`CP` feitos no §35c. (c) Efeitos da desonra: zaap com desonra 3, zapi com 2 e canal feitos (§35c); falta o banco, o cercado e a agressão por pedido de duelo. (d) Sair do
lado ao deixar a guilda de alinhamento. (e) Desenho do molde `UI_Conquest` no `Ui` (hoje só o modelo em `retro_game::conquest`).

## 29. Desafio (duelo) e agressão (volta T254)

**Referência.** Duas lutas entre personagens: o desafio (tipo 0) e a agressão (tipo 1).

- `GA900<alvo>` pede um duelo. O mapa ouve `GA;900;quem pede;alvo`. Quem pede, se ocupado (em luta, diálogo, loja, banco, ofício, estábulo, colheita, troca, ou já com um duelo pendente), ouve `GA;903;<eu>;o`. O alvo que não está no mapa, está morto, em luta, em troca ou já com duelo pendente faz quem pede ouvir `GA;903;<eu>;z`.
- `GA901<quem pediu>` aceita: o mapa ouve `GA;901;quem pediu;quem aceitou` e a luta nasce na hora, sem sorteio de iniciativa. `GA902` recusa (o pedido que recebi) ou cancela (o que fiz): o mapa ouve `GA;902;<outro>;<eu>`. O pedido também cai quando um dos dois sai do mapa ou da conexão.
- `GA906<alvo>` agride: os lados têm de diferir (dois neutros e dois do mesmo lado não lutam; neutro contra lado vale nos dois sentidos), o alvo no mesmo mapa, vivo e fora de luta. Se o alvo é neutro, quem agride ganha um ponto de desonra e ouve `Im084;1`. As asas de quem agride, se tem lado e estão fechadas, abrem. O mapa ouve `GA;906;agressor;alvo` e a luta começa.
- `GJK` do desafio: botão de cancelar sim, duelo sim, tempo 0 (sem contagem de colocação); da agressão: botão de cancelar não, duelo sim, tempo 45 000 ms. O `GE` leva o tipo na posição do tipo da luta (0 ou 1).
- Fim do desafio: nada se perde; a vida do personagem fica como estava antes. Entrada do vencedor no formato da luta contra monstros, sem ganhos; a do perdedor, `0;id;nome;nível;;morto;mín;xp;máx;;;;|` (13 campos, figura vazia).
- Fim da agressão: o lado derrotado perde energia como na luta contra monstros (dez por nível), morre a zero, volta ao ponto de salvamento com 1 de vida e gasta uma resistência da arma; entrada de honra de 19 campos: `2|0;id;nome;nível;figura;morto;honraMín;honra;honraMáx;honraGanha;patente;desonra;desonraGanha;;0;0;0;0;0|`.
- Honra (só quando os dois lados que abriram a luta têm alinhamento): o fator é a taxa de honra (1) vezes o fator da conquista do lado e da patente (`Conquest::factor`). Vencedor: zero se o nível médio dos vencedores passa 20 do dos perdedores; zero se a soma dos níveis dos vencedores passa a dos perdedores em mais de 20 por vencedor; diferença de níveis `−20` se a média dos vencedores é 20 abaixo da dos perdedores; resultado `round(100·fator − difNíveis + 3·(−difPatentes) + 15·perdedores)`. Perdedor: diferenças de nível e patente (a sua contra a média dos vencedores) com piso 1; resultado `round((−100·fator − difNíveis − 3·difPatentes − 5·vencedores) · m)`, em que `m` é 1,5 / 2 / 2,5 / 3 / 4 / 6 / 8 / 12 para as patentes 3 a 10 e 1 nas demais; arredonda metade para cima, como o Java. O vencedor com desonra perde um ponto dela (`−1` na coluna). A honra fica entre 0 e 18 000.

**Nosso.** `crate::pvp` (regras puras: quem pode agredir quem, `honor_change`, `Duels` com `ask`, `accept` e `cancel`, os pacotes `GA` 900, 901, 902, 903 e 906); `fight::pvp` (`Fight::between_players`, times 0 e 1, `hero_lost`, `places_of`, `pvp_end_for`, `PvpEnding`, `HonorEnd`); `session/pvp.rs` (os quatro comandos, a luta a partir da conexão de quem agride ou aceita, `settle_honor`) e a mudança em `session/combat.rs::conclude` (por herói: perde quem está do lado derrotado; o desafio não tira energia nem vida). `Fight.pvp` guarda o tipo e `kind()` devolve 0 ou 1 por ele. No protocolo: `ClientMessage::{AskDuel, AcceptDuel, CancelDuel, Aggress}` e a leitura do `GE` com entrada de honra (`PvpEnd`) e de perdedor de desafio. A outra conexão (a de quem foi atacado ou aceitou) recebe seus pacotes pela presença e assume a luta na linha seguinte (`Session::take_up_fight`).

**Desvios.** Sem verificação de IP; sem o dobro de honra do assinante; sem as marcas de mapa de agressão ou desafio proibidos (o pacote não tem esses dados); sem conversão de `GA900` em agressão na superárea 3; sem a regra da área 42; a entrada de terceiros e o `GQ` de cancelar na colocação ficaram para o §30; sem a bandeira de luta no mapa (`Gc+`); o primeiro a jogar é quem abriu a luta. A referência dobra a perda quando a honra do perdedor chega a zero; aqui a perda para em zero. **Stand-in:** mapa sem células de colocação usa a distância, onde a referência recusa. **Limite conhecido:** o dano, as resistências e os buffs (`effects.rs`, `life.rs`, `buffs.rs`) tratam o time 0 como personagem, então o personagem do time 1 é lido ali como monstro; fica para a volta dos efeitos.

**Testes.** Unidade: regras puras e `honor_change` em `pvp`; motor em `fight::pvp` (times, colocação por time, `GJK` por tipo, início com os dois prontos, sem fim por tempo no desafio, quem perdeu, os dois formatos do `GE`); sessão em `session/pvp.rs` (pedir, ocupado, fora do mapa, recusar e cancelar, sair do mapa, aceitar, assumir a luta, fim do desafio, lados que diferem, desonra do neutro, honra do vencedor e do perdedor, piso zero, desonra devolvida, derrota do agressor); protocolo (`GA900` a `GA906`, `GE` de honra e de perdedor); sessão por socket em `crates/server/tests/pvp.rs` (duelo com pedido, cancelamento, aceite, colocação e início; agressão de um lado a um neutro).

## 30. Opções de luta, lista de lutas e saída da colocação (volta T255)

**Referência.** Pacotes `f` do jogo e o `GQ`:

- `fL` devolve `fL` + as lutas do mapa separadas por `|`, cada uma `id;início;tipo,alinhamento,tamanho;tipo,alinhamento,tamanho` (início `-1` na colocação; tipo 0 equipe de personagens, 1 de monstros; o alinhamento só conta na agressão). `fD<id>` devolve `fD<id>|nome~nível;...|nome~nível;...` (monstro pelo número do modelo).
- `fN` (bloquear entrada), `fP` (só o grupo) e `fH` (pedir ajuda) valem para a equipe do chefe; `fS` (espectadores) é da luta. Só o chefe de uma equipe (o primeiro personagem dela) liga ou desliga: quem não é recebe `BN`. O mapa inteiro ouve `Go<+|-><A|P|H|S><chefe>` e a equipe ouve `Im095`/`096` (bloqueio), `Im093`/`094` (só grupo), `Im0103`/`0104` (ajuda); os espectadores, `Im040;<nome>`/`Im039;<nome>` para todos os lutadores.
- `GA903;<alvo>` entra na equipe do alvo enquanto a luta não começou. Recusa com `GA;903;<alvo>;f` quando a equipe bloqueou a entrada, quando só aceita o grupo e quem entra não está no grupo do chefe (chefe sem grupo não restringe), ou, na agressão, quando quem entra é neutro ou de lado diferente do chefe. O desafio aceita qualquer um. Equipe cheia (8) e luta começada continuam recusadas como antes.
- `GQ` na colocação: o chefe com um número expulsa o colega da mesma equipe (não o chefe); quem não é chefe e não dá número sai; o chefe sem número cancela a luta para todos. Quem sai ou é expulso ouve `GV` e volta ao mapa; os outros ouvem `GM|-<id>`; o cancelamento devolve o grupo de monstros ao mapa. Depois do começo da luta o `GQ` não faz nada aqui.

**Nosso.** `fight::options` (`FightOptions`, `TeamOptions`, `FightOption`, `Departure`; `Fight::chief`, `team_heroes`, `toggle_option`, `listing`, `details`, `remove_hero`, `leave_placement`), `Fight::join_hero_in` (equipe 0 ou 1), `session/fight_options.rs` (`fL`, `fD`, as quatro opções, `GQ`) e a mudança em `session/combat.rs::join_fight` (equipe do alvo, bloqueios, lado). A sessão de quem saiu limpa a luta na hora; a das outras conexões na linha seguinte (`Session::handle` confere se o personagem ainda está na luta). No protocolo: `ClientMessage::{FightDetails, FightList, FightBlockJoiners, FightPartyOnly, FightAskHelp, FightBlockSpectators, LeaveFight}`, `ServerMessage::{FightList, FightDetails, FightOption, FightLeft}` e `FightListing`, `TeamListing`, `FightDetails`. No cliente: `retro_game::fight_options` (19 moldes, botões por estado, linhas da janela de lutas, pedidos) e o estado `GameState::fights`; `GV` volta ao mapa com `GC`.

**Desvios.** O início na lista `fL` é o da colocação (a luta não guarda outro); a agressão cancelada não passa pela honra; sem as asas ligadas de quem entra na agressão, sem a verificação de IP. (Espectador, energia de quem cancela, `Gc+` e `fC` foram feitos na T293: §38.) Os moldes são modelo (estado, moldes por botão, pedidos): o desenho no `Ui` fica para depois.

**Testes.** Unidade: `fight::options` (chefe e opções, lista e detalhes de luta contra monstros, saída da colocação), `session/fight_options.rs` (lista, lados na agressão, detalhes, as quatro opções com `Go` e aviso, quem não é chefe, entrada em equipe de desafio e de agressão, bloqueio e só grupo, `GQ` de saída, expulsão, cancelamento e luta começada), protocolo (`fL`, `fD`, `Go`, `GV`, os sete pedidos do cliente) e cliente (`tests/fight_options.rs`: lista, detalhes, opções por chefe, pedidos, `GV`, os 19 moldes no pacote real). Sessão por socket em `crates/server/tests/fight_options.rs`: duelo, lista e detalhes vistos por um terceiro, bloqueio com `Go` ao mapa e recusa `f`, `GQ` do chefe com `GV` para os dois.

## 31. Desafios de luta (volta T257)

**Referência.** Na luta contra monstros (e só nela) o servidor sorteia, ao começar, um desafio da tabela do banco (46 linhas: número, XP, drop, bônus por monstro, bits de condição). Os bits: 1 exige vários inimigos, 2 vários aliados, 4 os dois sexos entre os aliados, 8 número par de inimigos, 16 inimigos em número maior ou igual ao dos aliados (as regras 44 a 47 também exigem mais de um personagem). Casos à parte: 48 só com diferença de nível entre aliados (a conta da referência dá "diferença" também para dois do mesmo nível abaixo do 190, o que mantivemos), 5 fora de chefe, 36 só com algum inimigo a 5 células ou mais, 19 só com classe de dano indireto, e listas de desafios proibidos por chefe. Os desafios que ligam a um feitiço de classe (7, 12, 14, 15) saem do sorteio sem o feitiço. O sorteio escolhe uma linha ao acaso, sem repetir, e no máximo uma de cada grupo que não combina (movimento, alvo, feitiço, quem mata, cura). XP e drop do desafio somam o bônus por monstro do grupo.

**Pacotes.** `Gd<número>;<tem alvo>;<alvo>;<xp>;0;<drop>;0;` ao começar (antes do primeiro `GTS`), `Gf<lutador>|<célula>` quando o desafio aponta um alvo (e a cada novo alvo), `GdOK<número>` quando é cumprido, `GdKO<número>` quando se perde, seguido de `Im0188;<nome de quem perdeu>`. No fim da luta o que ainda vive é cumprido, menos 44 e 46 com algum personagem sem morte atribuída.

**Ganhos.** XP: fator `1 + soma do XP dos cumpridos / 100` multiplicado na partilha (`share_xp_bonus`). Drop: a chance de cada item é multiplicada por `1 + soma do drop dos cumpridos / 100`. Desvio: a referência soma 1 ao percentual mesmo sem desafio cumprido (chance ×1,01); não copiamos, a luta sem desafio cumprido fica como estava.

**Nosso.** `fight/challenges.rs`: `TABLE`, `Conditions`/`eligible`/`pick`, `Challenge` (estado por regra), `Event` (início e fim de turno, passo, lançamento, vida perdida, golpe por efeito de dano, cura, perda de PM/PA/alcance, morte) e `Fight::challenge_event`. O `Fight` não ganhou ganchos nos arquivos dos efeitos: `cast_watched`, `strike_watched` e `walk_watched` (usados pela sessão) comparam vida, PA, PM e buffs de cada lutador antes e depois da ação e entregam os eventos; `pass` e `next_turn` avisam o fim e o início de turno; o fim da luta fecha os desafios (`challenges_settle`, uma vez). `Fight::with_challenges(bool)` liga o sorteio; a sessão liga nas lutas contra grupo (`World::fight_challenges`, ligado no servidor, desligado nos testes de sessão que contam com a recompensa simples). Regras portadas (42): 1 a 6, 8 a 11, 17 a 25, 28 a 50.

**Desvios.** Os eventos de dano e de cura vêm da mudança de vida, não do efeito: o elemento (20) e o conjunto de alvos usam os efeitos do feitiço lançado e quem perdeu vida. 21 a 23 leem a perda de PM, PA ou alcance (ou um buff novo) num inimigo junto com o efeito do feitiço. 19 considera morte por lançamento do personagem no turno dele (sem a exceção de armadilha e glifo). 30 e 48 comparam o nível de quem matou com o menor nível do grupo, como a referência. Sem boss conhecido (`BOSS_BANS` usa os números de monstro da referência). 7, 12, 14 e 15 ficam fora do sorteio (o `Fight` não guarda os feitiços dos personagens). Sem o desafio na reconexão (`Gd` ao voltar) e sem 2 desafios na arena. A tela de resultado (`GameResult*`) não usa os desafios: o `GE` da referência não os leva; o estado do cliente (`GameState::challenges`) já os guarda.

**Testes.** `fight/challenges/tests.rs`: tabela, condições, sorteio, mensagem inicial, XP e drop, uma regra por teste (1 a 6, 8 a 11, 17 a 25, 28 a 50), um lançamento pela vigia (efeito, vida e perda) e a passagem de turno.

## 32. Mercado: venda, busca e compra (volta T258)

**Referência.** O mercado é um mapa com uma linha na tabela do banco (`hdvs`): tipos de objeto que lista, taxa em percentual, nível máximo, anúncios por conta e horas de venda. Duas janelas: a de venda (`ER10`) e a de compra (`ER11`). Quem tem 5 ou mais de desonra recebe `Im183`. Um anúncio é um objeto com preço e lote de 1, 10 ou 100 unidades; os anúncios do mesmo modelo e dos mesmos efeitos formam uma linha, que mostra o menor preço de cada tamanho de lote.

**Tabela.** `mercados.txt` na pasta de dados (fora do repositório, gerado do dump): `mapa:tipos:taxa:nível:anúncios por conta:horas`, 58 linhas. Sem o arquivo não há mercado.

**Pacotes.** Abrir: `ECK11|<info>` (compra) e `ECK10|<info>` seguido de `EL<lista da conta>` (venda); `info` = `1,10,100;<tipos>;<taxa com uma casa>;<nível>;<anúncios>;-1;<horas>`. Compra: `EHT<tipo>` responde `EHL<tipo>|<modelo>;...` (modelos do tipo com anúncio); `EHl<modelo>` responde `EHl<modelo>|<linha>;<efeitos>;<p1>;<p10>;<p100>;<modelo>|...` (preço vazio: sem lote desse tamanho); `EHP<modelo>` responde `EHP<modelo>|<preço médio>`; `EHS<tipo>|<modelo>` responde `EHS` (nada) ou `EHSK`, a lista do tipo, o preço médio e as linhas; `EHB<linha>|<lote 1 a 3>|<preço>` compra o anúncio mais barato do lote na linha, desde que o preço seja o que o cliente viu; responde `EHm-<linha>`, `EHm+<linha>|<modelo>|<efeitos>|<p1>|<p10>|<p100>` se a linha ainda tem anúncio, a ficha, o peso e `Im068`. Recusa (preço mudou, lote que não existe, kamas que não bastam): `Im172`. O dono do anúncio, se estiver no jogo, recebe `Im065;<preço>~<modelo>~<modelo>~1`. Venda: `EMO+<objeto>|<lote 1 a 3>|<preço>` cobra a taxa (`preço × taxa ÷ 100`, arredondada para baixo, em ponto flutuante de 32 bits como a referência), tira o lote do saco e responde `EmK+<anúncio>|<quantidade>|<modelo>|<efeitos>|<preço>|<horas>` e `EL...`; `Im058` com o limite de anúncios da conta no mercado e `Im176` quando os kamas não pagam a taxa. Retirar: `EMO-<anúncio>|<n>` devolve o lote ao saco e responde `EmK-<anúncio>`.

**Pagamento.** O preço de uma compra vai para os kamas do banco da conta do vendedor (`BankKamas`), como na referência; o comprador paga com os kamas do personagem.

**Volta do que não vendeu.** A referência deixa a expiração como pendência; aqui, ao abrir qualquer janela de mercado, os anúncios mais velhos que as horas do mercado saem e seus objetos vão para o banco da conta do vendedor (objetos em nome de `@<conta>`).

**Nosso.** `markets.rs` (tabela, anúncios, linhas, preços, média, expiração; estado puro, em `Presence::markets`), `session/market.rs` (as duas janelas), objetos à venda no inventário em nome de `$market<mapa>` (números únicos no mundo, gravados com os itens), anúncios na tabela `market_listings` da loja (`store::markets`, `Store::put_markets`), pacotes em `retro_protocol::market` (e as variantes `Market*` das mensagens), estado e perguntas do cliente em `retro_game::market`.

**Desvios.** A linha ganha o número na ordem em que aparece (a referência numera do mesmo jeito, por mercado). Os objetos retirados voltam ao saco juntando com o igual. O anúncio novo usa o número do anúncio (a referência manda o número do objeto em `EmK+` e o do anúncio em `EL`). A quantidade do lote é conferida antes de cobrar a taxa (a referência confere depois). O preço médio fica só na memória.

**Falta.** Preço médio gravado, nível máximo na venda, almas de monstro (tipos 85, 124 e 125 listam pelos monstros da alma), objetos presos, desenho dos moldes `BigStore*`.

**Testes.** Unidade: `markets.rs` (tabela, taxa, lotes, linhas e menor preço, desempate, tipos, contagem por conta, média, expiração, linhas gravadas), `session/market.rs` (abrir as duas janelas, desonra, ocupado, venda com taxa, limite de anúncios e kamas, retirada, busca, compra, recusas, aviso ao vendedor, expiração, sair), `store::markets`, `retro-protocol` (`market_packets_round_trip`) e `retro_game::market` e `tests/market.rs`.

## 33. Banca, modo comerciante, atalhos, obvijevan e oficina pública (volta T260)

**Referência.** A banca é a lista de objetos do personagem à venda, cada um com o preço de um. Abrem-se duas janelas: a própria (`ER6`) e a de um comerciante do mapa (`ER4|<número>`). Na própria, `EMO+<objeto>|<quantidade>|<preço>` tira o objeto do saco e o põe na banca (o mesmo modelo e os mesmos efeitos juntam, e um objeto que já está na banca só muda de preço) e `EMO-` o devolve. `Eq` pede a taxa de deixar o personagem como comerciante e `EQ` a paga: o personagem sai do mapa como jogador, fica nele como comerciante virado para uma de três direções, a conexão fecha. Quem entra no mapa vê o comerciante com o ator de tipo -5. Na banca de outro, `EB<objeto>|<quantidade>` compra (os kamas vão ao comerciante; a compra do último objeto tira o comerciante do mapa e fecha a janela). Quando o personagem volta a jogar, deixa de ser comerciante e a banca fica como estava.

**Pacotes.** `ECK6` e `ECK4|<comerciante>` seguidos de `EL<objeto>;<quantidade>;<modelo>;<efeitos>;<preço>|...` (a lista é reenviada a cada mudança). `Eq1|1|<taxa>`; recusas por `Im123` (banca vazia), `Im125;<n>` (o mapa já tem o máximo: 6, ou 25 nos mapas 33, 38, 4601, 4259, 8036 e 10301) e `Im176` (kamas não cobrem a taxa). Oficina pública: `EW+` responde `Ej+<ofício>` de cada ofício, `EW+` e `EW+<número>|<perícias dos ofícios>` (as perícias só existem para os ofícios de runa e de forja mágica; os outros mostram vazio); `EW-` desfaz. `EJF<ofício>` responde uma linha `EJ+<ofício>;<número>;<nome>;<nível>;<mapa>;<no ateliê>;<classe>;<sexo>;<cores>;<acessórios>;<opções>,<lugares>` por artesão conectado com a oficina aberta, ou um aviso quando não há. Atalhos: `OrA<lugar>;<objeto>` (o mesmo objeto sai do lugar antigo com `OrR`), `OrM<lugar>;<outro>` e `OrR<lugar>`; o servidor responde `OrA<lugar>;<modelo>;<efeitos>` e `OrR<lugar>`, e manda os atalhos ao entrar; erro é `BN`. Obvijevan: efeitos 970 a 974 no texto do objeto (valores em hexadecimal); `Ox` tira os quatro efeitos 971 a 974 para um obvijevan novo do modelo do tipo do equipamento (amuleto 9255, anel 9256, chapéu 9234, capa 9233) e o objeto volta sem os cinco (`OCO`); `Of` consome uma unidade de outro objeto e soma um terço do nível dele à experiência (974), que para de crescer acima de 500; `Os` escolhe a aparência de 1 a 20 (972). Os pacotes `O` são ignorados com uma janela aberta.

**Nosso.** `merchants.rs` (bancas, preços, comerciantes por mapa, taxa, ator; estado puro em `Presence::merchants`), `shortcuts.rs`, `obvijevans.rs` (sobre o texto de efeitos), `session/merchant.rs`, `session/object.rs`, `session/artisan.rs`. Os objetos da banca ficam no inventário em nome de `$stand<nome>` (gravados com os itens); os preços e o lugar do comerciante na tabela `merchant_stands` da gravação. Cliente: `GameState::stand` (janela e linhas), `merchant_tax`, `shortcuts`, `book`. Textos para o jogador em `session::merchant::texts` (pt-BR).

**Desvios.** O comerciante aparece em `GM|~` como na referência. O preço de zero não entra na banca (a referência o aceita e expulsa o personagem na taxa). O objeto que vai para a banca ganha um número novo quando junta com outro igual. O comerciante ocupa a célula de onde saiu, sem tornar a célula intransponível. A direção sai do relógio do servidor (1 a 3). `Eq` e `EQ` não valem com a janela da banca aberta (a referência recusa com qualquer troca aberta).

**Falta.** `OD` (largar no chão e pegar ao andar) e `Ef` (estábulo e cercado), a tabela de mapas que proíbem comerciante (arena e mapas sem vendedor, `Im113`), gravar os atalhos e a oficina pública entre reinícios, opções de ofício (`JO`) no livro, acessórios no ator do comerciante e no livro, aparência do obvijevan nos atores.

**Testes.** Unidade: `merchants.rs` (limites por mapa, preços, taxa, comerciante por mapa e linhas gravadas, ator, oficina pública), `shortcuts.rs`, `obvijevans.rs` (tipos, tirar, alimentar, aparência), `session/merchant.rs` (abrir as janelas, pôr e tirar, taxa e recusas, pagar e fechar a conexão, comprar, recusas, último objeto, voltar a jogar), `session/object.rs` (atalhos, obvijevan, janela aberta), `session/artisan.rs`, `store` (tabela `merchant_stands`), `retro-protocol` (ida e volta dos pacotes) e `retro-game` (`tests/stand.rs`).

## 34. Conta: fila, presentes, nome sorteado, reviver, mimibiote e trocar de personagem (volta T263)

**Referência.** Os 16 pacotes `A`/`H` do jogo: `AA`, `AB`, `AD`, `AL`, `AS`, `AT`, `AV` já existiam; entram `Af`, `Ag`, `AG`, `Ai`, `Ak`, `AR`, `AP`, `AE` e `HS`.

**Pacotes.**
- `Af`: `Af1|1|1|1|<servidor>` (o jogo não tem fila; é sempre o primeiro lugar).
- `Ag<idioma>`: `Ag1|<primeiro modelo>|<título>|<texto>|DOFUS|<presentes>`, cada presente `1~<modelo hex>~<quantidade hex>~~<efeitos do modelo>` separados por `;`; sem presentes não há resposta. O título e o texto são nossos (em português, em `session/account.rs`).
- `AG<modelo>|<personagem>`: um objeto do presente vai para a mochila do personagem (que precisa ser da conta; `perfeito` rola o máximo), o que sobrou é reenviado em `Ag` e `AG` fecha. Modelo que não é presente, personagem de outra conta ou inexistente: sem resposta e nada muda.
- `Ai` e `Ak`: lidos, sem resposta.
- `AR<id>`: `BN` e a lista. Só revive personagem da conta morto por energia e fora do jogo, e só antes de escolher personagem: volta ao nível 1, sem experiência, kamas, pontos, feitiços subidos, honra nem lugar, com a energia cheia; a mochila fica. Qualquer outro caso responde só `BN`.
- `AP`: `APK<nome>`, sorteado de três listas de sílabas nossas (`names.rs`) a partir do relógio; pula nomes que já existem.
- `AEi1|<ficado>|<comido>` e `AEi0|<objeto>`: o mimibiote põe a aparência de um objeto em outro (`mimibiotes.rs`, efeito 969 `<número>;<modelo>` em hexadecimal). Regras: fora de luta, os dois na mochila e não vestidos, nenhum com aparência, mesmo tipo, tipo de chapéu, capa, mochila, escudo ou arma, nível do que fica não menor que o do comido, e o mimibiote (modelo 4) na mochila. O comido e o mimibiote saem (`Im022;1~<modelo>` para cada); `AEi0` devolve o comido (como era, se o servidor ainda o guarda; senão um novo do modelo) e um mimibiote novo (`Im021`).
- `HS`: `HS<ficha>`, uma ficha de uso único no repositório de bilhetes compartilhado (`Grant` da conta e do servidor). O login a aceita no lugar da senha (spec 40 §8b).

**Nosso.** `gifts.rs` (presentes por conta, `Presence::gifts`), `names.rs`, `mimibiotes.rs` (texto de efeitos e objetos comidos, `Presence::eaten`), `session/account.rs` (os tratadores). Protocolo: `ClientMessage::{FriendServers, Gifts, GiftAttribute, Identity, KeyIndex, Revive, RandomName, MimibioteAssociate, MimibioteDissociate, SwitchCharacter}` e `ServerMessage::{FriendServers, Gifts, GiftsDone, RandomName, SwitchToken}`. Cliente: `retro_game::account` (`ChooseNickName`, `Register`, `Gifts`, só estado e pacotes; textos em `retro_game::texts`).

**Desvios.** (Os presentes e os objetos comidos são gravados desde a T281.) A referência revive qualquer personagem da conta no modo heroico; aqui só o morto por energia. Mimibiote em objeto vestido não manda a troca de aparência ao mapa: o servidor ainda não manda os acessórios vestidos dos personagens ao mapa (`GM`/`Oa`), nem ao vestir; a troca vem junto com isso. O sorteio de nome não usa a lista de sílabas da referência.

**Falta.** Gravar presentes e objetos comidos; dar presentes por comando ou por missão; troca de aparência no mapa do objeto vestido; desenho dos moldes `Register`, `ChooseNickName` e `Gifts`; (a resposta secreta no apagar passou a valer na T294).

**Testes.** Unidade, um por pacote ou regra: `session/account.rs` (`Af`, `Ai`/`Ak`, `Ag` com e sem presentes, `AG` um por vez, `AG` recusado, presente perfeito, `AP`, `AR` e recusas, `HS`, mimibiote: associar, recusas, sem mimibiote, dissociar), `gifts.rs`, `names.rs`, `mimibiotes.rs`, `retro-protocol/tests/messages.rs` (ida e volta dos pacotes), `retro_game::account`.

## 35. Ações do jogo restantes: prisma, casamento, marcas de luta e ações de célula (volta T265)

**Referência.** Os pacotes `G` que faltavam: `GA512` (menu de prismas), `GA618`/`GA619` (resposta do casamento), `GA912` (ataque ao prisma), `Gd` (alvo de um desafio), `Gf` (marca de célula) e `GF` (virar fantasma).

**Pacotes.**
- `GA512`: neutro, em luta, morto, ocupado: nada. Com desonra 3 ou mais, `Im183`. Senão `Wp<mapa>|<mapa do prisma>;<custo>...`, um item por prisma do lado do personagem; o custo é o da viagem pelas coordenadas dos zaaps (zero no mapa onde está, nunca negativo).
- `GA618<resposta>` e `GA619`: o personagem diz "sim" ou "não" no mapa (chat). O noivo é quem está na célula 282 (homem) e a noiva na 297 (mulher). Com os dois em "sim": o sacerdote declara o casamento e os dois ficam casados, respostas zeradas. Com um só "sim": se algum já é casado, o mapa recebe o aviso; senão o sacerdote pede a resposta e o outro recebe `GA;617;<ele>;<ele>,<outro>,-1`. Um "não" limpa as respostas e o mapa ouve `Im048;<noivo>~<noiva>`. Sem alguém numa das células, só a fala vale.
- `GA912<prisma>`: vivo, livre, alinhado, o prisma no mapa onde está e de outro lado: passa. A luta não começa (não portada).
- `Gdi<desafio>`: a resposta é `Gf<lutador>|<célula>` do alvo do desafio; nada fora de luta, para desafio que a luta não tem ou que não aponta ninguém.
- `Gf<célula>`: a equipe de quem pediu (e ele mesmo) recebe `Gf<personagem>|<célula>`; quem não está na luta não marca.
- `GF`: o `F` que já existia (virar fantasma) agora também é lido como `GF`, a forma do jogo.

**Ações de célula.** `cell_actions.rs`: regras por (mapa, célula) com gatilho `step` (o passo terminou na célula, depois das portas deslizantes) ou `use:<perícia>` (alavanca: o objeto da célula usado com a perícia, antes das outras tratas de `GA500`) e efeitos em ordem: `tp:<mapa>:<célula>` (encerra a série), `kamas:<valor>` (`Im045`/`Im046`), `info:<código>`. Formato de texto `mapa|célula|gatilho|efeitos` com `CellActions::parse`; o servidor ainda não lê arquivo (o pacote não tem a tabela; a leitura entra com as tabelas do importador).

**Nosso.** `session/prism.rs`, `session/wedding.rs`, `session/fight_marks.rs`, `session/cell_action.rs`, `marriages.rs`, `cell_actions.rs`, `Conquest::prisms_of`, `Fight::challenge_pointer`, textos em `retro_game::texts` (`wedding_*`). Protocolo: `ClientMessage::{PrismMenu, WeddingAnswer, PrismAttack, ChallengeTarget, FlagCell}`, `ServerMessage::PrismMenu`.

**Desvios.** O prisma é nomeado pela subárea (o pacote não tem números de prisma) e o ataque só passa pelas checagens; sem espera de 10 minutos depois do início do servidor, sem `Im1154`/`Im1157` (sem estado novo de prisma nem vizinhança de subáreas). Casamento: o diálogo do sacerdote abre a cerimônia (ação `W`, volta T285), os dois noivos ficam presos (`GA001` recusado) até o sim dos dois, um não ou o aviso de já casado, e `D` é o divórcio (50 000 kamas, `Im047`, remoção gravada); o jogo de referência não tem aliança. As respostas em andamento ficam só na memória. O nome que fala pelo sacerdote e os textos são nossos.

**Testes.** Unidade, um por pacote e regra: protocolo (`tests/messages.rs`: os cinco pedidos, `Wp`, `GF`), `session/prism.rs` (lista com custo, neutro e desonra, ataque passa e recusas), `session/wedding.rs` (sim, os dois sim, não, já casado, ninguém na célula, o sacerdote abre e prende os dois, preso não anda e a cerimônia solta, sacerdote recusa casado, divórcio com kamas e gravado), `session/fight_marks.rs` (alvo do desafio, fora de luta, marca da equipe), `session/cell_action.rs` (passo com kamas e aviso, teletransporte, célula sem regra, alavanca por perícia, ocupado), `cell_actions.rs`, `marriages.rs`, `conquest.rs`.

## 35b. Prismas: tabela, número, colocar, tirar e estado (volta T284)

**Referência (conferida no código).** 1. **Tabela.** Cada subárea tem área, vizinhas, lado e a marca de conquistável; só as
conquistáveis entram nas contas de `Cb` e `CW`. O prisma tem número negativo (o primeiro `-105`, cada novo três abaixo do menor),
lado, nível (1), mapa, célula, honra de quem o pôs e a área que tomou. 2. **Colocar (objeto com a ação 22).** Pela ordem: nível
abaixo de 10, neutro ou mercenário `Im1155`; sem asas `Im1148`; nenhuma subárea vizinha do lado `Im1147`; área 42, subárea 9 ou 95,
mapa que proíbe prisma, com menos de duas casas de luta ou com monstro fixo `Im1146`; subárea que já tem lado ou não é conquistável
`Im1149`; os do lado na subárea mais numerosos que os outros `Im1153` (a conta do Brakmar começa em 1, então um personagem sozinho
desse lado sempre cai aqui). Passando: o prisma fica na célula do personagem, a subárea toma o lado, a área também se ainda não
tinha lado (o prisma guarda a área que tomou), todos recebem `am<subárea>|<lado>|<n>` (n = 1 para neutro) e, se a área foi tomada,
`aM<área>|<lado>`, o mapa recebe o `GM` do prisma (`célula;1;0;número;nome;-10;sprite^100;nível;patente;lado`, nome 1111 e sprite 8101
para o lado 1, 1112 e 8100 para o outro), o objeto some e vem `Im022;1~<modelo>`. Recusado: nada se gasta. 3. **Estado.** Novo por uma
hora (não pode ser atacado), depois normal; em luta enquanto a luta dura (o `GM` some). `CIJ` responde `-3` sem prisma, `-2` em luta e
`-1` de pé. `Wp` põe `*` no lugar do custo do prisma em luta. 4. **Atacar (`GA912<número>`).** Com o prisma no mapa, de outro lado e
fora de luta; prisma novo manda `Im1154` (e a referência segue), e sem subárea vizinha do lado `Im1157` (para).

**Nosso.** `conquest.rs` (`Prism`, `PrismState`, `Conquest::{load, place, remove, set_fighting, state_text, owns_near, rows,
with_rows}`), `session/prism.rs` (`prism_place`, `prism_remove`, `prism_attack`, `prism_menu`), `session/alignment.rs`
(`subarea_of`: subarea pelo mapa de posições e área pela tabela), gancho em `use_item` (ação 22 da tabela de ações de objeto),
`ServerMessage::AreaSide` (`aM`), `ClientMessage::PrismAttack(i32)`, gravação (spec 49 §15) e `subareas.txt` (spec 46 §32). O prisma
aparece a quem entra no mapa (`movement.rs`).

**Desvios.** Não portados por falta de dado no pacote: o mapa que proíbe prisma, o mínimo de duas casas de luta e o monstro fixo
(a recusa `Im1146` só vale para a área 42 e as subáreas 9 e 95 e para subárea fora da tabela). O objeto de recordar o prisma (ação 23) e a luta
entraram na volta T287 (§35c). A espera de dez minutos do servidor para atacar não existe. Sem `subareas.txt` o prisma não pode ser posto (a subárea fica fora da tabela: `Im1146`).

**Testes.** Unidade, um por regra em `session/prism.rs` (menu com custo e com `*`, ataque que passa e as recusas, `Im1154` e `Im1157`,
o objeto que põe o prisma com `am`, `aM` e `GM`, cada recusa com seu aviso, a regra do mais numeroso, números e remoção, estado novo e
normal, `CIJ` pelo estado real, a linha do `GM`, o prisma visto ao entrar, subárea pelas posições e área pela tabela, a leitura do
arquivo, reinício), `store/prisms.rs` e `importer/catalogs.rs` (tabela juntada).

## 35c. A luta contra o prisma (volta T287)

**Referência (conferida no código).** 1. **Atacar.** `GA912<número>` passa pelas checagens do §35b e começa uma luta de tipo 2 (a
conquista): o personagem é o time 0 e o prisma o único lutador do time 1; o mapa o vê sair, o lado do prisma recebe `CA<mapa>|<x>|<y>` e as
listas `Cp+<prisma>|<id>;<nome>;<nível>;0;...` (atacantes) e `CP+<prisma>|<id>;<nome>;<figura>;<nível>;<cores>;<lotado>;...`
(defensores), os números em base 36 com o sinal. 2. **O lutador.** Nome 1111 ou 1112 e sprite 8101 ou 8100 pelo lado; vida de 10 000 por
nível, 6 PA, nenhum PM, nenhum feitiço (a vez passa), resistência de 9 por nível nos cinco elementos e nas duas esquivas; a linha do
lutador é `célula;1;0;id;nome;-2;sprite^100;nível;-1;-1;-1;0,0,0,0;vida;PA;PM;cinco resistências;duas esquivas;time`. 3. **Defender.**
`CFJ`: quem é do lado do prisma entra no time 1 em qualquer mapa (o jogo o leva ao mapa), só na colocação; falha é `BN` (outro lado,
ocupado, morto, luta já começada). Sem luta do prisma não responde nada. Por `GA903` o time é escolhido pelo lado: o do prisma entra
no time do prisma e todo outro (neutro também) no dos atacantes. 4. **Fim.** Prisma vivo: volta a ser ator do mapa, o lado ouve
`CS<mapa>|<x>|<y>`, e os atacantes perdem energia como em toda luta perdida. Prisma morto: o lado ouve `CD...`, o prisma sai da conquista
(a área que ele tomou volta a ninguém, `aM`) e todos recebem `am` da subárea. A subárea fica sem lado e não conquistável por cinco
minutos (T288, como a referência; a T287 a dava ao lado dos atacantes): `Conquest::remove(id, agora)` marca `neutral_until = agora + 300` (`NEUTRAL_SECONDS`),
`Conquest::place` recusa com `Held` (`Im1149`) antes disso, `is_waiting` diz se a espera corre, e passados os cinco minutos ela pode ser tomada de novo
por qualquer lado. Todos recebem `am` da subárea com lado 0. A espera não é gravada (o prazo é do relógio da partida, como o do jogo de referência). 5. **Honra.** Só a luta de aliança conta: o prisma entra na conta como um
lutador do seu time (nível e patente); um prisma sozinho no time perdedor não dá honra a ninguém; sem o ponto de desonra de volta
que a agressão dá. `GE` com o tipo 2 e as colunas de honra. 6. **Desonra.** A lista do zaap é recusada com `Im183` a partir de 3, a viagem
ao zapi a partir de 2 (o jogo faz o mesmo no menu de prismas e `Wp`: 3 e 2); o canal de alinhamento a partir de 1 já estava. O jogo não dá desonra
por atacar um prisma. 7. **Ação 23 do objeto (recordar o prisma).** Fora de luta, leva ao prisma do lado mais perto do mapa (o quadrado da
distância das coordenadas, o primeiro entre iguais) e gasta um objeto; sem lado ou sem prisma não faz nada.

**Nosso.** `fight/prism.rs` (`PrismFoe`, `prism_sheet`, `Fight::against_prism`, `Fight::prism_joinable_by`, `KIND_PRISM`), `Fight.prism`,
`session/prism.rs` (`prism_attack`, `prism_join`, `prism_fight_over`, `prism_recall`, as listas), `Presence::everyone` (quem está no
jogo ou em luta), `ServerMessage::PrismNotice` (`CA`, `CS`, `CD`, `Cp`, `CP`), `Conquest::give`, `session/pvp.rs::settle_honor` (luta de
prisma), `session/zaap.rs` (limites de desonra). Os defensores entram pela mesma função dos defensores do coletor.

**Desvios.** O prazo de colocação é o nosso (45 s, a referência 60 s), sem o segundo prazo. A espera de dez minutos depois de ligar o
servidor não existe. A viagem do `Wp` (`Wv`, desonra 2), o limite de desonra do banco (1) e do cercado (5) e a agressão a quem tem desonra
por pedido de duelo não foram feitos. As cores das linhas `CP` vão como `-1`.

**Testes.** Unidade, um por regra: `fight/prism.rs` (time 1 com vida por nível, a linha do lutador, quem entra em que time),
`session/prism.rs` (a luta de tipo 2 e as notas ao lado do prisma, a recusa `Im1157` sem luta, `CFJ` com defensor e recusas, sem luta
ou com luta começada, a escolha de time por `GA903`, prisma que morre é tomado, prisma que vence volta de pé, honra com defensores,
ação 23), `session/zaap.rs` (desonra), protocolo (`tests/messages.rs`, `CA` e `CP`).

## 36. Valores de base por classe e energia: taverna, objeto, roteiro e estátuas (volta T268)

Regras do jogo de referência, conferidas no código de referência (leitura). Fecha o que a §15 deixava em aberto.

1. Base por classe. A prospecção base é 120 para a classe 3 e 100 para as outras (`breeds::base_prospecting`, usada em
   `hero_of`). Um ponto de capital em vitalidade dá 2 de vitalidade para a classe 11 e 1 para as outras
   (`breeds::vitality_gain`); o custo de capital é 1 nas duas, e a vida máxima sobe o mesmo tanto. A iniciativa fora da
   luta é `(vida máxima - 55) / 4 + objetos + força + inteligência + sorte + agilidade`, com divisor 8 para a classe 11, vezes a
   parte da vida que resta, nunca abaixo de zero (`breeds::initiative`). O resto da base (6 PA, 7 a partir do nível 100, 3 PM,
   1000 pods, nascimento e feitiços de início por classe) já estava na §3 e na §4l.
2. Taverna. Quem tem energia acima de zero e abaixo do máximo, ao entrar num mapa de taverna (19 mapas, `energy::is_tavern`),
   começa a estada; no mapa seguinte que o personagem entrar, a estada acaba e a energia sobe 1 por segundo passado, até o
   máximo. O servidor manda `Im092;<ganho>` e a ficha. Fantasma, morto e personagem com energia cheia não começam estada. A
   estada não vai para o arquivo.
3. Objeto de energia. O efeito 139 de um objeto da bolsa sobe a energia pelo valor do efeito (fixo, ou sorteado entre o mínimo e
   o máximo), até o máximo; gasta um objeto; responde com a mudança do objeto, a ficha, os pods e `Im07;<valor>`. Com energia
   cheia nada acontece e nada é gasto.
4. Roteiro. O passo `energy:<min>[:<max>]` (ação 21 de script do jogo) soma energia do mesmo modo e manda a ficha.
5. Estátuas. O fantasma recebe `IH<lista>` com as estátuas de fênix (as coordenadas `x;y` do jogo, `energy::PHOENIX_LIST`); quem
   volta à vida recebe `IH` vazio. `retro-protocol` ganha `ServerMessage::PhoenixList`.

Pendências desta seção:

1. Lentidão de fantasma (-40): o servidor não tem velocidade de andar; só entra com ela.
2. Cemitério: o jogo manda o fantasma ao cemitério da área; o servidor não tem dado de área. O fantasma fica onde morreu.
3. Lista de estátuas do Incarnam: o jogo manda só a estátua do Incarnam (`1;5`) a quem está na superárea 3; o servidor manda
   a lista inteira a todos (sem área do mapa em `World`).
4. Iniciativa: a função existe, mas o personagem joga sempre primeiro nas lutas contra monstros (§18), então ela não entra na
   ordem. A ficha `As` também não carrega a iniciativa.
5. Vida base: o jogo carrega a vida com 55 e a recalcula com 50 ao subir de nível; seguimos 50 (a §3).

Testes desta seção:

- `energy.rs`: mapa de taverna conhecido; ganho de 1 por segundo com teto; soma de energia com teto; a lista tem 15 estátuas.
- `breeds.rs`: prospecção 120 e 100; vitalidade 2 e 1; iniciativa pela vida que resta e com divisor 8; piso em zero e caso sem
  parte de vida.
- `scripts.rs`: o passo `energy` lê valor fixo e faixa e recusa texto.
- `session/`, com clientes sintéticos: a estada em taverna soma 1 por segundo ao sair para outro mapa (`Im092`); fantasma e
  personagem cheio não começam estada; o objeto com efeito 139 sobe a energia até o máximo e se gasta, e cheio não se gasta; o
  fantasma recebe `IH` com a lista e a volta à vida recebe `IH` vazio; a classe 3 luta com prospecção 120 e a 1 com 100; um
  ponto de vitalidade da classe 11 dá 2 de vida por 1 de capital; o passo de roteiro `energy` sobe a energia e manda a ficha.
- `retro-protocol`: `IH<lista>` e `IH` vazio vão e voltam.

## 37. Objetos no chão (volta T289)

Módulo `crate::ground` (`GroundItems`, em `Presence::ground`), `session/object.rs`.

- **`OD<objeto>|<quantidade>`** (largar): ignorado em luta e com janela aberta. O objeto cai na primeira célula livre das quatro
  abaixo do personagem, na ordem do jogo: `célula - largura`, `célula - largura + 1`, `célula + largura - 1`, `célula +
  largura`. Livre quer dizer: existe, anda-se nela, não tem objeto no chão, nenhum personagem e nenhum objeto interativo. Sem
  nenhuma livre: `Im1145` e nada muda. Um objeto vestido sai da posição antes (`OM`). A quantidade passa do que há: larga tudo
  o que há. Resposta: `OR` ou `OQ`, `GDO+<célula>;<modelo>;0` ao mapa inteiro e a ficha com o peso. Os efeitos do objeto ficam
  com ele.
- **Pegar**: quando o personagem termina a caminhada (`GKK`) numa célula com objeto, o objeto vai para a bolsa (junta-se ao
  mesmo modelo e efeitos), a célula é limpa (`GDO-<célula>` ao mapa) e o peso é enviado. Em luta nada se pega. O pegar vem antes
  da regra de célula e do encontro com o grupo.
- **Estado do mapa**: quem entra recebe um `GDO+` por objeto do chão e, no mapa de um cercado, um `GDO+<célula>;<modelo>;1;<dur>;<máx>`
  por objeto de criação posto.
- **Persistência**: nenhuma, como no jogo (o chão fica na memória; reiniciar o servidor o limpa). O estado do cercado já é gravado
  (spec 49 §13).

Testes: `ground.rs` (uma célula, um objeto; o primeiro a chegar leva), `object.rs` (largar com as quatro células, tudo de uma vez,
objeto que não é da bolsa; pegar ao andar e juntar à pilha; quem entra recebe os objetos).

## 38. Espectador, bandeira da luta, energia de quem sai e desafios de feitiço (volta T293)

**Referência.** `GA903<luta>` (um campo só) põe o personagem a olhar a luta de número `<luta>` do mapa dele; com dois campos (`<luta>;<alvo>`) entra na equipe do alvo, como antes. Quem olha precisa de luta já começada, não pode estar em outra luta e, se o `fS` está ligado, é recusado com `Im157`. Entrando: sai do mapa (`GM|-` para os outros), recebe `GJK` com o estado de luta ativa e a marca de espectador, `GS`, os lutadores, a ordem de turnos e o turno aberto; a luta ouve `Im036;<nome>`. Daí em diante ouve tudo o que a luta manda; `GQ` o devolve ao mapa (`GV`); `fS` ligado devolve todos os que olham (`GV`); no fim recebe o `GE` e o mapa. A luta, ao nascer, põe uma bandeira no mapa (`Gc+<chefe>;<tipo>|<chefe>;<célula>;<aparência>|<outro>;<célula>;<aparência>`, tipo 0 entre personagens, 4 contra monstros, 5 contra coletor) e a tira (`Gc-<chefe>`) quando a luta começa ou é cancelada; o mapa ouve `fC<n>` com quantas lutas tem quando uma acaba ou é cancelada. Quem sai da colocação por vontade própria, ou cancela a luta sendo o chefe, perde energia em luta de monstro, agressão, coletor e prisma (10 por nível, mais 3000 contra coletor; o duelo não cobra, e o expulso pelo chefe também não): `Im034;<perda>`, vida 1 se sobra energia, morte por energia se zera. Os desafios 7, 12, 14 e 15 são os dos feitiços 367, 373, 101 e 370: só saem no sorteio se um aliado conhece o feitiço; 7, 12 e 15 perdem no fim do turno de quem o conhece e o tem pronto (sem espera); o 14 perde se o feitiço estava pronto no começo do turno e não foi lançado.

**Nosso.** `Fight::{spectators, audience, spectate_messages, known_spells, flag}`; `session/fight_watch.rs` (`spectate_fight`, `stop_spectating`, `kick_spectators`, `announce_flag`, `sweep_flags`, `tell_fight_count`, `refresh_known_spells`, `leave_penalty`); `energy::leave_loss`; protocolo `ClientMessage::SpectateFight`, `ServerMessage::{FightFlag, FightFlagGone}` (`FlagSide`); `fight/challenges.rs` (`Conditions::spells`, `Fight::can_launch`). A bandeira sai na primeira mensagem que um personagem manda depois do início (o que cobre o início pelo relógio também, pela mensagem seguinte de qualquer um).

**Desvios.** Quem cancela não é levado ao ponto de salvamento (só energia, vida 1 e, sem energia, a morte); o administrador não fura o `fS`; o aviso de início real na lista `fL` segue sendo o da colocação; os feitiços dos personagens são lidos ao começar a luta.

**Testes.** Unidade: protocolo (`GA903<luta>`, `Gc+`, `Gc-`), `fight/options.rs` (luta começada olhável até o `fS`), `fight/challenges/tests.rs` (sorteio por feitiço conhecido, 7, 12, 15 com e sem espera, 14 lançado ou não), `energy.rs`, `session/fight_options.rs` (bandeira, espectador entra e ouve, recusa na colocação, `fS` devolve, `GQ` do espectador, chefe que cancela perde energia e o duelo não, quem sai perde e o expulso não).

## 39. Escolta na sessão (volta T293)

**Referência.** A missão de escolta (tipo 10) leva um NPC que anda atrás do personagem até as coordenadas do objetivo (spec 31 §24). **Nosso.** `session/escort.rs`: enquanto `QuestBooks::escorting` diz que há objetivo de escolta aberto, a entrada no mapa (`GI`) põe o NPC (`WalkingNpc`, ator `-3000000 - personagem`, aparência de reserva: o pacote não nomeia o escoltado) numa célula livre ao lado do personagem, os outros do mapa recebem `GM|+`, e quem entra depois o recebe entre os atores (`Presence::escort_actors`, só com o dono no mapa); a cada fim de caminhada o NPC anda até uma célula vizinha com um `GA` de movimento ao mapa (`Escorts::follow`); na troca de mapa sai do mapa velho com o personagem (`Presence::leave`) e aparece no novo ao `GI`; ao chegar às coordenadas (`QuestBooks::arrive`) a entrada seguinte o termina. **Desvios.** A patrulha por rota (`patrol`) ainda não tem tique na sessão; o escoltado não sobrevive a reiniciar o servidor (volta na primeira entrada no mapa se o objetivo segue aberto). **Teste.** `an_escort_quest_shows_the_walking_npc_follows_the_walk_changes_map_and_ends_on_arrival` (`session/quests.rs`) e `the_escorts_of_a_map_are_listed_with_their_characters` (`escort.rs`).

## 40. Ordem de turnos, início real, ponto de salvamento e acessórios no mapa (volta T297)

**Referência.** A ordem de turnos nasce no começo da luta: cada time lista os seus lutadores por iniciativa, do maior ao menor; o time com a maior iniciativa abre, os times alternam e o que sobra do time maior fecha (empate entre os dois melhores: abre o time 1; empate entre dois do mesmo time: joga primeiro o que está mais adiante na lista do time, porque a referência escolhe o maior com "maior ou igual" e o último igual vence; a ordem de iteração da tabela dela não é copiada, vale a lista da luta, T305). A lista `fL` mostra a hora em que a luta começou de verdade, não a da colocação, somada ao deslocamento cru do fuso da máquina (`Fight::listed_begin`, com `SERVER_UTC_OFFSET_HOURS`, hoje 0). Quem cancela a luta e ainda tem energia vai ao ponto de salvamento (sem energia, morre). O que o personagem veste (arma, chapéu, capa, mascote, escudo; chapéu e capa podem mostrar outro objeto pelo mimibiote) sai no `GM` do mapa e, ao vestir, ao tirar e ao tirar a aparência do mimibiote de um objeto vestido, em `Oa<personagem>|<arma>,<chapéu>,<capa>,<mascote>,<escudo>` para todo o mapa.

**Nosso.** `fight::alternating_order` e `Fight::with_initiative_order` (a ordem é refeita em `start_messages`; se um monstro abre, `Fight::play_opening` joga a vez dele e as seguintes até o personagem, chamada pelo relógio, por `GR` e por `STARTFIGHT`; o personagem leva a iniciativa da ficha, estatística 174, e o monstro a da ficha dele); o mundo liga isso com `World::fight_by_initiative` (ligado no servidor, desligado na maioria dos testes, que jogam o personagem primeiro, como `fight_challenges`). `Fight::started_at` (marcado em `mark_clock`) entra em `listing`. `session/fight_options.rs`: quem sai ou cancela, pagando energia e vivo, vai ao ponto de salvamento e recebe o `MapData`. `session::login::{worn_looks, show_worn}` e `Presence::wear`.

**Desvios.** Empate de iniciativa dentro do time segue a ordem da lista (a referência pega o último do mapa de lutadores). A hora de `fL` é em UTC (a referência soma o fuso da máquina). O atraso da vez do monstro segue sem porte (sem cliente real não há como conferir a ordem dos pacotes). Chapéu e capa com visual vivo (efeito 970) saem só com o modelo ou com a aparência do mimibiote.

**Testes.** `fight/mod.rs` (times que alternam, ordem refeita só quando pedido), `fight/clock.rs` (início real e anotado uma vez), `session/fight_options.rs` (ponto de salvamento de quem cancela, duelo sem aviso), `presence.rs` (`Oa` e a próxima entrada), `session/account.rs` (modelo vestido, aparência do mimibiote).

## 41. Reconexão conferida e o atraso da vez do monstro (volta T301)

**Referência.** Na reconexão para a luta o servidor manda o pacote de time (`Gt`), os estados e, na ordem dos buffs, a ação 149 (morfo) e a 150 (invisibilidade) antes do `GIE` de cada um; na colocação, lugares e estados de carregado e carregador. Nosso código já fazia tudo isso desde a T133 (`Fight::rejoin`, `resent_buffs`, `team_packet`, `placement_states`); a lista "o que falta" estava velha. O relógio da vez volta com o tempo que resta (`turn_time_left`).

**Atraso da vez do monstro, sem porte.** Na referência o único atraso de 2.100 ms antes da vez seguinte depende de `onAction` verdadeiro, e toda chamada passa falso: nunca vale. O atraso que o jogador vê é o espaçamento por passo da IA: 250 ms antes do primeiro passo, 100 ms de espera enquanto há ação em curso, o tempo de cada passo (cada IA calcula o seu) e 1.000 ms ao zerar PA e PM. O motor joga a vez do monstro numa chamada só; pôr esse espaçamento pede um escalonador de pacotes no servidor e um cliente real para conferir a ordem.

**Morfo completo.** Ver §30 e §33 de 46 (`Character::full_morph`, `hero_of` e `sheet` leem a ficha imposta).

**Testes.** `catalog_actions.rs` (troca e volta dos feitiços, ficha imposta e volta, fantasma), `catalogs.rs` (lista de feitiços e doze características).
