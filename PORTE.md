# PORTE — o que falta para o Dofus Retro 1.39.8 jogável em Rust

Inventário do porte, em ordem proposta. Cada item tem **critério de pronto** (o teste que fecha o item) e **estado**.
Regra de método: ver `README.md` (duas salas). Fonte do inventário: dossiês do cliente (03) e do servidor (02 e 02b),
que ficam fora deste repositório.

Estados: **feito** (com teste), **parcial**, **a fazer**.

## Migração para inglês (19/11/2026)

Regra do autor: código (crates, módulos, arquivos, tipos, funções, campos, variáveis, constantes, features, testes,
opções de linha de comando, comentários e mensagens de commit) em inglês; texto de jogador em português do Brasil num
lugar só (`retro_game::texts`; o conversor tem `converter::texts`); documentos em português. Glossário:
`ESPECIFICACOES/00-glossario.md`. Feita como mudança mecânica (mesmos 88 testes, mesmos casos).

| # | Item | Critério de pronto | Estado |
|---|---|---|---|
| M1 | Código em inglês, textos de jogador em `texts` | fmt, clippy `-D warnings` (com e sem `window,sound`), os 88 testes | **feito** |
| M2 | Chaves do pacote de dados em inglês (mudar junto com os conversores) | formatos `folha-2`, `sons-1`, `efeito-1`, `leiaute-1`, `documento-1`, `pacote-1` e as chaves dos arquivos com nomes em inglês, conversores Python da ferramentas externas e leitores Rust mudados no mesmo dia, pacote regenerado no Mac | a fazer (hoje os tipos Rust estão em inglês e leem as chaves em português) |
| M3 | Roteiro `gerar_pacote_de_dados.sh` (ferramentas externas) com os nomes novos | chama `target/release/retro-converter` e `cargo build --release -p converter` | a fazer pelo autor (o conversor ainda aceita os subcomandos antigos; o caminho do binário mudou) |

## Interface pelo pacote (19/11/2026, tarde)

Critério do autor: com o pacote real a tela sai igual à do original; a reserva própria só serve para testes sem pacote.

| O que | Funciona (testado aqui, pacote sintético) | Igual ao original (a conferir pelo autor com o pacote real) |
|---|---|---|
| Desenho de molde (peças paradas, compostos, componentes da biblioteca, cor, escala, peles, ícones, estilos) | sim (`template`, testes `pack_ui`) | a conferir; diferenças conhecidas: fonte embutida, sem cantos arredondados/degradês, sem giro/inclinação |
| Telas de entrada (6 moldes) | sim | a conferir (`tela-entrada.png`, `tela-personagens.png`) |
| Barra de jogo (`UI_Banner`) e linha do tempo | sim | a conferir (`mapa-<n>.png`, `luta-<n>-*.png`); entradas da linha do tempo em posição inventada |
| Efeitos de feitiço na cena | sim (orientado, linha do tempo e partículas) | a conferir; partículas: primeiro executor (24/11), valores nossos; 76 só sorteiam números, sem executor |
| Papéis → componentes (tabela `ui_roles`) | resolvem nos 341 moldes reais (estrutura) | a conferir se cada papel é o componente certo |
| Moldes completos e estilos no pacote | ferramentas novas na ferramentas externas, rodadas aqui só na estrutura (341 moldes, 234 estilos) | o autor roda `interface_completa.py` e `estilos.py` no Mac (README) |

**Parada a pedido do autor (19/11, 16h27)** — onde retomar: passo 1 fechado (acima); passo 3 (entrada completa: fila,
apelido, apagar, erros) feito junto; **em andamento** o passo 2 (C18): `retro_game::windows` e `character` têm só o
esqueleto (janela abre/fecha pelo botão da barra, lista de feitiços na reserva) — falta ler e gastar pontos (`AB`),
subir feitiço (`SB`), itens (`OAKO`, `OM`, `Od`, `OU`) e as telas pelos moldes `UI_StatsJob`/`UI_Spells`/`UI_Inventory`,
e a especificação `17-personagem.md` (citada no código, ainda não escrita). **Retomado em 20/11**: protocolo, estado, servidor falso, especificação 17 e a janela de atributos pelo molde feitos; ver C18a a C18c abaixo. Passos 4 a 7 (C20, mundo e social, casca
Bevy, teste de luta contra o the reference) não começados.

**Primeiros quadros com a arte real (20/11/2026, Mac do autor)** — pacote gerado pelo caminho curto e `--shot` rodado;
corrigido o que os quadros mostraram: máscaras dos moldes, cor-chave das peles, estado inicial e textos da entrada, dos
personagens e da barra, fontes do programa em atlas, formato dos campos de texto, pedestal, escolha do monstro e do
efeito no quadro de luta (`ESPECIFICACOES/16`, §6). Depois, as telas de servidores, criação, apelido e fila (estado
inicial, textos, peles em três partes, áreas de texto com quebra de linha). Falta para "mesmo visual": seletor de
classes e de cores da criação, linha do tempo da luta, borda e realce das peles, botões por nível, executor das
partes internas dos efeitos, nomes e título do mapa com as fontes do jogo.

Negado nesta sessão: mudar `conversao/perfis.py` da ferramentas externas para usar os moldes completos; por isso os perfis novos
ficam em `the data tools/ferramentas/interface_completa.py`, que roda o motor sem mexer nos perfis antigos.

## Ordem proposta

Primeiro um cliente em Rust que fala com o servidor the reference de verdade (o servidor Java continua sendo a referência
de comportamento), até jogar Incarnam inteiro. Só depois o servidor em Rust, sistema por sistema, testado contra as
mesmas sondas. Assim cada lado é provado contra o original e nunca os dois mudam ao mesmo tempo.

| Fase | Entrega | Critério de saída |
|---|---|---|
| A | Protocolo de entrada + dados + cliente sem tela | `headless-client` passa contra o the reference no Mac (feito contra servidor falso aqui) |
| B | Ver o mapa: janela que desenha células, chão e objetos com arte própria de teste | mapa 10354 (ou qualquer) desenhado com as células nos lugares certos |
| C | Andar e trocar de mapa no cliente Rust | percorrer 6825 → 6824 → 6826 sem queda, como a sonda Python |
| D | Figuras animadas | personagem andando nas 8 direções com folha de quadros |
| E | Interface mínima: entrada, servidores, personagens, criação, chat | entrar e criar personagem só pela janela Rust |
| F | Luta PvM básica | ganhar uma luta contra um monstro em Incarnam pelo cliente Rust |
| G | Resto do cliente (inventário, NPCs, missões, trocas...) | jogar Incarnam inteiro só no cliente Rust |
| H | Servidor em Rust, sistema por sistema | cada sistema passa nas mesmas sondas que o the reference |

## Cliente

