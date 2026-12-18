# 51 — Comandos do jogador (chat) e comandos de administração (console)

Escopo: os comandos que o jogo aceita por texto. Há dois canais: o **chat do mapa**, onde uma linha que começa com
`.` é um comando de jogador, e o **console de administração**, a mensagem `BA<texto>` do cliente, que só responde a
personagens que têm um grupo de administração. Este arquivo cresce por voltas; cada volta tem a sua seção.

## 1. O acesso: grupos, não níveis numéricos

O jogo **não tem nível de GM na conta**. O acesso é um **grupo de administração**, guardado **no personagem** (número
inteiro; `-1` = nenhum grupo). Cada grupo tem: número, nome, um marcador "é de jogador" e o conjunto de comandos que
pode usar (ou "todos"). Os grupos que o jogo traz:

| Grupo | Nome | Comandos |
|---|---|---|
| 1 | Fondateur | todos |
| 2 | Administrateur | todos |
| 3 | Community Manager | lista fixa (ver `commands.rs`, tabela `COMMUNITY_MANAGER`) |

Os dois marcadores "é de jogador" são falsos nos três grupos. Não existem outros grupos; um número desconhecido é
"sem grupo" para efeito de acesso.

Nota de projeto: a tarefa pedia "campo de nível GM na conta". O jogo não faz isso, então o campo foi para o
**personagem** (`group`), e o formato do banco subiu de 3 para **4** (o 3 já era o das senhas com hash). O registro do
personagem passou da versão 1 para a 2 (campo `group` no fim); um registro v1 lê-se com grupo `-1`. A migração do
formato 3 para o 4 só regrava o número do formato; nenhum dado se perde. Para criar o primeiro administrador sem
console, a linha de texto do personagem aceita o sufixo `:g<número>` (antes do `:j…` dos ofícios, ou depois).

## 2. O console (`BA<texto>`)

- A mensagem é cortada em palavras por espaço; a primeira é o comando.
- Quem não tem grupo que o conheça: o jogo **desconecta** o jogador (sem grupo). Nós seguimos: sem grupo, a sessão fecha.
- Se o grupo não tem o comando: resposta `Commande invalide !` (aviso normal).
- A comparação com a lista de um grupo restrito é **exata, com maiúsculas**; um grupo "todos" aceita qualquer nome, e
  um nome que ninguém implementa não responde nada. Os comandos implementados comparam sem diferenciar maiúsculas.
- Erro interno durante o comando: o jogador recebe `Error: <causa>` como aviso normal.
- Todo texto de saída vai em `BAT<tipo>|12||<texto>` (a versão do cliente é maior que 1.35.0): tipo 0 normal, 1 erro,
  2 sucesso.
- Cada linha de console de um personagem com grupo é registrada no log do servidor (conta, personagem, linha).

### Volta 1 — comandos portados

| Comando | Efeito |
|---|---|
| `HELP [parte]` | sem argumento: o nome do grupo e todos os comandos do grupo, com argumentos e descrição; com argumento: só os comandos cujo nome contém o texto (maiúsculo) |
| `TP <mapa> <casa> [nome]` | teleporta; mapa que não existe → "MapID invalide."; casa fora do mapa → "cellID invalide." (aqui a volta 1 só teleporta o próprio personagem; o alvo nomeado fica para a volta 2) |
| `GON`/`GONAME`/`JOIN <nome>` | vai até o personagem (mesmo mapa e casa dele); nome que não existe → "Le personnage de destination n'existe pas." |
| `INFOS` | tempo ligado em d/h/m/s e jogadores conectados |
| `SAVE` | grava o estado e responde que a gravação foi lançada |

A tabela `COMMANDS` de `commands.rs` traz só os comandos que já têm código (nome e argumentos como no jogo; a descrição
é nossa); `HELP` lista os do grupo que estão nela. Os nomes que o grupo 3 lista e que ainda não têm código respondem
nada. A lista do grupo 3 **não contém `HELP`** (nem `LEVEL`, `KAMAS`, `ITEM`, `SETGROUPE`…): para ele `HELP` é
"comando inválido", como no jogo.

