# 41 — Servidor de jogo: primeira e segunda parte (S2), entrada no mapa (começo do S3) e andar (S4, primeira parte)

Crate `crates/game-server`: biblioteca com a máquina de estados por conexão e um binário que escuta só em
`127.0.0.1` (porta padrão 5555). Escrito a partir do protocolo que o nosso cliente já fala (`retro-protocol` e
`headless-client`). Nada de código do servidor de referência.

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

Para rodar os dois juntos: `crates/server` (binário `server`), com `--accounts`, `--characters`, `--server`,
`--login-port` (450) e `--game-port` (5555). O `game-server` sozinho aceita a porta e o arquivo de personagens, mas
sem login nenhum o cofre fica vazio e todo bilhete é recusado.

## 3. Personagens

Arquivo de texto fora do repositório (`--characters ARQUIVO`), uma linha por personagem:

`conta:nome:classe:sexo:nivel:cor1:cor2:cor3`, ou com o lugar no fim: `conta:nome:classe:sexo:nivel:cor1:cor2:cor3:mapa:casa`
(sem o lugar, vale `--start MAPA:CASA`; padrão `10295:300`). Linha com nove ou onze campos é recusada.

- Classe é o número da classe (`BreedId`). Sexo `0` ou `1`. Nível de 1 para cima. Cores em decimal, `-1` é sem cor.
- Nomes não repetem em nenhuma conta. Linhas vazias e as que começam com `#` são ignoradas.
- O id do personagem é o número da linha (a partir de 1).
- Enquanto o S5 não traz as regras de classe, a aparência (`sprite`) é o número da classe: lugar provisório.
- Equipamento e inventário ficam vazios. Nada disso é lido do arquivo ainda.

### 3b. Criar e apagar (S2, segunda parte)

Criar (`AA<nome>|<classe>|<sexo>|<cor1>|<cor2>|<cor3>`, cores em decimal, `-1` sem cor):

- Recusas, na ordem: nome já usado em qualquer conta, sem diferença de maiúscula (`AAEa`); nome ou classe inválidos,
  ou conta sem nome (`AAEF`); conta com `MAX_PER_ACCOUNT` (5) personagens (`AAEf`). Sexo fora de 0 e 1 e cor que não
  é número não leem: também `AAEF`, para o cliente não ficar esperando.
- Nome: de 3 a 20 letras sem acento e hífens, no máximo seis hífens, sem três letras iguais seguidas e sem as palavras
  proibidas da lista do código. Classe de 1 a 12.
- Aceito: a linha nova vai para o fim do arquivo (nível 1, sem lugar; começa no `--start`), o arquivo é reescrito
  com temporário e troca atômica, e o servidor responde `AAK` seguido da lista (`ALK`).
- Recusado enquanto um personagem está escolhido nesta conexão (`AAEF`): a criação é da tela de lista, antes da
  escolha.

Apagar (`AD<id>|<resposta>`):

- Só personagem da própria conta, de nível abaixo de 20. A resposta secreta não é lida: o arquivo não guarda
  resposta, então o personagem de nível 20 ou mais fica (`ADE`). Id desconhecido, de outra conta, linha que não lê,
  ou personagem escolhido nesta conexão: `ADE`.
- Aceito: a linha sai do arquivo (mesma escrita atômica), os ids depois dele descem um (são número de linha) e os lugares
  guardados na memória descem junto. Responde a lista (`ALK`); não há mensagem de confirmação própria.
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
- A conferência é `retro_game::pathfinding::check` (o mesmo critério da spec 12, do lado do servidor de referência),
  no grid do mapa: cada trecho é reto e anda por casas andáveis, até 64 casas. Sem saídas e sem outros atores nesta
  parte, então a lista de casas que param fica vazia.
- Caminho inteiro aceito: `GA<ação>;1;<id>;<caminho>`. O caminho da resposta começa na casa de saída, com direção 0 (como
  o servidor de referência escreve). Caminho que para no meio (casa não andável no trecho) responde só o trecho andado.
- Recusado com `GA;0`: casa final não andável, trecho que não chega à casa em linha reta, nada andável no começo, ou
  outro andar ainda pendente.
- `GKK<ação>` só fecha o andar pendente com o mesmo número; outro número não move nada. A casa final vira a casa da
  sessão e a casa guardada do personagem.
- Casa guardada: `Places` (no `Shared`, por personagem). Uma conexão nova, com o mesmo personagem, entra na última casa
  (`GC1`/`GI`). Cada `GKK` que muda a casa regrava o arquivo de personagens (`--characters`): a casa vai no fim da linha
  (`:mapa:casa`, ou troca a que a linha já tinha), as outras linhas, comentários e a ordem ficam como estavam. A escrita
  é num arquivo temporário ao lado (`<arquivo>.tmp`) renomeado por cima, feita sob a mesma trava da casa. Sem arquivo
  (personagens só em memória, como nos testes) nada é gravado. Erro de escrita sai no stderr e não derruba a conexão.
  Teste: `walk_end_is_written_to_the_character_file_and_a_new_server_starts_there` (arquivo temporário, andar, reabrir,
  nova sessão entra na casa gravada) e `saved_places_keep_the_other_lines_and_their_order`.