| # | Item | Critério de pronto | Estado |
|---|---|---|---|
| C1 | Enquadramento nos dois sentidos | pacote partido, UTF-8 partido, várias linhas por pacote, limite de tamanho | **feito** (`retro-protocol::frame`) |
| C2 | Cifra da senha | ida e volta; exemplo calculado à mão | **feito** |
| C3 | Mensagens de entrada, lista, criação, escolha, mapa | ida e volta de cada uma; desconhecidas preservadas | **feito** |
| C4 | Movimento (`GA001`, `GA..;1`, `GKK`, `GKE`, `GA;0`) | ida e volta; códigos de célula e direção | **feito** (só mensagens) |
| C5 | Cliente sem tela (entrada até o mapa) | igual ao `provar_jogo.py`: 7 passos, código de saída | **feito** contra servidor falso; **falta rodar no Mac contra o the reference** |
| C6 | Movimento no cliente sem tela (andar e trocar de mapa) | sonda Rust repete a `sonda_passo.py`: 6825 → 6824 sem queda | **feito** contra servidor falso (`headless-client --walk`, teste `walk`: 1001 → 1002 → 1001 pela borda); falta rodar no Mac contra o the reference |
| C7 | Mensagens de mapa: `GM` (atores), `GDF` (objetos), `GDO`, `As` (atributos), `Ow`, `SL`, `Im`, chat | ida e volta com amostras sintéticas; leitura de captura real sem erro | **feito** (`retro-protocol::map`, `tests/map.rs`; leitura tolerante: campo desconhecido fica guardado; captura real atrás de `DOFUS_RETRO_CAPTURA`, a rodar no Mac) |
| C8 | Leitor de SWF e do código dos arquivos de dados | os 532 arquivos de idioma e os 9.460 mapas abrem | **feito** (`retro-data`) |
| C9 | Idioma tipado: feitiços, itens, monstros, mapas, classes, diálogos (um tipo de cada vez) | cada tipo vira estrutura com campos nomeados; conta de entradas bate com o dossiê | **feito** para o que o porte usa: mapas/subáreas/áreas, áudio, classes, itens (mínimo), feitiços **com os seis níveis** (21 posições, efeitos), **monstros** (graus, raças, super-raças), **diálogos** (perguntas e respostas) e **não jogáveis** (ações), conferidos nos arquivos reais (`02` §5: 9.569 níveis, 1.553 monstros, 7.459/6.857 textos de diálogo, 1.191 NPCs). A posição 11 do nível de feitiço e os indicadores `d`/`k`/`s` dos monstros não foram decifrados. Os outros tipos (missões, ofícios, panóplias...) ficam genéricos até o porte precisar |
| C10 | Mapa: decifração e células | 9.245 mapas reais decifram com a chave do servidor | **feito** |
| C11 | Caminho (A* em grade losango, diagonais, células andáveis, altura) | mesmo caminho que o servidor aceita em 1.000 pares de células sorteados | **feito** (`retro-game::pathfinding`; 2.480 caminhos da busca + 1.483 sorteados em 150 mapas reais, 0 diferenças contra o `the server`; `12`) |
| C12 | Linha de visão e zonas de feitiço | igual ao servidor em casos sorteados | **feito** (`retro-game::sight`; 2.550 visões, 1.200 zonas, 2.550 distâncias, 0 diferenças) |
| C13 | Desenho do mapa (fundo, chão, objetos, ordem de profundidade) | mapa de teste com arte própria; posições conferidas com o cliente original lado a lado | **feito aqui** com pacote sintético (`scene::for_map`, compositor, animados e início sorteado; testes `desenho`); **a conferir pelo autor** lado a lado: `client --shot <pasta> --map <n> [--fight]` grava o quadro com o pacote real, sem servidor (README, "Ver com a arte do jogo") |
| C14 | Figuras animadas: formato de destino (folha + máscara + metadados) e leitor | leitor com teste sintético; conversor cobrindo todas as animações das 1.112 figuras | **feito** (`sheet::FrameSheet`, `folha-2`; perfil `figuras` com todas as animações, âncora exata, eventos, encaixes) — falta rodar no Mac |
| C15 | Figuras: desenhar (vetor → imagem) e pintar pelas casas de cor | personagem 80 desenhado e pintado igual ao original, a olho do autor | parcial: desenho e pintura feitos (regra num lugar só, `PAINT_RULE`, a conferir); direção → animação a conferir (`SHEET_DIRECTION`); falta o olho do autor |
| C16 | Montaria (camadas da frente e de trás), equipamentos encaixados | cavaleiro na montaria 7002 | parcial: trás/cavaleiro/frente e acessórios nos encaixes desenhados (sintético); eventos por quadro (som, fim, parar, remover) feitos; casa do acessório a conferir |
| C17 | Interface: entrada, servidores, personagens, criação | entrar e criar pela janela | **funciona** sem janela (teste `headless_window` e `pack_ui`): entrada, servidores, personagens (escolher, apagar com confirmação), criação, **apelido** (`AlEr`/`AlEs`), **fila** (`Af`), erros de entrada em PT-BR (`f`, `v`, `b`, `d`, `k` com tempo, `m`, `w`, `p`, `r`, `s`). **Pelo pacote** (19/11): `UI_Login`, `UI_ChooseServer`, `UI_ChooseCharacter`, `UI_CreateCharacter`, `UI_ChooseNickName`, `UI_WaitingQueue` desenhados pelo molde, arte do programa e estilos (`16`); papéis resolvidos nos 341 moldes reais (estrutura). Reserva: só a lista de classes da criação (o seletor original é código). **Igual ao original: a conferir pelo autor** (`client --shot`, `tela-entrada.png`, `tela-personagens.png`); diferenças conhecidas em `16` §1 (fonte embutida, sem cantos arredondados, sem giro) |
| C18 | Interface de jogo: barra, chat, mapa do mundo, inventário, feitiços, atributos | cada tela com teste de interação | parcial. **Barra de jogo pelo pacote** (`UI_Banner`: chat, fala, vida, PA/PM, relógio, botões de janela, barra de feitiços com ícones `feiticos/icons/<n>`), teste `pack_ui`; reserva sem pacote. Janelas: ver as linhas C18a–C18c. **Igual ao original: a conferir** (`mapa-<n>.png` do `--shot`) |
| C18a | Atributos: ler e gastar pontos | `AB` aceito pelo servidor falso; tela pelo molde `UI_StatsJob` | **feito** (20/11): `AB`, janela pelo molde real com rótulos do idioma, valores, barras e "+"; teste `headless_character`; quadro `janela-atributos.png`. Custo por ponto não mostrado |
| C18b | Feitiços: lista, subir nível, barra | `SB`, posição na barra | **feito** (20/11): `SB`/`SUK`/`SUE` e `SM`; janela pelo molde `UI_Spells` com uma linha por feitiço (`SpellsItem`: ícone, nome, nível, PA, alcance, "+"), feitiço escolhido vai para o lugar da barra clicado; testes `headless_character` e `character_windows`; quadro `janela-feiticos.png`. Sem rolagem, sem os visores laterais, sem tirar da barra |
| C18c | Inventário e equipamento: itens e efeitos, equipar, desequipar, mover, apagar, usar, carga e kamas | `OAKO`, `OM`, `Od`, `OU` | parcial (20/11): lista do `ASK`, `OAKO`/`OCO`/`OR`/`OQ`/`OM`/`OdE`; janela pelo molde `UI_Inventory` (espaços de equipamento, grade da bolsa com ícones e quantidade, kamas, carga; escolher, vestir, tirar, usar); destruir só no painel de reserva; testes `headless_character` e `character_windows`; quadro `janela-inventario.png`. Falta: efeitos e detalhes do item, filtros, rolagem, largar no chão, prévia do personagem |
| C19 | Interface de luta: posicionamento, linha do tempo, PA/PM, alcance | luta completa pela janela | parcial. **Funciona** contra o servidor falso, sem janela (`headless_fight`: posicionar, pronto **pelo botão da barra do pacote**, alcançáveis, andar, escolher feitiço **no espaço da barra do pacote**, alcance, lançar até vencer, **efeito do feitiço desenhado**, voltar ao mapa); mensagens tipadas, estado e conferências no núcleo; `15-luta.md`. **Pelo pacote**: botões passar/pronto e desistir, PA/PM e vida do lutador, relógio do turno (`UI_Banner`), linha do tempo (`UI_Timeline` + `TimelineItem`, posição das entradas inventada). **Efeitos** (`efeito-1`): executor na cena (`16` §4), partículas não. **Igual ao original: a conferir** (`luta-<n>-*.png`). **Contra o the reference: não rodado.** A linha de visão bloqueada por lutadores está a conferir |
| C20 | NPC, diálogo, missões, trocas, banco, ofícios | cada tela contra o servidor | parcial (20/11): **diálogo** feito (`DC`/`DCK`/`DQ`/`DR`/`DV`, textos do idioma com valores, balão com respostas clicáveis; `ESPECIFICACOES/18`; teste `headless_dialog`; quadro `dialogo.png`). **Menu de ações e loja** feitos (`ER0`/`ECK`/`EL`/`EB`/`ES`/`EV`; menu ao lado do NPC; loja no painel de reserva: comprar e vender; teste `headless_shop`; quadro `loja.png`). **Missões** feitas no painel de reserva (`QL`/`QS`, idioma `quests` tipado, etapa, descrição e objetivos; `ESPECIFICACOES/19`; teste `headless_quests`; quadro `missoes.png`). **Troca entre jogadores** feita no painel de reserva (`ER1`/`ERK`/`EA`/`EMO`/`EMG`/`EK`/`EVa`, menu do jogador; `ESPECIFICACOES/20`; teste `headless_trade`; quadro `troca.png`). **Banco** feito no painel de reserva (`ECK5`, lista `EL` do banco, `EMO`/`EMG`, `EsKO`/`EsKG`; `ESPECIFICACOES/21`; teste `headless_bank`; quadro `banco.png`). **Ofícios**: lista com nível, experiência e habilidades (`JS`/`JX`/`JN`, idiomas `jobs` e `skills`; `ESPECIFICACOES/22`; quadro `oficios.png`). A fazer: colher em objeto do mapa e tela de criação com receita; loja, missões, troca e banco pelos moldes `UI_NpcShop`, `UI_Quests`, `UI_Exchange`, `UI_Storage` |
| C20c | Colheita em objeto interativo | contra o servidor | parcial (20/11): objetos do idioma (`interactiveobjects`), clique anda até o lado e pede (`GA500`), espera do `GA;501`, fim por `GKK`, resultado (`OAKO`/`OQ`, `IQ`, `JX`) e estado por `GDF`; avisos do jogo passam a aparecer no chat; `ESPECIFICACOES/28`; teste `headless_gathering`; quadro `colheita.png` (no mapa 6825 não há objeto, sai o mapa puro). Falta: menu de habilidades, desenho dos quadros do objeto, animação de colher, número sobre a cabeça, habilidades livres (zaap, porta), servidor real |
| C20d | Criação na bancada | contra o servidor | parcial (20/11): receitas (`crafts`) e itens que cada habilidade faz (`skills`); `ECK3|espaços;habilidade` abre o painel "Bancada"; ingredientes por `EMO`/`EMKO`, pedido por `EK`, resultado por `Ec` (`K;modelo`, `EF`, `EI`) e `EmKO`; receita reconhecida pelo idioma; `ESPECIFICACOES/29`; teste `headless_crafting`; quadro `bancada.png`. Falta: janela pelo molde `UI_Craft`, livro de receitas, repetição, assinatura, criação segura, forjamagia, balão `IO`, servidor real |
| C20e | Janelas de troca pelos moldes do pacote | cada janela com o pacote real | parcial (20/11): **loja** pelo `UI_NpcShop` (listas de itens desenhadas na caixa dos visores, item escolhido no visor do meio, Comprar e Vender; `ESPECIFICACOES/18` §4b; teste `the_shop_window_picks_buys_and_sells`; quadro `loja.png`). **Banco** pelo `UI_Storage` (duas grades, kamas de cada lado, visor do item escolhido; primeiro clique escolhe, o seguinte move uma unidade; clique nos kamas deposita ou retira 10; quadro `banco.png`; `ESPECIFICACOES/21` §2b; teste `the_bank_window_picks_moves_and_shows_kamas`). **Troca** pelo `UI_Exchange` depois de aberta (ofertas dos dois lados, bolsa, kamas, Confirmar; `ESPECIFICACOES/20` §2b; teste `the_trade_window_offers_takes_back_and_confirms`; quadro `troca.png`). **Bancada** pelo `UI_Craft` (ingredientes numa fileira, casa do resultado com a receita prevista, bolsa, Criar; `ESPECIFICACOES/29` §5b; teste `the_workbench_window_puts_takes_back_and_crafts`; quadro `bancada.png`). **Missões** pelo `UI_Quests` (linhas pelo molde de linha com marca e nome, contagem, etapa e objetivos da escolhida à esquerda; marcas do idioma resolvidas nos rótulos fixos; `ESPECIFICACOES/19`; testes `the_quest_book_lists_marks_and_shows_the_picked_step` e `lang_marks_in_fixed_labels`; quadro `missoes.png`). **Amigos** pelo `UI_Friends` (abas, campo que recebe o teclado para adicionar, linhas pelo molde de linha com botão de tirar; `ESPECIFICACOES/23`; teste `the_friends_window_switches_tabs_adds_by_name_and_removes`; quadro `amigos.png`). **Guilda** pelo `UI_Guild` (nome, nível, experiência, abas, membros com expulsar e sair na linha escolhida; `ESPECIFICACOES/27` §2b; teste `the_guild_window_lists_members_kicks_and_leaves`; quadro `guilda.png`). Todas as janelas previstas pelo molde estão feitas; abas pintadas pelo estilo como no original (`ESPECIFICACOES/16` §6, regra das partes de botão; teste `tab_skins_take_the_style_colors_in_their_drawn_parts`), `UI_Quests`, `UI_Friends`, `UI_Guild` |
| C21e | Efeitos de feitiço com peças internas | com o pacote real | feito no conversor (23/11): a raiz de um quadro só passa a ser desenhada pelo tempo dos clipes de dentro (teto 240 quadros); 128 dos 151 efeitos parados agora animam, 23 só animam por código (partículas, não executadas); `ESPECIFICACOES/16` §4. O cliente não mudou: toca a folha uma vez e acaba no último quadro. Conferido na tela com o quadro `luta-6825-feitico.png` (efeito 1001 no meio da animação). Partículas (24/11): primeiro executor no núcleo (`retro_game::particles`, 6 testes sintéticos, `16` §4), com valores nossos a conferir; o efeito 2012 ganha as cópias no quadro (`--efeito 2012 --time 1000`), visível só de leve. Falta: os 76 efeitos que só sorteiam números e a emissão no tempo |
| C21f | Linha do tempo da luta | com o pacote real | feito (23/11): retratos lado a lado pela ordem dos turnos a partir do componente do molde, figura de lado espelhada a 80% recortada no retrato, vida em barra vertical na cor da equipe, ponteiro atrás do lutador da vez; `ESPECIFICACOES/16` §4b; teste `the_timeline_lines_up_portraits_frames_the_current_one_and_shows_life`; quadro `luta-6825-turno.png`. Falta: invocações, ponteiro deslizando, clique e passar o mouse, rolagem |
| C21g | Luta contra o the reference real | luta inteira contra monstros no canteiro | parcial (23/11, 1ª de 2 voltas): contra o servidor real, entrada, personagem, mapa, decifragem e caminhada passam; ao andar em Incarnam (mapa 10277) o servidor começou uma luta. O cliente sem janela ganhou `--fight` (anda até um grupo, ou segue a luta que começar no caminho; fica pronto e passa os turnos) e a contagem das mensagens não entendidas; teste `walks_to_the_monster_group_and_fights` contra o servidor falso. Achados no canteiro: os grupos de monstros não aparecem nos mapas (a criação deles na partida está comentada no the reference), e o login e o jogo escutam em todas as interfaces (o código abre a porta sem endereço). **2ª volta:** duas lutas inteiras contra o real (mapa 10277, 18 turnos, o personagem perde e volta ao 10294); passo para a própria célula pulado (o servidor derruba a conexão com caminho vazio); sete mensagens passaram a ser lidas (`eL` com sinal, `GDO` vazio, `cs`, `ILS`, `ILF`, `cC`, política XML); `ESPECIFICACOES/30`. **3ª volta:** lidas também `AR`, `FO`, `Rx`, `ZS`, `al`, `am`, `GIE`, `Gd`, `GdOK`/`GdKO` (efeitos e desafios guardados no estado da luta); luta inteira contra o real sem nenhuma mensagem não entendida. **4ª volta:** o cliente sem janela luta de verdade (feitiço no inimigo mais perto quando alcança, senão anda até ele); contra o falso lança e vence; contra o real, 8 feitiços e 6 caminhadas aceitos em 8 turnos, mas a luta não acabou nos 4 minutos. **5ª volta:** `--fight-time` e dano no relatório; contra o real a luta acabou no 6º turno: 5 feitiços, 30 de vida tirados dos inimigos, o personagem de nível 1 morreu; `Gf` lida. Falta: uma luta ganha. **Ficha do lutador** com os efeitos ao passar o ponteiro (no mapa ou no retrato; `ESPECIFICACOES/16` §4d; quadro `luta-6825-ficha.png`) |
| C21h | Desafios da luta na tela | com o pacote real | feito (23/11): coluna de ícones no alto à esquerda pelo molde `UI_FightChallenge`, ícones do idioma `fightChallenge` e da arte `clips/challenges` (48 convertidos), marca de cumprido ou perdido; `ESPECIFICACOES/16` §4c; testes da coluna e do idioma; ficha do desafio ao passar o ponteiro (nome, descrição e estado; `ESPECIFICACOES/16` §4c; teste `the_card_of_the_challenge_under_the_pointer`; quadro `luta-6825-desafio.png`); quadro `luta-6825-turno.png`. Abrir e fechar pelo botão do molde (teste `the_challenge_column_opens_and_closes_on_its_button`; quadro `luta-6825-desafios-fechados.png`). Falta: efeitos sobre os lutadores na tela |
| C20b | Mundo e social: amigos, grupo, emotes, mapa do mundo, guilda | cada parte contra o servidor | parcial (20/11): **amigos e inimigos** (`FL`/`FA`/`FD` e `iL`/`iA`/`iD`, menu do jogador, painel de reserva; `ESPECIFICACOES/23`; teste `headless_friends`; quadro `amigos.png`). **Grupo** (`PI`/`PIK`/`PA`/`PR`/`PCK`/`PL`/`PM`/`PV`, convite pelo menu do jogador, painel com membros, expulsar e sair; `ESPECIFICACOES/24`; quadro `grupo.png`). **Emotes e direção** (`eL`/`eU`/`eUK`/`eD`, animações `emote<n>` e `emoteStatic<n>`, painel pelo clique no próprio personagem; `ESPECIFICACOES/25`; teste `headless_emotes`; quadro `emote-sentado.png`). **Mapa do mundo** em texto (posição, subárea, área, região, vizinhos e arredores pelo idioma `maps`; `ESPECIFICACOES/26`; quadro `mapa-do-mundo.png`). **Guilda** (`gS`/`gIG`/`gIM`/`gJ`/`gK`: geral, membros, convidar, aceitar, expulsar, sair; `ESPECIFICACOES/27`; quadro `guilda.png`). A fazer: criação de guilda, cargos e direitos; mapa do mundo ilustrado |
| C21 | Som: efeitos e músicas pelo índice do idioma `audio` | toca a música do mapa | **feito** (escolha em `retro-game::sound`, testada sem áudio; reprodução `rodio` atrás da feature `sound`); **ouvir: autor** |
| C22 | Pacote de dados: conversores de todas as famílias de SWF | `retro-converter index` sem nenhuma entrada pendente | **feito** aqui (17 de 17 famílias com conversor, leitor e medição); falta rodar no Mac (`gerar_pacote_de_dados.sh`) |
| C23 | Cena lógica separada da 2D | o núcleo monta uma cena sem pixels (mapa, célula, direção, animação por nome, tempo, cores, camadas); a tradução para peças 2D fica na casca | **feito** (`retro_game::logical`: cena sem pixels, lugar por célula e progresso, animação por nome e relógio; `render2d` traduz para peças 2D e dá a mesma cena de antes, conferido peça por peça em 7 instantes com montaria, acessórios, figura faltando e andar; testes `logical_scene`; `13` §6). Nada 3D feito |
| C25 | Tutorial: o caminho do personagem novo em Incarnam, jogado pelo cliente em Rust contra o the reference | cada passo da especificação 31 feito ou anotado como bloqueado; quadro PNG por passo; nenhuma mensagem não entendida | em andamento (23/11): roteiro lido no servidor e escrito em `ESPECIFICACOES/31-tutorial.md` (11 missões, NPC, mapas, objetivos). Gravação sem janela feita (`--headless --enter --record`, quadros por passo, provada contra o the reference até o mapa 10277); corrigidos: mensagens `Im` pelo idioma e servidor no ar primeiro na lista. Roteiro no cliente (`--script tutorial`, `--character`) provado contra o the reference: cinco trocas de mapa, diálogo com o NPC 843 e missão 172 começada; corrigidos `GX` (clipe extra do NPC) e o chat que cortava a linha mais nova. Missão 172 inteira provada (luta vencida contra o 973 por cliques, volta ao NPC, missão concluída, nível 2); corrigidos clique no grupo de monstros, `GC1` depois da luta, plural nas mensagens, `AN`. Missão 173 concluída (ronda de mapas até achar o 971, três lãs, entrega, descoberta do 10307; nível 3). Missão 179 concluída (três guardas em três mapas, 22 trocas de mapa) e 174 aceita. Lutas da 174: passo `Hunt` e clique no grupo corrigido; personagem de teste no nível 200 (console `BA`, itens no máximo); 980, 971 e 974 vencidos; limites de feitiço respeitados. Missão 174 concluída (976 por grupo pedido ao console de teste, fala de conclusão do NPC); `BAT` entendido. Tradução própria por cima do idioma (`traducao_pt.json` no pacote; 462 itens e 133 monstros; profissões já em português). Missões 180 e 181 concluídas (desvio e escala do roteiro); `OS` e `IC` entendidos; nomes de item e de missão nos avisos. Missões 183 e 188 concluídas (lado oeste pelo TP do console de teste). Entregas 182, 184 e 185 concluídas (itens de colheita pelo console de teste). Missões 191, 193, 199 e 200 concluídas: toda a cadeia da ilha jogada, menos a 189 (precisa de um amigo de outra conta) e a 198 (vazia no servidor). Colheita contra o servidor real (volta 56): Fazendeiro aprendido com o NPC 849 (três respostas); o trigo não saiu, o servidor não aceitou o pedido `GA500` (sem `GA501`); hipótese: ferramenta equipada, que o cliente ainda não sabe fazer (seção 22 de 31-tutorial). Marca de missão sobre o NPC desenhada (24/11, seção 21c de 31-tutorial). Falta: colheita de fato, vida de quatro dígitos no coração, missões 180 em diante, caminho de volta depois de uma derrota; nome da missão nas mensagens, quadro de nível, `//` no nome da subárea, `[texto 32]` nos Emotes, quebra de linha no chat. Bloqueio: monstros não aparecem no canteiro Volta 57 (23/11): passo `Equip` (gadanha na posição 1) provado contra o the reference (`OM70|1` confirmado). Colheita de trigo segue bloqueada: o mapa 10312 não carrega do pacote de dados. |
| C24 | Segunda casca em Bevy (decisão do autor: casca leve ou Bevy como padrão) | crate fora dos membros padrão; `cargo check` aqui e para `aarch64-apple-darwin`; desenha a mesma cena | **passo 2 feito** (23/11): crate `shells/bevy` (Bevy 0.15, features mínimas, workspace próprio) roda o `App` do cliente leve (crate `client`) como núcleo vivo: quadro copiado para a mesma imagem a cada tique, mouse e teclas levados ao núcleo (`window_to_frame` com teste), 8 testes headless; `ESPECIFICACOES/33-casca-bevy.md`. Falta: mapa local (abre a tela de entrada), som, atlas por página e máscara de cor como material; o núcleo não depende da casca | **Modo roteirizado (23/11)**: `--play ROTEIRO` roda um roteiro de texto (`wait`, `click`, `key`, `type`, `shot`) sem janela, pelo mesmo caminho de entrada da casca; contra o the reference local entrou pela tela de login, escolheu servidor e personagem, entrou no mapa de Incarnam e andou por um clique (quadros lidos: o personagem muda de posição ao longo de cinco quadros); `ESPECIFICACOES/33` §4.

