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
| `friends` | conta | lista de contas amigas, na ordem em que entraram (spec 23 §4; sem linha = lista vazia) |
| `enemies` | conta | lista de contas inimigas, no mesmo formato (spec 23 §4) |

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
A versão 4 do registro do personagem acrescenta, no fim, o livro de missões: lista de (missão u32, etapa u32, lista de
objetivos feitos u32, concluída u8). Um registro sem esse fim (versão 3 ou anterior) lê livro vazio (spec 41 §26).
A versão 8 do registro do personagem acrescenta, no fim, o alinhamento: lado u8, honra u32, desonra u32, asas u8 (spec 41 §28); um registro mais antigo lê neutro, sem honra e sem asas.
`jobs` = lista(u32 ofício, u64 experiência). `item` = dono texto, objeto u32, modelo u32, quantidade u32, posição opt(u8), efeitos texto.
A versão 2 do registro do item acrescenta o poço da forjamagia (i32) depois dos efeitos; a versão 1 lê poço 0 (spec 48 §8).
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

## 10. Número permanente do personagem (P2, P6)

O jogo dá a cada personagem um número no momento da criação, tirado de um contador que só sobe; o número nunca é
reaproveitado e nunca muda, mesmo que outros personagens sejam apagados. É esse número que o cliente recebe na lista de
personagens e devolve ao escolher ou apagar. Esta seção **substitui** os trechos das seções 3, 6 e 9 que falavam em
renumerar ao apagar.

- A tabela `meta` ganha a chave `next_character` (u64): o próximo número a dar. Sobe junto, na mesma transação, de toda
  gravação que cria ou escreve uma linha de personagem (nunca desce). Ao abrir, o servidor usa o maior entre esse valor e
  (maior número existente + 1); assim o número de um personagem apagado, mesmo o último, não volta.
- `Characters::create` usa o contador; `Characters::parse` (texto) continua numerando pelas linhas e começa o contador
  depois da última.
- Apagar um personagem numa só transação: some a linha de `character`, a de `jobs`, a de `zaaps` e os objetos da bolsa
  dele (dono = nome do personagem; o jogo apaga os objetos do personagem junto). Nada é renumerado: nem personagens, nem
  ofícios, nem zaaps, nem objetos. O banco da conta não é tocado. Na memória, o livro de ofícios, os zaaps conhecidos, a
  bolsa e o lugar guardado do personagem apagado são esquecidos; os demais não se mexem (P6 resolvida).
- O nome de um personagem apagado pode ser usado de novo, e o novo personagem começa com a bolsa vazia (antes herdava
  objetos que ficavam órfãos).
- Arquivos já gravados continuam válidos (as chaves de `character` já eram números); o contador é calculado do maior
  número na primeira abertura.
- Testes: o número do personagem criado depois de apagar o último é novo; apagar o primeiro não muda o número dos outros
  (linha, ofícios, zaaps, lugar); os objetos do apagado somem e os dos outros ficam; o contador sobrevive a reabrir o
  arquivo.

## 11. Gravar só o que mudou (P1)

Cada ação continua sendo **uma** transação, mas ela agora só escreve as linhas que mudaram. Esta seção substitui o
parágrafo "Por que reescrever as tabelas inteiras" da seção 5.

- `Store::save_players` recebe a fotografia do servidor como antes, e dentro da transação compara com o que o banco já
  tem, tabela por tabela: linha igual (mesmos bytes) não é tocada; linha nova ou diferente é gravada; linha que sumiu da
  fotografia é apagada. As tabelas não são mais apagadas e recriadas.
- A comparação lê as tabelas na própria transação de escrita (o arquivo é de um processo só, então ninguém muda as linhas
  no meio). O custo de ler é pequeno perto de reescrever; o ganho é que as páginas do arquivo de outros personagens não
  são mexidas e a ação de um personagem não regrava a bolsa de ninguém.
- A resposta é um resumo `Changes` (linhas gravadas e apagadas por tabela) para os testes e para o servidor registrar.
- **Formato 2 da tabela `item`:** a chave passa a ser o **número do objeto** (único no mundo), e não a ordem na lista.
  Com a ordem como chave, tirar um objeto do meio deslocava e regravava todos os seguintes, de todos os donos. Ao ler, os
  objetos vêm em ordem crescente de número. A ordem dentro da bolsa, que antes era a da lista, passa a ser a do número;
  isso só difere quando um objeto de número menor entrou depois de um maior (troca, por exemplo). É pendência P7 se o jogo
  mostrar outra ordem.
