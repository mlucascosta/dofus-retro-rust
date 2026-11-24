# 09 — Efeitos: feitiços, auras e cinemáticas

Leitor: `retro_data::effect::Effect` (arquivo `efeito.json`, `formato: efeito-1`) junto com a folha da mesma pasta
(`05-figura.md`). Conversor: perfil `feiticos` (e `interface`, para auras e cinemáticas) da ferramentas externas.

## Origem

- `clips/spells/<n>.swf`: 274 animações de feitiço. A animação pode estar na linha do tempo principal (animação `raiz`
  da folha) e em símbolos exportados (que o código cria durante o efeito).
- `clips/spells/icons/<n>.swf`: 541 ícones de feitiço (folha de imagem; zoom 1; sem `efeito.json`).
- `clips/auras/*.swf` (4) e `clips/cinematics/*.swf` (11): mesma classificação.

## O que o código faz

Classificação lida do código de cada arquivo (sem executar), em três tipos:

| `tipo` | Critério | O que o motor faz |
|---|---|---|
| `linha_do_tempo` | o código só toca som, avisa fim, para ou remove o clipe | toca a folha; os eventos estão na folha |
| `orientado` | usa dados que o jogo passa ao efeito — célula de origem (`origem`), célula de destino (`destino`), ângulo (`angulo`), ângulo calculado entre dois pontos (`angulo_calculado`), nível do feitiço (`nivel`) ou giro (`rotacao`) — sem criar clipes nem sortear | toca a folha posicionada e girada pelas `entradas`; **precisa do motor** para a regra exata de cada entrada |
| `particulas` | cria clipes (`clipes_criados` = nomes exportados que o código usa), sorteia números, roda código a cada quadro ou usa temporizador | **precisa do motor**: um executor de partículas; a folha traz cada partícula como animação |

`efeito.json`: `tipo`, `entradas`, `sinais` (pistas: `onEnterFrame`, `attachMovie`, `setInterval`, `Math`,
`aleatorio`, `duplica_clipe`, `relogio`), `clipes_criados`, `precisa_do_motor`, `duracao_quadros` (quadros da linha do
tempo principal).

Parâmetros numéricos de trajetória e de partículas (velocidades, quantidades, ângulos fixos) estão no código como
contas, não como dados: não são extraídos. Para os efeitos `orientado` e `particulas`, o comportamento exato é
reimplementado no motor a partir da leitura do código na ferramentas externas, um efeito de cada vez (`PORTE.md`).

## Classificação nos arquivos reais (815 arquivos de `clips/spells`)

| Tipo | Arquivos |
|---|---|
| ícone (`icons/`) | 541 |
| `linha_do_tempo` | 83 |
| `orientado` | 35 |
| `particulas` | 156 (76 só sorteiam números — quadro ou posição inicial —, 80 criam clipes ou rodam código a cada quadro; 66 dos 156 também usam entradas) |
| **total** | **815** |

Entradas usadas pelos 274 arquivos de animação: destino 55, origem 32, ângulo 27, nível 23, giro 14, ângulo
calculado 11. Auras: 2 `linha_do_tempo`, 2 `particulas` (temporizador e sorteio). Cinemáticas: 11 `linha_do_tempo`.

## Executor na cena (19/11/2026)

O efeito de um feitiço lançado na luta toca na cena pelo número de animação que o servidor manda (`GA;300`): ver
`16-interface-do-pacote.md` §4 (lugar por tipo, eventos, fim). Partículas: há um executor novo (`crates/retro-game/src/particles.rs`, o que `16` §4 descreve); os valores de
trajetória e quantidade são nossos, a conferir com o original.