## Destino de cada SWF

Regra do autor: nenhum `.swf` pode ser necessário para rodar o jogo em Rust (ver `ESPECIFICACOES/04-destino-dos-swf.md`).
Contagens reais da pasta do cliente 1.39.8 (19.513 `.swf`) e da pasta de idioma (532). Conversores: idioma, mapas e
documentos no `retro-converter` (este repositório, só código próprio); todo o resto em
`the data tools/ferramentas/conversao/` (motor genérico + um perfil por família; ver o README de lá). O
destino é o pacote de dados (`ESPECIFICACOES/06-pacote-de-dados.md`), fora de qualquer repositório; no fim,
`retro-converter completeness <pacote>` dá a tabela por família.

Medição: 19/11/2026, nuvem (Linux, 2 núcleos, um processo), nos arquivos reais do cliente local; cada saída foi medida
e apagada (nada convertido foi guardado nem olhado). "Âncora" = âncoras conferidas / animações. Tempo no Mac:
`the data tools/README.md`.

| # | Família | Arquivos | Formato (espec.) | Conversor | Leitor Rust (teste sintético) | Medição nos reais | Pronto |
|---|---|---|---|---|---|---|---|
| 1 | `data/maps` (mapas) | 9.460 | mapa claro (03) | `retro-converter maps` + `import-maps` | `PlainMap` (sinteticos, destino) | 9.245 com a chave do servidor; os outros 215 pela ferramentas externas (9.460 de 9.460 em 20,9 s) | **sim** |
| 2 | idioma (`lang/swf`) | 532 | `idioma-1` (02) | `retro-converter lang` | `lang_from_json` | 266 vigentes em 2,5 s | **sim** |
| 3 | `audio/musics.swf` | 1 (42 sons) | `sons-1` (07) | perfil `sons` | `sound::SoundIndex`, `mp3_duration`, `map_track` (formatos) | 42 de 42, 88,2 MB, 0,7 s | **sim** |
| 4 | `audio/effects.swf` | 1 (905 sons) | `sons-1` (07) | perfil `sons` | idem | 905 de 905 (766 numerados + 139 só com nome), 10,8 MB, 0,1 s | **sim** |
| 5 | `clips/sprites` (figuras, `accessories`, `chevauchor`) | 1.112 | `folha-2` com eventos, encaixes, camadas (05) | perfil `figuras` | `sheet::FrameSheet` (formatos) | amostra de 27 (estratificada por número de quadros, inclui `accessories` e `chevauchor`; 62.718 quadros = 3 % do total de 2.055.180): 27 de 27; âncora 1.193/1.193; 994 eventos; 2.981 trilhas de encaixe; 48 % dos quadros eram repetidos e foram gravados uma vez; 1 figura com forma que derruba o JPEXS (8 de 16 animações com quadros faltando, marcados); 195 MB; 20 min. Estimativa para as 1.112: ~6,5 GB e ~11 h aqui (um processo) | **sim** (medição completa: no Mac) |
| 6 | `clips/items` | 5.669 | `folha-2` (+ máscara nas 172 pintadas) (05) | perfil `itens` | `FrameSheet` | 5.663 de 5.669; 6 falhas (4 derrubam o JPEXS, 2 sem nada desenhável); 14.006 quadros = 14.006 do arquivo; âncora 6.422/6.442; 207 MB; ~9 min | **sim** |
| 7 | `clips/spells` (274 animações + 541 ícones) | 815 | `folha-2` + `efeito-1` (09) | perfil `feiticos` | `FrameSheet`, `effect::Effect` | 815 de 815; 20.384 quadros = arquivo; âncora 1.075/1.075; 1.344 eventos; 68 MB; 4 min 19 s. Tipos: 541 ícones, 83 linha do tempo, 35 orientados, 156 partículas | **sim** (comportamento `orientado`/`particulas` é do motor) |
| 8 | `clips/artworks/big` | 775 | `folha-2` zoom 1 (10) | perfil `ilustracoes` | `FrameSheet` | 1.156 de 1.160 (as duas linhas); 4 falhas: 3 travam o JPEXS (cortados pelo limite de tempo) e 1 sem nada desenhável; 1.627 quadros = arquivo; âncora 1.422/1.422; 104 com máscara; 44 MB; ~5 min de trabalho + ~8 min nas travas | **sim** |
| 9 | `clips/artworks/` `mini`, `faces`, `servers`, `breeds`, `illu`, `symbols` | 385 | `folha-2` (zoom por subpasta) | perfil `ilustracoes` | `FrameSheet` | (somado na linha 8); convertido em 23/11 para `ilustracoes/<sub>/<n>/` no pacote: `servers` 99 de 99 (3,9 MB, ~12 s), `mini` 76, `faces` 74, `breeds` 14, `illu` 45, `symbols` 12; no total do perfil 1.161 de 1.165 (4 sem nada desenhável) em 48 MB. Os cartões da tela de servidores desenham a ilustração (`ilustracoes/servers/<id>`, na caixa `GAPILoader` do cartão); servidor sem arte fica sem figura | **sim** |
| 10 | `clips/gfx` (chão, objetos e fundos de mapa) e `clips/maps` (arte de sub-área, não lida) | 15 + 5 | `folha-2` por arquivo, uma animação por número (08) | perfil `graficos` | `map_graphics` (`map_pieces`, `MapGraphics`) | 20 de 20; 7.540 símbolos; 21.660 quadros = arquivo; âncora em todos; 228 MB; 8 min 20 s | **sim** |
| 11 | `clips/` soltos (`ground`, `objects`, `cells`, `circle`, `flag`...) | 16 | `folha-2` (10) | perfil `interface` | `FrameSheet` | 16 de 16; 452 quadros = arquivo; âncora 104/104; 1,1 MB; 3 s | **sim** |
| 12 | `clips/emblems` | 151 | `folha-2` | perfil `interface` | `FrameSheet` | 151 de 151; 151 quadros; âncora 151/151; 0,2 MB; 12 s | **sim** |
| 13 | `clips/challenges`, `jobs`, `alignments`, `smileys`, `emotes`, `gifts`, `extra`, `auras` | 194 | `folha-2` (+ `efeito-1` nas auras) | perfil `interface` | `FrameSheet`, `Effect` | 194 de 194; 380 quadros = arquivo; âncora 254/254; auras: 2 linha do tempo, 2 partículas; 2,1 MB; 27 s | **sim** |
| 14 | `clips/cinematics` | 11 | `folha-2` + `fluxo.mp3` + `efeito-1` | perfil `interface` | `FrameSheet`, `Effect` | 11 de 11; 8.309 quadros = arquivo; âncora 40/40; 4.289 quadros repetidos gravados uma vez; nenhum som em fluxo de verdade (16 cabeçalhos vazios: o som vem por eventos); 11 de 11 são `linha_do_tempo`; 1,33 GB; 48 min | **sim** |
| 15 | `data/docs` (776 documentos + 32 imagens) | 808 | `documento-1` (10); imagens em `folha-2` | `retro-converter docs`; imagens no perfil `interface` | `document_from_json` (conversor) | 776 de 776 em 0,2 s (com tutoriais); 32 imagens: 32 de 32, 58 quadros, 2 MB, 19 s | **sim** |
| 16 | `data/tutorials` | 91 | `documento-1` (10) | `retro-converter docs` | `document_from_json` | 91 de 91 | **sim** |
| 17 | programa: `loader.swf`, `preloader.swf`, `modules/core.swf`, `modules/soma.swf` | 4 | arte em `folha-2` + `leiaute-1` por tela (10); o código vira o motor | perfil `interface` (arte e moldes); perfil `moldes` (só leiautes) | `layout::Layout` | 4 de 4; `loader`: 1.009 símbolos de arte, 3.214 quadros = arquivo, âncora 1.008/1.009, 4,3 MB, 295 moldes de tela (3.264 componentes), 20 s; os outros três quase só código | **sim** (conversão); o comportamento é o porte inteiro |