- Migração: ao abrir um arquivo de formato 1, a tabela `item` é relida na ordem antiga e regravada com a chave nova, na
  mesma transação que troca `formato` para 2. Dois objetos com o mesmo número recusam a abertura (arquivo corrompido).
- Testes: gravar de novo a mesma fotografia não muda nenhuma linha; mudar os kamas de um personagem muda exatamente uma
  linha de `character` e nenhuma de `jobs`, `item`, `bank`, `zaaps`; tirar um objeto de um personagem não toca nos
  objetos do outro; uma linha que sumiu é apagada; migração do formato 1 para o 2 preserva os objetos; a ação de um
  personagem no servidor não mexe nas linhas do outro (resumo `Changes`).

## 12. Senhas guardadas com hash (P3)

**O que o login exige.** O cliente manda a senha cifrada com a chave da conexão (`#1` e pares de símbolos), e a chave é a
que o próprio servidor enviou. A cifra é reversível por quem tem a chave: o login decifra, obtém a senha em texto e
compara. Portanto o servidor **precisa da senha em claro por um instante, só na memória, durante a conferência**, mas
**não precisa guardá-la**: o que fica no arquivo pode ser só um hash. Não há restrição que obrigue a guardar a senha
legível. (A cifra do cliente não protege nada no fio; o login só escuta em 127.0.0.1.)

**Escolha.** Argon2id, pela caixa `argon2` (RustCrypto, Rust puro, sem código C), com os parâmetros padrão da caixa
(memória 19 MiB, 2 passadas, 1 faixa, os mínimos recomendados para senhas), sal aleatório de 16 bytes por senha. Motivos:
é o algoritmo recomendado hoje para guardar senhas, custa memória (encarece o ataque com placa gráfica), os parâmetros e o
sal ficam dentro da própria cadeia `$argon2id$v=19$m=...,t=...,p=...$sal$hash`, então dá para aumentar o custo no futuro
sem mudar o formato, e a conferência já é em tempo constante na caixa. Uma função rápida (SHA-256) foi descartada: deixa
adivinhar bilhões de senhas por segundo.

- A caixa `store` passa a depender também de `argon2` (a seção 5 dizia só `redb`).
- Módulo `store::password`: `hash(clear)` devolve a cadeia; `verify(clear, cadeia)` diz se confere (cadeia inválida
  vira "não confere", nunca pânico).
- Registro `account`: versão 2 (o campo de senha passa a se chamar `password_hash`). O leitor ainda entende a versão 1 (a
  senha em texto antiga), mas o servidor nunca a entrega ao login: ao abrir um arquivo de formato 2, a migração para o
  **formato 3** relê cada conta de versão 1, troca a senha pelo hash e regrava como versão 2, na mesma transação que
  muda o `formato`. Depois disso o arquivo não tem mais nenhuma senha legível.
- `Store::put_accounts` e `Store::import` recusam uma senha que não seja cadeia Argon2 (assim ninguém grava texto claro
  sem querer). Quem tem texto claro chama `store::password::hash` antes.
- Importação dos textos antigos (`--import-text`): o texto lido de `accounts.txt` é transformado em hash a caminho do
  banco. O arquivo de texto não é alterado (continua legível no disco; apagá-lo depois de importar é por conta de quem
  usa).
- Login: a conta lida do banco traz o hash; a conferência decifra a senha do cliente e chama `verify`. As contas lidas de
  texto (`Accounts::parse`, só para testes e para a importação) seguem comparando em claro; nunca vêm do banco.
- Aceleração: nos testes de desenvolvimento a caixa `argon2` é compilada com otimização (`[profile.dev.package.argon2]`),
  senão cada hash passaria de um segundo.
- Testes: ida e volta de `hash`/`verify`; duas senhas iguais geram cadeias diferentes (sal); senha errada, cadeia
  inválida e cadeia vazia não conferem; `put_accounts` recusa texto claro; migração do formato 2 hashifica as contas e o
  login com a senha antiga ainda entra; importação grava hash; fluxo de login com conta do banco.
- Pendências: P8. Troca de senha (não existe comando no jogo para isso). P9. Refazer o hash no login quando os parâmetros
  mudarem. P10. A conferência de uma conta que não existe não gasta o tempo de um hash, o que deixa um atacante local
  descobrir nomes de conta pelo tempo; irrelevante enquanto o login só escuta em 127.0.0.1.

