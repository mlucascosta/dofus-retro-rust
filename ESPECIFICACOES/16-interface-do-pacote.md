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
  ilustração do servidor; sem a ilustração no pacote, o destaque fica escondido e o escolhido ganha uma moldura. A marca
  de população e o seu texto começam escondidos.
- **Criação**: o nome longo da classe e a figura dela (dez vezes o número da classe, mais um para a feminina) no
  visor; as partes do passivo de evento ficam escondidas.

Estado inicial e textos preenchidos (conferidos pelos quadros): entrada, servidores, personagens, criação, apelido, fila e
barra de jogo. `client --shot` grava também `tela-servidores.png`, `tela-criacao.png`, `tela-apelido.png` e
`tela-fila.png`.

A conferir: o seletor de classes da criação (carrossel com as ilustrações) e o seletor de cores ainda não são do
pacote, vale a lista de reserva; a ilustração de cada servidor não está no pacote; os botões de PvP e de montaria da barra aparecem por nível do personagem (hoje ficam escondidos); a faixa
dos ovos da entrada depende das notícias; o efeito de feitiço cuja animação-raiz tem um quadro só precisa do executor
das partes internas (não feito).

## 7. Como se testa

Pacote sintético com arte própria e moldes no formato do conversor (`retro_game::synthetic_ui`): o que fica onde
(pele esticada, ícone centrado, cor do retângulo pela transformação, texto na cor do estilo), papéis, cliques, apelido,
fila, apagar, barra de jogo, efeitos (`retro-game/tests/pack_ui.rs`, `shot.rs`; `client/tests/headless_fight.rs` usa a
barra do pacote para escolher o feitiço e ficar pronto e confere o efeito desenhado). Contra os moldes reais: só a
estrutura (`real_templates.rs`). A arte real foi aberta no Mac do autor em 20/11/2026 (§6); a igualdade ponto a ponto
com o original continua sendo conferência do autor.