**Caminho completo: 17 de 17 famílias** (formato especificado, conversor que roda na família inteira e escreve no
pacote com entrada no índice, leitor em Rust com teste sintético, medição nos arquivos reais). Só as figuras foram
medidas por amostra (27 de 1.112; o resto leva ~11 h aqui); a conta completa sai no Mac, com a tabela de completude.

Índice do pacote: `retro-converter index` lista cada `.swf` do cliente (com a família), cada idioma convertido e
cada som (pelo `sons/sons.json`, 947); marca `convertido`, `falhou` (com o motivo, do registro dos conversores) ou
`pendente`. `retro-converter completeness` imprime a tabela por família.

### O que o motor precisa reimplementar (o que era código nos SWF)

Levantado nas conversões (ferramentas externas), para virar especificação e código próprio:

| O que | Onde aparece | O que já está em dado | O que é do motor |
|---|---|---|---|
| Pintura pelas cores do personagem | 460 figuras, 172 itens, 104 ilustrações, 3 feitiços | máscara por casa de cor (`folha-2`) | regra de mistura cor × desenho (C15; a conferir com o cliente aberto) |
| Sons por quadro | 853 figuras com pedidos de som; 1.344 eventos nos feitiços; itens e cinemáticas | eventos `som` com id do índice (`05`, `07`) | tocar no quadro certo; nomes sem som (dedução: o programa ignora) |
| Fim de animação, parada, remoção | figuras, feitiços | eventos `fim`, `parar`, `remover` | trocar de animação / encerrar efeito |
| Acessórios encaixados | 265 figuras pedem acessório por casa e direção | encaixes por quadro (posição + matriz) | ligar item → símbolo do acessório (idioma `items` + servidor) e desenhar no encaixe |
| Montaria | 86 cavaleiros + montarias com `_Front`/`_Back` | camada `frente`/`tras` | desenhar trás, cavaleiro, frente |
| Objetos de mapa com início sorteado | gráficos de mapa (`aleatorio`) | marca `aleatorio` por número | sortear o quadro inicial |
| Chão inclinado, giro e espelho de célula | todos os mapas | regras em `08`; `map_pieces` | desenhar com a transformação (C13) |
| Música, ambiente, música de luta | mapas, idioma `audio`/`maps` | `map_track`, índice de sons e ambientes (`07`) | tocar; sortear esporádicos; escolha da música de luta (não achada) |
| Efeitos orientados (35) e de partículas (156 + 2 auras) | feitiços, auras | tipo, entradas, clipes criados (`09`) | executor de efeitos: posicionar por origem/destino, girar, criar e mover partículas (partículas: feito 24/11, primeiro executor, `16` §4; origem/destino e girar de partículas, não) |
| Telas (295 moldes) | `loader.swf` | leiaute de cada tela (`10`) | comportamento de cada componente e tela (C17–C20) |
| Documentos e tutoriais | 776 + 91 | campos em `documento-1` | tela de livro/carta (marcação simples) e executor de roteiro de tutorial |
| Cinemáticas | 11 | quadros e eventos de som (sem som contínuo) | tocar em ordem, com os sons nos quadros certos |
| Programa (`loader`, `core`, `soma`) | — | constantes e moldes | o jogo inteiro (seção Cliente) |