Alvo em outra conexão: cada conexão é uma sessão própria, então `TP … <nome>` e `GON … <nome>` deixam uma **ordem**
na presença (`Teleport`, `Kick`); a conexão do alvo a cumpre no próximo tick (até ~1 s) e responde ao alvo como a um
mudança de mapa. Alvo em luta: recusado. Alvo que não está no jogo: o jogo mexe no personagem fora de linha; aqui
recusa (pendência).

## 3. Comandos de jogador (chat do mapa, canal `*`)

- Uma linha que começa com `.` é comando e **não** chega ao mapa; o servidor responde `BN` ao fim. O `|` é removido
  da linha antes de tudo.
- O nome casa por **prefixo sem diferenciar maiúsculas**, e a linha precisa ser **mais longa** que `.` + nome
  (`.help` casa; `.infosxyz` também casa com `infos`). A ordem de teste é fixa (abaixo).
- Um comando desconhecido responde o texto de ajuda.
- Resposta ao jogador: `cs<font color='#B9121B'>texto</font>`.

Ordem de teste: help, all, noall, staff/admin, deblo, infos, master/maitre/maître/maestro, pass, interval,
start/astrub, walkfast, vip, savepos, transfert, banque, groupe, event, auction.

### Volta 1 — portados

| Comando | Efeito |
|---|---|
| `.help` | o texto de ajuda |
| `.infos` | tempo ligado e jogadores em linha |
| `.staff` / `.admin` | lista os personagens conectados com grupo (nome do grupo e nome), exceto os invisíveis; sem nenhum, aviso próprio |
| `.deblo` | se a casa onde o personagem está **não** anda: vai a uma casa livre aleatória do mesmo mapa; se anda: "Você não está bloqueado." Não age em luta |
| `.savepos` | volta ao ponto de salvamento (não age em luta) |
| `.start` / `.astrub` | vai ao mapa 952, casa 250 (não age em luta) |

## 4. Pendências (volta 1)

- Os textos de saída são nossos (o jogo os tem em arquivos de tradução de um servidor específico); só o efeito vale.
- `INFOS` do console no jogo também lista memória e threads da máquina virtual: não se aplica.
- Fora desta volta, dos comandos de jogador: `.all`/`.noall` (canal geral entre servidores), `.master`/`.pass`/
  `.interval` (mulas de grupo), `.transfert`, `.banque` (exige assinatura), `.groupe`, `.event`, `.auction`, `.vip`,
  `.walkfast`.
- Estado de prisão e `cantTP` do jogo (impedem `.start` etc.) ainda não existem aqui.
- A invisibilidade (`INV`) ainda não existe: `.staff` lista todos os conectados com grupo.
- `.deblo`: o jogo exclui da escolha também as casas com objeto, curral e casas de fim de movimento, e as de grupos de
  monstros e de jogadores; aqui só as casas que não andam e as de NPC são excluídas.
- `TP` para alvo fora de linha, e o alvo que só entra no jogo depois do teleporte (ainda sem `GI`): sem tratamento.
- Os comandos do console não têm limite de ritmo; o jogo também não tem.

## 5. Volta 2 — comandos portados

Alvo de um comando: o jogo procura o personagem **em linha** pelo nome; onde o texto diz "ou o próprio" é porque o jogo
cai no próprio personagem quando o nome não existe (e não responde erro).

