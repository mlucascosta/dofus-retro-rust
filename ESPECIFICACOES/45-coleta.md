# 45. Coleta (colher recursos nos objetos do mapa)

Estado em 25/11/2026. As regras abaixo estão com nossas palavras. **Regras ainda não confirmadas contra o jogo oficial.**

## 1. Coleta no jogo

- A coleta é guiada por tabelas e scripts de dados: a tabela `SKILLS` (perícia → função), as perícias de cada ofício e as animações dos objetos. Pontes no código: a entrada da ação, o estado da célula com o pacote `GA`, e o item recebido, o nível do ofício e a XP do personagem.
- Um recurso é um **objeto interativo** do mapa (árvore, minério, planta, peixe). O objeto tem uma lista de perícias (`RegisterIODef(id, ResourceObjectType, {perícia})`, por exemplo o freixo, id 1, perícia 6). O gráfico do objeto (sprite) liga ao id do objeto (exemplo: `[7500] = 1`).
- A perícia (id) é o que o cliente manda: `GA500<célula>;<perícia>`.

## 2. Pacotes e passos, na ordem

1. **Cliente**: `GA500<célula>;<perícia>`. Nosso lado já lê e escreve esse pacote: `crates/retro-protocol/src/client.rs`
   (`UseSkill`, linhas 70, 386 e 427).
2. **Entrada**: a ação fica guardada e `startActionOnCell` é chamado. Nesse caminho o jogo só checa se o objeto da célula **permite** a perícia (`allowSkill`). Não há checagem de distância entre o personagem e a
   célula. Se não permite, nada é enviado (o jogo registra "cheat attempt" e sai).
3. **Despacho**: o personagem chama `onSkillUse`, que cai no tratador de perícias do jogador. Perícia desconhecida: só um log.
4. **Requisitos**: o personagem conhece o ofício (nível maior que zero; zero é recusa), tem o nível mínimo da perícia, e a ferramenta na arma bate com o tipo do ofício ou com a lista de ids. Qualquer falha: **return sem pacote**.
   Pendente: a mensagem de chat para essa falha ainda não está definida.
5. **Estado da célula** tem que ser `ready`. Se não, return sem pacote (mensagem interna `OBJECT NOT READY`).
6. **Célula em `locked`**: `GDF` para o mapa, com o quadro 2.
7. **Ação de troca** `UsingObjectAction` no personagem.
8. **Pacote do ator**: `GA0;501;<ator>;<célula>,<duração>` para todos do mapa, inclusive o ator. O pacote `GA` é montado como `GA` + id da ação + `;` + tipo + `;` + ator + `;` + texto.
9. **Espera** pela duração: ver §3.
10. **Recompensa**: quantidade (§3); `addItem(itemID, quantidade)` e `IQ<ator>|<quantidade>`; XP do ofício se maior que zero, com `JX` sempre e, se subiu de nível, `JS`, `JN`, `STATS`, `Ow` e `JO`.
11. **Célula em `in_use`** e fim da ação de troca.
12. **Animação sozinha**: `in_use` dura 633 ms nos minérios e nas plantas e peixes, e 1033 ms nas árvores; depois passa
    para `notready`. Cada troca automática manda `GDF`.
13. **Reaparecimento**: depois de `respawn` sorteado, contado da recompensa, a célula só volta se
    ainda estiver `notready`; então `readying` (quadro 5, 1000 ms nos minérios e 1033 ms nas árvores) e `ready`.

Pacotes que o jogo manda e já temos: `GDF` (`map.rs` 318-353), `GA` de ação de mapa (`map.rs` 355-395, `SkillUse`),
`IQ` (`server.rs` 408), `JS`, `JX`, `JN` (`server.rs` 328-334). **Nenhum pacote novo para a coleta.**

## 3. Regras de número

- **Duração**: `12000 - 100 x (nível do ofício - nível mínimo da perícia)` ms. O nível é o do
  início da ação. Com a checagem de nível mínimo, a diferença vai de 0 a 100, então a duração vai de 12000 a 2000 ms.
- **Quantidade**: inteiro sorteado de 1 a `2 + diferença / 5` (com a divisão para baixo), **os dois extremos incluídos**.
  O nível usado é o do fim da ação.
- **Reaparecimento**: inteiro sorteado de 6000 a 10000 ms, extremos incluídos. Todas as perícias das
  duas listas (lenhador e mineiro) usam `{6000, 10000}`.
- **XP**: fixo por perícia. Lenhador: 10 a 75. Mineiro: 10 a 50.
- **Nível mínimo e item**: por perícia, nas listas (ex.: lenhador, freixo: nível 0, item 303,
  XP 10; mineiro, ferro: nível 0, item 312, XP 10).
- **Ferramenta**: lenhador tipo 19, mineiro tipo 21, fazendeiro tipo 22. Alquimista e pescador usam lista de ids.
  Pendente: detalhe da lista de ids do pescador.
- **Ofícios**: lenhador 2, mineiro 24, alquimista 26, pescador 36, fazendeiro 28, carniceiro 56, caçador 41.

