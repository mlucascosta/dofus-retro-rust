# 16 — Interface desenhada pelo pacote (moldes, arte do programa, estilos, efeitos)

Especificação própria, escrita a partir da **estrutura** do `loader.swf` (nomes dos moldes e dos símbolos, colocações,
valores que o código de criação grava em cada componente) e do comportamento observado; nenhum código do programa
original é reproduzido. Implementação: `retro_game::template` (desenho e caixas), `retro_game::ui_roles` (tabela de
papéis), `retro_game::ui` (telas), `retro_game::windows` (janelas do jogo), `retro_game::effects` (efeitos de feitiço).
Formato dos dados: `10-interface-e-leiautes.md`.

Critério do autor (19/11/2026): com o pacote real, a tela tem de sair igual à do cliente original. A **reserva**
(painéis lisos, fonte embutida) só existe para testes e para rodar sem pacote.

## 1. Como uma tela é desenhada

Cada tela tem um molde (`UI_<tela>`); cada componente do molde, em ordem de profundidade, é de um de três tipos:

| Tipo | Como se reconhece | Como se desenha |
|---|---|---|
| peça parada | tem `arte` (forma, clipe sem nome exportado, texto fixo) | a animação `arte` da folha do programa, quadro 0, na origem do componente, com a escala e a transformação de cor acumuladas |
| componente composto | o `tipo` tem molde próprio (`Rectangle`, `Heart`, `Chat`, `MouseShortcuts`, `ChooseCharacterSprite`...) | recursão: o molde do tipo, dentro da transformação do pai (posição, escala, cor); a caixa é a união das partes |
| componente da biblioteca | `tipo` é um dos componentes da biblioteca (`Button`, `Label`, `TextInput`, `TextArea`, `List`, `DataGrid`, `ChatArea`, `Window`, `BackgroundHidder`, `Container`, `ProgressBar`, `StylizedRectangle`, `CircleChrono`, `GAPILoader`...) | o motor desenha pelos `parametros` e pelo estilo, no tamanho `tamanho` |

Componentes da biblioteca:

| Componente | Desenho |
|---|---|
| botão | pele `backgroundUp` (ou `backgroundDown` quando apertado/selecionado) esticada até o tamanho do componente (a origem da pele fica na origem do componente); sem pele no pacote, retângulo da cor `bgcolor` do estilo. Ícone `icon` com o centro da caixa da arte no centro do botão. Rótulo (`label` ou o que o jogo puser) centrado, na cor do estilo `labelupstyle` |
| rótulo, campo de texto, área de texto | texto do jogo (ou `text`), cor `labelcolor` (ou `color`) e alinhamento `labelalign` (ou `align`) do estilo `styleName`; o campo com foco ganha cursor |
| lista, grade, área de chat | linhas do jogo, altura `rowHeight` (20 sem ele); a linha escolhida com `cellselectedcolor` |
| escurecedor (`BackgroundHidder`) | retângulo `backgroundcolor` com `backgroundalpha` % do estilo (preto a 50 % sem estilo) |
| janela, retângulo estilizado | fundo `backgroundcolor`/`bgcolor`, borda `bordercolor` de `borderwidth`, faixa de título `titleheight` em `titlecolor` |
| barra de progresso | fundo e a fração que o jogo dá |
| relógio circular | a pele `background` no tamanho do componente |
| recipiente, carregador | nada; o jogo põe peças centradas (ícone de feitiço, figura) |

**Diferenças conhecidas** (o autor confere): o texto usa a fonte embutida 8 × 8 (as fontes do programa não estão no
pacote); cantos arredondados e degradês das janelas não são desenhados; o giro/inclinação (`giro`) das colocações não
é aplicado (só escala e espelho); componentes que o código mostra/esconde ao abrir a tela aparecem como no primeiro
quadro do molde, a não ser os escondidos pela tabela de papéis.

## 2. Papéis (dado, `retro_game::ui_roles`)

Cada tela liga papéis a caminhos no molde. Caminho = nomes de instância separados por `/`; componente sem nome legível
é `@<profundidade>`. Seletores da tabela: nome (`_btnOK`), ou o n-ésimo componente de um tipo, em ordem de
profundidade (`TextInput#0`), também aninhado (`_hHeart/texto_editavel#0`).

| Tela | Molde | Papéis |
|---|---|---|
| entrada | `UI_Login` | conta `TextInput#0`, senha `TextInput#1`, entrar `_btnOK` |
| servidores | `UI_ChooseServer` | cartão `_css0`..`_css4` (nome `Label#0`, estado `_lblState`), vazio `_mcServerEmpty0`..`4`, escolher `_btnSelect` |
| personagens | `UI_ChooseCharacter` | cartão `_cciSprite0`..`4` (nome `Label#0`, nível `Label#1`, figura `GAPILoader#1`, apagar `Button#0`), jogar `_btnPlay`, criar `_btnCreate`, voltar `_btnBack` |
| criação | `UI_CreateCharacter` | nome `_itCharacterName`, criar `_btnValidate`, voltar `_btnBack`; as classes ficam na reserva (o seletor de classes do original é desenhado por código) |
| apelido | `UI_ChooseNickName` | apelido `TextInput#0`, confirmar `_btnOk`, cancelar `_btnCancel` |
| fila | `UI_WaitingQueue` | texto `Label#12`, sair `_btnLeaveQueue` |
| jogo | `UI_Banner` | fala `_txtConsole`, chat `_cChat/ChatArea#0`, vida `_hHeart/texto_editavel#0`, PA `_pvAP/texto_editavel#0`, PM `_pvMP/texto_editavel#0`, relógio `CircleChrono#0`, passar/pronto `_btnNextTurn`, desistir `_btnGiveUp`, janelas `_btnStatsJob`, `_btnSpells`, `_btnInventory`, `_btnQuests`, `_btnMap`, `_btnFriends`, barra de feitiços `_msShortcuts/_ctr1`..`_ctr14` |
| luta | `UI_Timeline` + entradas `TimelineItem` e seta `TimelinePointer` | posição das entradas **a conferir** (o original as põe por código): da direita para a esquerda, 32 px cada, em y = 392 |

Conferido nos 341 moldes reais (estrutura, 19/11/2026, teste `real_templates` com `DOFUS_RETRO_DADOS`): todos os
papéis acham componente. **A conferir pelo autor**: se cada papel é o componente certo (por exemplo, se `Label#12`
é a linha da posição na fila, se `GAPILoader#1` é a figura grande do cartão).

Papel que o molde não tem continua na reserva, no mesmo lugar de antes. Com cartões (servidores, personagens), a lista
da reserva some.

## 3. O que o jogo põe em cada papel

- Entrada: conta e senha (asteriscos), foco com cursor.
- Servidores: cartão de cada servidor com nome e estado; cartão sem servidor escondido (e o clipe "vazio" aparece);
  o escolhido ganha moldura clara.
- Personagens: nome, "Nível n", figura parada (`static` virada para a tela) com as cores; moldura no escolhido. Apagar:
  primeiro clique no X avisa ("Clique de novo..."), o segundo manda `AD<id>|` (resposta secreta vazia; o servidor exige
  a resposta a partir do nível 20 e responde `ADE` quando recusa).
