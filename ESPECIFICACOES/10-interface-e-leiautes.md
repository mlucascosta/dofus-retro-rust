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
Destino: `interface/programa/loader/moldes/UI_<tela>.json`. Leitor: `retro_dados::leiaute::Leiaute`.

| Campo | Conteúdo |
|---|---|
| `tela` | nome sem o prefixo `UI_` |
| `quadros` | quadros do molde (quase sempre 1) |
| `componentes` | lista: `nome` (nome da instância, como o programa a chama; nulo se não tem), `profundidade`, `tipo` (nome exportado do símbolo — por exemplo o componente de botão, de lista, de janela — ou `clipe`, `forma`, `texto`, `texto_editavel`), `simbolo`, `x`, `y` (origem, em pixels), `escala` `[x, y]`, `caixa` `[x0, y0, x1, y1]` (área ocupada) ou nulo, `largura`, `altura` |

O comportamento de cada tela (o que cada botão faz, como as listas se enchem) é código do programa e vira código do
motor (`PORTE.md`, C17 a C20); o leiaute dá onde cada coisa fica e de que tipo é.

Medido no `loader.swf` do 1.39.8: 295 moldes, 3.264 componentes (2.067 com nome; 2.247 com tipo dado por nome
exportado, 449 clipes, 550 formas, 18 textos), em 0,3 s.

## Documentos e tutoriais (`documento-1`)

`data/docs/<língua>_<n>_<data>.swf` (776 livros, cartas e cartazes) e `data/tutorials/<n>_<data>.swf` (91 roteiros
de tutorial) só têm código que grava campos no próprio arquivo (`this.title = ...`). Viram JSON com o mesmo desenho
do idioma (`02-idioma.md`), com `formato: documento-1`, em `documentos/<nome>.json` e `tutoriais/<nome>.json`:

- documento: `type`, `title`, `subtitle`, `author`, `style`, `pages` (lista de páginas em texto com marcação simples;
  imagens apontam para `data/docs/swf/<n>.swf`, que vira folha em `interface/data/docs/swf/<n>`), `chapters`;
- tutorial: `mapID`, `rootBlocID`, `rootExitBlocID`, `canCancel` (em parte), `actions` (blocos de ação do roteiro).

Conversor: `retro-conversor documentos <cliente> <pacote>` (o mesmo executor do idioma, agora com `this`). Leitura:
`retro_dados::destino::documento_de_json` (campos genéricos; tipos com campos nomeados ficam para as telas de
documento e tutorial). Medido: 867 de 867 em 0,2 s.

`data/docs/jpg/*.jpg` (2 mapas do mundo) são copiados como estão (`interface/data/docs/jpg/`), sem conversão.
