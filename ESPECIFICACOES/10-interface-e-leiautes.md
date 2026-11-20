# 10 — Interface, leiautes de tela, documentos e tutoriais

## Arte de interface

Tudo em `clips/` que não é figura, item, feitiço, ilustração ou gráfico de mapa — arquivos soltos (`ground`,
`objects`, `cells`, `circle`, `flag`, `highlight`, `ready`, ícones de estado e de efeito...), `emblems`,
`challenges`, `jobs`, `alignments`, `smileys`, `emotes`, `gifts`, `extra`, `auras`, `cinematics` —, as imagens de
documentos (`data/docs/swf/*.swf`) e a arte exportada do programa (`loader.swf` e os outros três) viram folhas
(`05-figura.md`) em `interface/<caminho de origem sem .swf>` (o programa em `interface/programa/<nome>`). Zoom 1, e 2
para `emotes` e `smileys`. Cada folha tem a animação `raiz` (a linha do tempo principal, quando ela desenha algo) e uma
animação por símbolo exportado. Auras e cinemáticas ganham `efeito.json` (`09-efeitos.md`); cinemática com som
contínuo ganha `fluxo.mp3` (os blocos MP3 da linha do tempo, juntos).

## Leiaute de tela (`leiaute-1`)

Cada tela da interface do programa original tem um **molde**: um clipe exportado com nome `UI_<tela>` no `loader.swf`
(há variantes `_TripleFramerate`). O molde é dado, não código: os componentes que ele põe no primeiro quadro.
Destino: `interface/programa/loader/moldes/UI_<tela>.json`. Leitor: `retro_data::layout::Layout`.

| Campo | Conteúdo |
|---|---|
| `tela` | nome sem o prefixo `UI_` |
| `quadros` | quadros do molde (quase sempre 1) |
| `componentes` | lista: `nome` (nome da instância, como o programa a chama; nulo se não tem), `profundidade`, `tipo` (nome exportado do símbolo — por exemplo o componente de botão, de lista, de janela — ou `clipe`, `forma`, `texto`, `texto_editavel`), `simbolo`, `x`, `y` (origem, em pixels), `escala` `[x, y]`, `caixa` `[x0, y0, x1, y1]` (área ocupada) ou nulo, `largura`, `altura` |

Campos acrescentados em 19/11/2026 (moldes completos; leitores antigos os ignoram):

| Campo | Conteúdo |
|---|---|
| `parametros` | valores que o código de criação do componente grava nele (lidos da estrutura do arquivo por um emulador mínimo do código de inicialização): nomes de pele (`backgroundUp`, `backgroundDown`, `background`), ícone (`icon`), estilo (`styleName`), rótulo (`label`, `text`), altura de linha (`rowHeight`), desenhista de célula (`cellRenderer`)... |
| `tamanho` | `[largura, altura]` de um componente da biblioteca de interface: a caixa base do componente (o quadro de medida do seu primeiro quadro: 100 × 18 o botão, 100 × 20 o rótulo, 100 × 25 o campo de texto...) vezes a escala; nulo nos outros |
| `escala`, `giro` | termos da matriz da colocação (`a`, `d` e `b`, `c`) |
| `cor` | transformação de cor da colocação: `[mult r, g, b, a, soma r, g, b, a]` (mult 1 e soma 0 = igual; muitos retângulos de fundo são uma forma branca com mult 0 e a cor na soma) |
| `arte` | nome da animação da folha do programa que desenha a peça (`simbolo-<n>`), nas peças paradas (formas, clipes sem nome exportado, textos fixos); nulo nos componentes |
| `mascara_ate` | quando a peça é máscara: a última profundidade que ela recorta; nulo nas outras |

Além dos `UI_*`, a pasta `moldes/` passa a ter o molde de cada **componente composto** (clipe exportado usado como
componente, sem caixa de medida: `Rectangle`, `Heart`, `Chat`, `MouseShortcuts`, `ChooseCharacterSprite`...),
recursivamente: 341 moldes, 3.619 componentes, 2.007 com parâmetros, 956 com transformação de cor (medido no
`loader.swf` 1.39.8, 0,8 s). A folha do programa (`interface/programa/loader`) passa a ter também as peças paradas
(`simbolo-<n>`) e as peles e ícones citados nos parâmetros, inclusive os `UI_*Icon` (509 alvos a mais).

Ferramentas (ferramentas externas, novas em 19/11/2026, em `the data tools/ferramentas/`): `moldes_completos.py` (os
moldes e a lista de arte), `interface_completa.py` (perfis `interface_completa` e `moldes_completos` por cima do motor
de conversão, sem mudar os perfis existentes) e `estilos.py` (a tabela de estilos).

## Estilos (`estilos-1`)

`interface/programa/loader/estilos.json`: `{formato: "estilos-1", estilos: {<nome>: {<campo>: valor}}}`. A tabela de
estilos é dado dentro do código do programa (objetos com nomes legíveis): fonte (`labelfont`), tamanho (`labelsize`),
cor (`labelcolor`, `color`), alinhamento (`labelalign`, `align`), fundo (`bgcolor`, `backgroundcolor`,
`backgroundalpha`), borda (`bordercolor`, `borderwidth`), título (`titlecolor`, `titleheight`, `titlestyle`), estilos
de rótulo dos botões (`labelupstyle`, `labeldownstyle`), cores de lista (`cellselectedcolor`...). Cores em número RGB;
−1 = nenhuma. Medido: 234 estilos com nome legível (dos 187 nomes citados nos moldes, `default`, `none` e alguns outros
não estão na tabela: o motor usa o padrão). Leitor: `retro_data::layout::Styles`.

O comportamento de cada tela (o que cada botão faz, como as listas se enchem) é código do programa e vira código do
motor (`PORTE.md`, C17 a C20); o leiaute dá onde cada coisa fica, de que tipo é e com que pele e estilo. Como o motor
desenha uma tela a partir disso: `16-interface-do-pacote.md`.

Medido no `loader.swf` do 1.39.8: 295 moldes, 3.264 componentes (2.067 com nome; 2.247 com tipo dado por nome
exportado, 449 clipes, 550 formas, 18 textos), em 0,3 s.

## Documentos e tutoriais (`documento-1`)

`data/docs/<língua>_<n>_<data>.swf` (776 livros, cartas e cartazes) e `data/tutorials/<n>_<data>.swf` (91 roteiros
de tutorial) só têm código que grava campos no próprio arquivo (`this.title = ...`). Viram JSON com o mesmo desenho
do idioma (`02-idioma.md`), com `formato: documento-1`, em `documentos/<nome>.json` e `tutoriais/<nome>.json`:

- documento: `type`, `title`, `subtitle`, `author`, `style`, `pages` (lista de páginas em texto com marcação simples;
  imagens apontam para `data/docs/swf/<n>.swf`, que vira folha em `interface/data/docs/swf/<n>`), `chapters`;
- tutorial: `mapID`, `rootBlocID`, `rootExitBlocID`, `canCancel` (em parte), `actions` (blocos de ação do roteiro).

Conversor: `retro-converter docs <cliente> <pacote>` (o mesmo executor do idioma, agora com `this`). Leitura:
`retro_data::destination::document_from_json` (campos genéricos; tipos com campos nomeados ficam para as telas de
documento e tutorial). Medido: 867 de 867 em 0,2 s.

`data/docs/jpg/*.jpg` (2 mapas do mundo) são copiados como estão (`interface/data/docs/jpg/`), sem conversão.