- Apelido: o login manda `AlEr` quando a conta não tem apelido; a tela de apelido manda o apelido como linha inteira;
  `AlEr` de novo = igual ao nome da conta, `AlEs` = inválido ou usado.
- Fila: `Af<posição>|<total>|...` com posição maior que zero mostra a fila; sair fecha a conexão.
- Jogo: as últimas 5 falas no chat; vida, PA e PM (na luta, os do lutador); botões de luta só na luta (rótulo "Pronto"
  no posicionamento, "Passar" no turno); relógio com a fração do turno; ícone de cada feitiço da barra
  (`feiticos/icons/<feitiço>`, 24 px; sem ícone, as três primeiras letras do nome); moldura no feitiço escolhido.
  Clique no espaço da barra escolhe o feitiço; clique em passar/pronto age como Enter na luta; clique num botão de
  janela abre ou fecha a janela (`17-personagem.md`). Nome do mapa no canto de cima.

## 4. Efeitos de feitiço na cena

`GA;300;<lançador>;<feitiço>,<célula>,<animação>,<nível>,...`: o número de animação abre `feiticos/<animação>` (folha e
`efeito.json`). O efeito toca uma vez, pelo relógio, com os eventos da folha (som, `fim`/`remover` encerram), no máximo
5 s. Lugar (a conferir): `linha_do_tempo` e `particulas` na célula alvo; `orientado` na célula alvo, ou na do lançador
quando só recebe a origem, girado para o alvo no quarto de volta mais próximo quando recebe ângulo. As partículas
(clipes criados por código) não são executadas: só a animação raiz.

Partículas (24/11/2026, primeiro executor; `retro_game::particles`, usado por `retro_game::effects`): para um efeito
`particulas` com `clipes_criados`, cada nome vira a animação de mesmo nome da folha (uma cópia por clipe, três cópias
cada), emitida na célula alvo, com direção sorteada numa semente fixa do efeito (o número da animação). Cada partícula
anda em linha reta, a cada quadro, e some ao fim da vida; o efeito só sai da cena quando a raiz acabou e não resta
partícula. O relógio é o do jogo: quadros = (tempo − início) × 12 / 1000, sem relógio real, então o estado de um quadro
depende só da emissão e do tempo. Valores nossos, a conferir com o original (no código do Flash, não no pacote):
- 3 cópias por clipe; no máximo 64 vivas ao mesmo tempo;
- vida de 12 a 24 quadros; velocidade de 1 a 3 pixels de cena por quadro; direção sorteada, sem gravidade;
- opacidade cai linearmente de 1 a 0 com a idade.
Não feito: os 76 efeitos que só sorteiam números (quadro ou posição inicial) e o que o original faz com a origem e o
destino das partículas; emissão ao longo do tempo (aqui é só no início). Quadro de conferência:
`client --shot <pasta> --map 6825 --fight --efeito 2012 --time 1000 --only feitico` (efeito 2012: fumaça criada por
código; `--time` obrigatório, porque o início do efeito é `tempo − 250 ms` e com 0 o efeito ficaria no quadro 0).
No quadro, a diferença para o padrão fica na área da célula alvo; a fumaça ainda é pouco visível e precisa de olho do
autor.

Raiz de um quadro só (23/11/2026): mais da metade dos arquivos de efeito (151 de 273) tem a linha do tempo principal com
um único quadro; quem anima são os clipes colocados nela, que no Flash têm a sua própria linha do tempo e continuam
tocando. O conversor agora desenha essa raiz pelo tempo das peças de dentro (o maior número de quadros entre os clipes
colocados, olhando também os clipes dentro deles, com teto de 240), e o `efeito.json` traz essa duração. No jogo nada
muda: a folha passa a ter os quadros, e o efeito toca uma vez e acaba no último. Os que continuam com um quadro só (24)
não têm clipe animado dentro, ou animam só por código (partículas).

## 4b. Linha do tempo da luta

A fila de turnos no canto de baixo à direita, sobre o mapa. O molde `UI_Timeline` só traz o componente (no canto, em
727, 390), as setas de rolar e os números de volta; os retratos o original cria por código:

- Um retrato por lutador vivo, na ordem dos turnos (`GTL`), lado a lado: cada um ocupa 34 pontos, e o último termina no
  componente, então a fila cresce para a esquerda. Um lutador morto sai da fila e os outros andam.
- O retrato é a arte `TimelineItem` (30 × 35): por dentro, a figura do lutador na animação parada de lado, espelhada e
  a 80%, com os pés em (15, 32), recortada na área clara do retrato; na faixa da direita, a vida, como barra vertical
  que cresce de baixo para cima na proporção vida ÷ vida máxima, na cor da equipe (vermelho para a primeira,
  azul para a segunda).
- O ponteiro (`TimelinePointer`, com a seta em cima) fica atrás do retrato de quem está jogando, emoldurando-o.
- A conferir e a fazer: invocações (o original as põe menores, a 80%, dois pontos abaixo, ligadas ao dono por um fundo
  próprio); o ponteiro deslizando de um retrato a outro; clique num retrato abrindo a ficha do lutador; passar o mouse
  destacando o lutador no mapa; rolagem quando a fila não cabe.

## 4c. Desafios da luta

Os desafios (`Gd<desafio>;…`, e `GdOK`/`GdKO` quando se decidem) aparecem no alto à esquerda: o molde
`UI_FightChallenge` traz só o botão de abrir e fechar (em 9,5, 49); embaixo dele, uma coluna com um ícone por desafio,
o primeiro 15 pontos abaixo do botão e os seguintes a cada altura de ícone mais 6. O ícone sai do idioma de desafios
(`fightChallenge`: nome, o que pede e o número do ícone) e da arte `clips/challenges/<número>` (40 × 41), convertida
nesta volta; sobre ele, quando o desafio se decide, a marca `ChallengeOK` (cumprido) ou `ChallengeKO` (perdido). Sem
desafio, nada aparece.

A ficha do desafio: com o ponteiro sobre um ícone da coluna, abre ao lado dele uma ficha desenhada por código, com o
nome do desafio (do idioma), o que ele pede (quebrado em linhas curtas) e, já decidido, a linha "Desafio cumprido" ou
"Desafio perdido". Ela tem preferência sobre a ficha do lutador e usa o mesmo desenho dela (`windows::draw_card`).

O botão do molde alterna a coluna: clicar nele fecha ou abre (estado `challenges_closed` na tela); fechada, só o botão
fica, sem ícones nem ficha, e clicar de novo abre. Falta: a ficha do desafio ao clicar (`FightChallengeViewer`; hoje a
ficha abre ao passar o ponteiro) e o brilho do desafio recém-decidido.

## 4d. Ficha do lutador

Com o ponteiro sobre um lutador, na casa dele no mapa ou no retrato da linha do tempo, abre ao lado do ponteiro uma
ficha desenhada por código (o original também a desenha por código, fora dos moldes): o nome (de um monstro, pelo
idioma de monstros a partir do número do modelo), a vida, os PA e os PM, e um efeito duradouro por linha (`GIE`), com
o texto do idioma de efeitos (`#1`, `#2`, `#3` trocados pelos valores; a parte `{~1~2 x}` só quando há o segundo
valor) e os turnos que faltam. A ficha fica dentro da tela. O ponteiro chega como evento próprio da janela (mover o
mouse sem apertar).