## Servidor (sistemas do dossiê 02)

O servidor em Rust só começa na fase H. Até lá o the reference é a referência e os testes do cliente rodam contra ele.

| # | Sistema | Critério de pronto | Estado |
|---|---|---|---|
| S1 | Login (contas, chave, senha, fila, servidores, bilhete) | `headless-client` e o cliente original entram nele | parcial: login mínimo em `crates/login-server` (21 testes); falta fila real, apelido novo, banco, banimento, pergunta secreta, personagens e estados reais (spec 40) |
| S2 | Rede do jogo e sessões (bilhete, lista, criação, escolha, entrada) | idem, até o mapa | parcial: `crates/game-server` com bilhete, lista, escolha e entrada (`GC1`/`GCK`/`GDM`/`GI`/`GM`/`GDK`, spec 41 §4b); testes ponta a ponta com o cliente, e `client --headless --enter` contra o `server` local termina em "tela final: Game". Criação e remoção de personagem feitas (volta 82: `AA`/`AAK`/`AAE` e `AD`/`ADE`, spec 41 §3b; testes sintéticos, sem conferir contra o the reference). Prova ponta a ponta feita (volta 83: `crates/server/tests/end_to_end.rs`, login → criar → entrar → andar → reconectar na casa salva → apagar, sem the reference e com pacote sintético; spec 41 §5b). Volta 84 (feito, não provado contra o the reference nem o cliente original): registro de conexões (`presence.rs`), outros jogadores no mapa (`GM|+` ao entrar, `GM|-` ao sair, `GA` do andador repassado aos outros) e apagar recusado com `ADE` para personagem ligado em outra conexão (spec 41 §4d, §5c; teste `crates/server/tests/presence.rs`). Falta resposta secreta (nível 20) e demais |
| S3 | Mundo: carga dos mapas (Lua → formato próprio), células, saídas | 9.346 mapas, 23.629 saídas, nenhuma para mapa ausente | parcial (começo): o servidor lê a data de cada mapa do pacote (`--pack`) e a chave de `--map-keys` (o pacote não tem chave); entrada no mapa feita. Saídas por `--exits` (volta 85, spec 41 §4e): o pacote não traz saídas, então a tabela é externa, e cada saída confere origem e destino no pacote. Falta carga de células e as 23.629 saídas do alvo (a tabela real não está no repositório). Volta 87: saídas com casa de chegada não andável são descartadas na carga (aviso contado, não derruba o servidor) |
| S4 | Movimento e caminho no servidor, troca de mapa, ações de célula | sonda de passo igual à do the reference | parcial (primeira parte): andar com caminho conferido no grid do pacote (`GA001`/`GA`/`GKK`), casa final guardada, entregue em nova conexão e gravada no arquivo de personagens a cada `GKK` (escrita atômica; spec 41 §4c). Outros jogadores vendo o andar feito (volta 84, spec 41 §4d). Troca de mapa pelas saídas feita (volta 85: `GKK` em casa de saída manda `GDM` do mapa de destino, quem estava no mapa antigo recebe `GM|-`; spec 41 §4e e §5d, `crates/server/tests/exits.rs`; sem the reference, com mapas sintéticos). Falta: ações de célula, comparação com o the reference. Volta 87: saída só vale se a casa de chegada for andável na grade do mapa de destino (senão descartada na carga, com aviso contado: 132 de 23.286 no pacote real). Prova visual: o cliente gráfico (`client --headless 60 ... --enter --script saida:MAPA:CASA:DESTINO --record`) criou personagem, entrou no mapa de origem, andou até a casa de saída e trocou de mapa, contra o `server` em Rust com o pacote real (quadros e ids reais fora do repositório) |
| S5 | Personagens e classes (12 + as do autor), atributos, níveis, XP | criação e subida de nível iguais | parcial (volta 88): figura por classe e sexo (`classe*10+sexo`) na lista, na escolha e no ator do mapa, com as três cores; ficha `As` ao entrar (vida 50, PA 6, PM 3, nossos, a conferir, iguais para as doze classes). Falta: valores de base por classe lidos do the reference, atributos e subida de nível, XP; a caminhada até a saída na prova da volta 88 não rodou (o cliente não mandou `GA`). Boneco confirmado no quadro (volta 88, `ESPECIFICACOES/41` §3c) |
| S5b | Chat do mapa e privado (`BM*`, `BM<nome>`; `cMK`, `cMKF`/`cMKT`, `cMEf`) | chat do the reference nos mesmos casos | parcial (volta 91): mapa (quem está no mapa recebe, quem falou recebe o eco), privado pelo nome (só ao destinatário ligado, eco ao remetente, `cMEf` se ausente), vazio não é dito, mais de 200 caracteres cortados (regra nossa). Testes: `crates/server/tests/chat.rs`, unidade em `presence.rs`. Falta: outros canais (equipe, grupo, comércio, recrutamento, guilda, Incarnam), frequência, silêncio, bloqueios. Não rodado contra o the reference (spec 41 §4f) |
| S5c | NPCs no mapa (tabela `--npcs`, atores negativos no `GI`) | cliente em Rust desenha os NPCs do mapa de início com a tabela real e não desenha sem ela | feito (volta 92): testes sintéticos e prova com o pacote real; posição na tela não conferida; NPC que anda e diálogo ficam para S14 |
| S6 | Fórmulas (dano, resistência, esquiva, cura, XP, drop) | tabelas de casos contra o Java | a fazer |
| S7 | Feitiços e efeitos (~180 efeitos) | cada efeito com caso de teste | a fazer |
| S8 | Luta (tipos, posicionamento, turnos, fim, ganhos), armadilhas, invocações, desafios | luta PvM gravada igual à do the reference | parcial (volta 105, spec 41 §4m): fichas reais de monstro (vida, PA, PM, iniciativa) e do personagem (vida por nível), vida guardada depois da luta, monstro lança o feitiço de dano do grau; prova: vitória (ver registro). Antes, volta 103, spec 41 §4l: feitiços da tabela do the reference (`--spells`), `SL` ao entrar, custo, alcance e dano direto do nível real na luta; prova de feitiço no cliente ainda não chegou a `GA300` (ver registro da volta 103). Antes, volta 101, spec 41 §4k: início da luta contra um grupo (volta 99) e, nesta volta, turnos (andar `GA001` com PM, passar `Gt`, `GTF`/`GTS`/`GTM`), feitiço `GA300` (3 PA, 10 de vida, distância 1 a 6, nosso), morte pelo `GTM`, fim com `GE` e volta ao mapa. Valores nossos. Falta: feitiços reais (efeitos do pacote), ganhos, reaparecimento, prova contra o the reference real |
| S9 | IA dos monstros (25 modelos) | mesmas decisões em cenários fixos | parcial (volta 105, spec 41 §4m): anda até o alcance do feitiço de dano do grau e lança; sem ele, bate por 5 (reserva nossa); faltam os 25 modelos |
| S10 | Monstros, grupos e reaparecimento | contagem e tempos | parcial (volta 108, spec 41 §4p): vários grupos por mapa (a contagem e a faixa do dump), luta com qualquer grupo, derrota devolve o grupo, reaparecimento em 120 s (a conferir) com relógio do servidor; prova real adiada. Antes, volta 95: um grupo de 1 a 3 monstros por mapa, sorteado com semente fixa, vai como ator -3 na entrada (`--monsters`, spec 41 §4i); prova com o pacote real: o grupo sai no servidor, a figura não foi vista no quadro. Volta 99: o grupo sai do mapa ao começar a luta (spec 41 §4j). Falta: fim da luta e reaparecimento, IA, grupos múltiplos e tamanho real |
| S11 | Itens, conjuntos, forjamagia, condições | uso e equipamento iguais | a fazer |
| S12 | Inventário, banco, trocas, mercados, leilão | troca entre dois clientes | a fazer |
| S13 | Ofícios e colheita | colher e fabricar | a fazer |
| S14 | NPCs, diálogos, missões (motor Lua ou substituto) | missões de Astrub e Incarnam | parcial (volta 94): diálogo com NPC pela tabela `--dialogs` (`DC`, `DR`, `DV`, spec 41 §4h); prova com o tutorial contra o pacote real, quadro com o texto da pergunta. Falta: ações complexas (item, teleporte, missão), condições da tabela, NPC que anda, missões |
| S15 | Mascotes, montarias e cercados | alimentar e montar | a fazer |
| S16 | Guildas, coletores, casas, baús | criar guilda e casa | a fazer |
| S17 | Alinhamento, conquista, PvP, prismas | agressão e honra | a fazer |
| S18 | Masmorras | entrar e sair de uma masmorra | a fazer |
| S19 | Comandos de administrador e de jogador | comandos usados no canteiro | a fazer |
| S20 | Gravação (substituir MyISAM sem transação) | queda no meio não deixa estado parcial | a fazer |

