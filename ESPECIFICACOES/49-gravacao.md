# 49 — Gravação do estado dos jogadores (banco embutido)

Decisão do autor (27/11): o estado dos jogadores passa a viver num banco de dados embutido, escrito em Rust puro, sem
dependência de C: o **redb**. Os dados do jogo (feitiços, monstros, mapas, receitas, zaaps do mundo… só leitura,
produzidos pelo importador) continuam em arquivos de texto e não mudam de lugar.

## 1. O que existe hoje

| Estado | Onde fica hoje | Quem escreve | Quem lê |
|---|---|---|---|
| contas do login (`conta:senha:apelido`) | texto lido no início | ninguém (só leitura) | login |
| personagens (conta, nome, classe, sexo, nível, cores, lugar, experiência, kamas, vida, energia, ponto de salvamento) | `characters.txt`, reescrito inteiro por arquivo temporário | criar, apagar, andar, lutar, zaap, loja, banco, ofício | início do servidor |
| ofícios do personagem (ofício, experiência) | sufixo `j…` da linha do personagem | quem salva personagens | início do servidor |
| bolsa dos personagens | `inventarios.txt`, dono = nome do personagem | luta, loja, troca, banco, ofício, criação | início |
| itens do banco da conta | mesmo arquivo, dono `@<conta>` | banco | início |
| kamas do banco | `banco.txt` | banco | início |
| zaaps conhecidos | só memória (perdidos ao desligar) | zaap | zaap |

Os pontos de escrita estão em `characters.rs` (salvar lugares, criar, apagar), `inventories.rs`, `bank.rs` e nas sessões
(`combat`, `movement`, `zaap`, `shop`, `bank`, `jobs`, `login`). Hoje uma ação grava até três arquivos em instantes
diferentes; uma queda no meio deixa o estado pela metade.

## 2. Arquivo único e transação única

- Um arquivo (`--store FILE`, por padrão ao lado do arquivo de personagens, `estado.redb`) guarda todas as tabelas.
- **Cada ação do jogador vira exatamente uma transação de escrita.** Ou todas as tabelas mudam, ou nenhuma. Não há
  estado salvo pela metade, e a queda do processo entre duas gravações deixa o último estado confirmado.
- O servidor continua guardando o estado vivo em memória (como antes); a transação grava a fotografia dele. A
  leitura do banco acontece no início do servidor.
- Sem arquivo (testes de unidade, personagens dados como texto) nada é gravado, como hoje.

## 3. Tabelas

Chaves e valores do redb. Os valores são bytes no formato da seção 4.

| Tabela | Chave | Valor |
|---|---|---|
| `meta` | texto | bytes (`formato` = versão do esquema, 1) |
| `account` | nome da conta | senha, apelido |
| `character` | número do personagem (u64, da ordem de criação; o servidor continua a numerar de 1 e a puxar os números ao apagar, como antes) | conta, nome, classe, sexo, nível, três cores, lugar (opcional), experiência (opcional), kamas, vida (opcional), energia, ponto de salvamento (opcional) |
| `jobs` | número do personagem | lista de (ofício, experiência), na ordem em que o personagem os aprendeu |
| `item` | ordem na lista (u64, de 0; guarda a ordem das bolsas) | dono, número do objeto, modelo, quantidade, posição (opcional), efeitos. O dono é o nome do personagem, ou `@<conta>` para o banco da conta |
| `bank` | conta | kamas do banco (i64, sempre positivo; sem linha = zero) |
| `zaaps` | número do personagem | lista de mapas dos zaaps conhecidos, na ordem em que foram aprendidos |

O número do personagem segue o comportamento atual (a posição na lista): apagar um personagem renumera os seguintes, e a
gravação do mesmo ato reescreve `character`, `jobs`, `zaaps` já renumerados. Os itens ficam sob o **nome**, que não muda.

## 4. Formato dos valores (versionado)

Sem biblioteca de serialização: um escritor e um leitor de poucas linhas, em `crates/store/src/codec.rs`.

- Primeiro byte: **versão do registro** (hoje 1). Um leitor recusa uma versão que não conhece, com mensagem clara.
  Um campo novo vira versão 2; o leitor da versão 2 ainda lê a 1.
- Inteiros sem sinal e com sinal: little-endian de largura fixa (u8, u16, u32, u64, i32, i64).
- Texto: u32 com o tamanho em bytes, depois UTF-8.
- Opcional: um byte 0 (ausente) ou 1 (presente) seguido do valor.
- Lista: u32 com a quantidade, depois os elementos.
- Bytes que sobram depois do último campo são erro (registro corrompido).