A conferir e a fazer: o desenho exato da ficha do original (cores, fonte, posição), os ícones de estado.

## 5. Quadros para o autor (`client --shot`)

`tela-entrada.png` (entrada pelo pacote, conta digitada), `tela-personagens.png` (um personagem com a figura do
quadro), `mapa-<n>.png` (mapa com a barra de jogo do pacote) e, com `--fight`, `luta-<n>-posicionamento.png` e
`luta-<n>-turno.png` (alcance do feitiço e um efeito de feitiço tocando no monstro: a primeira animação de
`feiticos/` do pacote).

## 6. Regras conferidas com a arte real (20/11/2026)

Achadas ao gravar os primeiros quadros com o pacote de dados real; cada uma tem o seu lugar no código.

- **Máscara** (`mascara_ate` no molde): uma peça que é máscara não é desenhada; as peças das profundidades seguintes, até
  a que ela indica, só aparecem dentro da caixa dela (a faixa ilustrada da entrada). O recorte é pela caixa, não pelo
  contorno da forma.
- **Cor-chave**: a arte do programa traz em magenta puro os pontos que o estilo do componente pinta. Na pele de um
  botão, esses pontos tomam a cor de fundo do estilo (`bgcolor`, ou `bgdowncolor` apertado); sem cor no estilo, branco.
  Borda e realce do estilo ainda não são pintados à parte.
- **Estado inicial da tela** (`hidden` em `ui_roles`): cada tela esconde, ao abrir, as peças dos seus outros estados
  (painel de detalhes, alertas, servidor de teste, conexão automática, máscaras auxiliares). A lista é dado, por
  seletor; a tela de entrada, a de personagens e a barra de jogo estão preenchidas, as outras não.
- **Textos fixos** (`labels` em `ui_roles`): rótulos e botões recebem o texto do idioma do pacote pela chave (textos
  soltos, `lang`), e um texto nosso quando a chave falta.
- **Rótulo-padrão de botão**: o texto `Label` do molde é o valor de fábrica do componente; só aparece em botão cujo
  estilo tem estilo de rótulo.
- **Fontes** (`fonte-1`, `interface/programa/loader/fontes/<Fonte>-<tamanho>.json` + `.png`): um atlas de glifos por
  fonte embutida e tamanho (glifos brancos, a transparência é a cobertura; por glifo: posição e tamanho na página,
  deslocamento a partir da caneta e avanço). O estilo dá fonte e tamanho (`labelfont`/`labelsize` ou `font`/`size`); as
  fontes do sistema (`_sans`, `verdana`) usam a fonte simples. Sem o atlas, vale a fonte 8 × 8 embutida.
- **Campo de texto do molde** (`texto_editavel`): traz o próprio formato nos parâmetros (`alinhamento`, `cor_texto`,
  `tamanho_texto`, `fonte`); vale quando o componente não tem estilo (vida, pontos de ação e de movimento).
- **Fundo de componente composto**: o parâmetro `background` de um composto (mostradores de pontos) é desenhado atrás
  das suas partes.
- **Pedestal de personagem**: a figura fica em pé com os pés na origem do primeiro carregador do molde do pedestal,
  ampliada 1,8 vez; o "?" só aparece no lugar vazio; o destaque do pedestal marca o escolhido; o botão de reiniciar e o
  contador de mortes são de servidores especiais.

- **Linhas de lista**: uma lista ou grade com desenhista de linha (`cellRenderer`) desenha, para cada entrada, o
  molde da linha no seu lugar (altura `rowHeight`), recortado na caixa da lista; a lista é uma caixa esticada pela
  colocação, as linhas mantêm o tamanho próprio. Os desenhistas citados nos parâmetros também são moldes do pacote.
- **Cor-chave com luz e sombra**: os pontos mais claros e mais escuros que o magenta puro (bordas da pele) tomam a cor
  do estilo clareada ou escurecida na mesma medida.
- **Estilo pelo nome**: um estilo de rótulo que falta na tabela é lido do próprio nome (cor, alinhamento, tamanho,
  negrito).
- **Pele em três partes**: a pele desenhada em duas pontas e um meio, separados por colunas vazias na arte (botão
  comum, caixa de escolha, aba), mantém as pontas na proporção e estica só o meio; as outras esticam inteiras.
- **Área de texto** (`TextArea`): quebra o texto em linhas que cabem na largura, a partir do topo, respeitando as
  quebras do próprio texto.
- **Um papel, vários componentes**: o mesmo papel pode apontar para mais de um componente e todos recebem o mesmo
  conteúdo (a fila repete o texto em quatro cópias escuras ao redor da clara: é o contorno).
- **Cartão de servidor**: o destaque do escolhido é uma caixa colorida que só aparece como borda em volta da
  ilustração do servidor (`ilustracoes/servers/<id>`); o destaque segue escondido e o escolhido ganha uma moldura. Servidor sem ilustração no pacote fica sem figura no cartão. A marca
  de população e o seu texto começam escondidos.
- **Criação**: o nome longo da classe e a figura dela (dez vezes o número da classe, mais um para a feminina) no
  visor; as partes do passivo de evento ficam escondidas.

Estado inicial e textos preenchidos (conferidos pelos quadros): entrada, servidores, personagens, criação, apelido, fila e
barra de jogo. `client --shot` grava também `tela-servidores.png`, `tela-criacao.png`, `tela-apelido.png` e
`tela-fila.png`.

A conferir: o seletor de classes da criação (carrossel com as ilustrações) e o seletor de cores ainda não são do
pacote, vale a lista de reserva; a ilustração dos servidores está no pacote desde 23/11 (601, 612, 613 e 614; o 616 não tem arte no cliente); os botões de PvP e de montaria da barra aparecem por nível do personagem (hoje ficam escondidos); a faixa
dos ovos da entrada depende das notícias; o efeito de feitiço cuja animação-raiz tem um quadro só precisa do executor
das partes internas (não feito).

### Cores das partes de um botão (abas)

O fundo de um botão é feito de três partes (esquerda, meio e direita). Dentro de cada uma o original tem peças com
nome (`bg`, `border` e outras) e pinta cada peça, inteira, com a cor do estilo do botão de mesmo nome: `bgcolor` e
`bordercolor` com o botão solto, `bgdowncolor` e `borderdowncolor` com ele apertado; peça sem cor no estilo fica como
foi desenhada. Na maioria dos fundos essas peças estão desenhadas em magenta, e a regra da cor-chave faz o mesmo
papel. Nas abas (`ButtonTabUp`, `ButtonTabDown`) não: o fundo vem num degradê de laranja-escuro (vermelho três vezes o
verde, sem azul, o tom cheio é `#993300`) e a borda em cinza `#cccccc`, porque a conversão achatou as peças com os
nomes. Regra aplicada às artes de aba: o tom do fundo recebe a cor de fundo do estilo, com o mesmo sombreado; o cinza
da borda recebe a cor de borda; o resto (o filete vermelho da beirada) fica como está. O certo a longo prazo é o
conversor guardar as peças com nome como máscara.