| Comando | Efeito |
|---|---|
| `KICK <nome> [motivo]` | sem nome: erro "informe o nome"; nome que não está em linha: erro; senão o alvo recebe `M018\|<quem expulsou>;` (com `<br>motivo` quando há motivo) e a conexão fecha; sucesso para quem expulsou |
| `KAMAS <qtd> [nome]` | soma (ou tira, se negativa) kamas do alvo ou do próprio; valor que não é número: "valor incorreto"; zero: "valor inútil"; o resultado fica entre 0 e 1.000.000.000; o alvo recebe a ficha |
| `LEVEL <nível> [nome]` | alvo ou o próprio; nível menor que 1 vale 1, maior que o máximo (200) vale o máximo; **só sobe**: se o nível atual é menor, o personagem vai ao nível pedido com a experiência mínima dele e vida cheia, e o alvo recebe `AN<nível>` e a ficha; sucesso (tipo 2) mesmo quando nada mudou; texto que não é número: "nível inválido" |
| `ITEM <modelo> [qtd] [jp]` | cria o objeto na bolsa de quem digita; modelo 0 ou que não existe: "o modelo N não existe"; quantidade menor que 1 vale 1; responde "criação do item N concluída"; manda o objeto, a ficha e os pods |
| `NGO <nome> [destino]` | leva o alvo até o destino (ou até quem digita); alvo fora de linha: erro; alvo em luta: erro; destino fora de linha: erro |
| `DEBUG <nome>` | leva o alvo ao ponto de salvamento; sem nome não faz nada; alvo em luta: erro |
| `SETGROUPE <grupo> [nome]` | -1 tira o grupo; um número sem grupo lista os grupos ("-> id - nome"); sem nome: erro "nenhum jogador"; alvo que não está em linha: nada; senão grava o grupo e o alvo recebe `BAIO` (com grupo) ou `BAIC` (sem) |
| `ANAME <texto>` | manda a todos em linha uma mensagem `Im116` com o nome e o grupo de quem escreveu; o texto perde `<` e `>` quando uma tag não fecha |

Pendências da volta 2:
- `ITEM`: o jogo sorteia os atributos do objeto (ou usa o máximo com `MAX`) e aceita um quinto argumento que liga o
  objeto ao jogador citado; o servidor ainda não sorteia atributos de objeto (a loja também dá o objeto sem atributos),
  então `jp` e o quinto argumento são lidos e ignorados. Objetos de criação sem texto-modelo e certificados de
  montaria (o jogo trata cada um à parte) não foram portados.
- `LEVEL`: o jogo também dá 5 pontos de capital, 1 ponto de feitiço e os feitiços do nível; o servidor ainda não guarda
  esses pontos. Sem tabela de experiência o nível sobe mas a experiência fica sem valor próprio.
- `KAMAS` e `LEVEL` com nome que não está em linha caem no próprio personagem, como o jogo.
- `SETGROUPE`: o jogo só procura personagens em linha; também aqui.

## 6. Volta 3 — comandos portados

| Comando | Efeito |
|---|---|
| `STARTFIGHT` | fora de luta: "você precisa estar em uma luta"; em luta: força o início da luta de quem digita (todos os da luta passam a prontos; o início é o mesmo do último pronto) e responde que a luta começou |
| `INCARNAM` | teleporta quem digita ao mapa 10292, casa 284 |
| `ASTRUB` | teleporta quem digita ao mapa 7411, casa 311 (o `.start` do jogador vai a outro lugar: mapa 952, casa 250; são dois destinos do jogo) |
| `A <texto>` | manda a todos em linha `Im116` com o prefixo `<b>Server</b>`; sem texto: erro |
| `ENERGIE <n> <nome>` | os dois argumentos são obrigatórios (sem eles o jogo não responde); alvo que não está em linha: nada; soma `n` à energia do alvo, no máximo 10000; o alvo recebe a ficha |
| `LIFE <pct> [nome]` | porcentagem de 0 a 100 da vida máxima; o alvo cai no próprio personagem quando o nome não existe; número ruim: "valor incorreto"; o alvo recebe a ficha |

Pendências da volta 3:
- **`SPAWN`** (grupo de monstros na casa de quem digita, no formato `monstro,graumin,graumax;…`, grau sorteado entre os
  que cabem no intervalo, grupo que não é fixo): não portado. Exige grupos criados em tempo de execução; hoje os
  grupos de um mapa vêm da tabela e cada um é achado por número de ordem (`Monsters::group(mapa, k, …)`), e a
  presença, o encontro e a luta partem desse número. Um registro de grupos criados em execução toca `monsters.rs`,
  `combat.rs` e a presença (e o trabalho das masmorras). Fica para uma rodada própria.
