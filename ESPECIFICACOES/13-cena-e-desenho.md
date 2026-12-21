# 13 — Cena e desenho (o contrato de desenho)

Especificação própria. Vale para o crate `retro-game` (núcleo sem janela) e para qualquer casca que desenhe.

## 1. Divisão

- **Núcleo** (`retro-game`): estado do jogo, atores, animações, som (só a escolha), interface mínima. Não depende de
  janela, placa de vídeo nem som. Monta, a cada quadro, uma **cena**.
- **Casca**: abre a janela, lê teclado e mouse, transforma a cena em pixels, toca os comandos de som e cuida da
  rede. Hoje: `client` (winit + softbuffer, compositor por software do núcleo). Outra casca (Bevy, placa de vídeo)
  só precisa implementar o mesmo contrato.
- A cena é **o único contrato** entre jogo e desenho. A casca não conhece mapas, atores nem animações; o núcleo não
  conhece janela.

## 2. A cena

Tamanho (largura × altura), cor de fundo e uma lista de itens com ordem. Cada item é um de:

| Item | Campos |
|---|---|
| Peça | folha, página, recorte (x, y, l, a) na página, âncora (ponto do recorte sobre a origem), zoom da folha (pixels da folha por pixel da cena), origem (x, y) na cena, escala (sx, sy; negativa = espelho), giro em quartos de volta (horário, depois da escala), cores por casa (até 5, opcional), opacidade 0–1 |
| Retângulo | x, y, largura, altura, cor RGBA |
| Texto | x, y, texto, cor, escala inteira (fonte de mapa de bits 8 × 8) |

Ordem: camada, depois profundidade, depois ordem de entrada (o primeiro fica por baixo). Camadas: fundo (0), chão
(1), objeto 1 (2), mundo (3: objeto 2 do mapa e atores juntos), sobre o mundo (4), interface (10). Profundidade no
mundo: objeto 2 da célula `c` usa a profundidade do mapa (`08`); o ator na célula `c` usa `c × 100 + 50` (na frente
do objeto da própria célula, atrás das células seguintes).

## 3. Como uma peça vira pixels (compositor por software)

Para cada pixel da cena dentro da caixa da peça, toma-se o **centro** do pixel, aplica-se a inversa de
(escala/zoom, depois giro) em relação à origem, soma-se a âncora e lê-se o ponto da folha mais próximo (sem
filtragem). Ponto transparente não pinta. Se a peça tem cores e a folha tem máscara, o ponto da máscara com alfa ≥ 128
diz a casa (a chave de cor mais próxima da folha); a cor da casa entra pela **regra de pintura** e o resultado é
misturado por cima com transparência normal multiplicada pela opacidade.

**Regra de pintura — a conferir com o original.** Fica num único lugar (`compositor::PAINT_RULE`). Valor atual:
*substituir* (a cor da casa troca o RGB do ponto, mantendo a transparência). Alternativa já implementada:
*multiplicar*. O autor confere no Mac com o personagem pintado lado a lado com o cliente original.

## 4. Animação

O quadro sai do **tempo** (ms desde o início × 60), não do número de quadros desenhados. Todo clipe anda a **60 quadros
por segundo**, seja qual for a velocidade gravada no seu SWF (e em `quadros_por_segundo` da folha): o programa é um filme
AS2 (Flash 8) cuja raiz é o `preloader.swf`, de 60 quadros por segundo, e um filme carregado por outro anda na velocidade
da raiz. Conferido em 21/12/2026 no cabeçalho dos SWF do cliente de Mac (`preloader.swf` 60, `loader.swf` 20, figura 80
60, figura 83 12); antes o porte usava a velocidade de cada folha, e as figuras de 40 (a maioria) andavam 1,5 vez mais
devagar.
Laço volta ao início; sem laço para no último. Eventos da folha (`som`, `fim`, `parar`, `remover`) disparam **uma
vez** quando o quadro é alcançado (também quando vários quadros passam entre dois passos). `parar` congela no quadro;
`fim` (ou o último quadro sem laço) avisa o dono, que volta à animação parada; `remover` tira o efeito.

Direção do protocolo (0–7) → letra da folha e espelho: 0 `R`, 1 `F`, 2 `S`, 3 `F` espelhado, 4 `R` espelhado,
5 `B` espelhado, 6 `L`, 7 `B`. **A conferir** (pendência de `05`), num único lugar (`animation::SHEET_DIRECTION`).
Falta de animação: a direção oposta espelhada, depois `S`, depois a primeira da ação.

Gráficos de mapa animados começam no quadro 0, ou num quadro sorteado (determinístico por semente, célula e número)
quando marcados `aleatorio`.

## 5. Atores

- Andar: 0,07 px/ms; correr: 0,16 px/ms; corre quando o caminho tem 4 células ou mais. A posição sai do tempo,
  interpolada entre centros de células.
- Montaria: quando o ator tem montaria, a folha do cavaleiro tem camadas `tras` e `frente`; ordem: montaria de trás,
  cavaleiro, montaria da frente (montaria de teste: figura 7002).
- Acessórios: os encaixes do quadro (posição + matriz) recebem a folha do acessório pelo gráfico do item; casa do
  acessório por posição: 1 a 5 (a conferir).

## 6. Cena lógica e tradução 2D

São dois níveis (C23, feito em 19/11/2026):

1. **Cena lógica** (`retro_game::logical::LogicalScene`), montada pelo núcleo (`GameState::logical_scene`), **sem
   pixels**: o mapa (número e semente dos quadros iniciais sorteados), o instante, as células destacadas (caminho
   pedido, na ordem, sem repetição) e cada ator (`LogicalActor`) com número, tipo, nome, figura, escala, três cores,
   itens visíveis, montaria (figura e cores), **lugar**, direção do protocolo, ação da animação por nome (`static`,
   `walk`, `run`...) e o relógio da animação (`Animator`: início, laço, quadro parado). Lugar (`ActorPlace`): sobre
   uma célula, ou entre duas células vizinhas com o progresso de 0 a 1 enquanto anda; a célula de profundidade é a
   mais próxima (progresso < 0,5 → a de saída). Nada aqui cita folha, página, recorte ou pixel de tela.
2. **Tradução 2D** (`retro_game::render2d::render`), usada pelas cascas 2D: põe as peças do mapa (`08`), os losangos
   do caminho, as peças de cada ator (montaria de trás, corpo ou cavaleiro, acessórios nos encaixes, montaria da
   frente), um marcador quando a figura falta no pacote e o nome dos personagens. O ponto de um lugar na tela é o
   centro da célula, ou a reta entre os dois centros (`screen_point`). `GameState::scene` é exatamente
   `render(logical_scene())`.

Uma casca 3D (futura, decisão do autor: cenário 3D, câmera isométrica fixa, personagens com cel shading) lê a mesma
cena lógica e troca só a tradução: põe modelos nas células, escolhe o clipe pela ação e pela direção, e usa o mesmo
relógio. Nada 3D foi feito agora.

## 7. Como se testa

Com o pacote sintético gerado no teste (arte própria em blocos): posições por invariantes (ponto do boneco sobre a
célula, cobertura do losango pelo chão, espelho e giro), não por imagens guardadas. A cena lógica é testada **sem
abrir pacote nenhum** (`retro-game/tests/logical_scene.rs`): lugares e progresso durante o andar, ordem dos atores,
determinismo, e um consumidor que não é 2D (atores por célula) usando só a cena lógica.