## 7. Como se testa

Pacote sintético com arte própria e moldes no formato do conversor (`retro_game::synthetic_ui`): o que fica onde
(pele esticada, ícone centrado, cor do retângulo pela transformação, texto na cor do estilo), papéis, cliques, apelido,
fila, apagar, barra de jogo, efeitos (`retro-game/tests/pack_ui.rs`, `shot.rs`; `client/tests/headless_fight.rs` usa a
barra do pacote para escolher o feitiço e ficar pronto e confere o efeito desenhado). Contra os moldes reais: só a
estrutura (`real_templates.rs`). A arte real foi aberta no Mac do autor em 20/11/2026 (§6); a igualdade ponto a ponto
com o original continua sendo conferência do autor.

## 8. Chat, menu, opções, atalhos e código da porta (`retro_game::menus`, 17/12/2026)

Sete telas que não são janelas do personagem, cada uma com **tabela** (molde, controles por seletor, o que esconde ao
abrir), **leiaute** medido do molde (`MenuLayout`: caixa de cada controle, controle sob um ponto, preenchimentos) e
**estado** que responde a um controle com uma `Action` (sem janela, sem desenho): `Chat` (e `ChatFilters`, `Smileys`),
`UI_Options`, `UI_MainMenu`, `UI_Shortcuts`, `UI_KeyCode`, `MouseShortcuts`. Os 34 moldes em uso estão em
`menus::MOLDS` (as telas, a linha da lista de atalhos, os quadros de casa da barra, as células do código, os cinco ícones
do menu, o aviso de linha do chat, o ícone do filtro 0 e a linha do painel de efeitos que substitui o chat na luta).

- **Chat**: nove botões de filtro (números 0, 2 a 8 e 10; o 1, erros, não tem botão); os padrões são os do idioma
  (`C.CHAT_FILTERS`: tudo ligado, menos o comércio). Cada canal cai num filtro (`*` comum, `$ # F T` privado, `%` guilda, `!`
  alinhamento, `?` recrutamento, `:` comércio, `^` novatos). O painel de smileys abre e fecha; com a opção
  `AUTOHIDESMILEYS` fecha sozinho depois de uma escolha. Sentar é o emote 1. Os botões especiais (1 e 2), a ajuda dos
  comandos e a máscara do painel de luta ficam escondidos ao abrir.
- **Menu principal**: opções, sair (seleção de personagem, desconectar ou sair), manual, bug e assinar; bug e assinar
  dividem o mesmo lugar, e só um aparece (assinar, que é o caso de quem não é assinante; o porte não tem contas assinantes).
  As dicas vêm de `MAIN_MENU_*`.
- **Opções**: três abas (geral, áudio, exibir; textos de `OPTIONS_*`) e 33 opções de marcar (`OPTION_DEFS`), com rolagem;
  as de número ou escolha (`DISPLAYSTYLE`, `POINTS_STYLE`, `CREATURESMODE`, `MOVABLEBARSIZE`, qualidade, cache) ficam
  para depois. **A conferir**: a aba de cada opção e o valor inicial (o molde dá os lugares e o idioma dá os nomes).
- **Atalhos**: o idioma `shortcuts` (tipado em `retro_data::typed_lang::Shortcuts`: 77 ações, 8 grupos, 9 tipos de
  teclado, 617 teclas) agrupa a lista pela posição do grupo; clicar numa tecla pede outra (Esc desiste, tecla de outra ação
  é recusada com `SHORTCUT_ALREADY_IN_USE`, senão vira o atalho, com `Ctrl+` e `Shift+` no nome); o botão de padrões e a
  escolha do teclado perguntam antes (`SHORTCUTS_RESET_TO_DEFAULT`) e só trocam depois do sim. Padrão: teclado 3
  (`SHORTCUTS_DEFAULT_SET`). Os campos `o` e `s` do idioma ficam sem uso (significado não confirmado).
- **Código da porta**: oito dígitos (spec 54 §1), um botão por símbolo de 0 a 9, cursor que anda (setas) e apaga a casa
  (espaço, Del); validar só com as oito casas, "nenhum código" manda `None`.
- **Barra de atalhos móvel** (`MouseShortcuts`): duas fileiras de sete casas; as duas abas medem zero no molde (o tamanho
  é posto por código), por isso o estado aceita `Control::SlotTab` mas a tabela não as tem.

Falta ligar: o desenho dessas telas no `Ui` (hoje as tabelas, o leiaute e os preenchimentos estão prontos e provados contra
os moldes reais; o `Ui` ainda usa o chat e a barra do `UI_Banner`), a gravação das opções e dos atalhos, e os pacotes de
chat (S5b). Testes: `retro-game/tests/menus.rs` (estados sempre; moldes reais com `DOFUS_RETRO_DADOS`).

### 8.1 Desenhadas no `Ui` (T275, 18/12/2026)

`retro_game::menu_ui::MenuUi` (campo `Ui::menus`) junta o estado de cada tela de `menus` (`ChatBox`, `Options`, `MainMenu`,
`ShortcutsWindow`, `KeyCode`, `SlotBar`) com o leiaute medido do molde e desenha tudo por `template::draw`, sem lógica de
pixel: o `Ui::scene` só empurra os itens na lista de desenho. O **chat** é desenhado sozinho no lugar do `_cChat` do
`UI_Banner` (a cópia do banner fica escondida), com as linhas que os filtros deixam passar (`line_filter`: canal da linha,
aviso do jogo é informação), o ícone `FilterIcon0` sobre o filtro 0 e o painel `Smileys` quando aberto. As outras telas são
**janelas empilhadas** (`Ui::toggle_menu(Kind)`): ficam centradas, menu principal no canto de cima à direita, barra de
atalhos acima do banner; o menu principal põe seus 5 ícones sobre os botões, e o código da porta, seus 10 símbolos. Um
clique dentro de uma tela vai ao estado dela (`MenuUi::click`) e o que sai de lá vira pedido: filtro 4 a 8 liga ou desliga o
canal (`C::Channel`), emote vai por `C::UseEmote`, sair vira `Request::Disconnect`, fechar fecha, "opções" troca o menu pelas
opções. Teste: `retro-game/tests/menu_ui.rs` (pacote real; confere os textos da lista de desenho e o estado depois do clique,
sem janela e sem imagem). **Falta:** os moldes de parte (linha de atalhos, quadros da barra, células do código, aviso de
linha, `ChatFilters`, linha de efeitos), escolha por célula nas grades de smiley e emote, e a gravação de opções e atalhos.

### 8.2 Inventário, ficha de item e jogos de equipamento no `Ui` (T276, 18/12/2026)

`retro_game::items_ui::ItemsUi` (campo `Ui::items`, `Ui::toggle_items`) desenha por `template::draw` e liga ao estado do cliente
(mochila, itens vestidos, efeitos do item, lang) as telas abaixo; um clique volta ao modelo de estado e vira pedido
(`MoveItem`, `UseItem`). Quais controles são quais foi lido dos nomes do pacote e **falta o autor conferir**.