- `STARTFIGHT` quando a luta já começou: o jogo chama o início de novo e responde o mesmo texto; aqui nada muda e a
  resposta é a mesma.
- `ENERGIE`: o jogo aceita soma negativa (energia abaixo de zero). O servidor usa -1 como "morto"; uma soma abaixo de
  zero, ou um alvo morto, não muda nada (pendência).
- Dos comandos do catálogo do jogo ainda sem código: `WHO`/`WHOALL` (precisam de nome de classe e IP), `MUTE`/`JAIL`/
  `BAN…` (estado de conta ainda não existe), `RES` (fantasma e estátua da fênix existem, mas o jogo mexe em estados
  que ainda não guardamos), `KICKALL`, `SHUTDOWN`/`EXIT`/`ETATSERVER`, `MORPH`/`SIZE`, `ADDNPC`/`DELNPC`, os de
  armadilha (`…TRIGGER`), os de mapa de luta (`…FIGHTPOS`, `…SF`), os de missão, de ofício, de guilda, de monstros
  de sub-área e os de pacote bruto (`SEND…`).

## 7. Lote 1 de moderação e consulta (18/12)

Código em `session/console_admin.rs`; estado em `moderation.rs` (na `Presence`); respostas ao jogador em português em
`retro_game::texts` (`admin_*`). Um teste por comando.

| Comando | Efeito |
|---|---|
| `WHO`, `WHOALL`, `WHOFIGHT` | lista (30 primeiros, todos, só os em luta): nome, número, classe, sexo, nível, mapa e "Luta"; `WHO` conta os que passam do limite; sem ninguém em luta o texto diz isso |
| `WHOIS <nome>` | os personagens da conta do alvo, com o grupo e "banido" (o jogo agrupa por IP; aqui não há IP) |
| `MAPINFO` | jogadores e NPCs do mapa de quem digita |
| `ETATSERVER <n>` | guarda o estado do servidor (1 sem número) |
| `SHOWITEM`, `SHOWBANK <nome>` | objetos (número, modelo, quantidade) e kamas do personagem ou do banco da conta |
| `JAIL <nome>`, `UNJAIL <nome>` | prisão: mapa 666, uma de quatro células sorteada; grupo de administração não se prende; alvo em luta ou fora de linha: erro; `UNJAIL` leva ao ponto de salvamento só quem está no mapa da prisão |
| `BAN <nome> [dias]`, `BANACCOUNT <conta>`, `BANBYID <n>`, `UNBAN <nome>` | banem ou liberam a conta (sem dias, para sempre); quem está em linha recebe a expulsão (em luta, só o aviso `Im1201`); uma conta banida não escolhe mais personagem. Só memória: a recusa no login e a gravação são da S1 |
| `KICKALL` | expulsa (`M04`) todos os que não têm grupo |
| `RES [nome]` | morto por energia volta com 1000; os outros ficam com a vida cheia; em luta: erro |
| `SHUTDOWN <1\|0> [min]`, `EXIT` | agenda (30 min sem número) ou cancela o reinício; com 15 min ou menos bloqueia as lutas; avisa todos (`Im115`); ao fim da contagem, ou com `EXIT`, o relógio do servidor grava e sai (`net::restart_tick`). O jogo, ao cancelar, deixa as lutas bloqueadas; aqui elas se liberam |
| `FREEZE`, `NOAGRO`, `BLOCKFIGHT`, `BLOCKMAP`, `BLOCKTRADE`, `SETMAX`, `WALKFAST`, `MPTOTP` | guardam o marcador ou o bloqueio e respondem; **o jogo ainda não os lê** (andar, agressão, luta, mapa, troca e limite de jogadores) |
| `SPELLPOINT`, `CAPITAL <n> [nome]` | somam (ou tiram, até zero) pontos; o alvo recebe a ficha |
| `DELINVENTORY <nome>` | apaga todos os objetos (`OR` de cada um e a ficha) |
| `SEND`, `SENDTO`, `SENDTOMAP` | pacote bruto para si, para um jogador, para o mapa |
| `SHOWRIGHTGROUPE <grupo> [parte]` | comandos do catálogo que o grupo tem |
| `JOBLEFT` | solta a oficina que espera |