## 4. O que já temos e o que falta

Já no repositório, pelo dado gerado da linguagem do cliente (`crates/retro-data/src/typed_lang.rs`):

- perícias (`skills`): nome, ofício e se é de fabricação (619-640);
- objetos interativos (`interactiveobjects`): nome, lista de perícias e tipo, e o gráfico que liga ao objeto (676-713);
- nomes dos ofícios (`jobs`, 790-800).
- No mapa, o objeto da célula já sai da camada `object2` e a perícia dele é lida em `state.rs` 847.

**Falta para a coleta sair de verdade** (nada disso está no dado gerado):

- por perícia: nível mínimo, id do item, XP, faixa do reaparecimento (tabelas de dados dos ofícios, não o cliente);
- por ofício: tipo ou lista de ferramentas (tabelas de dados dos ofícios);
- por gráfico do objeto: duração de `in_use` e de `readying` (tabela de animações); hoje não temos a tabela de animações;
- XP dos ofícios: a tabela de nível de ofício (`ExperienceTables.jobs`, vem do banco). Nosso
  `experiencia.txt` é a tabela de personagem, não a de ofício;
- a fórmula da duração e da quantidade é regra do jogo; em Rust fica no código, não no gerador.

## 5. O que o nosso cliente de teste faz (não é a regra do jogo)

`crates/headless-client/src/fake_server.rs`: perícia 6, gráfico 10, 4000 ms de coleta (`GATHER_MS`), 10 de XP
(`GATHER_XP`), ofício 2 no nível 3, um item de 1 a 3 unidades. Tudo isso é invenção nossa para o teste de cliente. Não usar
como regra.

## 6. Pendências (não portadas, ou ainda não confirmadas no jogo)

- **Perícia 161 aparece duas vezes** no mineiro: Bauxita (nível 70) e Dolomita (nível 100). O último registro substitui o primeiro na tabela `SKILLS`, então a Bauxita não é alcançada pela
  perícia 161. Não corrigido: fica como erro conhecido até conferir no jogo oficial.
- Pendente: os tempos de reaparecimento e as recompensas das listas de lenhador e mineiro ainda não estão confirmados.
- **Recusa**: pendente. Nenhuma recusa manda pacote (`GA;0` não aparece neste caminho), e o cliente fica sem resposta. Não sabemos
  se o cliente espera algo (`GKK`, `GA` de fim).
- **`GKK` depois de `GA501`**: pendente o que o jogo faz no fim de ação de coleta.
- **Pacote de item recebido**: `addItem` escolhe entre `OAKO` e outros pela flag `display`. Não fechado.
- **Ferramenta sem arma**: pendente (`p:gearAt(WeaponSlot)` vazio não confirmado); o jogo só falha se o tipo não bate.
- **Aprender o ofício**: pendente (`tryLearnJob` e o nível inicial de ofício).
- **Caminhada até a célula** antes de `GA500`: pendente; o jogo não checa distância nesse caminho.
- **Perícia sem ofício**: perícia 102 com recompensa fixa, sem ofício. Fica para depois.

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

1. **Tabela de perícias de coleta** (gerador fora do repositório, a partir dos dados dos ofícios): por perícia, id,
   ofício, id do objeto (ou gráfico), nível mínimo, id do item, XP, reaparecimento mínimo e máximo (hoje só `skills`
   e `interactiveobjects` vêm da linguagem do cliente).
2. **Ferramenta por ofício**: tipo (19 lenhador, 21 mineiro, 22 fazendeiro) ou lista de ids (alquimista, pescador; ler
   os dados do alquimista e do pescador antes).
3. **Tempos da animação por gráfico**: duração de `in_use` e de `readying` (tabela de animações); sem eles o objeto não
   volta sozinho para `notready`.
4. **Tabela de XP dos ofícios** (`ExperienceTables.jobs`, do banco): hoje só temos a de
   personagem (`experiencia.txt`).
5. **Agendador por mapa**: o jogo espera 12 s (menos o que o nível tira) e depois 6 a 10 s; o servidor em Rust não tem fila de tempo para isso. Não é do ofício, é da casa dos mapas: pendente de quem cuida do
   mapa.
6. **Estado do objeto no mapa** (`LOCKED`, `IN_USE`, `NOT_READY`, `READYING`, `READY`) guardado por célula, com `GDF` a
   cada troca. O tipo do `GDF` existe (`map.rs` 318-353); falta quem guarde o estado.
7. **Pontes do personagem**: `addItem` com o pacote de objeto novo (não fechado), `IQ` e `JX`.

Com 1 a 4 prontos, a volta 3 liga `GA500` em `session.rs` com teste de integração (um personagem, um mapa sintético, um
objeto, tempo passado pelo relógio de teste). Com 5 e 6 faltando, a volta 3 fica no lado da regra e não fecha a coleta.

Pendência extra: a perícia 161 aparece duas vezes no mineiro (§6). Qualquer tabela gerada tem que dizer
qual das duas vale (a última registrada) ou deixar a Bauxita de fora, com aviso.