- **Ficha** (`UI_ItemViewer`, e os moldes `ItemViewerLite` e `ItemViewerBigLite` como variantes de janela): nome, tipo, nível,
  descrição, ícone, botão de ação (equipar, desequipar, usar, pelo `InventoryPanel`), três abas. Efeitos: o painel
  `ItemViewerEffects` com uma linha por efeito (`effect_lines`: id e valores em hexadecimal, texto do idioma de efeitos);
  características e condições: uma linha de `ItemViewerItem` por item (o cliente não guarda condições do item). Preço, barra
  de etéreo e marca de duas mãos ficam escondidos (só loja os preenche). Dentro da janela do inventário, o molde `ItemViewer`
  é desenhado sobre o visor vazio, com o item escolhido, e o contorno do encaixe onde o item vai (`UI_InventoryContainerHighlight`;
  a variante `TripleFramerate` quando já há outro item lá, que seria trocado).
- **Visor da mochila** (`GridInventoryViewer` em grade e `ListInventoryViewer` em lista): botões de filtro por tipo (a tabela
  `group_of` leva o número do tipo do lang a equipamento, outros, recursos, pedra de alma, runas, cartas ou missão; o sétimo
  botão sem nome foi lido como missão), célula com fundo (`UI_InventoryGridBackground`, ou `UI_ExchangeGridBackground` com uma
  troca aberta) e destaque no escolhido, linhas pelo molde `ListInventoryViewerItemNoPrice`, `KamaSymbol` e `PlayerWeight` pela
  carga. O primeiro clique numa célula escolhe, o segundo veste ou usa.
- **Busca** (`UI_InventorySearch`): campo de texto com o teclado, lista dos itens (vestidos também) cujo nome tem o texto, botão
  de ver abre a ficha.
- **Jogos de equipamento** (`UI_CustomSet`, `UI_CustomSetEdit` e os 3 `UI_CustomSetContainer*`): dez lugares; salvar guarda o que
  está vestido (posição e modelo), carregar pede `MoveItem` para cada peça que não está no lugar, editar muda nome e ícone
  (uma das peças), apagar esvazia o lugar. **Falta gravar** os jogos (hoje só na memória do cliente).
- **Aviso de item ganho** (`UI_ItemFound`): aparece 4 s depois de `OAKO`.

Também nesta volta: o `Ui` desenha a linha de atalhos pelo molde `UI_ShortcutsItem` (descrição e as duas teclas nos botões), os
quadros da barra de atalhos (`UI_ShortcutsPanelContainer*`, destaque no último usado) e as células do código da porta
(`UI_KeyCode*`, cursor e último símbolo). Testes: `retro-game/tests/items_ui.rs` (pacote real; lista de desenho, sem janela e
sem imagem). **Falta:** `UI_Gifts` e `UI_GiftsSprite`, `UI_ChooseItemSkin`, `LivingItemsViewer`, `BuffViewer`, os seletores e o
`UI_MakeMimibiote`.

### 8.3 Ofício, bancada, guilda, casa e montaria no `Ui` (T277, 18/12/2026)

`retro_game::window_ui::WindowUi` (campo `Ui::panels`, `Ui::toggle_panel`) desenha por `template::draw` e liga ao estado do cliente
as telas abaixo; um clique volta ao modelo de estado e vira pedido. Quais controles são quais foi lido dos nomes do pacote e
**falta o autor conferir**. As telas que o servidor abre (casa, estábulo, descrição de montaria, venda do cercado, fim da troca)
abrem e fecham por `WindowUi::message`; as outras, por `toggle_panel`.

- **Artesãos** (`UI_CrafterList`, linha `CraferListItem`, `UI_CrafterCard`): as linhas do livro (`EJ`, guardadas em `GameState::book`)
  na grade, uma por artesão (nome, nível, ofício, mapa, na oficina, opções, vagas); o combo anda pelos ofícios do livro; o primeiro
  clique numa linha a escolhe e o segundo abre o cartão, com as três condições do serviço (bits 1, 2 e 4 das opções) nos botões.
- **Receita** (`CraftViewerCraftItem`): a receita da bancada aberta (`CraftPanel`), ícone do item feito e um quadro por ingrediente.
- **Bancada com jogador** (`UI_SecureCraft`, arte de célula `UI_SecureCraftGrid*`) e **forjamagia** (`UI_ForgemagusCraft`, arte de
  quadro `UI_ForgemagusContainer*`): o que está na bancada (`craft` ou a troca), a mochila em grade, o que o outro pôs; clique na
  mochila põe 1 (`EMO+`), clique no que está na bancada tira (`EMO-`), pronto é `EK`, fechar é `EV`; a forjamagia tem item, runa e
  assinatura em quadros e o botão de limpar tira tudo.
- **Guilda:** `UI_CreateGuild` (nome digitado, lista de 16 brasões por aba de fundo e de símbolo, cor pelo seletor, `Emblem` sobre o
  brasão; criar manda `gC` só com nome de 3 letras ou mais e fundo e símbolo escolhidos), `UI_GuildMemberInfos` (cargo, parte da
  experiência de 10 em 10 até 90 e os 12 direitos da spec 53 §1.2, o líder já vem com todos; modificar manda `gP`),
  `UI_GuildHouseRights` (os 8 bits da spec 54 §1.9 em 4 grupos; validar manda `hG<número>`) e `UI_TaxCollectorStorage` (os coletores
  da guilda, lidos de `gITM` em `GameState::guild_panels`, na lista da esquerda e a mochila na da direita; recolher manda `gF`).
- **Casa:** `UI_HouseSale` (aberta por `hCK`/`hSK`, fechada por `hV`; dígitos do preço; validar, cancelar e fechar pelas respostas de
  `window_panels::on_house_sale`) sobre `UI_HouseIndoor`, que não tem nenhum componente no pacote.
- **Montaria:** `UI_Mount` (a montaria vestida, de `Re+`: nome, nível, barras de energia, experiência, maturidade e amor; montar
  `Rr`, renomear `Rn`, parte da experiência `Rx`), `UI_MountStorage` (estábulo e cercado, cada montaria pela linha
  `MountStorageMountItem`; para o cercado `Efp`, para o estábulo `Efg`), `UI_MountParkSale` (preço; `Rs` ou `Rv`),
  `UI_MountViewer` (a descrição de `Rd`) e `UI_MountAncestorsViewer` (desenhado, sem os antepassados: o cliente não os guarda).
- **Estado novo no cliente:** `window_panels::HouseInfo` (`h`), `GuildPanels` (`gITM`, `gIB`) e `mount_panels::MountState::equipped`
  com `mount_panels::sheet` (lê o pacote da montaria).

Testes: `retro-game/tests/window_ui.rs` (pacote real; lista de desenho e estado depois do clique, sem janela e sem imagem). **Falta:**
os 3 `UI_StatsJobContainer*`, as abas de bônus, coletores, cercados e casas de `UI_Guild`, o cartão da montaria no estábulo, o
conteúdo do baú do coletor, o seletor de cor do brasão de verdade (hoje o clique escolhe pela posição) e a tecla de abrir cada tela.