Pendências: comandos de IP (`BANIP`, `BANBYIP`, `UNBANIP`, `MUTEIP`, `UNMUTEIP`; o servidor de jogo não guarda o IP), `KICKFIGHT`,
`RENAMEPERSO` (o nome é a chave dos objetos), `SPAWN` (§6), `XPJOB`, `LJOB` e os demais do lote 2.

## 8. Lote 2 de administração (18/12)

Código em `session/console_lot2.rs`; respostas em português em `retro_game::texts` (`admin_*`). Um teste por comando.

| Comando | Efeito |
|---|---|
| `SHOWPOINTS [nome]` | "<nome> possui N ponto(s) de loja"; N são os pontos da conta do personagem no armazém (0 sem armazém ou sem a conta, T305) |
| `SHOWSTORE <nome>` | os objetos da banca do personagem (número, modelo, quantidade), entre duas linhas de `=` |
| `ONLINE [nome]` | grava e manda o jogador embora (`M04`) para ele entrar de novo com o estado lido; sobre si mesmo só grava e responde |
| `XPJOB <ofício> <xp> [nome]` | soma experiência a um ofício que o alvo conhece; valor que não é número, ofício -1 ou experiência negativa: "valores inválidos"; ofício que o alvo não tem: erro; o alvo recebe `JX` (e `JN` se subiu de nível) |
| `LJOB <ofício> [nome]` | o alvo aprende o ofício no nível 1 (`JS`, `JX`, `JO`); número que não é ofício: "valor inválido" |
| `DELJOB <ofício> [nome]` | o alvo esquece o ofício; número menor que 1 ou ofício que o alvo não tem: nada; nome que não está em linha: erro |
| `RENAMEGUILDE <antigo> <novo>` | renomeia a guilda (sem distinguir maiúsculas no antigo); guilda que não existe ou nome já usado: erro; grava as guildas |
| `RENAMEPERSO <antigo> <novo>` | renomeia o personagem (qualquer um da lista, não só os em linha); os objetos e a banca vão junto; nome já usado: erro; o jogo não confere as letras do nome novo, nem aqui |
| `LISTEXTRA` | "não existe nenhum monstro extra" (o servidor não tem monstros extras) |
| `LISTTYPE <tipo>` | os números dos modelos de objeto daquele tipo, em ordem |
| `ITEMSET <panóplia> [MAX]` | um objeto de cada peça da panóplia na bolsa de quem digita; panóplia 0 ou desconhecida: erro |
| `RESET [nome]`, `RESETALL` | zera os pontos comprados (base e vitalidade) e devolve ao capital 5 pontos por nível depois do primeiro; `RESETALL` vale para todos os personagens do servidor |
| `LOG` | liga e desliga o registro do console (só o marcador) |

### Banimento gravado

O banimento (`BAN`, `BANACCOUNT`, `BANBYID`, `UNBAN`) agora vai ao banco (`store`, tabela `bans`: conta e segundo em
que acaba, ou sem fim), em cada mudança, e o servidor o relê ao ligar. A recusa ao escolher personagem (`AS`) já
existia (§7) e passa a valer depois de um reinício.

Pendências do lote 2:
- `SPAWN` (§6), os de IP (`BANIP`, `BANBYIP`, `UNBANIP`, `MUTEIP`, `UNMUTEIP`: o servidor de jogo não guarda o IP).
- `KICKFIGHT`, `ENDFIGHT`, `ENDFIGHTNULL`, `ENDFIGHTALL`, `CLEANFIGHT`: mexem no motor de luta, que outra frente está
  tocando.
- `MORPH`, `SIZE`, `DEMORPHALL`, `FULLMORPH`, `UNFULLMORPH` (o personagem não tem aparência trocável), `TITRE`, `INV`,
  `EMOTE`, `LSPELL`, `UNLSPELL`, `GETCASES`, `RETURNTP`, `SAVETHAT`, `APPLYTHAT`.
