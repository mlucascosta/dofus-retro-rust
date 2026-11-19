# 05 — Figura animada convertida (formato de destino)

Uma figura animada do cliente vira uma **pasta** com três arquivos. É o que o conversor do autor
(`figuras/figura_para_folha.py`, no repositório de ferramentas) já produz; aqui fica o contrato que o leitor em Rust
(`retro_dados::destino::Folha`) segue.

## Arquivos

| Arquivo | Conteúdo |
|---|---|
| `base.png` | RGBA. Todos os quadros, desenhados sem a cor do jogador, numa grade: uma linha por animação, quadros lado a lado |
| `mascara.png` | RGBA, mesmo tamanho e mesma grade. Cada ponto opaco tem a cor-chave da casa de cor a que pertence; transparente = nenhuma casa |
| `folha.json` | metadados (abaixo) |

As duas imagens têm sempre o mesmo tamanho; o leitor recusa a pasta se não tiverem.

## `folha.json`

| Campo | Tipo | Significado |
|---|---|---|
| `figura` | texto | nome do arquivo de origem (só para referência) |
| `zoom` | inteiro | escala com que os quadros foram desenhados (o desenho original é vetorial) |
| `quadros_por_segundo` | número | ritmo das animações |
| `casas_de_cor` | objeto `"casa": quantidade de peças` | casas de cor usadas pela figura (1 a 5) |
| `chaves_da_mascara` | objeto `"casa": [r, g, b]` | cor com que cada casa aparece na máscara |
| `animacoes` | lista | uma entrada por animação |

Cada animação: `nome` (ex.: `walkR`), `acao` (`walk`), `direcao` (`S`, `R`, `L`, `F`, `B` ou vazio), `quadros`,
`largura` e `altura` do quadro, `ancora` (`[x, y]`, o ponto do quadro que fica sobre o centro da célula, ou nulo),
`ancora_conferida_pelo_tamanho` (booleano) e `posicoes` (canto superior esquerdo de cada quadro na folha).
O leitor confere que `quadros` = tamanho de `posicoes` e que todo quadro cabe na folha.

## Pintura

Para cada ponto, a casa vem da máscara (cor-chave mais próxima, tolerância de 96 por canal em distância euclidiana;
`Folha::casa_do_ponto`). A regra exata com que o cliente original mistura a cor do jogador com o desenho **ainda não
foi conferida** (a prévia do conversor usa uma multiplicação simples): critério de pronto é o autor comparar lado a
lado com o cliente aberto.

## Pendências do formato

Direções: o arquivo traz 5 desenhadas; as outras 3 saem por espelhamento (a especificar). Equipamentos encaixados por
código, montaria (camadas da frente e de trás), sons por quadro e eventos de fim de animação ainda não têm campo;
entram como `eventos` por quadro numa versão 2.