## 9. Janela de conquista (`retro_game::conquest`, 18/12/2026)

O molde `UI_Conquest` (742 × 432, a janela marrom em 492,28) tem os controles `_btnTabStats`, `_btnTabZones`,
`_btnTabJoin`, `_btnClose`, `_lblTitle` e `_ctrAlignment`; os rótulos de dentro têm nomes de bytes sem sentido, então só os
de nome legível entram. O que cada controle faz foi lido dos nomes e **falta o autor conferir**. O modelo
(`ConquestWindow`) tem três abas: estatísticas (lado, patente, honra, desonra e asas, da ficha `As`), zonas (fatia do mundo e
da área, e bônus: `Cb`, `CB`; o mapa `CW` fica guardado) e entrar (estado do prisma, `CIJ`). Abrir uma aba pergunta ao servidor
o que ela mostra (`ConquestWindow::questions`); o estado do cliente guarda lado (`ZS`, `ZC`), custo das asas (`GIP`) e as
respostas da conquista. Textos em `texts.rs` (pt-BR). Falta ligar o desenho no `Ui`. Teste: `retro-game/tests/conquest.rs`
(modelo sempre; os controles contra o molde real com `DOFUS_RETRO_DADOS`).

## 10. Inventário, ofício, guilda, casa, viagem e lojas (`retro_game::window_panels`, 18/12/2026)

Segundo terço das telas: 78 moldes do pacote entram em uso (de 85 para 163 de 295). Famílias: inventário e fichas de item
(`Inventory*`, `ItemViewer*`, listas de itens, grades de troca, `ChooseItemSkin`), jogos salvos (`CustomSet*`), ofício
(`Crafter*`, `SecureCraft*`, `Forgemagus*`, peças de `StatsJob`), guilda (`GuildHouseRights`, `GuildMemberInfos`,
`CreateGuild`, brasão, baú do coletor), casa (`HouseSale`, `HouseIndoor`), montaria (peças), viagem (`Waypoints*`,
`Subway*`, `PayZone*`) e lojas (`BigStore*`, `PlayerShop*`). Cada molde abre e mede no teste de leiaute; 13 telas principais
têm os controles nomeados conferidos contra o pacote (`SCREENS`).

Estado guardado: a lista de zaaps (`WC`, primeiro campo é o ponto de salvamento) e de zaapis (`Wc`) com fechamento (`WV`,
`Wv`) e recusa (`WUE`); clicar numa linha manda `WU<mapa>` ou `Wu<mapa>`. A lista de casas da guilda (`gIH`) guarda casa,
dono, coordenada (pode vir vazia) e direitos; clicar manda `gh<casa>`. A venda da casa lê o preço digitado (só dígitos; vazio
é zero, que tira da venda): validar manda `hS<preço>`, cancelar e fechar mandam `hV`. Textos em `texts.rs` (pt-BR).
Falta ligar o desenho no `Ui`, os filtros do inventário por tipo e os painéis que o servidor ainda não manda (direitos da
casa da guilda, jogos salvos). Teste: `retro-game/tests/window_panels.rs`.

## 11. O resto dos moldes (`retro_game::extra_panels`, 18/12/2026)

Último terço das telas: 182 moldes entram em uso e fecham os 295 de 295 (a pasta do pacote tem 351 arquivos; todos têm dono e o
teste `every_template_of_the_pack_is_in_use` confere). Famílias: `Ask*` (26), `Popup*` (7), banner (20), cartas (8), `Quests*`
(8), conhecimento e ajuda (7), `Temporis`, tutorial, cinematic, documentos e recompensas (11), fim de luta `GameResult*` (12),
feitiços, efeitos e fichas (26), login, servidores e espera (22) e peças soltas (35). Três moldes não têm componente próprio
(`UI_Indicator`, `UI_IndicatorLight`, `DefaultCellRenderer`): a arte entra em tempo de execução.

Modelos ligados ao estado do cliente: convite de guilda (`gJ`) e de grupo (`PI`) viram a pergunta sim/não (`ask_from`: sim manda
`gJK`/`PA`, não manda `gJE`/`PR`); a quantidade (`Quantity`) guarda só dígitos e prende o valor entre mínimo e máximo; a busca da
base de conhecimento exige todas as palavras; as abas do `Temporis`; o documento aberto (`dCK`, `dV`, `GameState::document`) com
página e fechamento (`DocumentClose`); e a tabela dos ícones do banner e da janela que cada um abre. 23 janelas principais têm os
controles nomeados conferidos contra o pacote (`SCREENS`). Textos em `texts.rs` (pt-BR). Falta ligar o desenho no `Ui` e os pacotes
que o servidor não manda (cartas, Temporis). Teste: `retro-game/tests/extra_panels.rs`.

## 12. Viagem, lojas e mundo (`retro_game::travel_ui`, 18/12/2026)

O `Ui` desenha 25 moldes por `template::draw`, no campo `Ui::travel`, na ordem em que as telas abrem (a mais nova por cima). Os textos vêm do estado do cliente e de `texts.rs` (pt-BR); o clique volta ao modelo de estado e vira pedido. As telas que o estado do jogo abre e fecha sozinhas: lista de zaap e de zaapi (`GameState::waypoints`), metrô (`Subway`, vindo de `Wp`), mercado de compra e de venda (`GameState::market`), banca de outro comerciante e a própria banca (`GameState::stand`, `seller`) e a faixa do grupo (`GameState::party`). As outras abrem por clique: busca por nome e de almas, aviso e imagem da zona paga, e o explorador do mundo.

- **Zaap e zaapi** (`UI_Waypoints`, linha `UI_WaypointsItem`, 25 px por linha): nome da sub-área, coordenadas e preço da lang, seta na linha do mapa atual, ícone de localizar, ponto de salvamento no rodapé ou a recusa. Clicar numa linha manda `Wu`/`Wc`-par (`ZaapUse`/`ZaapiUse`); fechar manda `ZaapLeave`/`ZaapiLeave`.
- **Metrô** (`UI_Subway`, `UI_SubwayItem`): prismas de `Wp<mapa>|<mapa>;<custo>|...`, `*` no lugar do custo é prisma em luta e não responde ao clique. O servidor ainda não executa a viagem de prisma: o clique manda `ZaapiUse` como provisório.
- **Zona paga** (`UI_PayZone`, `UI_PayZoneIcon`, `UI_PayZoneDialog2`, `UI_PayZoneDialog`): o ícone abre o aviso, o botão de mais informações abre a imagem, um clique nela fecha. O servidor não manda nada sobre a zona paga: o cliente guarda só o sinal `TravelUi::pay_zone`.
- **Mercado** (`UI_BigStoreBuy` com `Categories` e `PriceItem`, `UI_BigStoreSell`, `Search`, `SearchFullSoul`): o tipo gira entre as categorias do `ECK`, a lista de modelos pede linhas e preço médio, cada linha mostra o menor preço por lote (1, 10, 100) e a coluna clicada compra o lote (`EHB`); a venda põe um objeto da mochila no lote e no preço digitados, mostra a taxa (`info.fee`) e tira um anúncio da conta; a busca lista os modelos cujo nome contém o texto, no tipo aceito pelo mercado.
- **Bancas** (`UI_PlayerShop`, `UI_PlayerShopModifier`): comprar uma unidade da linha escolhida (`ShopBuy`); na própria banca, pôr da mochila (`StoreAdd`), mudar o preço da linha escolhida (o servidor trata `StoreAdd` de um objeto já posto como troca de preço), tirar (`TradeItem`) e sair do ar (`MerchantTax`).
- **Grupo** (`UI_Party`, `UI_PartyItem`, `UI_PartyItemInfo`): um item por membro, líder primeiro, rosto pelo sprite e cores, barra de vida; o botão de abrir e fechar recolhe a faixa; o botão de sair manda `PartyLeave`. O convite continua pelo painel de reserva.
- **Explorador do mundo** (`UI_MapExplorer`, `Flag`, `Rectangle`, `SelectRectangle`): retângulos de 40 por 23 px em volta do mapa do personagem (`WorldMap::around`), bandeira no mapa atual, clique escolhe o mapa e mostra sub-área, área e coordenadas; centrar volta ao mapa atual. Sem zoom nem arrastar. `Emotes` abre o molde `Smileys` (o pacote não tem `UI_Emotes`).