Registros: `account` = senha, apelido. `character` = conta, nome, classe u16, sexo u8, nível u32, cores 3×i32, lugar
opt(u32 mapa, i32 casa), experiência opt(u64), kamas u64, vida opt(i64), energia i64, ponto de salvamento opt(u32, i32).
`jobs` = lista(u32 ofício, u64 experiência). `item` = dono texto, objeto u32, modelo u32, quantidade u32, posição opt(u8), efeitos texto.
`bank` = i64. `zaaps` = lista(u32).

## 5. O módulo

`crates/store` (crate `store`, depende só do `redb`; o `redb` 5.0.0 é a versão atual no crates.io). Não conhece os tipos do
jogo: oferece registros simples.

- `Store::open(caminho)` cria o arquivo e as tabelas se faltam; `Store::in_memory()` para testes.
- `Store::load()` lê tudo numa transação de leitura e devolve um `State` (contas, personagens, ofícios, itens, bancos,
  zaaps).
- `Store::save_players(&Players)` apaga e reescreve as tabelas de jogadores (`character`, `jobs`, `item`, `bank`, `zaaps`)
  **numa só transação**. As contas não são tocadas.
- `Store::put_accounts(&[Account])` grava contas (uma transação).
- Erros viram `String` com o caminho/ação, como o resto do projeto.

Por que reescrever as tabelas inteiras e não só a linha que mudou: o servidor já mantém o estado todo em memória e
já reescrevia o arquivo inteiro a cada ação; a fotografia numa transação mantém a atomicidade com a menor mudança de
comportamento. Gravar só as linhas alteradas é uma otimização possível, sem mudar o formato (pendência P1).

## 6. Mudança nos servidores

- `game_server::persist::save(world)` junta personagens, ofícios, bolsas, banco e zaaps conhecidos numa fotografia e
  chama `Store::save_players`. Todos os pontos de escrita das sessões passam a chamar só essa função (uma transação por
  ação, em vez de até três arquivos).
- Os zaaps conhecidos passam a ser lidos do banco no início e gravados a cada zaap aprendido (**persistem**).
- Login: as contas vêm do banco (`--store`); `Accounts::parse` continua para testes.
- Os arquivos de texto dos dados do jogo não mudam.
- Argumentos: `server --store ARQUIVO` (login e jogo no mesmo processo, um arquivo só) substitui `--accounts` e
  `--characters`; `game-server --store ARQUIVO` e `login-server --store ARQUIVO` idem. O redb trava o arquivo para um
  processo só: o login e o jogo **separados** não podem abrir o mesmo arquivo ao mesmo tempo (o login usa um arquivo só
  de contas, o jogo um de jogadores); `server` é o modo normal.
- A criação de um personagem grava só a linha nova, e a exclusão renumera `character`, `jobs` e `zaaps` na mesma
  transação (os zaaps conhecidos também são renumerados na memória, o que antes não acontecia).
- Os textos antigos nas especificações 21, 40, 41 e 46 (arquivos `characters.txt`, `inventarios.txt`, `banco.txt`,
  `--accounts`) descrevem o formato de importação; a gravação em uso é esta seção (pendência P5: atualizar esses textos).

## 7. Importação única dos textos antigos

`server --store ARQUIVO --import-text DIR` lê `DIR/accounts.txt`, `DIR/characters.txt` (obrigatórios) e
`DIR/inventarios.txt`, `DIR/banco.txt` (opcionais; faltando, listas vazias) e grava tudo no banco numa só transação
(`Store::import`); recusa um banco que já tem personagens (sem sobrescrever) e um texto com linha ruim (não grava nada).
Depois de importar, o comando termina sem servir. O texto antigo não é apagado. Os zaaps conhecidos não existiam em texto: começam vazios.

## 8. Testes

Armazenamento: ida e volta de cada registro; versão desconhecida recusada; bytes sobrando recusados; transação que falha
no meio não deixa nada (abortada); reabrir o arquivo devolve o mesmo estado. Servidor: os testes que liam o texto dos
personagens/inventários passam a ler o banco; zaaps conhecidos sobrevivem a reabrir o banco; importação do texto.

## 9. Pendências

- P1. Gravar só as linhas alteradas (hoje a fotografia inteira).
- P2. Número estável do personagem (hoje a posição, que muda ao apagar), exigiria mudar o protocolo de apagar.
- P3. Senhas das contas guardadas como o texto antigo as tinha (sem hash); troca de senha não existe.
- P5. Atualizar os textos das especificações 21, 40, 41 e 46 que ainda falam dos arquivos de texto.
- P6. O livro de ofícios do jogo não renumera ao apagar um personagem (comportamento que já existia nos arquivos); só os
  registros do banco acompanham a renumeração.
- P4. Cópia de segurança do arquivo e migração para a versão 2 do formato quando houver campos novos.
