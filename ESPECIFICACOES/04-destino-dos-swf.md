# 04 — Destino dos SWF: nenhum SWF no jogo em Rust

Regra do autor (19/11/2026): "todo swf também deve virar rust". Leitura adotada: o jogo em Rust não abre nenhum
arquivo `.swf`. Cada família de SWF tem (1) um formato de destino próprio, (2) um conversor e (3) um leitor em Rust.
O que é dado ou arte da Ankama convertido fica no **pacote de dados** (`06-pacote-de-dados.md`), fora deste
repositório; o código que estava dentro dos SWF vira comportamento do motor, escrito a partir de especificação.

## Formatos de destino

| Formato | Para | Especificação | Leitor em Rust |
|---|---|---|---|
| `idioma-1` (JSON) | arquivos de idioma | `02-idioma.md` | `retro_dados::destino::idioma_de_json` |
| mapa claro (texto) | mapas | `03-mapa.md` | `retro_dados::destino::MapaClaro::ler` |
| `folha-2` (pasta: `folha.json` + páginas PNG + máscaras) | **toda a arte**: figuras, itens, ilustrações, feitiços, gráficos de mapa, interface, arte do programa | `05-figura.md` | `retro_dados::folha::FolhaDeQuadros` (PNG: `retro_dados::png`) |
| `sons-1` (MP3 como veio + `sons/sons.json`) | músicas e efeitos sonoros | `07-sons.md` | `retro_dados::som::IndiceDeSons` |
| peças do mapa (calculadas) + folhas de `graficos-de-mapa/` | desenhar um mapa | `08-graficos-de-mapa.md` | `retro_dados::grafico_de_mapa` |
| `efeito-1` (`efeito.json` ao lado da folha) | feitiços, auras, cinemáticas | `09-efeitos.md` | `retro_dados::efeito::Efeito` |
| `leiaute-1` (um JSON por tela) | moldes de tela do programa | `10-interface-e-leiautes.md` | `retro_dados::leiaute::Leiaute` |
| `documento-1` (JSON) | documentos e tutoriais | `10-interface-e-leiautes.md` | `retro_dados::destino::documento_de_json` |
| índice `pacote-1` | o pacote inteiro | `06-pacote-de-dados.md` | `retro_dados::pacote::Pacote` |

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
| figuras (`clips/sprites`) | pinta peças pela casa de cor do jogador; toca som em certos quadros; avisa fim de animação; encaixa acessórios | pintura por máscara; eventos por quadro e encaixes na folha (`05`) |
| itens (`clips/items`) | pinta peças pela cor do corpo, da cabeça ou da parte de baixo (equipamento usado) | mesma pintura por máscara, com as casas do portador |
| ilustrações (`artworks/big`, `faces`, `breeds`) | pintam cabelo, pele, roupa pelas cores do personagem | idem |
| feitiços (`clips/spells`) | animação procedural: posição de origem e destino na célula, ângulo, números aleatórios, clipes criados e removidos a cada quadro | tipo de comportamento em `efeito.json` (`09`) + executor no motor para `orientado` e `particulas` |
| auras | temporizadores e escolha aleatória | idem, simplificado |
| gráficos de mapa (`gfx`) | objetos animados com quadro aleatório; alguns pintados | animação de objeto com início aleatório |
| documentos e tutoriais (`data/docs`, `data/tutorials`) | só gravam campos (título, páginas, ações) | `documento-1` (`10`) + tela própria |
| programa (`loader`, `preloader`, `modules/core`, `soma`) | é o jogo inteiro | o próprio porte (`PORTE.md`) |