As duas variantes `UI_BigStoreBuy_TripleFramerate` e `UI_PayZoneIcon_TripleFramerate` não têm desenho próprio. Quais controles são quais foi lido pelos nomes do pacote e fica **a conferir pelo autor**. Teste: `retro-game/tests/travel_ui.rs`.

## 13. Perguntas, popups, banner, cartas, ajuda e documentos (`retro_game::help_ui`, 18/12/2026)

O `Ui` desenha 78 moldes por `template::draw`, no campo `Ui::help`, por cima da viagem e das lojas. Os textos vêm do estado do cliente e de `texts.rs` (pt-BR); o clique volta ao modelo de estado (os modelos de `extra_panels`: a pergunta, a quantidade, a busca, o documento, as abas) e vira pedido. O estado do jogo abre e fecha sozinho a pergunta de convite (`GameState::guild_invite`, `party_invite`) e o documento (`GameState::document`); o resto abre por chamada (`HelpUi::ask`, `ask_quantity`, `play_cinematic`, `open`, `Ui::toggle_help`).

- **Perguntas** (`Ask*`): a janela do molde (`UI_AskYesNo` etc., 300 por 150, no meio da tela) e o conteúdo (`...Content`) pendurado nela, 20 px abaixo do topo e centrado; a pergunta toma todos os cliques. Sim e não mandam o que a pergunta traz (`Prompt::on_yes`, `on_no`); a linha de `AskYesNoIgnore` manda o ignorar e depois o não. Convite respondido não volta enquanto o estado o guarda. Mensagem privada manda `Whisper` (vazia não sai) ou `FriendAdd`; apelido manda `ChooseNickname`; o alerta do servidor guarda a caixa de não mostrar de novo. O menu principal, a pergunta secreta e o atalho personalizado só fecham (sem pedido de protocolo para eles). `UI_AskGameBegin`, `UI_AskLinkWarning`, `UI_AskReportMessage` e `UI_AskPayZoneInfosContent` têm janela própria no molde.
- **Quantidade e hexadecimal** (`Popup*`): o número fica entre os limites (`extra_panels::Quantity`), digitar e `Mín.`/`Máx.` mexem nele, o `OK` manda `DropItem`, `DestroyItem`, `ShopBuy` ou `ShopSell` (`QuantityFor`) e `UI_PopupQuantityOk` vai sobre o botão. A versão com descrição mostra o texto acima. O hexadecimal guarda só dígitos hexadecimais.
- **Banner** (`UI_Banner`): os 10 ícones sobre os botões, o comando de chat sobre o botão de ajuda, cinco quadros de feitiço (fundo e borda, destaque sob o ponteiro) nas marcas `_ctrCC` e `_ctr1` a `_ctr4`, e o círculo do meio: a bússola apontando para o lado dominante do destino de `IC` (quartos de volta, o molde aponta para cima) ou o relógio (ponteiros em quartos de volta, `HelpUi::clock`; sem hora, a bússola sem seta).
- **Base de conhecimento** (`UI_KnownledgeBase`, linhas `Category` e `Item`): lang `kb` lida para `retro_data::typed_lang::KnowledgeBase` (`KBC`, `KBA`, `KBT`); categorias (50 px por linha), artigos (25 px), texto do artigo e busca por todas as palavras do título e das palavras-chave; o título do alto volta um passo. **Dicas** (`UI_Tips`, `UI_FloatingTips`) giram pelas dicas `KBT`; o saiba mais abre a base. `Help` e `HelpWithBack` vão nas linhas dessas duas janelas.
- **Documentos**: `documentos/pt_<número>_*.json`, lido uma vez; o tipo escolhe `UI_DocumentBook`, `Parchment`, `RoadSignLeft` ou `RoadSignRight`; o livro mostra duas páginas por vez, com título e números, e os botões viram a página; fechar manda `DocumentClose`.
- **Temporis, tutorial, cinematográfico, cartas e missão**: abas do `Temporis` (`TemporisTab`) e tempotons em zero; parar o tutorial e pular o cinematográfico fecham; a coleção de cartas (`UI_CardsCollection`, fundo e destaque das casas), a reciclagem e a melhoria abrem e fecham, com as contas em zero até o servidor mandar a coleção; o painel de missão (`Screen::Tracker`) desenha a primeira missão em andamento com as marcas de conta, repetível e balão (lidas de `QuestEntry::rest` e `QuestStatus::rest`) e as linhas de etapa e de objetivo.

Quais controles são quais foi lido pelos nomes do pacote e fica **a conferir pelo autor**, assim como o tamanho da moldura das perguntas (o original a ajusta ao conteúdo) e a posição das marcas dos quadros do banner. Teste: `retro-game/tests/help_ui.rs`.

## 14. Resultado de luta, opções, lutas, conquista e o resto dos moldes (`retro_game::result_ui` e `rest_ui`, 18/12/2026)

`result_ui` (campo `Ui::results`) desenha, pelos moldes do pacote e pelo estado do cliente, a tela de fim de luta (`UI_GameResult*`, vencedores e perdedores com nível, barra e ganho de XP, kamas, itens, guilda e montaria; na luta de alinhamento, honra e grau; desafios cumpridos e duração), a versão leve, a tela de derrota (`UI_GameOver`, um clique fecha), a barra de opções da luta (cinco botões da chefia na colocação e dois do cliente depois; cada rosto é o molde "cima" ou "baixo" do estado em `FightsState`; variantes `_TripleFramerate` com `set_triple_framerate`), a lista e os detalhes das lutas do mapa (`FightList`, `FightDetails`, `JoinFight`) e a janela de conquista (abas, asas, honra). Os dois jogos de botões da barra dividem o mesmo lugar: o clique é lido pela fase da luta.