## Primeira janela jogável (19/11/2026)

O que existe: núcleo sem janela (`retro-game`: grade, caminho, visão, cena, compositor por software, animação com
eventos, atores, som, interface mínima, pacote sintético) e a casca leve (`client`: winit + softbuffer, rodio).
Provado aqui: tudo com pacote sintético e servidor falso (88 testes); compila para o Mac (job `mac-arm64` do CI).
**Só o autor confere na tela**: arte real nos lugares, pintura, direções, som, e o fluxo contra o the reference.

### O que falta nas 295 telas (por grupo, em ordem sugerida)

| Ordem | Grupo | Exemplos | Depende de |
|---|---|---|---|
| 1 | Entrada de verdade | moldes reais das 4 telas, arte dos botões, fila de espera, apelido, exclusão de personagem | conferir nomes dos moldes |
| 2 | Luta (C19) | posicionamento, pronto, linha do tempo, PA/PM, alcance e zona na grade, fim de luta | C11/C12 (feitos), feitiços tipados por nível |
| 3 | Personagem | atributos completos, feitiços (subir nível), inventário e equipamento, montaria | itens tipados completos |
| 4 | Mundo | mapa do mundo, mini mapa, emotes, menus de contexto de ator, grupo | idioma `maps` (feito) |
| 5 | NPC e missões (C20) | diálogo, missões, documentos e tutoriais | idioma de diálogos, `documento-1` |
| 6 | Economia | troca, banco, mercado, oficinas e ofícios | servidor |
| 7 | Social | amigos, inimigos, guilda, alinhamento, conquista | servidor |
| 8 | Resto | opções, atalhos, ajuda, cinemáticas, avisos | — |

