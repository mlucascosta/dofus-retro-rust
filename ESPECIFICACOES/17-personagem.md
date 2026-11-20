# 17 — Personagem: atributos, feitiços e itens (C18)

O que o personagem tem, como o servidor conta e como o jogador muda. Escrito a partir do comportamento do servidor de
referência e das telas do programa original; as mensagens ficam em `retro-protocol` (`inventory`, `client`, `server`),
o estado em `retro_game::state` e as janelas em `retro_game::character` e `windows`.

## 1. Atributos

A ficha chega em `As` (grupos separados por `|`, ver `11-mensagens-de-mapa.md`): experiência (atual, piso do nível,
piso do próximo), kamas, pontos de capital, pontos de feitiço, vida, energia, iniciativa, prospecção, pontos de ação e
de movimento e, a partir do grupo 11, os seis atributos de base na ordem dos seus números: força (10), vitalidade (11),
sabedoria (12), sorte (13), agilidade (14), inteligência (15). Cada atributo vem em partes: base, equipamento, dons,
efeitos.

- **Gastar um ponto**: o cliente manda `AB<número do atributo>`. O servidor decide o custo (depende da classe e de
  quanto o atributo já tem) e, se o capital cobre, responde com uma `As` nova. Não há resposta de recusa: sem capital,
  nada volta.
- O cliente só oferece o "+" quando há capital; o que mudou é sempre o que a `As` seguinte disser.

## 2. Feitiços

A lista chega em `SL` (`id~nível~posição;...`). A posição é o lugar na barra de feitiços, em hexadecimal; vazia ou
alta quando o feitiço não está na barra.

- **Subir de nível**: `SB<feitiço>`. Aceito: `SUK<feitiço>~<nível novo>` e uma `As` nova (os pontos de feitiço
  caíram). Recusado: `SUE`. Um feitiço tem seis níveis; subir do nível *n* custa *n* pontos.
- **Mudar de lugar na barra**: `SM<feitiço>|<posição>` (−1 tira da barra). O servidor responde com a mesma `SM`; o
  lugar passa a ser desse feitiço e quem estava nele sai da barra.

## 3. Itens

Um item é `id~modelo~quantidade~posição~efeitos`, os quatro números em hexadecimal; a posição fica vazia quando o item
está na bolsa. Os efeitos ficam como vieram. A lista inteira vem com o personagem escolhido (`ASK`, itens separados por
`;`).

Posições de equipamento: 0 amuleto, 1 arma, 2 anel esquerdo, 3 cinto, 4 anel direito, 5 botas, 6 chapéu, 7 capa,
8 familiar, 9 a 14 troféus, 15 escudo. Acima disso são estados que o servidor dá (montaria, bênçãos, maldições), não
peças que o jogador veste.

| Mensagem | Sentido | O que diz |
|---|---|---|
| `OAKO<item>;...` | servidor | itens recebidos |
| `OCO<item>;...` | servidor | itens cujos efeitos mudaram |
| `OR<id>` | servidor | o item saiu do personagem |
| `OQ<id>\|<quantidade>` | servidor | quantos restam |
| `OM<id>\|<posição>` | servidor | o item agora está nessa posição (em decimal; vazia = de volta à bolsa) |
| `OdE` | servidor | o item não foi destruído |
| `Ow<usado>\|<máximo>` | servidor | carga |
| `OM<id>\|<posição>[\|<quantidade>]` | cliente | vestir na posição, ou −1 para tirar |
| `Od<id>\|<quantidade>` | cliente | destruir essa quantidade |
| `OU<id>` | cliente | usar o item em si mesmo |

Regras do servidor que o cliente respeita: um item vestido não se destrói (tira-se antes); em luta nada disso vale;
vestir numa posição ocupada devolve à bolsa quem estava lá (o servidor avisa com a `OM` de cada um). Depois de vestir,
tirar, usar ou destruir, o servidor manda `As` e `Ow` novas.

**Onde cada tipo de item se veste** (o tipo é o do idioma `items`): 1 amuleto; 2 a 8 e 19 a 22 arma; 9 anel (o
esquerdo se estiver livre, senão o direito); 10 cinto; 11 botas; 16 chapéu; 17 e 81 capa; 18 familiar; 23 troféu (o
primeiro lugar livre); 82 escudo. O que não é equipamento é "usar".

## 4. Janelas

As janelas abrem pelos botões da barra de jogo. Cada uma é desenhada pelo seu molde do pacote quando os seus papéis
estão em `ui_roles::WINDOWS`; senão vale o painel de reserva (uma linha por entrada e duas colunas de ação à direita).

- **Atributos** (`UI_StatsJob`, feito pelo molde): nome, nível, energia e experiência em barra, vida, pontos de ação e
  de movimento, iniciativa, prospecção, os seis atributos (a base e, entre parênteses, o que equipamento e efeitos
  somam), o capital e um "+" por atributo, que só aparece com capital. O painel de ofícios à esquerda começa escondido.
- **Feitiços** (`UI_Spells`, feito pelo molde): os pontos de feitiço e uma linha por feitiço, desenhada pelo molde de
  linha da lista (`SpellsItem`): ícone, nome, nível, custo em pontos de ação, alcance, quantos pontos faltam para subir
  e um "+", que só aparece quando os pontos cobrem o custo e o feitiço não está no nível 6. Clicar numa linha escolhe o
  feitiço; com um feitiço escolhido, clicar num lugar da barra de feitiços pede para pô-lo ali (`SM`). Os visores
  laterais (detalhes do feitiço, subir em etapas) e o filtro por tipo começam escondidos e não estão feitos.
- **Inventário** (`UI_Inventory`, feito pelo molde): cada item vestido no espaço da sua posição (`_ctr0` a `_ctr15`),
  a bolsa numa grade de quatro colunas com o ícone (`itens/<tipo>/<gráfico>`) e a quantidade, kamas e a barra de carga.
  Clicar num item da bolsa escolhe (moldura de destaque e nome embaixo); clicar de novo veste, ou usa quando não é
  equipamento. Clicar num espaço de equipamento devolve o item à bolsa. O painel de reserva (sem molde) tem as mesmas
  ações em colunas, mais "Destruir" com dois cliques. Começam escondidos a prévia do personagem, o painel de item
  vivo, os detalhes do item e o espaço da montaria; os filtros por tipo são desenhados e ainda não filtram.

## 5. A conferir e a fazer

- O custo de cada ponto de atributo (tabela por classe) não é mostrado.
- Inventário: o número de colunas da grade (4) e as cores do espaço de item são leitura do molde, a conferir; a grade
  não rola; faltam destruir e largar pelo molde, os detalhes e efeitos do item, os filtros e a prévia do personagem.
- A lista de feitiços não rola (cabem as primeiras linhas) e tirar um feitiço da barra não tem gesto.
- Largar item no chão, alimentar, conjuntos, efeitos de item por extenso.
- Tudo foi provado contra o servidor falso; contra o the reference, não.