`rest_ui` (campo `Ui::rest`) desenha as 46 telas restantes: as partes da entrada (servidores, migração, espera, presentes), as ferramentas de item (skin, seletor, invocador, utilidade, mimibiote, alimentar, recompensa), as cartas de feitiço e de reforço, os buffs e os efeitos de um lutador, e as peças soltas do HUD. Os textos fixos moram em `texts::rest_label`; o resto vem do estado. Telas que seguem o jogo (informação do mapa, menu de desafios, buffs, moldura do diálogo) abrem e fecham por `sync`. Os controles foram lidos pelos nomes no pacote e ficam **a conferir pelo autor**. Testes de dados em `tests/result_ui.rs` e `tests/rest_ui.rs`; este último falha se algum molde das famílias não é chamado por um módulo.

## 15. Teclas que abrem as telas (`retro_game::shortcut_keys`, T296, 18/12/2026)

Cada tela desenhada desde a T275 abre por uma tecla, pelos mesmos modelos de estado que o clique usa (`Ui::toggle`,
`toggle_menu`, `toggle_items`, `toggle_help`, `toggle_results`, `toggle_rest`, `toggle_travel`, `toggle_panel`), reunidos em
`Ui::toggle_target` e `Ui::shortcut`. Sem janela: a tecla é um dado (`KeyPress`: código, Ctrl, Shift, Alt) e o teste confere
tecla -> tela aberta.

- **Tabela do pacote.** `KeyMap::from_lang` lê o arquivo de atalhos do pacote (`lang.shortcuts`, teclado 3): o código da
  tecla (código de tecla do sistema original) e os modificadores que o nome da tecla traz (`Ctrl+G`). Sem o arquivo, vale a
  tabela de reserva com os mesmos valores. As ações que abrem tela: `CHARAC` (c), `SPELLS` (s), `INVENTORY` (i), `QUESTS`
  (q), `MAP` (m), `FRIENDS` (f), `GUILD` (g), `GUILD_TAX_COLLECTOR` (Ctrl+G, o coletor), `MOUNT` (d), `MOUNT_INVENTORY`
  (Ctrl+D, o armazém da montaria) e `CONQUEST_AND_HUNT` (p, a conquista). A mesma tecla fecha a tela aberta; outra tecla
  troca a janela.
- **Telas sem atalho no pacote.** Perguntas, popups, cartas, mercado, viagem, ofícios e o resto dos moldes só abrem por
  um evento do servidor na referência. Para poder ver cada uma sem o servidor, **F12** (Shift+F12 volta) percorre a lista
  inteira, família por família (`Target::all`: janelas, menus, itens, ajuda, resultado, resto, viagem, painéis), fecha a
  anterior e abre a próxima que o pacote tenha molde para (a que não tem é pulada).
- **Esc** fecha a janela aberta e tira o foco do chat.
- **Chat.** Com o chat em foco, a tecla sem Ctrl nem Alt é caractere digitado: o atalho não rouba a conversa. Fora do jogo
  (entrada, servidores, personagens) nenhuma tecla é atalho.
- **Janela.** `client/src/window.rs` lê a tecla do winit sem modificadores e os modificadores à parte e a entrega a
  `App::key`; se não for atalho, segue como caractere (`Event::Text`).
- **Testes.** `retro_game/tests/shortcut_keys.rs` (7: teclas, trocar e fechar, chat, fora do jogo, navegador com e sem
  pacote) e `client/tests/shortcut_keys.rs` (4, por `App::key`); mais 5 de unidade no módulo.

## 16. Sobras do cliente (T300, 19/12/2026)

- **Menu principal (`AskMainMenu`).** Os três botões deixam um pedido de saída em `HelpUi::exits` (`Exit::Disconnect`,
  `Exit::ChangeCharacter`, `Exit::Quit`); o `Ui` o traduz em `Request::Disconnect`, `Request::Send(SwitchCharacter)`
  (`HS`) e `Request::Quit` (fecha a conexão e o programa: `App::quit`, lido pela casca de janela). Cancelar só fecha.
- **Pergunta secreta (`AskSecret`).** `Prompt::secret(personagem)`: a resposta vazia mantém a pergunta aberta; com
  texto, manda `AD<personagem>|<resposta>` (a resposta que o servidor exige para apagar personagem de nível alto).
- **Atalho personalizado (`AskShortcut`).** `Prompt::shortcut(espaço, tecla)`: a tecla digitada vira o rótulo (maiúscula;
  caractere sem código de tecla é ignorado); "Nenhuma" e "Padrão" limpam; OK grava em `HelpUi::keys` e recusa a tecla que
  outro espaço já tem.
- **Guardado do cliente (`retro_game::client_store`).** O servidor não conhece os jogos de equipamento nem as teclas
  personalizadas: o cliente os guarda, por número de personagem, em JSON (`Ui::load_store`, `Ui::sync_store`); o `App`
  lê e grava o arquivo (`App::use_store`; `main` usa `~/.retro-client/client-store.json`). Trocar de personagem traz
  só o que é dele.
- **Guilda, abas.** Aba 1 (bônus): pontos restantes e as quatro linhas `k`, `o`, `p`, `x`; a ação da linha escolhida
  gasta um ponto (`gB<letra>`) e só vale com pontos. Aba 2 (coletores): retira (`gF<id>`). Aba 3 (cercados, `gIE`):
  vai ao cercado (`gf<mapa>`). Aba 4 (casas, `gIH`): vai à casa (`gh<casa>`). Abrir a aba pede a lista (`gI` + `B`,
  `T`, `E`, `H`); a lista vazia diz isso numa linha. A mensagem `gIE+<mapa>;<montarias>;<capacidade>|...` é nova no
  protocolo (`ServerMessage::GuildPaddocks`); o servidor ainda não responde a `gIE`.
- **Custo por ponto (`retro_game::boost_cost`).** Tabela `servidor/custos-capital.txt` do pacote lida pelo cliente
  (`GameState::boost_costs`, classe de `ASK` em `GameState::breed`): o "+" do atributo some quando o capital não paga e o
  clique só vai quando paga; sem linha na tabela o custo é 1.
- **Efeitos sobre lutadores.** O bônus de feitiço (`GA` com efeito de `STAT_BUFFS`) entra em `FightState::effects_on`
  como o `GIE`, com os turnos no campo `EFFECT_TURNS`; ao fim do turno do alvo perde um turno e sai ao chegar a zero
  (turnos negativos não acabam); o desfazer feitiço e a morte tiram os efeitos do alvo. A criatura de ator tipo -1 fica
  marcada em `Fighter::summoned`.
- **Colheita.** Objeto com mais de uma habilidade possível abre um menu ao lado dele (`GameState::gather_menu`,
  `dialog::draw_gather_menu`); a escolha anda e pede a habilidade (`use_skill_on`). Enquanto a habilidade corre, a barra
  do tempo fica sobre o personagem (`dialog::draw_gather_bar`, fração de `Waiting`).
- **Testes.** `retro_game/tests/client_leftovers.rs` (10) e 3 em `tests/help_ui.rs` e `tests/fight.rs`, mais os de unidade
  de `client_store` e `boost_cost`; sem janela e sem imagem.
