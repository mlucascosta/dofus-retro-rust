# 07 — Sons: arquivos, índice e regra de música por mapa

Leitor: `retro_dados::som` (`IndiceDeSons`, `quadro_mp3`, `duracao_mp3`, `trilha_do_mapa`).
Conversor: perfil `sons` dos conversores da ferramentas externas (sem desenhista externo).

## Origem

- `audio/musics.swf`: 42 sons; `audio/effects.swf`: 905 sons. Todos MP3 (músicas estéreo 44,1 kHz; efeitos quase todos
  mono, 11 a 44 kHz), cada um com nome exportado (músicas: o próprio nome do arquivo, como `x.mp3`; efeitos: nomes
  de arquivo ou nomes de monstro e ação, sem extensão).
- Cada som tem, no arquivo, o número de amostras e a taxa: a duração sai daí, sem decodificar.
- O bloco de som traz 2 bytes de atraso inicial antes do MP3; o conversor os tira e grava o MP3 como veio, sem
  recodificar. Formato PCM (se aparecer) vira WAV; nenhum som do 1.39.8 é PCM.

## Destino

```
sons/musicas/<nome exportado>.mp3
sons/efeitos/<nome exportado>[.mp3]
sons/sons.json
```

`sons.json` (`formato: sons-1`):

| Campo | Conteúdo |
|---|---|
| `sons` | lista: `id`, `tipo` (`musica` ou `efeito_sonoro`), `numero` (no idioma `audio`, ou nulo), `nome`, `arquivo` (caminho no pacote, ou nulo se o idioma cita um som que não existe), `laco`, `volume` (0–100), `deslocamento`, `indicador_s` (campo `s` do idioma, sem significado conferido), `duracao_ms`, `taxa`, `canais` |
| `nomes` | nome em minúsculas → id: as constantes legíveis do idioma (`AUMC`, `AUEC`), o nome de arquivo do idioma (com e sem extensão) e o nome exportado |
| `ambientes` | `numero`, `fundo` (ids dos sons em laço), `esporadicos` (ids sorteados), `intervalo_min_s`, `intervalo_max_s` |
| `nomes_de_ambiente` | constantes legíveis de ambiente (`AUAC`) → número |

Ids: `musica/<n>` e `efeito_sonoro/<n>` pelo número do idioma; os sons que só têm nome (pedidos pelo código das
figuras e dos feitiços) ficam `efeito_sonoro/nome/<nome>`. O nome do idioma e o exportado casam sem diferença de
caixa (3 efeitos só casam assim).

## Ligação com o idioma `audio`

`AUM` (músicas) e `AUE` (efeitos) são listas indexadas pelo número, com `f` (arquivo), `l` (laço), `v` (volume),
`o` (deslocamento), `s`. Conferido no 1.39.8: as 42 músicas e os 766 efeitos numerados casam com um som exportado; 139
efeitos exportados não têm número (são pedidos pelo nome).

## Sons pedidos pelo código

As figuras, feitiços, itens e cinemáticas pedem sons pelo nome ao objeto de som do programa (evento `som` da folha,
`05-figura.md`). Dos 876 nomes distintos pedidos pelo código: 429 casam com uma constante `AUEC`, 176 com um nome
exportado, e o resto não casa com nada (o programa não toca nada; dedução). O conversor das folhas grava o id quando
acha e nulo quando não.

## Que música e que ambiente tocam (regra)

Lido do programa original (ferramentas externas):

1. Ao terminar de carregar um mapa: se `ambianceId` do mapa > 0, começa o ambiente com esse número (`AUA`); se
   `musicId` > 0, começa a música com esse número, em laço. Mapa com 0 não troca o que já está tocando.
   (`retro_dados::som::trilha_do_mapa`.)
2. Ao fim de uma luta, volta a música do mapa (`musicId`).
3. Música de luta: o programa lê números de `AUMC` por nome (`FIGHT_<região>`); **qual nome usa em cada luta não foi
   achado** (precisa do programa). Hipótese: pela superárea/área do mapa.

Medido nos 9.460 mapas: 8.162 têm `musicId` > 0 (8.158 desses existem em `AUM`); 7.691 têm `ambianceId` > 0 (todos
existem em `AUA`). A lista de músicas da subárea (`MA.sa[...].m`, idioma `maps`) tem sempre uma música; ela coincide
com o `musicId` do mapa em só 2.054 dos 8.162 mapas com música. **Para que serve a lista da subárea não foi achado**
(o carregamento do mapa usa só o `musicId`; precisa do programa).

Ambiente: toca os sons de `fundo` em laço e, a cada intervalo sorteado entre `intervalo_min_s` e `intervalo_max_s`,
um dos `esporadicos` (dedução pelos nomes dos campos; a confirmar com o programa).

## Conferência nos arquivos reais

947 sons extraídos em 0,8 s (98,9 MB). Amostra de 60 aberta por um decodificador externo: 60 decodificam; em 54 a
duração bate (±80 ms) com a do arquivo; nos 6 restantes (todos efeitos só com nome) o decodificador estima 0,2 s a
mais (estimativa por taxa média; a duração do arquivo é a de referência).