- Armadilhas (`ADDTRIGGER`...), mapa (`ERASEMAP`, `RMOBS`, `MOVEMOB`, `ADDNPC`, `DELNPC`...), monstros de sub-área,
  `SF`, `FIGHTPOS`, guilda criada por comando, presentes, `RELOAD`, `UTILITY`.
- `RENAMEPERSO`: quem está em linha vê o nome antigo até entrar de novo; o nome é chave dos objetos e da banca (feito)
  e de nada mais que o servidor guarde por nome (a conferir quando o nome deixar de ser chave).

## 9. Lote 2 de comandos de jogador (18/12)

| Comando | Efeito |
|---|---|
| `.all <texto>` | uma linha no canal geral (`Im116`, com a hora, "Geral" e o nome), para todos em linha que não desligaram o canal, quem fala incluído; `;` vira `:` e `~`, `<` e `>` somem; quem não tem grupo espera 10 s entre duas linhas ("espere mais N segundo(s)"); preso (mapa 666) não fala; o canal desligado responde "seu canal geral está desativado". Sem o envio a outros servidores (o servidor é um só) |
| `.noall` | liga e desliga o canal geral só para quem digitou |
| `.walkfast` | liga e desliga a marcha instantânea (o mesmo marcador do console, sem checar grupo; o jogo ainda não o lê) |
| `.vip` | mostra o texto do bônus VIP |
| `.banque` | abre o banco da conta de qualquer lugar (o jogo exige assinatura; aqui toda conta tem); sem efeito em luta, preso, ou com banco, loja ou oficina abertos |
| `.transfert [bank]` | com o banco aberto, passa para o banco todo objeto solto da bolsa (fora os modelos 491, 493 a 496); `bank` traz de volta só os objetos sem efeitos; responde "N objeto(s) transferido(s)" e mostra o banco de novo; sem o banco aberto: aviso |
| `.master`, `.pass`, `.interval` | só as recusas do jogo: sem grupo ("você não está em nenhum grupo"), sem ser o líder, sem mestre; o modo mestre (seguidores, passar a vez, intervalo) não existe, então o grupo nunca tem mestre |

Pendências: `.groupe` (grupo com os outros personagens da mesma conexão), `.event`, `.auction`; o modo mestre inteiro;
`.transfert` sem a exclusão dos tipos de objeto do jogo (poção, documento, missão e outros) e sem a variante do mestre
(recolher os objetos dos seguidores); `.banque` sem a assinatura.

`LISTMAP` (T283): lista os mapas que estão na mesma posição do mundo que o mapa de quem digita, `número | ` para cada um, pela tabela de
posição do importador (spec 46 §31); sem posição para o mapa, uma linha avisando.

## 10. Lote 3 de administração e o grupo (18/12, T292)

Código: `session/console_lot3.rs` (comandos), `edits.rs` (ajustes dos comandos, só na memória: o servidor ao reiniciar volta
às tabelas), `parties.rs` e `session/party.rs` (grupo). Textos em `retro_game::texts` (bloco "Console, lote 3").

**Pacotes do grupo (S12b).** `PF+<id>` / `PF-<id>`: seguir (bússola `IC` na célula do seguido, resposta `PF+<id>`; o seguido
recebe `Info` 052 com o nome de quem o segue); `PF-` desfaz (bússola apagada, `PF-`, o seguido recebe `Info` 053). `PG+<id>` /
`PG-<id>`: o mesmo para todo o grupo (`Info` 0178). `PW`: lista `x;y;mapa;2;id;nome` de cada membro. Sair do grupo desfaz o
seguir. A ficha ao vivo `PM~` vai a todo o grupo quando a vida, o nível ou a posição do membro mudam (comando `LIFE`, ficha
refeita, fim de luta).

**Endereço (IP).** Cada conexão guarda o endereço do par (`Presence::set_ip`). O servidor recusa conexão de endereço banido
(tabela de bans, linha `ip:<endereço>`).

