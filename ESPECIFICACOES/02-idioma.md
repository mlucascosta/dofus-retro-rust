# 02 — Arquivos de idioma

Implementação: `crates/retro-dados` (`swf`, `avm1`, `idioma`).

## 1. Onde estão

- `versions_<língua>.txt`: uma linha `&f=` seguida de itens `tipo,língua,versão` separados por `|`. Diz qual versão
  de cada tipo vale para a língua. São 38 tipos (feitiços, itens, mapas, diálogos, classes...).
- `swf/<tipo>_<língua>_<versão>.swf`: um arquivo Flash por tipo, língua e versão.

## 2. Contêiner Flash

- Cabeçalho de 8 bytes: assinatura `FWS` (sem compressão) ou `CWS` (o resto comprimido com zlib), versão, tamanho
  total (u32, little endian).
- Depois: retângulo da tela (os 5 primeiros bits dizem quantos bits tem cada um dos quatro números; o retângulo ocupa
  `teto((5 + 4 × bits) / 8)` bytes), taxa de quadros (2 bytes) e número de quadros (2 bytes).
- Blocos: cabeçalho u16 LE; tipo = 10 bits altos, tamanho = 6 bits baixos; tamanho 63 indica que o tamanho real
  vem num u32 LE logo depois. O bloco de tipo 0 encerra. O bloco de tipo 12 traz código.

## 3. Código

Os arquivos de idioma e de mapa usam só um subconjunto da máquina de pilha da linguagem do cliente: não há saltos
nem funções definidas. Instrução: 1 byte de código; se ≥ 0x80, segue u16 LE com o tamanho dos dados.

| Código | Efeito |
|---|---|
| 0x00 | fim |
| 0x88 | define a tabela de constantes: u16 quantidade, depois textos terminados em zero |
| 0x96 | empilha valores; cada um com 1 byte de tipo: 0 texto (até o zero), 1 número de 4 bytes, 2 nulo, 3 indefinido, 4 registrador (1 byte), 5 booleano (1 byte), 6 número de 8 bytes **com as metades de 4 bytes trocadas**, 7 inteiro de 4 bytes, 8 constante (índice de 1 byte), 9 constante (índice de 2 bytes) |
| 0x17 | descarta o topo |
| 0x1C | lê variável (tira o nome, empilha o valor) |
| 0x1D | grava variável (tira o valor, tira o nome) |
| 0x4E | lê campo (tira o nome do campo, tira o objeto) |
| 0x4F | grava campo (tira valor, nome do campo, objeto) |
| 0x42 | monta lista (tira a quantidade e os elementos; o primeiro tirado é o elemento 0) |
| 0x43 | monta objeto (tira a quantidade e os pares; em cada par sai primeiro o valor, depois o nome) |
| 0x40 | cria objeto novo (tira o nome do tipo, a quantidade e os argumentos) |
| 0x47 | soma (texto se um dos lados é texto) |
| 0x52 | chama método (tira nome, objeto, quantidade e argumentos; empilha indefinido) — aparece uma vez por arquivo, para permissão de domínio |
| 0x3D, 0x4A, 0x4B | chama função, converte para número, converte para texto (raros) |

Objetos são referências: `X = new Object()` e depois `X[1] = {...}` altera o mesmo objeto. Chaves numéricas viram
texto. Qualquer outra instrução é erro (para nunca devolver dado errado em silêncio).

Conferido contra os arquivos reais (sem copiar nada): os 532 arquivos usam só as instruções acima.

## 4. Conteúdo

Cada arquivo grava variáveis de controle (`VERSION`, `FILE_BEGIN`, `FILE_END`) e uma ou mais variáveis de dado
(por exemplo, uma letra para o tipo: objeto cujas chaves são os números das entradas). O significado dos campos de
cada tipo está no dossiê do cliente (fora deste repositório) e será especificado aqui tipo a tipo quando o porte
chegar a ele.
