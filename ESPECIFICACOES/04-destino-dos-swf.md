# 04 — Destino dos SWF: nenhum SWF no jogo em Rust

Regra do autor (19/11/2026): "todo swf também deve virar rust". Leitura adotada: o jogo em Rust não abre nenhum
arquivo `.swf`. Cada família de SWF tem (1) um formato de destino próprio, (2) um conversor e (3) um leitor em Rust.
O que é dado ou arte da Ankama convertido fica no **pacote de dados** (`06-pacote-de-dados.md`), fora deste
repositório; o código que estava dentro dos SWF vira comportamento do motor, escrito a partir de especificação.

## Formatos de destino

| Formato | Para | Leitor em Rust |
|---|---|---|
| `idioma-1` (JSON) | arquivos de idioma | `retro_dados::destino::idioma_de_json` |
| mapa claro (texto) | mapas | `retro_dados::destino::MapaClaro::ler` |
| figura (pasta: `folha.json` + `base.png` + `mascara.png`) | figuras animadas, itens com cor do jogador, ilustrações com cor | `retro_dados::destino::Folha` (ver `05-figura.md`) |
| imagem PNG (com `mascara.png` quando há casa de cor) | ilustrações, ícones, emblemas, interface parada | a fazer (decodificar PNG no motor) |
| folha de efeito (figura + `efeito.json` com o comportamento) | feitiços e auras com código | a fazer |
| atlas de mapa (PNG por número + `ancoras.json`) | chão e objetos de mapa (`gfx`) | a fazer |
| áudio (MP3 como veio, com índice no pacote) | músicas e efeitos sonoros | índice: `retro_dados::pacote::Pacote` |

## Mapa claro

Texto UTF-8 (só ASCII na prática), uma linha `campo = valor` por campo: `id`, `width`, `height` e, quando houver,
`backgroundNum`, `ambianceId`, `musicId`, `bOutdoor`, `capabilities`; a última linha é `mapData = ` seguida das
células em claro (10 símbolos cada, ver `03-mapa.md`). É exatamente o que a ferramenta de decifração da ferramentas externas
grava, então os dois caminhos se misturam sem conversão.

## Idioma em JSON

`{"formato": "idioma-1", "variaveis": {...}}`. Cada variável do arquivo de idioma vira um valor JSON: objeto,
lista, texto, número, booleano ou nulo (indefinido vira nulo). Chaves numéricas continuam texto.

## Código embutido que vira comportamento do motor

Levantado por amostra dos nomes usados no código de cada família (sem copiar código):

| Família | O que o código faz | Comportamento a especificar |
|---|---|---|
| figuras (`clips/sprites`) | pinta peças pela casa de cor do jogador; toca som em certos quadros; avisa fim de animação; troca de animação em morte | pintura por máscara; tabela de sons por quadro; eventos de fim |
| itens (`clips/items`) | pinta peças pela cor do corpo, da cabeça ou da parte de baixo (equipamento usado) | mesma pintura por máscara, com as casas do portador |
| ilustrações (`artworks/big`, `faces`, `breeds`) | pintam cabelo, pele, roupa pelas cores do personagem | idem |
| feitiços (`clips/spells`) | animação procedural: posição de origem e destino na célula, ângulo, números aleatórios, clipes criados e removidos a cada quadro | efeito descrito em dados (`efeito.json`: trajetória, emissores, duração) + executor no motor |
| auras | temporizadores e escolha aleatória | idem, simplificado |
| gráficos de mapa (`gfx`) | objetos animados com quadro aleatório; alguns pintados | animação de objeto com início aleatório |
| documentos e tutoriais (`data/docs`, `data/tutorials`) | montam o conteúdo da tela por código | conteúdo em dados + tela própria |
| programa (`loader`, `preloader`, `modules/core`, `soma`) | é o jogo inteiro | o próprio porte (`PORTE.md`) |
