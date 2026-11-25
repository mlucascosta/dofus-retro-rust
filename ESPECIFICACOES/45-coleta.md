# 45. Coleta (colher recursos nos objetos do mapa)

Estado em 25/11/2026. Fonte: leitura da referência (the reference, `the reference/the reference-Game` no commit 038dd961, clone local
``), só leitura. Nada de código ou texto dela entra aqui; o que segue são as regras com nossas
palavras. As linhas citadas são desse commit. **Lido do the reference, não provado contra o jogo oficial.**

## 1. O que a referência chama de coleta

- A coleta não está em Java. Está em scripts Lua: a tabela `SKILLS` (perícia → função) em , as
  perícias de cada ofício em  e as animações dos objetos em .
  Os trechos Java que os alimentam são a entrada da ação ( 3918-3920 e 4159-4183) e as pontes
   100-118 (estado da célula e pacote `GA`) e  553-607 (item recebido, nível do ofício, XP).
- Um recurso é um **objeto interativo** do mapa (árvore, minério, planta, peixe). O objeto tem uma lista de perícias
  (`RegisterIODef(id, ResourceObjectType, {perícia})`,  3, por exemplo o freixo, id 1,
  perícia 6). O gráfico do objeto (sprite) liga ao id do objeto em  25-… (`[7500] = 1`).
- A perícia (id) é o que o cliente manda: `GA500<célula>;<perícia>`.

## 2. Pacotes e passos, na ordem (referência)

1. **Cliente**: `GA500<célula>;<perícia>`. Nosso lado já lê e escreve esse pacote: `crates/retro-protocol/src/client.rs`
   (`UseSkill`, linhas 70, 386 e 427).
2. **Entrada**: `gameAction` guarda a ação e chama `startActionOnCell` ( 4159-4183;  3049).
   Nesse caminho a referência só checa se o objeto da célula **permite** a perícia (`allowSkill`,
    21-23;  3050-3071). Não há checagem de distância entre o personagem e a
   célula. Se não permite, nada é enviado (a referência escreve "cheat attempt" e sai).
3. **Despacho**:  3072 chama `onSkillUse`, que cai em `Handlers.players.onSkillUse`
   ( 3-11). Perícia desconhecida: só um log.
4. **Requisitos** ( 24-61): o personagem conhece o ofício (nível maior que zero; zero é recusa, linha 32),
   tem o nível mínimo da perícia (linha 37), e a ferramenta na arma bate com o tipo do ofício (linha 52) ou com a lista
   de ids (linhas 44-50). Qualquer falha: **return sem pacote** (a referência tem `TODO: Chat message ?`).
5. **Estado da célula** tem que ser `ready` ( 110-114). Se não, return sem pacote ("OBJECT NOT READY").
6. **Célula em `locked`** ( 116): `GDF` para o mapa, com o quadro 2 ( 640-686).
7. **Ação de troca** `UsingObjectAction` no personagem ( 117).
8. **Pacote do ator**: `GA0;501;<ator>;<célula>,<duração>` para todos do mapa, inclusive o ator ( 126;
    111-118;  1411-1419 monta `GA` + id da ação + `;` + tipo + `;` + ator + `;` + texto).
9. **Espera** pela duração ( 128): ver §3.
10. **Recompensa** ( 168-184): quantidade (§3); `addItem(itemID, quantidade)` ( 152-154) e
    `IQ<ator>|<quantidade>` ( 1322-1325;  553-557); XP do ofício se maior que zero
    ( 182), com `JX` sempre ( 596-607) e, se subiu de nível, `JS`, `JN`, `STATS`, `Ow` e `JO`
    ( 70-91).
11. **Célula em `in_use`** ( 133) e fim da ação de troca (135).
12. **Animação sozinha**: `in_use` dura 633 ms nos minérios e nas plantas e peixes, e 1033 ms nas árvores; depois passa
    para `notready` ( 4,  5,  4,  4). Cada troca
    automática manda `GDF` ( 666-686; o comentário ali diz que o oficial não manda, a referência manda).
13. **Reaparecimento** ( 140-143): depois de `respawn` sorteado, contado da recompensa, a célula só volta se
    ainda estiver `notready`; então `readying` (quadro 5, 1000 ms nos minérios e 1033 ms nas árvores) e `ready`.

