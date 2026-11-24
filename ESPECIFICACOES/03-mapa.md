# 03 — Mapas e células

Implementação: `crates/retro-data` (`map`).

## 1. Arquivo

`data/maps/<id>_<data>X.swf` no cliente. Contêiner Flash (ver `02-idioma.md`) com um bloco de código que grava:
`id`, `width`, `height`, `backgroundNum` (fundo), `ambianceId`, `musicId`, `bOutdoor`, `capabilities`, `mapData`
(o texto das células, **cifrado**, em hexadecimal) e alguns indicadores (`canAggro`, `canUseInventory`...).
A chave não está no arquivo: o servidor manda em `GDM|<id>|<data>|<chave>`.

## 2. Decifração

1. **Chave**: os pares hexadecimais da chave viram bytes (um dígito sozinho no fim vale sozinho); no resultado,
   cada `%XX` vira o byte XX. Chame de K, com tamanho L.
2. **Deslocamento**: some `byte mod 16` de todos os bytes de K; tome mod 16 e multiplique por 2. Chame de d.
3. **Bytes**: cada par hexadecimal *i* do `mapData` vira um byte, que faz "ou exclusivo" com `K[(i + d) mod L]`.
4. **Desescape**: no texto resultante, cada `%XX` vira o byte XX.
5. **Conferência**: o texto claro só tem os 64 símbolos do alfabeto e seu tamanho é múltiplo de 10. Se não, a
   chave está errada.

Nos arquivos reais o texto antes do desescape já só tem símbolos do alfabeto (`-` e `_` não são escapados).
As chaves reais, preparadas, têm de 128 a 400 bytes.

## 3. Células

10 símbolos por célula; cada símbolo vale 0–63 (6 bits). Com `d0..d9` os valores:

| Campo | Bits |
|---|---|
| ativa | `d0 & 0x20` |
| linha de visão | `d0 & 0x01` |
| altura (nível) | `d1 & 0x0F` |
| movimento (0 = não anda) | `(d2 & 0x38) >> 3` |
| inclinação | `(d4 & 0x3C) >> 2` |
| chão (11 bits) | `((d0 & 0x18) << 6) | ((d2 & 0x07) << 6) | d3` |
| objeto 1 (14 bits) | `((d0 & 0x04) << 11) | ((d4 & 0x01) << 12) | (d5 << 6) | d6` |
| objeto 2 (14 bits) | `((d0 & 0x02) << 12) | ((d7 & 0x01) << 12) | (d8 << 6) | d9` |
| interativo | `(d7 & 0x02) >> 1` |

Giro e espelhamento do chão e dos objetos: ver `08-graficos-de-mapa.md` (`Cell::layers`). Os bits restantes não
têm campo conhecido; a célula guarda os 10 valores brutos.

## 4. Geometria

O mapa é desenhado na origem (0, 0) da área de jogo, **sem centrar**: as células ocupam 0 a 742 × 0 a 432 e as meias-casas
da borda de cima e da esquerda são cortadas pela janela, como no cliente original (volta 98; a volta 97 tinha centrado).

- Linhas alternadas: a primeira com `largura` células, a segunda com `largura - 1` (deslocada meia célula), e assim
  por diante. O número de células costuma ser `largura × altura + (largura − 1) × (altura − 1)` (479 em 15×17),
  mas há mapas com outro total: use o que o texto traz.
- Losango de 53 × 27 pixels no cliente original; linha a linha, 13,5 pixels para baixo; cada nível de altura acima
  de 7 sobe 20 pixels.

## 5. Conferido

Com os arquivos reais e as chaves do servidor (testes atrás de variável de ambiente): 9.460 arquivos abrem;
9.245 de 9.248 mapas com chave no servidor decifram (os 3 restantes têm chave errada no próprio servidor);
4.163.672 células lidas.