## 13. Casamento, cercado, presentes e objetos comidos (T281, formato 11)

O formato do arquivo passa de 10 para 11 (arquivos mais antigos abrem: as tabelas novas nascem vazias). Quatro tabelas novas,
cada uma com versão própria de registro (1), escrita só das linhas que mudaram (`sync_numbers`/`sync_texts`) e lida em
`Store::load` para o `persist::load`:

| Tabela | Chave | Valor |
|---|---|---|
| `marriages` | número do personagem | o cônjuge; uma linha por casado, então um par ocupa duas (spec 41 §35). As respostas do casamento em andamento não são gravadas: reiniciar cancela a cerimônia. O fim do casamento (`Marriages::end`) grava a remoção das duas linhas |
| `paddock_states` | mapa do cercado | dono (opcional), guilda (opcional), preço pedido (opcional), objetos de criação (célula, modelo, quem pôs, durabilidade, máximo) (spec 52 §7.1). Cercado intocado não tem linha; a tabela do cercado (`cercados.txt`) é dado e as montarias postas ficam em `mounts` (versão 4) |
| `gifts` | conta | lista de (modelo, quantidade, perfeito) na ordem em que entraram; conta sem presente não tem linha (spec 41 §3c) |
| `eaten` | número guardado no efeito 969 do hospedeiro | modelo e efeitos do objeto comido pelo mimibiote (spec 48 §12b); o contador de números recomeça depois do maior número gravado |

Quem grava: `persist::save_marriages` (depois do casamento), `save_paddocks` (comprar, pôr à venda, tirar objeto; e o relógio
dos cercados, que gasta a durabilidade, por `save_paddocks_of`), `save_gifts` (depois de `AG`) e `save_eaten` (depois de
`AEi1` e `AEi0`). Testes: um de ida e volta por tabela no `store` (grava, repete sem escrever, muda, remove, registro
estragado recusado) e um de reinício por estado no servidor (`persist::testing::reload` lê o que o arquivo guardou).
Pendências: as da seção 14.

## 14. Apelido, pergunta secreta, canais, atalhos, opções de ofício, oficina pública e preço médio (T282, formato 12)

O formato passa de 11 para 12 (arquivos mais antigos abrem: as tabelas novas nascem vazias). O registro da conta passa à versão 3, que termina com a pergunta secreta (registros da versão 2 leem a pergunta vazia). Cinco tabelas novas, cada uma com versão própria de registro (1), escrita só das linhas que mudaram e lida em `Store::load`:

| Tabela | Chave | Valor |
|---|---|---|
| `channels` | número do personagem | os canais de chat ligados, na ordem em que foram ligados (`cC+`, `cC-`; spec 41 §4f); personagem que nunca mexeu fica com os canais de partida e sem linha |
| `shortcuts` | número do personagem | os lugares da barra: lugar, modelo e efeitos (`OrA`, `OrM`, `OrR`; spec 41 §33); barra vazia não tem linha |
| `job_options` | número do personagem | por número de ofício, opções (bits 1, 2 e 4) e lugares públicos (`JO`, spec 45 §15); ofício sem opção não entra |
| `workshops` | número do personagem | só a chave: a oficina pública está aberta (`EW+`/`EW-`) |
| `market_sales` | modelo do objeto | unidades vendidas e kamas pagos, de onde sai o preço médio de `EHP` (spec 41 §32) |

Login: `Accounts::attach(store)` liga o login à gravação. `Accounts::set_nickname` (resposta ao `AlEr`) grava o apelido da conta na hora (`Store::set_account_nickname`, uma transação que lê e reescreve o registro, sem mexer no hash) e `Accounts::set_question` grava a pergunta (`Store::set_account_question`); `from_store` lê as duas ao iniciar. O jogo não tem pacote que mude a pergunta, então só a API a escreve.

Jogo: `persist::save_channels`, `save_shortcuts`, `save_job_options`, `save_workshops` e `save_sales` escrevem depois da ação (`cC±`, `Or*`, `JO`, `EW±`, compra no mercado). Ao iniciar, `persist::load` entrega as linhas e `main` as aplica: `Chat::with_rows`, `Shortcuts::with_rows`, `Merchants::with_public`, `Markets::with_sale_rows` e, depois de `restore_jobs`, `JobBook::restore_options` (a opção volta ao ofício pelo número dele, não pelo lugar; ofício que o personagem não sabe mais é ignorado).