Pacotes que a referência manda e já temos: `GDF` (`map.rs` 318-353), `GA` de ação de mapa (`map.rs` 355-395, `SkillUse`),
`IQ` (`server.rs` 408), `JS`, `JX`, `JN` (`server.rs` 328-334). **Nenhum pacote novo para a coleta.**

## 3. Regras de número (referência)

- **Duração**: `12000 - 100 x (nível do ofício - nível mínimo da perícia)` ms ( 1 e 162-165). O nível é o do
  início da ação. Com a checagem de nível mínimo, a diferença vai de 0 a 100, então a duração vai de 12000 a 2000 ms.
- **Quantidade**: inteiro sorteado de 1 a `2 + diferença / 5` (com a divisão para baixo), **os dois extremos incluídos**
  ( 170, `math.random(1, n)` do Lua). O nível usado é o do fim da ação.
- **Reaparecimento**: inteiro sorteado de 6000 a 10000 ms, extremos incluídos ( 93-97). Todas as perícias das
  duas listas lidas (lenhador e mineiro) usam `{6000, 10000}`.
- **XP**: fixo por perícia (`xp` na lista,  182). Lenhador: 10 a 75. Mineiro: 10 a 50.
- **Nível mínimo e item**: por perícia, nas listas (ex.: lenhador,  6-21, freixo: nível 0, item 303,
  XP 10; mineiro, , ferro: nível 0, item 312, XP 10).
- **Ferramenta**: lenhador tipo 19 ( 2), mineiro tipo 21 ( 2), fazendeiro tipo 22
  ( 2). Alquimista e pescador usam lista de ids ( 15, , não lido em
  detalhe).
- **Ofícios**: lenhador 2, mineiro 24, alquimista 26, pescador 36, fazendeiro 28, carniceiro 56, caçador 41
  ().

## 4. O que já temos e o que falta

Já no repositório, pelo dado gerado da linguagem do cliente (`crates/retro-data/src/typed_lang.rs`):

- perícias (`skills`): nome, ofício e se é de fabricação (619-640);
- objetos interativos (`interactiveobjects`): nome, lista de perícias e tipo, e o gráfico que liga ao objeto (676-713);
- nomes dos ofícios (`jobs`, 790-800).
- No mapa, o objeto da célula já sai da camada `object2` e a perícia dele é lida em `state.rs` 847.

**Falta para a coleta sair de verdade** (nada disso está no dado gerado):

- por perícia: nível mínimo, id do item, XP, faixa do reaparecimento (Lua dos ofícios, não o cliente);
- por ofício: tipo ou lista de ferramentas (Lua dos ofícios);
- por gráfico do objeto: duração de `in_use` e de `readying` (Lua das animações); hoje não temos a tabela de animações;
- XP dos ofícios: a tabela de nível de ofício (`ExperienceTables.jobs`, vem do banco,  169). Nosso
  `experiencia.txt` é a tabela de personagem, não a de ofício;
- a fórmula da duração e da quantidade é regra da referência; em Rust fica no código, não no gerador.

## 5. O que o nosso cliente fake faz (não é a referência)

`crates/headless-client/src/fake_server.rs`: perícia 6, gráfico 10, 4000 ms de coleta (`GATHER_MS`), 10 de XP
(`GATHER_XP`), ofício 2 no nível 3, um item de 1 a 3 unidades. Tudo isso é invenção nossa para o teste de cliente. Não usar
como regra.

## 6. Pendências (não portadas, ou duvidosas na referência)

- **Perícia 161 aparece duas vezes** no mineiro: Bauxita (nível 70,  15) e Dolomita (nível 100,
   17). O último registro substitui o primeiro na tabela `SKILLS`, então a Bauxita não é alcançada pela
  perícia 161 na referência. Não corrigimos: fica como erro conhecido da referência até conferir no jogo oficial.
- As listas de lenhador e de mineiro têm `TODO: Fix respawn timers` e `FIXME timing / Reward`: os números de tempo e de
  recompensa são da referência, sem garantia.
- **Recusa**: nenhuma recusa manda pacote (`GA;0` não aparece neste caminho). O cliente fica sem resposta. Não sabemos
  se o cliente espera algo (`GKK`, `GA` de fim). Não lido.
