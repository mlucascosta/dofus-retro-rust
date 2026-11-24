# 41 — Servidor de jogo, primeira parte (S2)

Crate `crates/game-server`: biblioteca com a máquina de estados por conexão e um binário que escuta só em
`127.0.0.1` (porta padrão 5555). Escrito a partir do protocolo que o nosso cliente já fala (`retro-protocol` e
`headless-client`). Nada de código do servidor de referência.

Esta parte vai até a escolha do personagem (`AS` com resposta `ASK`). Mapa, criação de personagem e demais sistemas
ficam para as próximas voltas do S2.

## 1. O que faz

- Recebe o bilhete que o login entregou (`AT`) e aceita só se ele existir, for deste servidor e ainda não tiver sido
  usado. Recusa com `ATE` e fecha a conexão.
- Responde a versão regional (`AV`) e a lista de personagens da conta (`ALK`).
- Escolhe um personagem da conta (`AS<id>`): responde `ASK` com os dados do personagem. Escolha de personagem de outra
  conta responde `ASE`.
- Criação (`AA`) é recusada com falha geral (`AAE` com `F`): ainda não existe nesta parte.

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

`conta:nome:classe:sexo:nivel:cor1:cor2:cor3`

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

Linhas desconhecidas ou fora de ordem não têm resposta. Dois minutos sem dado derrubam a conexão. Ainda não há
limite de tamanho de linha: fica para quando houver conexão de fora do teste.

## 5. Testes

- Unidade, `crates/game-server/src/session.rs`: saudação; nada antes do bilhete; lista só da conta; escolha própria
  aceita e alheia recusada; bilhete inválido, usado, de outro servidor e segundo bilhete recusados; criação recusada.
- Unidade, `crates/game-server/src/characters.rs`: leitura de linhas, ids, cores, erros com número da linha.
- Integração, `crates/game-server/tests/flow.rs`: login e jogo no mesmo processo, em portas livres, com o
  `headless-client` (biblioteca): login até o endereço e bilhete, depois a lista, a escolha e a confirmação. Conta
  alheia recusada na escolha. Bilhete inválido e bilhete reusado recusados.
- `server-common`: bilhete de uso único (no `tickets`) e gerador.

## 6. O que falta do S2

- Criação de personagem, apagar, nome em uso e limite por conta.
- Mensagens depois do `ASK`: criar o jogo e receber o mapa (`GDM`) e demais.
- Personagens com equipamento e aparência real (S5).
- Arquivo de personagens gravado pelo servidor (hoje só leitura).