### Riscos

- Regras marcadas **a conferir** (pintura, direção → animação, casa dos acessórios, nomes dos moldes, ligação
  componente → papel por ordem): erradas até o autor olhar; cada uma fica num lugar só.
- Compositor por software: 742 × 556 cabe folgado, mas mapas cheios com muitas figuras podem pesar no Mac antigo;
  a saída é a casca em placa de vídeo (C24) sem mexer no núcleo.
- Clippy da imagem do CI (1.85) é diferente do local: o CI é quem decide.
- O rig Java de C11/C12 (`ferramentas/arnes-servidor` da ferramentas externas) ficou só na cópia local da ferramentas externas: o envio
  para o repositório de lá não foi autorizado nesta sessão; enviar à mão.
- Ações de fim de movimento, agressão de monstros e objetos interativos não estão no caminho do cliente (o servidor
  corta o caminho; o cliente mostra o que o servidor manda).

## Próximos três itens

1. **Autor no Mac**: rodar `client` com o pacote e o the reference; conferir pintura, direções, moldes e som; mandar o
   que estiver errado (cada regra tem um lugar só).
2. **C19 luta mínima**: posicionamento e turno com feitiço (mensagens já existem: `Gp`, `GR`, `Gt`, `GA300`).
3. **C23/C24**: cena lógica e decisão casca leve × Bevy.

- Volta 106: ganhos da luta vencida (XP por grau pela partilha de um personagem, kamas por faixa, nível com `AN`, ficha `As`) e linha de personagem com nível, XP, kamas e vida (spec 41 §4n). Drops ficam para depois. A conferir: bônus, desafio, estrelas e a lista do `GE` do Retro. Prova real com o cliente: ver registro do store.
- Volta 107: `GE` no formato do the reference (entrada por personagem: nível, figura, barra de XP, XP e kamas ganhos; spec 41 §4o). O cliente lê o `GE` (`read_fight_end`) e escreve XP e kamas no registro da luta. Prova real: vitória, linha gravada com XP, kamas e vida; a subida de nível fica no teste de sessão (`AN` e `As`). A conferir: itens e guilda do `GE` (vazios); a regra de kamas por grau.
