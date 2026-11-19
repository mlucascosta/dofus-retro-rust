# 08 — Gráficos de mapa: chão, objetos, fundos e como desenhar um mapa

Leitor: `retro_dados::grafico_de_mapa` (`pecas_do_mapa`, `GraficosDeMapa`, `canto_na_tela`). Conversor: perfil
`graficos` da ferramentas externas.

## Origem e destino

| Origem | O que tem | Destino |
|---|---|---|
| `clips/gfx/g1.swf`, `g2.swf` | chão: um símbolo exportado por número; símbolos com vários quadros = um quadro por inclinação | `graficos-de-mapa/g1`, `g2` |
| `clips/gfx/o1.swf` a `o12.swf`, `cell.swf` | objetos (camadas 1 e 2 da célula); alguns animados, alguns começam num quadro sorteado | `graficos-de-mapa/o1` … `o12`, `cell` |
| `clips/maps/0.swf`, `2`, `3`, `hints`, `dungeon` | fundos de mapa (`backgroundNum`) e marcadores | `graficos-de-mapa/fundos/<nome>` |

Cada arquivo vira **uma folha** (`05-figura.md`) com uma animação por número exportado (`nome` e `numero` = o número;
`aleatorio` = o código do símbolo sorteia o quadro inicial). Arquivo sem nomes exportados vai inteiro (animação
`raiz`). Desenho em zoom 1 (pixels do cliente original); a âncora é a origem do símbolo, que o programa põe no ponto
da célula dado por `posicao_na_tela`.

Há números repetidos entre arquivos de objetos (646, segundo o dossiê). `GraficosDeMapa` usa o primeiro na ordem
alfabética das pastas; **qual o programa usa não foi conferido** (os arquivos são reunidos por outro arquivo, que
importa os doze).

## Bits da célula (complemento de `03-mapa.md`)

| Campo | Bits |
|---|---|
| giro do chão (quartos de volta) | `(d1 & 0x30) >> 4` |
| chão espelhado | `d4 & 0x02` |
| giro do objeto 1 | `(d7 & 0x30) >> 4` |
| objeto 1 espelhado | `d7 & 0x08` |
| objeto 2 espelhado | `d7 & 0x04` |

Leitura: `Celula::camadas()`; montagem sintética: `Celula::com_camadas`.

## Regras de desenho (lidas do programa original)

Para cada célula **ativa**, na posição de `posicao_na_tela` (`03-mapa.md`):

1. **Fundo**: se `backgroundNum` > 0, o símbolo de fundo com esse número na origem do mapa, atrás de tudo.
2. **Chão** (se o número ≠ 0): se a inclinação ≠ 1, o símbolo fica **parado no quadro da inclinação** (quadro
   `inclinação`, contando de 1) e não gira; se a inclinação = 1 (plano) e o giro ≠ 0, gira `giro × 90°` e, quando o
   giro é ímpar (um quarto ou três quartos), a escala vira 51,85 % na horizontal e 192,86 % na vertical (o losango
   deitado). Espelhado: escala horizontal com sinal trocado.
3. **Objeto 1** (se ≠ 0): mesma posição; gira como o chão, mas **só quando o chão é plano**; espelhado como o chão.
4. **Objeto 2** (se ≠ 0): mesma posição; não gira; espelhado = escala horizontal −100 %; pode ser interativo.
5. Ordem: camadas fundo < chão < objeto 1 < objeto 2; dentro da camada, por índice da célula (objeto 2 usa
   profundidade célula × 100, para que figuras possam ficar entre objetos de células vizinhas).

`pecas_do_mapa(&MapaClaro)` devolve exatamente essa lista (camada, célula, número, x, y, giro, escala, quadro fixo,
interativo, profundidade). O canto de uma peça sem giro é `origem − âncora ÷ zoom` (`canto_na_tela`).

## Conferência nos arquivos reais (19/11/2026, nuvem, 2 núcleos)

20 arquivos, 20 convertidos (o `dungeon`, sem nome exportado, falhou na primeira passada e converteu depois da
correção que o manda inteiro). 7.540 símbolos, 21.660 quadros — igual ao número de quadros que os arquivos declaram;
âncora conferida em todos; 251 símbolos saem vazios (248 deles não têm desenho nenhum no arquivo). 228 MB de saída,
8 min 20 s (um processo).