- Grid: lido do arquivo do pacote do mapa em `GC1`, a cada conexão. Mapa sem arquivo legível: nada anda (`GA;0`).
- Falta: troca de mapa pelas saídas e ações de célula (S3, S4 segunda parte); a sonda de passo comparada com o
  the reference. Os outros jogadores do mapa já veem o andar (§4d).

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
  houver, a conexão sai do mapa antigo (mesma mensagem) e entra no novo como no `GI`.
- Apagar (`AD`): personagem que está no jogo em alguma conexão aberta é recusado com `ADE`, inclusive de outra conexão
  da mesma conta. "No jogo" quer dizer depois do `GI`; só ter escolhido (`AS`) não conta.
- Conexão sem caixa (sessão de teste, `Session::new`) não ouve nem fala com ninguém. A conexão do TCP escreve o que
  recebe da caixa entre duas leituras (espera de 50 ms), e segue caindo após 120 s sem nada do cliente.
- Testes: unidade em `presence.rs` (entrar vê e é visto; outro mapa não ouve; fechar avisa o mapa; andar chega só
  aos do mapa; quem entra depois vê a última casa; trocar de mapa sai do antigo e entra no novo); integração em
  `crates/server/tests/presence.rs` (§5c).

## 5. Testes

- Unidade, `crates/game-server/src/session.rs`: saudação; nada antes do bilhete; lista só da conta; escolha própria
  aceita e alheia recusada; bilhete inválido, usado, de outro servidor e segundo bilhete recusados; criação aceita
  com a lista; recusas de criação com o motivo (nome repetido sem maiúscula, classe 0 e 13, cor inválida, conta
  cheia, personagem já escolhido); apagar aceito com ids e lugares remanejados; apagar recusado (nível 20, outra
  conta, id inexistente, linha inválida).
- Unidade, `crates/game-server/src/characters.rs`: leitura de linhas, ids, cores, erros com número da linha; criação
  acrescenta a linha e mantém as outras (arquivo temporário, sem resto); recusas de nome, classe e conta cheia;
  apagar tira a linha, mantém comentário e ordem, desce os ids e os lugares.
- Unidade, `crates/game-server/src/session.rs` (entrada): `GC1` só depois de escolher; o mapa e a data vêm do índice;
  o personagem é o ator na casa dele; mapa do próprio lugar vence o inicial; mapa fora do pacote não tem resposta.
- Unidade, `crates/game-server/src/session.rs` (andar): caminho válido respondido, casa final só depois do `GKK` e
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

## 5b. Prova ponta a ponta (volta 83)

Teste `crates/server/tests/end_to_end.rs` (`create_enter_walk_reconnect_and_delete`): sobe o login e o jogo em portas
livres do próprio processo, como o binário `server`, com o diretório temporário para contas e personagens e um pacote
sintético (dados inventados, feitos no teste). Dirige a conversa com o `headless-client` (biblioteca, para o login e
os tipos) e com as mensagens do `retro-protocol`. Roteiro coberto, nesta ordem:

1. Login e escolha do servidor; lista vazia (`AL` → `ALK` sem personagem).
2. Criação (`AA` → `AAK`) e lista com o personagem (`ALK`); a linha entra no arquivo.
3. Escolha (`AS` → `ASK`), entrada (`GC1` → `GDM`, `GI` → `GDK`) e personagem na célula de partida.
4. Um passo (`GA001` → `GA`), confirmado pelo servidor e enviado com `GKK`; a célula final fica no arquivo de
   personagens, na mesma linha. A conferência é um `GI` depois do `GKK`, que só responde depois do fim do passo.
5. Nova conexão (novo bilhete): entra na célula guardada.
6. Apagar (`AD` → `ALK` vazia) de conexão que não escolheu o personagem; a linha sai do arquivo; apagar de novo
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

## 6. O que falta do S2

- Apagar com resposta secreta (nível 20 ou mais): depende de guardar a resposta no arquivo ou no banco. (O registro de
  conexões e a recusa de apagar personagem ligado estão feitos, §4d.)
- Criação com aparência, equipamento e nome de classe reais (S5).
- Mensagens depois de entrar: tudo que o cliente manda na tela de jogo (`GI` de novo, `BD`, pedidos de informação)
  é ignorado sem resposta. Troca de mapa pelas saídas e ações de célula (S3/S4), outros atores e objetos (S3, S5).
- Personagens com equipamento e aparência real (S5).
- Gravação do arquivo de personagens: o lugar (§4c), a criação e a remoção (§3b) já gravam; a gravação ainda não
  é feita com a lista travada (`Shared.characters`), uma conexão por vez; não há mais de um processo gravando.