| Comando | Efeito |
|---|---|
| `KICKFIGHT <nome>` | tira o personagem da luta (os outros veem a saída; ele volta ao mapa); luta sem um dos lados termina |
| `ENDFIGHT <0\|1\|2> [nome]` | encerra a luta do personagem (ou de quem digita): 0 sem vencedor, 1 time vermelho vence, 2 time azul |
| `ENDFIGHTNULL [nome]` | o mesmo com tipo 0 |
| `ENDFIGHTALL` | encerra as lutas ainda não começadas (time vermelho vence) |
| `CLEANFIGHT` | desfaz as lutas do mapa de quem digita, sem vencedor |
| `SPAWN <monstro,min,max;...>` | grupo de monstros na célula de quem digita (grau entre min e max) |
| `RMOBS` | apaga os grupos postos à mão e traz de volta os que sumiram do mapa |
| `MOVEMOB` | um grupo do mapa dá um passo para uma célula livre ao lado |
| `ADDMOBSUBAREA <grupo>` / `GSMOBSUBAREA <4 números>` | põe o grupo nos mapas da sub-área do mapa / guarda os limites da sub-área (só guarda) |
| `FINDEXTRAMONSTER` | lista os mapas dos monstros extras |
| `MORPH <figura> [nome]` | troca a figura (-1 devolve a própria); `FULLMORPH <figura>` o faz em quem digita; `UNFULLMORPH [nome]` e `DEMORPHALL` devolvem |
| `SIZE <percentual> [nome]`, `INV` | tamanho; `INV` liga e desliga o tamanho 0 (invisível) |
| `TITRE <título> [nome]` | título mostrado ao lado da classe |
| `EMOTE <n> [nome]` | dá o emoticon n (a lista é enviada de novo) |
| `LSPELL <feitiço> [nome]` | o personagem aprende o feitiço no nível 1 |
| `PETSRES <objeto>` | ressuscita o mascote do objeto (vida 1) |
| `SHOWMOUNT <nome>` | lista o que a montaria carrega (aqui a montaria não carrega objetos: só o cabeçalho; a referência lista os objetos do inventário da montaria, que não existe aqui, T305) |
| `ERASEMAP`, `ERASEALLMAP` | apagam os objetos do chão do mapa / de todos os mapas |
| `ADDTRIGGER <mapa>,<célula>`, `DELTRIGGER <célula>` | gatilho de passo que leva a outro lugar / apaga os gatilhos da célula |
| `SAVETHAT` (`STRIGGER`), `APPLYTHAT`, `APTRIGGER` | guarda o lugar; gatilho daqui para o lugar guardado; do lugar guardado para cá |
| `RETURNTP` | devolve quem foi levado por mensagem privada (`MPTOTP`) ao lugar de onde saiu |
| `ADDNPC <modelo>`, `DELNPC <número>` | põe um NPC (cópia do modelo da tabela) na célula de quem digita / tira o NPC do mapa |
| `ADDNPCITEM <npc> <objeto>`, `DELNPCITEM <npc> <objeto>` | põe e tira um objeto da loja do NPC (preço da tabela de objetos) |
| `SHOWFIGHTPOS`, `ADDFIGHTPOS <time> [célula]`, `DELFIGHTPOS <time> [célula]`, `DELALLFIGHTPOS` | células de posicionamento do mapa (valem na luta seguinte) |
| `ADDSF`, `RSF`, `MSF <de> <para>`, `SF <n>`, `ISSF <n>`, `SHOWSF`, `HAVESF` | esquemas de posicionamento: criar do mapa, apagar o do mapa, trocar um por outro, dar ao mapa, ver se cabe, listar, ver o do mapa |
| `DALLSFBUG`, `APPLYALEASF` | tira as células ruins dos mapas com monstros / dá esquema que cabe aos mapas sem células |
| `GETCASES` (`B1`), `A1`, `C1` | captura as células por onde quem digita anda (liga e desliga); célula das montarias do cercado; células de objeto do cercado |
| `FLOOD <nome> <n>` | só confere as palavras e recusa (o servidor nunca abre páginas no computador do jogador); a referência não tem esse comando, então não há comportamento a portar (T305) |
| `MUTEIP <nome> <min>`, `UNMUTEIP <nome>` | silencia / libera todas as contas que jogam do endereço do personagem |
| `BANIP <nome>`, `BANBYIP <ip>`, `UNBANIP <nome ou ip>` | bane o endereço (e as contas em linha dele) / bane o endereço dado / retira o ban |

