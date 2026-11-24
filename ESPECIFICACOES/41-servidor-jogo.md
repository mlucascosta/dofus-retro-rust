# 41 — Servidor de jogo: primeira e segunda parte (S2), entrada no mapa (começo do S3) e andar (S4, primeira parte)

Crate `crates/game-server`: biblioteca com a máquina de estados por conexão e um binário que escuta só em
`127.0.0.1` (porta padrão 5555). Escrito a partir do protocolo que o nosso cliente já fala (`retro-protocol` e
`headless-client`). Nada de código do servidor de referência.

Esta parte vai da escolha do personagem (`AS`, resposta `ASK`) até o personagem parado na célula dele, no mapa: o
cliente fica na tela de jogo. Criação de personagem e demais sistemas ficam para as próximas voltas do S2. Andar entra
nesta parte (§4c).

## 1. O que faz

- Recebe o bilhete que o login entregou (`AT`) e aceita só se ele existir, for deste servidor e ainda não tiver sido
  usado. Recusa com `ATE` e fecha a conexão.
- Responde a versão regional (`AV`) e a lista de personagens da conta (`ALK`).
- Escolhe um personagem da conta (`AS<id>`): responde `ASK` com os dados do personagem. Escolha de personagem de outra
  conta responde `ASE`.
- Criação (`AA`) é recusada com falha geral (`AAE` com `F`): ainda não existe nesta parte.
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

## 4. Sequência

| # | Cliente manda | Servidor responde | Observação |
|---|---|---|---|
| 1 | (conexão) | `HG` | |
| 2 | `AT<bilhete>` | `ATK0` ou `ATE` (e fecha) | bilhete inválido, usado, de outro servidor ou segundo bilhete na mesma conexão |
| 3 | `AV` | `AV0` | versão regional fixa |
| 4 | `AL` | `ALK0\|<n>\|<personagem>...` | só os personagens da conta do bilhete |
| 5 | `AS<id>` | `ASK...` ou `ASE` | `ASE` se o id não for da conta |
| 6 | `AA...` | `AAE` com `F` | criação ainda não existe |
| 7 | `GC1` | `GCK|1|<nome>` e `GDM|<mapa>|<data>|<chave>` | só depois de `ASK`; mapa fora do pacote: nada |
| 8 | `GI` | `GM|+<personagem>` e `GDK` | o próprio personagem na casa dele; nada de outros atores ainda |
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
- `GI` põe o personagem como ator (`GM|+...`), na célula do lugar dele, e depois `GDK`. Nenhum outro ator, nenhuma
  saída de mapa, nenhum objeto: ainda não.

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
- Falta: outros jogadores vendo o andar (hoje a resposta vai só para quem andou); troca de mapa pelas saídas e
  ações de célula (S3, S4 segunda parte); a sonda de passo comparada com o the reference.

## 5. Testes

- Unidade, `crates/game-server/src/session.rs`: saudação; nada antes do bilhete; lista só da conta; escolha própria
  aceita e alheia recusada; bilhete inválido, usado, de outro servidor e segundo bilhete recusados; criação recusada.
- Unidade, `crates/game-server/src/characters.rs`: leitura de linhas, ids, cores, erros com número da linha.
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

## 6. O que falta do S2

- Criação de personagem, apagar, nome em uso e limite por conta.
- Mensagens depois de entrar: tudo que o cliente manda na tela de jogo (`GI` de novo, `BD`, pedidos de informação)
  é ignorado sem resposta. Troca de mapa pelas saídas e ações de célula (S3/S4), outros atores e objetos (S3, S5).
- Personagens com equipamento e aparência real (S5).
- Arquivo de personagens gravado pelo servidor (hoje só leitura).
