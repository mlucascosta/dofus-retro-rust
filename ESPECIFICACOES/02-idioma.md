# 02 — Arquivos de idioma

Implementação: `crates/retro-data` (`swf`, `avm1`, `lang`, `typed_lang`).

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

## 5. Tipos lidos com campos nomeados (C9)

O porte tipa só o que a janela usa agora; o resto continua como valor genérico. Os arquivos ficam no pacote em
`idioma/<tipo>_<língua>.json` (`idioma-1`). Regra de leitura: cada entrada é um objeto numerado (ou lista com
buracos); a entrada com campo obrigatório faltando ou de outro tipo é **pulada e contada** (`ignoradas`), nunca
derruba a leitura. Campo opcional faltando vira valor neutro (texto vazio, zero, lista vazia).

| Arquivo | Variável | Entrada | Campos usados |
|---|---|---|---|
| `maps` | `MA.m` | mapa do mundo | `x`, `y` (coordenadas, obrigatórias), `sa` (subárea, obrigatória) |
| `maps` | `MA.sa` | subárea | `n` nome, `a` área, `m` lista de músicas (uso não achado) |
| `maps` | `MA.a`, `MA.sua` | área, superárea | `n` nome, `sua` superárea; a superárea é só o nome |
| `audio` | `AUM`, `AUE` | música, efeito | `f` arquivo, `l` laço, `v` volume 0–100 (padrão 100), `o` deslocamento |
| `audio` | `AUA` | ambiente | `bg` sons de fundo, `n` esporádicos, `mind`/`maxd` intervalo em segundos |
| `audio` | `AUMC`, `AUEC`, `AUAC` | constantes | nome legível → número |
| `classes` | `G` | classe | `sn` nome curto, `ln` nome longo, `d` descrição, `s` feitiços iniciais |
| `items` | `I.u`, `I.t` | item, tipo de item | `n` nome, `t` tipo, `g` gráfico (liga ao acessório), `l` nível; tipo: `n` |
| `spells` | `S` | feitiço | `n` nome, `d` descrição, `l1` a `l6` níveis (tabela abaixo) |
| `monsters` | `M` | monstro | `n` nome e `g` figura (obrigatórios), `b` raça, `a` alinhamento (−1 nenhum), `d`, `k`, `s` (indicadores não decifrados), `g1`…`g10` graus: `l` nível, `r` 7 resistências, raros `lp`, `ap`, `mp` |
| `monsters` | `MR`, `MSR` | raça, super-raça | `n` nome, `s` a de cima (número em texto); a chave pode ser −1 |
| `dialog` | `D.q`, `D.a` | pergunta, resposta | o texto, pelo número que o servidor manda |
| `npc` | `N.d`, `N.a` | não jogável, ação | `n` nome, `a` ações oferecidas; ação: o nome. A aparência vem do servidor |

**Nível de feitiço** (`SpellLevel`): lista de 21 posições. Significados deduzidos dos valores e dos campos de nível
do servidor de referência; a posição 11 não foi decifrada (0 em 97 % dos níveis).

| Posição | Campo | Posição | Campo |
|---|---|---|---|
| 0 | efeitos normais | 11 | não decifrado |
| 1 | efeitos de golpe crítico (nulo = nenhum) | 12 | lançamentos por turno (0 = sem limite) |
| 2 | custo em PA | 13 | lançamentos por alvo por turno |
| 3, 4 | alcance mínimo e máximo | 14 | turnos entre lançamentos |
| 5 | golpe crítico, "1 em N" (0 = nunca) | 15 | zona de cada efeito, duas letras cada (`12`) |
| 6 | falha crítica, "1 em N" | 16, 17 | estados exigidos, estados que impedem |
| 7 | só em linha | 18 | nível mínimo do personagem |
| 8 | precisa de linha de visão | 19 | falha crítica encerra o turno |
| 9 | precisa de célula livre | 20 | número único do nível |
| 10 | alcance pode ser aumentado | | |

Cada efeito: `[efeito, parâmetro 1, parâmetro 2, parâmetro 3, turnos, chance %, condição, dados]` (parâmetro
ausente = nulo; dados como `1d3+8`). Nível com outro formato é pulado e contado.

"Área (Subárea)" e as coordenadas do mapa do mundo dão o rótulo do mapa na interface. Conferência nos arquivos
reais (atrás de `DOFUS_RETRO_IDIOMA`, teste `typed_lang`): as contagens de mapas, subáreas, áreas, classes,
itens e feitiços batem com o dossiê; 9.569 níveis de feitiço lidos, nenhum pulado; 1.553 monstros (7.909 graus), 78
raças, 20 super-raças, 1.191 não jogáveis e 8 ações. Perguntas e respostas: 7.459 e 6.857 (o dossiê dá 7.365 e
6.842, de uma leitura anterior; o teste só exige mais de 7.000 e 6.500).

## 6. Tradução própria por cima do idioma

- O pacote de dados pode ter `idioma/traducao_<língua>.json` (formato `traducao-1`): `{"itens": {"<id>": "<nome>"}, "tipos": {...}, "profissoes": {...}}`. Ao abrir o idioma, cada nome dali troca o do idioma oficial; números que o idioma não tem são ignorados. Arquivo ilegível é erro (melhor falhar que mostrar metade).
- `monstros` também: os nomes de monstro mudam com o mesmo glossário dos itens, para o item e o monstro de onde ele cai terem o mesmo nome.
- O arquivo fica só no pacote, nunca em repositório: os nomes são do jogo. Quem o gera é uma ferramenta da ferramentas externas (`ferramentas/traducao/gerar_traducao.py`).
- Medição no idioma `pt` (23/11): profissões todas em português; dos 11.641 itens, os nomes já vêm em português, mas deixam em inglês os nomes próprios de criaturas e lugares (664 palavras; as mais comuns aparecem de 30 a 64 vezes). A primeira tradução troca 20 desses nomes por formas em português, decididas pelo sentido do nome original francês (420 itens mudam); a segunda, mais 10 (462 itens e 133 monstros). Concordância: quando o nome do glossário vira masculino e é o núcleo do nome (no começo), o adjetivo feminino logo depois passa ao masculino por uma tabela pequena ("Craquelador Polido"); em "Perna de X Conservada" o adjetivo concorda com "Perna" e não muda. Nomes de classe e palavras que já são portuguesas ficam.