`MPTOTP`: uma mensagem privada para quem o ligou leva essa pessoa ao lugar do remetente (fora de luta); o lugar de origem
fica guardado para o `RETURNTP`. Os ajustes de posicionamento, NPC, loja, grupos postos e gatilhos valem enquanto o servidor
roda.

Pendências do lote 3: resolvidas no lote 4 (§11), menos `GSMOBSUBAREA` e `ADDMOBSUBAREA`, que só guardam os números (o
sorteio de grupos não os lê), e as células de cercado de `A1` e `C1`, que ainda não entram no cercado real.

## 11. Lote 4 (T296, 18/12/2026): os últimos comandos e os efeitos reais

Com este lote o catálogo fecha em 158 de 158 comandos (módulo `session/console_lot4.rs`; um teste por comando).

Administrador:

| Comando | O que faz |
|---|---|
| `GETAREA` | mostra a sub-área do mapa de quem digita, a área (tabela de subáreas) e a superárea (posições do arquivo de língua); o que o dado não traz fica em -1 (T305) |
| `ITEMTYPE <tipos>` | lista os modelos de equipamento dos tipos dados, nível de 2 a 50, sem os tipos 23 e 18 |
| `LINEM <monstro>,<nível>` | monta a linha de grupo `\|monstro,nível\|` |

Jogador:

| Comando | O que faz |
|---|---|
| `.groupe` | junta num grupo os personagens em jogo do mesmo endereço de quem digita (`Parties::join`, sem convite) |
| `.event` | entra no evento aberto (`Events`: aberto, cheio, mesma rede, já começou); o evento em si não tem jogos ainda (a referência tem dois e lê a tabela de um banco que o pacote não traz; fica marcado, T305) |
| `.auction [mostrar\|preço]` | fila de venda do leiloeiro: até 3 por vendedor, preço de 10 a 1.000.000; a troca com o leiloeiro não está feita, o "aberto" é marcado por código |
| `.master [nome]` | liga e desliga o modo mestre, ou passa a chefia a outro do grupo; avisa o grupo |
| `.pass` | liga e desliga, para o seguidor, a opção de passar a vez |
| `.interval <s>` | intervalo do seguidor, de 1 a 29 segundos (outros valores são recusados) |

Modo mestre: quem tem o modo ligado leva os seguidores do grupo ao mesmo mapa e célula a cada troca de mapa
(`Order::Teleport`). Quando o mestre entra numa luta que já existe (`GA903`), cada seguidor que está no mesmo mapa e fora de luta recebe `Order::JoinFight` e entra na mesma luta depois dos segundos do seu `.interval` (T305). A saída do grupo, ou a mudança de chefe, apaga o mestre e as opções de quem sai. Substituto: `.pass` só guarda a opção.

Efeitos reais (antes só guardavam o sinal), cada um com um teste:

| Sinal | Efeito |
|---|---|
| `FREEZE` | o personagem não anda fora de luta |
| `NOAGRO` | o caminho não para em grupo de monstro que agride |
| `BLOCKFIGHT` | sem encontro de monstros, sem entrar em luta, sem duelo (calado) |
| `BLOCKMAP` | sem pegar objeto do chão |
| `BLOCKTRADE` | sem troca, sem banco (recusa `E`) |
| `SETMAX <n>` | a escolha de personagem é recusada quando já há n jogando, salvo quem tem grupo |
| `WALKFAST` | o passo termina na hora (os outros ainda veem a animação) |
