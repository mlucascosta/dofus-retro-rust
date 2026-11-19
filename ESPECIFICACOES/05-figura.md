# 05 — Folha de quadros (`folha-2`): o formato de toda a arte convertida

Toda arte do cliente (figuras, itens, ilustrações, feitiços, gráficos de mapa, interface) vira uma **pasta de folha**.
Leitor: `retro_dados::folha::FolhaDeQuadros` (`folha-2`). O formato antigo (`folha.json` com `base.png` e
`mascara.png` únicos, sem campo `formato`) continua lido por `retro_dados::destino::Folha`, só por compatibilidade.

## Arquivos

| Arquivo | Conteúdo |
|---|---|
| `folha.json` | metadados (abaixo) |
| `base_<n>.png` | página `n`: RGBA, quadros desenhados sem a cor do jogador, arrumados em prateleiras; página de no máximo 4096 × 4096 |
| `mascara_<n>.png` | só quando a arte é pintada pelo programa: mesmo tamanho da página; cada ponto opaco tem a cor-chave da casa de cor a que pertence |
| `efeito.json` | só em feitiços, auras e cinemáticas (`09-efeitos.md`) |
| `fluxo.mp3` | só em cinemáticas com som contínuo na linha do tempo |
| `moldes/<tela>.json` | só no programa (`10-interface-e-leiautes.md`) |

## `folha.json`

| Campo | Tipo | Significado |
|---|---|---|
| `formato` | texto | `folha-2` |
| `origem` | texto | arquivo do cliente de onde veio (referência) |
| `zoom` | inteiro | escala do desenho (o original é vetorial): 1 = pixels do cliente original |
| `quadros_por_segundo` | número | ritmo do arquivo original |
| `casas_de_cor` | objeto `"casa": peças` | casas de cor (1 a 5) usadas e quantas peças pintáveis cada uma tem |
| `chaves_da_mascara` | objeto `"casa": [r, g, b]` | cor de cada casa na máscara (1 vermelho, 2 verde, 3 azul, 4 amarelo, 5 ciano) |
| `paginas` | lista | `{base, mascara (ou nulo), largura, altura}` |
| `animacoes` | lista | uma entrada por símbolo desenhado (abaixo) |
| `sem_desenho` | lista de nomes | símbolos que o desenhista externo não conseguiu desenhar (forma corrompida no arquivo); ficam fora de `animacoes` |
| `quadros_repetidos` | inteiro | quantos quadros reaproveitam a posição de um quadro igual |

Animação: `nome` (o nome exportado no arquivo, ou `raiz` para a linha do tempo principal), `acao` e `direcao` (do
nome: `walkR` → `walk`, `R`; direções `S R L F B`), `camada` (`frente`, `tras` ou nulo: sufixos `_Front`/`_Back` das
montarias), `largura` e `altura` do quadro (todos os quadros da animação têm o mesmo tamanho), `ancora` `[x, y]`,
`ancora_conferida`, `quadros` (lista de `[página, x, y]`, canto superior esquerdo), e quando houver: `eventos`,
`encaixes`, `simbolo` (número no arquivo original), `aleatorio` e `numero` (gráficos de mapa, `08`),
`quadros_que_faltam` (quando o desenhista externo caiu no meio da animação: os quadros que existem estão certos, os
últimos faltam).

Quadros iguais ponto a ponto (base e máscara) são gravados uma vez só: os seguintes apontam para o mesmo
`[página, x, y]` (`quadros_repetidos` no `folha.json` conta quantos). O leitor não exige posições distintas.

O leitor recusa: formato diferente, página com nome que sai da pasta, quadro fora da página, animação sem quadros,
evento depois do último quadro, encaixe com número de quadros diferente, página com tamanho diferente do declarado.

## Âncora

A âncora é o ponto do quadro (em pixels da folha) que fica sobre a **origem do símbolo**: o centro da célula, para
figuras e gráficos de mapa. Para pôr na tela um quadro desenhado com zoom `z`: canto = origem − âncora ÷ `z`.