- **`GKK` depois de `GA501`**: não lido o que a referência faz no fim de ação de coleta.
- **Pacote de item recebido**: `addItem` da referência ( 2529-2562) escolhe entre `OAKO` e outros pela
  flag `display`. Não fechado.
- **Ferramenta sem arma**: `p:gearAt(WeaponSlot)` vazio não foi lido; a referência só falha se o tipo não bate.
- **Aprender o ofício**: `tryLearnJob` e o nível inicial de ofício não lidos ( 575-580).
- **Caminhada até a célula** antes de `GA500`: não lido; o servidor de referência não checa distância nesse caminho.
- **Perícia sem ofício** ( 31): perícia 102 com recompensa fixa, sem ofício. Fica para depois.

## 7. Porte (volta 2): regras puras em `crates/game-server/src/jobs.rs`

- `meets_level`: o ofício precisa ser conhecido (nível maior que zero) e o nível atingir o mínimo (§2, passo 4).
- `gather_time_ms`: 12000 menos 100 por nível acima do mínimo, `None` sem nível (§3).
- `gather_quantity`: inteiro de 1 a `2 + diferença / 5`, extremos incluídos, sorteado com semente (§3).
- `respawn_ms`: inteiro de 6000 a 10000, extremos incluídos, sorteado com semente (§3).
- `ToolRule` e `tool_matches`: ferramenta por tipo ou por lista de ids; sem arma, nunca bate (§2, passo 4).

Sorteio: a semente é dada por quem chama, como nos feitiços (`spells.rs`). Os testes conferem os limites com 20 mil
sementes e que os dois extremos saem. Duas expectativas erradas minhas foram corrigidas antes do commit (ofício 0 não
pode sortear; 30 de nível com mínimo 10 dá 10000 ms). A fórmula não mudou.

## 8. Parada (volta 3): fiação no `session.rs` não feita

A ação `GA500` ainda cai no `_ => Reply::default()` de `session.rs` (linha 290 no ramo de mensagens de jogo), então o
cliente não recebe nada. Para ligar a coleta falta, nesta ordem:

1. **Tabela de perícias de coleta** (gerador, na ferramentas externas, a partir dos  do the reference): por perícia, id,
   ofício, id do objeto (ou gráfico), nível mínimo, id do item, XP, reaparecimento mínimo e máximo (hoje só `skills`
   e `interactiveobjects` vêm da linguagem do cliente).
2. **Ferramenta por ofício**: tipo (19 lenhador, 21 mineiro, 22 fazendeiro) ou lista de ids (alquimista, pescador; ler
    e  antes).
3. **Tempos da animação por gráfico**: duração de `in_use` e de `readying` (); sem eles o objeto não
   volta sozinho para `notready`.
4. **Tabela de XP dos ofícios** (`ExperienceTables.jobs`, do banco,  169): hoje só temos a de
   personagem (`experiencia.txt`).
5. **Agendador por mapa**: a referência espera 12 s (menos o que o nível tira) e depois 6 a 10 s por `World.delayForMs`;
   o servidor em Rust não tem fila de tempo para isso. Não é do ofício, é da casa dos mapas: pendente de quem cuida do
   mapa.
6. **Estado do objeto no mapa** (`LOCKED`, `IN_USE`, `NOT_READY`, `READYING`, `READY`) guardado por célula, com `GDF` a
   cada troca. O tipo do `GDF` existe (`map.rs` 318-353); falta quem guarde o estado.
7. **Pontes do personagem**: `addItem` com o pacote de objeto novo da referência ( 2529-2562, não fechado), `IQ` e `JX`.

Com 1 a 4 prontos, a volta 3 liga `GA500` em `session.rs` com teste de integração (um personagem, um mapa sintético, um
objeto, tempo passado pelo relógio de teste). Com 5 e 6 faltando, a volta 3 fica no lado da regra e não fecha a coleta.

Pendência extra da referência: a perícia 161 aparece duas vezes no mineiro (§6). Qualquer tabela gerada tem que dizer
qual das duas vale (a última, pelo registro da referência) ou deixar a Bauxita de fora, com aviso.
