# 40 — Servidor de login (S1)

Crate `crates/login-server`: biblioteca com a máquina de estados por conexão e um binário que escuta só em
`127.0.0.1`. Escrito a partir do protocolo que o nosso cliente já fala (`01-protocolo.md` e `retro-protocol`).
Não há código do servidor real aqui.

## 1. O que faz

- Conta com senha conferida pela cifra do protocolo (chave sorteada por conexão).
- Fila de entrada (`Af`), servidores onde a conta tem personagem (`Ax`) e escolha de servidor (`AX`).
- Bilhete de troca para o servidor de jogo, guardado em memória para o S2 usar.
- Recusas: conta inexistente ou senha errada (`f`), versão diferente (`v`), servidor fora da lista (`r`).

## 2. O que não faz ainda (o S1 tem os 10 tratadores; lacunas)

- Fila de espera de verdade: a referência também responde sempre `Af0|0|0|1|-1`; o login faz o mesmo (spec 40 §8b).
- Conta já conectada (`AlEc`, `AlEd`): o login não conversa com o servidor de jogo para expulsar o jogador antigo.
- O apelido escolhido e as perguntas secretas ficam só na memória do login (a gravação não tem coluna para eles); o banimento é lido do banco ao ligar.
- Banco de contas: as contas ficam no banco embutido (spec 49, tabela `account`). Entram por `--import-text` (uma vez, a partir do texto antigo) ou por `Store::put_accounts`.
- Personagens por servidor: a contagem em `AxK` e em `AF` é sempre 1.
- Estado dos servidores: sempre 1 (disponível) e sempre pode entrar.
- Versão regional (`AV`), expiração de bilhete, bloqueio por endereço (VPN) e o comando `SERVERSTATE` do `BA`.

## 3. Conexão

- Escuta em `127.0.0.1`, porta padrão 450 (`--port`). Não há como escutar em outro endereço.
- Uma thread por conexão. Dois minutos sem dado derrubam a conexão.
- Ao conectar, o servidor manda `HC<chave>`: 32 símbolos do alfabeto de 64 (`01-protocolo.md`, seção 2), novos a cada
  conexão.

## 4. Sequência

| # | Cliente manda | Servidor responde | Observação |
|---|---|---|---|
| 1 | (conexão) | `HC<chave>` | |
| 2 | versão, sem prefixo | nada | diferente da configurada: anota recusa `v` |
| 3 | conta, sem prefixo | nada | guarda o nome |
| 4 | senha `#1...`, sem prefixo | nada | decifra com a chave da conexão e compara com a senha guardada na conta (banco, spec 49); errada ou conta inexistente: anota recusa `f` |
| 5 | `Af` | com recusa: `AlE<motivo>` e fecha. Sem recusa: `Ad<apelido>`, `Ac0`, `AH<id;1;0;1>...`, `AlK0` | a recusa sai aqui porque o cliente espera a resposta a `Af` |
| 6 | `Ax` | `AxK0\|<id>,1...` | só depois de entrar; sem entrada, nada |
| 7 | `AX<id>` | com id da lista: `AYK<host>:<porta>;<bilhete>`; sem: `AXEr` | o bilhete é gravado com a conta e o servidor |

Linhas que não se entendem no estado atual não têm resposta. Linha de mais de 1 MiB sem fim derruba a conexão.

## 5. Cifra da senha

A senha chega cifrada com a chave da conexão (`retro-protocol::cipher`). A verificação decifra e compara com a senha guardada
na conta (banco, spec 49). A chave tem 32 símbolos: senha com mais de 32 caracteres não cabe e vira recusa `f`. Decifrar com chave
errada pode dar lixo; o que vale é a comparação final.

## 6. Arquivos de configuração

- `--store ARQUIVO` (obrigatório): o banco embutido de onde o login lê as contas (spec 49). Antes (até 27/11) era
  `--accounts ARQUIVO`, um texto `conta:senha:apelido` por linha; esse texto só entra pelo `--import-text` do `server`.
  `Accounts::parse` (a leitura do texto) fica para testes e para a importação.
- `--game ID@HOST:PORTA`: servidor oferecido. Repetível; pelo menos um.
- `--version`: versão aceita (padrão `1.39.8`).

## 7. Bilhete

32 símbolos do alfabeto, sorteados sem repetir enquanto estiverem em uso. Vale uma vez: `take` tira o bilhete do
mapa. O S2 deve ler o bilhete com `TicketStore::take` quando o cliente entrar no jogo. O sorteio usa o gerador
padrão do Rust com semente de sistema: serve ao teste local, não é criptográfico.

## 8. Testes

- Unidade: contas e configuração (leitura e erros), gerador, bilhete de uso único, máquina de estados com linhas
  sintéticas (entrada, senha errada, conta inexistente, versão, fila antes da senha, escolha sem entrada, servidor
  fora da lista, linha desconhecida).
- Integração (`crates/login-server/tests/login_flow.rs`): o login da biblioteca `headless-client` conecta num login
  do `login-server` em porta livre e recebe o endereço e o bilhete; senha errada, versão errada e servidor fora da
  lista chegam como recusa.
- Nada disso abre o servidor de jogo: o S2 é que vai usar o bilhete.

## 8b. Apelido, banimento, amigos, administração e troca (volta T263)

Os dez tratadores do login: versão, conta, senha, apelido, `AF`, `Af`, `AX`, `Ax`, `BA` e `Ai`/`Ap` (lidos, sem resposta).

- **Apelido.** Conta sem apelido: `Af` responde `AlEr` e a próxima linha é o apelido. Igual ao nome da conta (sem distinguir caixa): `AlEr` de novo. Símbolo fora de letras, números e `.@-`, vazio ou já usado (como conta ou como apelido): `AlEs`. Bom: guarda em memória (`Accounts::set_nickname`) e segue com a resposta do `Af`.
- **Resposta do `Af`.** `Af0|0|0|1|-1`, `Ad<apelido>`, `Ac0`, `AH...`, `AlK<moderador>` e `AQ<pergunta secreta>` (vazia quando a conta não tem).
- **Banimento.** Conta banida: `AlEb` (para sempre) ou `AlEk<dias>|<horas>|<minutos>` (minutos contam um a mais, como a referência; as horas são as do dia, não o total) e a conexão fecha. Banimento que acabou deixa entrar. Vem da tabela `bans` ao ligar.
- **`AF<conta>`.** `AF<servidor>,<quantidade>;...` para a conta que existe; `AF` vazio para nome inválido ou desconhecido.
- **`BA<comando>`.** Só conta de moderador: `AUTHORIZED <endereço>`, `UNAUTHORIZED`, `LISTAUTHORIZED` e `EMPTYAUTHORIZED` mexem na lista de endereços e respondem em `BAT` (textos em `login-server/src/texts.rs`). A lista ainda não dispensa a senha.
- **Troca de personagem.** `#S` no lugar da conta: a linha seguinte é a ficha que o jogo deu em `HS` (spec 41 §34); vale uma vez, entra sem senha e segue com `Af`. Ficha desconhecida: `AlEf` e fecha.
- **Testes.** Unidade em `session.rs`: apelido pedido e guardado, apelido recusado (conta, símbolo, usado, vazio), `AF`, banimento eterno e com prazo, banimento vencido, pergunta e moderador, ficha de troca, `BA`, `Ai`/`Ap`.