Como o conversor chega a uma âncora exata (e por que a de antes errava):

- O desenhista externo (JPEXS) desenha cada quadro numa tela do tamanho da **caixa de tudo o que o clipe contém em
  todos os quadros**. A conta antiga refazia essa caixa, mas ignorava duas coisas que o desenhista conta: (1) clipes
  vazios — como o ponto de encaixe de um acessório — entram na caixa como um ponto na posição deles; (2) peças postas
  com a forma nova de colocação (a que admite filtros), que eram puladas. Por isso batia em parte. Medido no
  personagem 80 (101 animações desenhadas pelo JPEXS, zoom 1): contando as colocações novas mas sem os clipes
  vazios, 80 de 101 batem; contando os vazios, 96 de 101 (nos outros 4 a conta dá caixa maior que a do desenhista;
  causa não isolada). Com o envelope, a âncora não depende mais dessa conta.
- Para não depender de refazer a conta do desenhista, cada símbolo é desenhado dentro de um **envelope**: um clipe
  novo com o símbolo na origem e uma moldura transparente do tamanho da caixa calculada mais 32 pixels de margem.
  A tela sai do tamanho da moldura e a origem do símbolo cai num ponto conhecido. Quando há filtro (desfoque,
  brilho, sombra), o desenhista alarga a tela igualmente dos dois lados; a folga é metade da sobra (conferido com
  arquivos sintéticos com desfoques diferentes em x e y).
- Depois cada animação é recortada pela caixa dos pontos visíveis de todos os quadros, e a âncora acompanha o recorte.
- `ancora_conferida` = a tela saiu do tamanho esperado (ou maior, só onde há filtro).

## Pintura (casas de cor)

O programa pinta peças pelas cores do personagem (casas 1 a 5; 1 a 3 são as cores escolhidas pelo jogador, dedução).
O conversor faz uma segunda cópia do arquivo em que cada peça pintável vira a cor-chave chapada da sua casa; onde as
duas versões diferem, o ponto vai para a máscara. Leitura: `casa_do_ponto` (cor-chave mais próxima, tolerância 96).
A regra exata de mistura da cor com o desenho **ainda não foi conferida** com o cliente aberto (a prévia multiplica).

## Eventos por quadro

Lidos do código de cada quadro, simulando a linha do tempo: cada clipe filho avança um quadro por quadro do pai desde
que foi posto (e volta ao início no fim). O código de um quadro conta quando o clipe chega àquele quadro; clipe de um
quadro só conta na chegada.

| `tipo` | Quando | Campos |
|---|---|---|
| `som` | o código pede um som pelo nome ao objeto de som do programa; ou o quadro inicia um som embutido | `nome`; `som` = id no índice de sons (`07-sons.md`) ou nulo se o nome não existe lá |
| `fim` | o código avisa o programa que a animação acabou | — |
| `parar` | a linha do tempo da própria animação para | — |
| `remover` | um clipe se remove (fim de efeito) | `caminho` |

## Encaixes de acessório

Clipes vazios cujo código pede ao programa "encaixe o acessório da casa N (na direção D)" marcam onde chapéu, capa,
arma etc. são postos. Para cada um: `encaixes["N"]` ou `encaixes["N:D"]` = lista com um item por quadro, `[x, y, a, b,
c, d]` (posição em pixels da folha relativa ao canto do quadro, e a matriz de escala/giro do ponto) ou nulo quando o
ponto não está visível naquele quadro.

## Montaria

Cada ação da montaria tem duas animações, `..._Back` (`camada: tras`) e `..._Front` (`camada: frente`); o motor
desenha trás, cavaleiro, frente. O cavaleiro vem de `figuras/chevauchor/<n>`.

## Pendências

- Direções que faltam (3 das 8) saem por espelhamento: a especificar com o cliente aberto.
- A regra exata de pintura (acima).
- Acessórios (`figuras/accessories/*`): cada símbolo exportado é uma animação; a ligação item → símbolo vem do
  idioma `items` e do servidor (a especificar).