Conjuntos personalizados: o servidor não os guarda (o Retro 1.39 não tem pacote para eles; ficam no cliente, `CustomSet*`).

Testes: uma volta de ida e volta por tabela no `store` (grava, repete sem escrever, muda, remove, registro estragado recusado), apelido e pergunta no `store`, e um teste de reinício por estado: login (apelido por `AlEr` e pergunta, relidos por um login novo), canais (`cC-*`), atalhos (`OrA`, `OrM`, `OrR`), opções de ofício (`JO`), oficina pública (`EW+`/`EW-`) e preço médio (`EHB`).

Lista exata do que sobra de P1 a P4 e P6 (seção 9): P1, P2, P3 e P6 estão feitas (seções 10 a 12); sobram P4 (cópia de segurança do arquivo), P5 (atualizar os textos antigos das specs 21, 40, 41 e 46), P8 (troca de senha), P9 (novo hash quando os parâmetros mudarem) e P10 (tempo da conta que não existe).

## 15. Prismas e lados da conquista (T284, formato 13)

O formato passa de 12 para 13 (arquivos mais antigos abrem: as tabelas novas nascem vazias). Duas tabelas, cada uma com versão
própria de registro (1), escritas só das linhas que mudaram:

| Tabela | Chave | Valor |
|---|---|---|
| `prisms` | valor absoluto do número do prisma (os números são negativos, `-105`, `-108`, ...) | lado, nível, mapa, célula, honra de quem o pôs, subárea, área que tomou (-1 se a área já tinha lado) e o segundo do relógio em que foi posto |
| `conquest_sides` | número da subárea, ou da área com 1 na metade alta | o lado que a tem (0 ninguém); uma linha por subárea da tabela e por área já tocada, para o lado de partida do dump não voltar depois de um prisma cair |

Jogo: `persist::save_conquest` escreve as duas depois de pôr um prisma (e depois de tirá-lo). Ao iniciar, `main` lê `subareas.txt`
(spec 46 §32), cria a `Conquest` e aplica as linhas por cima (`Conquest::with_rows`: primeiro os lados, depois os prismas; prisma
de subárea que a tabela não conhece fica de fora). O estado do prisma (novo por uma hora, normal depois) sai do segundo gravado;
"em luta" não é gravado (a luta não sobrevive a um reinício).

Testes: ida e volta por tabela no `store` (grava, repete sem escrever, muda, remove, registro estragado recusado) e um teste de
reinício no servidor (`session/prism.rs`: o objeto põe o prisma, a gravação é relida e a `Conquest` volta igual).

## 16. Resposta secreta e pontos da conta (T294, formato 14)

O formato passa de 13 para 14 (arquivos mais antigos abrem). O registro da conta (`account`) passa à versão 4 e termina com a
resposta à pergunta secreta (texto) e os pontos da conta (número); a versão 3 lê-se com resposta vazia e zero ponto.

- A resposta é pedida ao apagar personagem de nível 20 ou mais (`AD<id>|<resposta>`, spec 41 §3); conta com resposta vazia recusa. Quem
  grava é `Store::set_account_answer` (a referência a tem na conta; aqui nenhum pacote a muda, ela vem do banco ou de `Accounts::set_answer`
  quando o login ganhar o comando).
- Os pontos são a moeda `-2` das lojas (`lojas.txt`, spec 41 §4t): `Characters::spend_points` lê e grava na mesma volta
  (`Store::account_secrets`, `Store::set_account_points`) e só tira quando há o bastante. Nenhum comando soma pontos ainda.
- Testes: ida e volta no `store` (resposta e pontos gravados, lidos sozinhos, conta que não existe) e, no jogo, apagar com a resposta
  certa, errada e sem resposta guardada, e a compra por pontos (cobra, recusa e não tira nada quando faltam).

## 17. Último aparecimento do bando (T297, formato 15)

O formato passa de 14 para 15 (arquivos mais antigos abrem). A hora (milissegundos desde 1970) do último aparecimento do bando fica na tabela `meta`, na chave `bandit_last` (um `i64`; ausente: nunca apareceu aqui). `Store::put_bandit_last` grava só se mudou; `State::bandit_last` lê. O servidor grava quando o bando aparece (`respawn_tick`) e, ao ligar, `Bandits::restore` fica com a hora mais tarde entre a do arquivo e a da tabela do catálogo, para a espera de 6 a 18 horas não ser sorteada de novo a cada reinício. Teste: `store` (gravar uma vez e ler) e `bandits.rs` (restaurar).
