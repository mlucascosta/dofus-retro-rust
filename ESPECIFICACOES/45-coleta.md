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
- Pendente: os tempos de reaparecimento e as recompensas das listas de lenhador e mineiro ainda não estão confirmados. Peixe raro e distância da vara não têm regra na referência (T294: a pesca de lá é só a tabela de peixes por perícia, 124 a 131, sem sorteio raro nem alcance): deixam de ser lacuna.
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

## 8. Parada (volta 3): fiação no `session/` não feita

A ação `GA500` ainda cai no `_ => Reply::default()` de `session/` (linha 290 no ramo de mensagens de jogo), então o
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

Com 1 a 4 prontos, a volta 3 liga `GA500` em `session/` com teste de integração (um personagem, um mapa sintético, um
objeto, tempo passado pelo relógio de teste). Com 5 e 6 faltando, a volta 3 fica no lado da regra e não fecha a coleta.

Pendência extra: a perícia 161 aparece duas vezes no mineiro (§6). Qualquer tabela gerada tem que dizer
qual das duas vale (a última registrada) ou deixar a Bauxita de fora, com aviso.

## 9. Dados de ofício do jogo (volta 2 do imp2)

**Fonte e método.** Os números desta seção vêm das tabelas de ofício do jogo, lidas pelo leitor da spec 46 §7
(sem executar nada). O importador escreve os arquivos da spec 46 §8. Nada disso entra no repositório.

**Objeto ligado à perícia pela lista do próprio objeto.** No jogo, a perícia de coleta não aponta para o
objeto pela tabela do ofício (o campo `obj` só dá o nome). Quem decide é a lista de perícias de cada objeto interativo.
Por isso o importador procura, para cada perícia, os objetos de recurso que a trazem. Um campo `obj` que aponta para outro
objeto (o fazendeiro tem o trigo redefinido com lista vazia) não muda o resultado.

**Regras confirmadas pela leitura** (o que o gerador faz e o que o jogo confere):
- Perícia repetida no mesmo ofício: vale a última registrada (é o que a tabela de perícias do jogo guarda). Só a
  perícia 161 é repetida (mineiro); a última é a Dolomita (nível 100, item 7033, XP 50). A Bauxita, de nível 70, não
  tem objeto com a perícia 161 e não entra. Isso fecha a pendência P5 da spec 46 pelo lado do gerador.
- Ferramenta: lenhador tipo 19, mineiro tipo 21, fazendeiro tipo 22. O alquimista passa uma lista de ids, mas a
  coleta só copia `toolType` e um campo `toolID` (singular) para a regra, que o alquimista não preenche. Então a
  coleta do alquimista não confere ferramenta. O craft confere a lista (outra regra, fora desta spec).
- Duração, quantidade e reaparecimento: valem as fórmulas da §3 (duração calculada no início da ação, quantidade no fim). Os valores de reaparecimento de todas as perícias de lenhador, mineiro, fazendeiro e
  alquimista são `6000` a `10000`.
- Tempos de animação: troca para `inuse` de 633 ms (minérios, plantas e cereais) e 1033 ms (árvores); troca para
  `readying` de 1000 ms (minérios, plantas e cereais) e 1033 ms (árvores). Os gráficos e seus objetos estão em
  `animacoes-coleta.txt`.
- Tabela de XP de ofício: uma lista de 100 valores, com o nível 1 em `0`. Vira `experiencia-oficios.txt`.

**Pescador (fora desta volta).** As perícias do pescador não passam pela coleta comum: têm chance de sucesso (40% abaixo
do nível 30; 100% em certas horas; 66,6% no resto; 100% para uma perícia fixa), tempo pela metade no acerto, e o item
é escolhido ao acaso entre uma lista. Não portado: fica para depois (spec 46 §8, P12). O sorteio com a mesma chance
e a mesma escolha é regra do jogo, então entra junto com o relógio do jogo.

**Pesquisa em fontes da comunidade.** Guias de jogo de versões mais novas descrevem a coleta de forma diferente do que as
tabelas trazem. Elas dizem que a coleta leva 3 segundos sem depender do nível, que o ofício vai até o nível 200, que o
lenhador não precisa de ferramenta, e que os níveis de cada recurso são outros (o freixo abre no nível 1, o carvalho
no 60). As tabelas trazem: 12 segundos menos 100 ms por nível acima do mínimo, nível máximo 100, ferramenta obrigatória.
Quando as duas divergem, vale o que as tabelas trazem. A divergência fica como pendência (abaixo), e não muda nada no código.

**Pendências (desta volta)**
1. **Alquimista sem conferência de ferramenta na coleta** (spec 46 P10): a lista de ids do alquimista não chega à regra
   da coleta, embora o dado pareça querer conferi-la. Seguimos o que as tabelas trazem. Confirmar no jogo.
2. **Reaparecimento e recompensa do lenhador**: o próprio dado traz um aviso de "corrigir os tempos". Os valores saem como
   estão. Confirmar no jogo.
3. **Pescador** fora da tabela (ver acima).
4. **Divergência com a comunidade** (duração fixa, nível máximo 200, lenhador sem ferramenta, níveis de recurso). Vale a
   tabela. Confirmar no jogo antes de mudar.
5. **Perícia 161** (spec 46 P5): o gerador escolhe a última registrada. Confirmar no jogo se a Bauxita deve existir.
6. **Nome do objeto diferente da lista de perícias** (dez casos no mineiro e um no fazendeiro): a lista do ofício
   nomeia um objeto, mas a perícia está na lista de outro objeto. Por exemplo, a perícia do cobre está na lista do
   objeto de id 53, que o dado chama de cobre, e a perícia da prata está na lista do objeto 24. O gerador segue a lista
   do objeto (é o que o jogo faz). O aviso do gerador lista cada caso. Conferir no jogo qual objeto é qual antes de
   usar a tabela. No fazendeiro, o trigo tem dois objetos com esse nome; o segundo não traz perícia.
7. **Objeto sem animação**: o objeto 39 (a lista de perícias do fazendeiro o traz) não tem tempo de animação no
   dado. Sem ele, a troca não volta sozinha. Pendente: o que o jogo faz nesse caso.

## 10. Volta 3 do imp2: tabelas da coleta no servidor (parcial)

**O que esta volta faz.** O servidor lê as quatro tabelas da spec 46 §8 (`coleta-pericias.txt`, `ferramentas-oficios.txt`,
`animacoes-coleta.txt` e `experiencia-oficios.txt`) e responde às consultas que a regra precisa: a perícia de um objeto,
o tipo de ferramenta de um ofício, os tempos de um gráfico e a XP de um nível de ofício. Os leitores são funções puras de
texto, com o número da linha no erro, como os outros arquivos do servidor.

**O que não faz, e por quê.** A ação `GA500` continua caindo no caminho padrão de `session/`. Ligar a coleta de fato
depende de dois itens desta seção que o servidor ainda não tem (§8, itens 5 e 6):
- **Estado do objeto por célula.** O mapa do servidor guarda, por célula, só se o objeto é interativo (`grid.rs`); não
  guarda o gráfico nem o número do objeto. Sem isso, o servidor não sabe qual perícia a célula aceita nem qual animação
  usar.
- **Agendador de tempo.** A troca de animação e o reaparecimento precisam de um relógio que mande `GDF` sem o cliente
  pedir. Há `world.now` para os grupos de monstro, mas nenhum agendador por mapa.
Com essas duas partes, a ligação em `session/` é pequena; sem elas, qualquer ligação inventaria a regra do tempo.

**Regras que a volta fixa** (todas vindas da spec 45 §2 a §3 e §9):
- Consulta da perícia: a chave é o par (perícia, objeto). Uma perícia sem linha para o objeto não é de coleta.
- Ferramenta: `type:N` confere o tipo da arma; `none` não confere nada. Sem arma, `type:N` não bate (já é a regra de
  `tool_matches`).
- Animação: a chave é o gráfico. A linha só existe para gráficos de objetos que têm perícia.
- XP de ofício: nível 1 é a primeira linha. Nível fora da tabela não tem XP (a tabela tem 100 níveis).

**Testes desta volta**: os leitores das quatro tabelas, com texto sintético (linha boa, linha com campo ruim, linha
repetida, faltando campo); as consultas (perícia de um objeto, ferramenta de um ofício, tempo de um gráfico, XP por
nível); a regra de ferramenta com `none`.

**Pendências que continuam**
- Ligação em `session/` (`GA500`), recusa sem pacote (spec 45 §6), e os pacotes `GA0;501` e `GDF`: dependem dos
  itens 5 e 6 acima.
- Pescador (spec 46 §8, P12).
- As pendências da spec 45 §9 (nomes de objeto, animação ausente, alquimista).

## 11. Pesca (volta 1 do pescador): regras puras

**Por que é outra regra.** O pescador (ofício 36) não segue a coleta comum das §2 e §3. Cada perícia de pesca tem
tempo base, sorte, escolha de item e ferramenta próprios. A coleta comum continua igual.

**O que o jogo faz (nossas palavras).**
- **Tempo base**: 16 segundos, menos 100 ms por nível acima do mínimo da perícia. (A coleta comum usa 12 s.)
- **Sorte**: no início da ação o jogo sorteia se a pesca dá certo. A chance, em porcentagem:
  - 100% na perícia do peixe certo (a única que não erra);
  - 40% quando o ofício está abaixo do nível 30;
  - 100% em certas horas do relógio do servidor: das 23h às 2h59, das 6h às 8h59 e das 18h às 20h59;
  - 66,6% no resto.
- **Tempo com acerto**: o tempo cai pela metade. Sem acerto, o tempo fica cheio e vai de 6 s a 16 s; com acerto, vai de
  3 s a 8 s.
- **Falha**: a ação dura o tempo cheio e termina sem item e sem XP.
- **Acerto, item**: o jogo escolhe ao acaso, com a mesma chance para cada item, entre a lista de itens da perícia.
- **Acerto, quantidade**: a mesma da coleta comum (§3): de 1 a `2 + diferença / 5`, com o nível do fim da ação.
- **Acerto, XP**: fixo por perícia.
- **Ferramenta**: a vara. As perícias de pesca usam a lista de varas do jogo; a perícia do peixe certo aceita só uma vara.
  Sem vara, a ação não passa (como na §2, passo 4).
- **Nível**: o ofício precisa estar aprendido e chegar ao mínimo da perícia (§7).
- **Reaparecimento**: 6 a 10 s, como na §3.
- **Sorteio**: a sorte é sorteada no início da ação e o item e a quantidade no fim, com as sementes de quem chama.

**Pesquisa em fontes da comunidade.** O guia de pescador consultado descreve a tabela de peixes por nível (goujon no
nível 1, truta no 20, enguia no 100, poisskaille no 200), com raros que caem em 0,5% dos recursos protegidos. Diverge do
dado do jogo em três pontos, e vale o dado do jogo: (a) o guia diz que pescar não pede ferramenta, e o dado pede vara;
(b) os níveis dos peixes são outros; (c) o guia não descreve a chance de acerto nem as horas, e por isso essas regras
vêm só do dado do jogo. O guia não descreve o tempo com acerto.

**Pendências desta volta** (não confirmadas no jogo; ficam de fora ou seguem o dado com aviso):
1. **Hora do servidor**: o dado lê o relógio do computador onde o servidor roda, no fuso desse computador. Não sabemos
   qual fuso o jogo oficial usava. A regra recebe a hora de quem chama; o fuso fica para a volta do relógio do jogo.
2. **Chance de 40% e de 66,6%**: o dado traz um aviso de "achar a chance oficial". Os valores saem como estão.
3. **Peixe raro (0,5% na comunidade)**: o dado declara a constante, mas não a usa. Não portado.
4. **Distância da vara**: um caminho antigo do jogo confere se o pescador está a até uma certa distância da célula, pelo
   tipo da vara. A §2 dizia que não há checagem de distância; o caminho que traz as perícias de pesca não confere. Não
   portado: a distância fica para depois de confirmar qual caminho vale.
5. **Tabela de peixes por nível**: o dado e o guia não batem (ver acima). Vale o dado.
6. **Mensagem de falha**: pendente (igual à §2, passo 4).
7. **Ordem de leitura do dado**: a tabela de pesca usa nomes locais que outros ofícios também usam. O importador
   (spec 46 §9) só lê a pesca se o arquivo dela vier por último entre os que definem os mesmos nomes; ver spec 46 P16.
## 12. Volta 4 (g1): estado do objeto por célula, temporizador e `GA500` no servidor

Estado em 27/11/2026. Esta volta liga a coleta no servidor: o objeto de cada célula tem um estado, um temporizador
do mapa troca esse estado sozinho e manda `GDF` a quem está no mapa, e `GA500` roda do início ao fim (item, XP,
reaparecimento). Regras do jogo, em palavras nossas; onde o jogo não está claro, fica na lista de pendências (§12.8).

### 12.1 Partes

- `timers.rs`: fila de eventos por instante, em milissegundos. Recebe o instante de quem chama (relógio do
  servidor ou relógio falso dos testes). Sai em ordem de instante e, em empate, na ordem de entrada.
- `objects.rs`: estado de cada célula interativa de cada mapa (a fase, o gráfico, e os tempos da animação do gráfico).
  Não sabe de pacotes: devolve os eventos que pediu.
- `gather.rs`: as checagens de `GA500`, a recompensa, a XP por ofício (tabela de `GatherTable`), a fila e a troca de fases
  com os pacotes. Usa `jobs.rs` só pelas funções de regra (`meets_level`, `gather_time_ms`, `gather_quantity`,
  `respawn_ms`, `tool_matches`).
- `session/`: `GA500` chama `gather.rs`; o mapa, ao ser pedido (`GI`), manda o `GDF` das células fora de pronto.
- `net.rs`: uma tarefa de 1 em 1 segundo chama o disparo da fila com o relógio do servidor (como faz com os grupos).
- `main.rs`: a opção `--gather DIR` carrega as quatro tabelas da coleta (fora do repositório, §9). Sem a opção, as
  tabelas ficam vazias e `GA500` não acha nenhuma perícia: nenhuma coleta acontece.

### 12.2 Máquina de estados do objeto

Fases, com o número do quadro do `GDF` (`retro-protocol`, `object_state`):

| Fase | Quadro | Quando |
|---|---|---|
| pronto (`READY`) | 1 | estado inicial de toda célula interativa |
| bloqueado (`LOCKED`) | 2 | o início da coleta foi aceito |
| em uso (`IN_USE`) | 3 | a coleta terminou e deu a recompensa |
| não pronto (`NOT_READY`) | 4 | o tempo `in_use` do gráfico passou (sozinho) |
| reaparecendo (`READYING`) | 5 | o reaparecimento sorteado passou, e a célula ainda está não pronta |

Transições (todas sozinhas, sem pedido do cliente, exceto a primeira):

1. pronto -> bloqueado: `GA500` aceito (§12.4).
2. bloqueado -> em uso: fim da duração da coleta; a recompensa sai antes da troca (§12.5).
3. em uso -> não pronto: `in_use_ms` do gráfico depois da recompensa.
4. não pronto -> reaparecendo: o reaparecimento sorteado (6000 a 10000 ms) contado da recompensa. Só troca se a
   célula ainda estiver não pronta; se não estiver, nada acontece.
5. reaparecendo -> pronto: `readying_ms` do gráfico depois da troca para reaparecendo.

Cada troca manda `GDF` a todos do mapa. O tempo de cada quadro vem da linha de animação do gráfico
(`animacoes-coleta.txt`, §9). Sem essa linha o gráfico não tem tempo e a célula não coleta (§12.4, item 2).

### 12.3 Temporizador

- A fila é uma só no servidor e cada evento leva o mapa e a célula. Assim o tempo fica por mapa sem uma fila por mapa.
- Eventos: `Frame` (troca de quadro do objeto), `Harvest` (fim da duração, com a recompensa) e `Respawn` (fim do
  reaparecimento sorteado).
- O disparo acontece em instantes de 1 segundo no servidor, como o reaparecimento dos grupos: um evento pode atrasar
  até 1 segundo. O jogo usa relógio de milissegundos; a precisão fica na pendência §12.8.
- Os testes usam um relógio falso: o instante é passado a cada chamada, então o resultado é o mesmo a cada execução.

### 12.4 `GA500` aceito (ordem dos pacotes)

Quando o cliente manda `GA500<célula>;<perícia>`, o servidor só aceita se tudo abaixo vale. Qualquer falha: nenhum
pacote (pendência §6, recusa).

1. O personagem tem lugar (mapa e célula) e não está em luta.
2. A célula tem objeto interativo cujo gráfico tem linha de animação, e o objeto dessa linha tem a perícia na tabela
   `coleta-pericias.txt` (par perícia, objeto).
3. O ofício é conhecido (nível maior que zero) e o nível atinge o mínimo da perícia (`meets_level`).
4. A ferramenta confere com o ofício (`tool_matches`; ofício sem checagem não pede ferramenta).
5. A célula está pronta. Se não, nenhum pacote (o jogo registra "OBJECT NOT READY" e sai).

Aceito: a duração sai da regra de §3 com o nível do início (`gather_time_ms`). Então, nesta ordem:

1. A célula vai para bloqueado e o servidor manda `GDF|<célula>;2` a todos do mapa, o ator incluso.
2. O servidor manda `GA0;501;<ator>;<célula>,<duração>` a todos do mapa, o ator incluso.
3. Agenda o `Harvest` para depois da duração.

O `GKK` que o cliente manda depois do `GA501` não tem efeito nesta volta (o jogo também não faz nada nele, §6).

### 12.5 Fim da duração (recompensa, nesta ordem)

1. A quantidade sai da regra de §3 com o nível do fim da ação (`gather_quantity`), e o item vai para a bolsa do
   personagem (`Inventories::add`). `IQ<ator>|<quantidade>` vai a todos do mapa.
2. Se a perícia dá XP, ela soma ao ofício. `JX` vai ao personagem sempre que a XP é maior que zero; se o nível subiu,
   `JN<ofício>|<nível>` também.
3. A célula vai para em uso: `GDF|<célula>;3` a todos do mapa.
4. Agenda `Frame` para não pronto, depois de `in_use_ms`; e agenda `Respawn`, depois de `respawn_ms` sorteado.

Sobre a XP do ofício: o nível sobe enquanto a XP for maior ou igual ao limiar do nível seguinte da tabela
`experiencia-oficios.txt` (§9), e para no fim da tabela. O limiar do nível atual é a base da barra em `JX`; no último
nível o teto é o próprio limiar.

### 12.6 Reaparecimento

- `Respawn` disparado: se a célula não estiver em não pronto, nada. Se estiver, vai para reaparecendo (`GDF|<célula>;5`)
  e agenda o `Frame` para pronto depois de `readying_ms`.
- `Frame` para pronto: `GDF|<célula>;1` a todos do mapa.

### 12.7 Mapa que o personagem entra

Quando o personagem recebe o conteúdo do mapa, o servidor manda `GDF` com as células que não estão prontas (como o
jogo faz para quem entra num mapa com objetos fora do estado inicial). As células prontas não entram no pacote.

### 12.8 Pendências desta volta

- **Interrupção e saída do mapa**: `GKE` e a troca de mapa no meio da coleta não são tratados. A recompensa sai mesmo
  assim, e o pacote só chega a quem estiver no mapa.
- **Inventário cheio**: o jogo não dá a recompensa quando não há peso livre (dado de comunidade, não confirmado no
  jogo oficial). Não tratado aqui; hoje a recompensa entra sem checagem.
- **Pacote do item novo**: o servidor só põe o item na bolsa. O pacote que o cliente usa para mostrar o objeto novo
  (`OAKO` ou outro, §6) não é mandado.
- **Subida de nível**: `JS`, `STATS`, `Ow` e `JO` (§2, passo 10) não são mandados; o servidor não tem as habilidades
  do ofício nem o estado de estatísticas de ofício.
- **Bandeira interativa**: o `GDF` sai como `célula;quadro`, sem a bandeira do quadro. A tabela de animações não traz
  a bandeira de cada quadro. Confirmar no jogo se o cliente precisa dela.
- **Aprender o ofício**: feito pelo diálogo (§16). Os testes de coleta ainda põem o ofício direto na tabela de ofícios.
- **Estado fora da memória**: o estado das células e a fila vivem na memória. Reiniciar o servidor volta todas as
  células a pronto. O jogo não se pronunciou sobre isso.
- **Precisão do disparo**: 1 segundo (§12.3).
- **Comunidade**: fontes de comunidade dizem que a coleta leva 3 segundos e que a ferramenta não é exigida no
  lenhador, e não falam de esgotamento ou reaparecimento. Seguimos a tabela, como em §9. A divergência continua
  pendente de confirmação no jogo oficial.
- **Gráfico sem linha de animação** (§9, item 7): recusado, sem pacote, como o jogo faz (sem animação não há estado
  para trocar).

## 13. Volta 5 (g2): pacotes da recompensa, subida de ofício e interrupção

Estado em 27/11/2026. Regras do jogo de referência (ordem dos pacotes e checagens), em palavras nossas. Esta seção
corrige dois pontos de §12: (a) o `IQ` vai só ao personagem que colheu, não a todo o mapa (§13.1); (b) o jogo não
recusa a recompensa por falta de peso ou de bolsa (§13.5). A aprendizagem do ofício (§13.6) continua fora.

### 13.1 Recompensa: pacotes do item (ordem do jogo)

Quando a colheita termina (§12.5, item 1), o jogo põe o item na bolsa e manda, só ao personagem e nesta ordem:

1. Se já há uma pilha do mesmo modelo, sem efeitos e fora dos equipamentos, a pilha cresce e vai `OQ<id>|<total>`.
   Se não há, o objeto novo vai `OAKO<objeto>`.
2. Só na pilha: `Ow<peso>|<máximo>` (o jogo não manda `Ow` quando o objeto é novo; seguimos assim, §13.7).
3. `Im021;<quantidade>~<modelo>` (aviso de item recebido).
4. `IQ<personagem>|<quantidade>` (o número que sobe sobre o personagem).
5. Depois, a XP do ofício (§13.2).

Os pacotes vão à conexão do personagem, mesmo que ele tenha trocado de mapa (§13.3). Sem conexão aberta, nada sai e a
bolsa é atualizada do mesmo jeito.

### 13.2 Subida de nível e XP (ordem do jogo)

- Quando a XP soma e o nível sobe, o jogo manda, nesta ordem: `JS` (habilidades do ofício), `JN<ofício>|<nível>`,
  `STATS` (ficha), `Ow` (peso e pods), `JO` (opções do ofício). `JS` e `JO` ficam pendentes (§13.7).
- Depois, sempre que a colheita dá XP, `JX<ofício>;<nível>;<piso>;<XP>;<teto>` vai ao personagem, mesmo sem subida.
- Nível 100 é o teto: um ofício que já está no nível 100 não soma XP (o jogo sai antes de somar). `JX` ainda sai,
  com os mesmos números.

### 13.3 Interrupção e troca de mapa

- `GKE` (o cliente cancela) durante a colheita não tem efeito: o jogo tira só a ação pendente da lista; o temporizador
  segue. A recompensa, a XP e os quadros do objeto saem como se nada tivesse acontecido.
- Troca de mapa durante a colheita: a colheita segue. Os pacotes do personagem (§13.1, §13.2) vão à conexão dele, no
  mapa novo. O `GDF` do objeto vai só aos que estão no mapa onde o objeto está.
- Desconexão: a colheita segue e a recompensa entra na bolsa (sem pacote, pois não há conexão).

### 13.4 Duas colheitas ao mesmo tempo (pendente)

No jogo de referência a segunda colheita começa mesmo com a primeira em curso (a ação de troca só é marcada se o
personagem não tem outra). Ao fim da primeira, a limpeza da ação falha. Não portamos esse comportamento: não se sabe
se o jogo oficial deixa a segunda começar (§13.7).

### 13.5 Bolsa cheia e peso

O jogo de referência não tem checagem de peso nem de bolsa na recompensa: o item entra sempre. Nossa regra segue isso.
Uma fonte da comunidade diz o contrário (a colheita se perde quando não há pods livres, com aviso no chat). A
referência manda e a divergência fica em §13.7.

### 13.6 Aprender o ofício

Não portado. O jogo aprende o ofício num diálogo com um NPC (uma ação do diálogo), com limites: no máximo 6
ofícios, o ofício novo pede que todos os ofícios atuais estejam em 30 ou mais, e o ofício de magia pede que o
ofício base esteja em 65 ou mais. Os pacotes seriam `Im02;<ofício>`, `JS`, `JX`, `JO` e `OT` (se a arma é a
ferramenta). O sistema de diálogo (`dialogs.rs`) só tem `Ask` e `Close`: não carrega "aprender" nem as checagens. Sem
mudar o diálogo, esta volta não aprende ofício. O motivo exato: o tipo `Action` do diálogo só tem perguntar e fechar; falta uma variante que aprenda o ofício.

### 13.7 Pendências desta volta

- **Habilidades por nível (`JS`, `JO`)**: o jogo monta a lista de habilidades do ofício por nível numa tabela própria,
  com quantidade mínima e máxima e tempo. Nossa tabela de coleta (§9) só tem o nível mínimo de cada perícia. Não
  inventamos os números. Além disso, a tabela do jogo e os registros dos scripts concordam nos níveis mínimos da pesca,
  mas não na duração (a tabela dá 12000 ms menos 100 por nível do personagem; os scripts dão 16000 ms menos 100 por
  nível acima do mínimo) nem na quantidade (a tabela dá 0 a 1; os scripts dão 1 a 2 mais a diferença sobre 5). Seguimos
  os scripts (§12.4).
- **`Ow` no objeto novo**: o jogo não manda `Ow` quando a recompensa é um objeto novo, só na pilha. Seguimos; confirmar
  no jogo oficial, porque o peso muda nos dois casos.
- **Peso e bolsa cheia**: a referência não recusa (§13.5). Uma fonte da comunidade (guia do Dofus, sobre versão mais
  nova) diz que a colheita se perde com o inventário cheio e manda um aviso. Divergência: a referência manda; fica
  pendente de confirmação no jogo oficial.
- **Duas colheitas ao mesmo tempo** (§13.4).
- **Movimento durante a colheita**: a referência não bloqueia a caminhada no servidor durante a colheita. Não
  confirmado se o cliente oficial bloqueia; nosso servidor também não bloqueia.
- **Nível máximo de ofício**: a referência usa 100. A comunidade cita 200 (versão mais nova). Seguimos 100.
- **Duração da colheita**: a comunidade cita 3 segundos; a tabela de §9 e a referência seguem outra conta (§12.8).
- **Aprender o ofício**: §13.6.

## 14. Volta fish2: pesca pelo `GA500` (mesmo caminho da coleta)

**Por que.** A pesca usa a mesma ação de objeto da coleta (`GA500`, §12.4). Antes só a coleta comum passava por ele.
As regras puras da pesca (§11) já existem em `jobs.rs`; esta volta as liga ao caminho da coleta.

**Ordem de um `GA500` de pesca.** A mesma da coleta (§12.4), com estas diferenças:
1. A perícia é de pesca (`fish` ou `fish-sure`, da tabela de perícias). O ofício precisa estar aprendido (nível acima
   de 0) e chegar ao mínimo da perícia (§7).
2. A vara: a arma na mão precisa estar na lista de varas da própria perícia. A perícia do peixe certo aceita só a vara
   dela (o dado traz uma vara só). A lista de varas vem da tabela; sem lista própria, vale a ferramenta do ofício.
3. Objeto pronto: como na coleta. Se não estiver pronto, nada é enviado.
4. Sorteio de sucesso, no início da ação. A chance vem do nível do ofício e da hora (§11). A semente é a do instante de
   início, do personagem e de um sal próprio da pesca.
5. Duração: a cheia da pesca (16 s menos 100 ms por nível acima do mínimo) se falhar; a metade se acertar.
6. O objeto vai a bloqueado e o pacote da ação sai com a célula e a duração, como em §12.4.

**Fim da ação.**
- Acerto: um item sorteado com a mesma chance entre a lista de itens da perícia; quantidade pela regra da coleta
  (1 a `2 + diferença / 5`, com o nível do fim); XP fixo da perícia. Os pacotes são os de §13.1 e §13.2.
- Falha: nada vai à bolsa, nada de XP. O objeto passa pelas mesmas duas mudanças de §12.5 (em uso, depois não pronto) e
  reaparece no tempo da perícia (§12.6).

**Hora.** A chance de pesca depende da hora do relógio do servidor. Esta volta usa a hora em UTC, obtida do relógio
em milissegundos do servidor (§14, pendência 1).

**Mensagem de falha.** A referência não envia mensagem quando a pesca falha, nem quando o objeto não está pronto ou a
ferramenta está errada (os avisos ali são comentários de "a fazer"). Um guia da comunidade sobre a pesca também não
descreve mensagem de falha. Por isso a falha não manda nada além da ação. Confirmar no jogo oficial.

**Pendências desta volta**
1. **Fuso da hora**: a referência lê a hora do computador onde o servidor roda (fuso local). Esta volta usa UTC. Falta
   confirmar qual fuso o jogo oficial usava.
2. **Peixe raro (10%)**: a referência declara a constante, mas não a usa (anotada como "a fazer"). Não portado.
3. **Chances de 40% e de 66,6%**: a referência marca como "a achar a chance oficial". Os valores ficam como estão (§11).
4. **Distância da vara**: continua pendente (§11, pendência 4).
5. **Mensagem de falha**: a referência não manda; confirmar no jogo oficial (acima).
6. **Duração**: a referência tem duas contas. A tabela de habilidades (§15) dá 12 s menos 100 ms por nível do personagem;
   a regra de execução da pesca dá 16 s menos 100 ms por nível acima do mínimo. Seguimos a de execução (§13.7).

## 15. Volta fish2: pacotes das habilidades de ofício (`JS`) e das opções (`JO`)

**O que o jogo manda.** Três pacotes do ofício:
- `JS`: as habilidades de cada ofício, com o nível atual. Cada entrada tem a habilidade, a quantidade mínima e máxima
  (ou o número de vagas e 0, na criação), o tempo (ou a chance de acerto, na criação). No formato do jogo: `JS` seguido
  de `|ofício;habilidade~a~b~0~d,...`.
- `JX`: nível e XP de cada ofício (§13.2).
- `JO`: opções e vagas públicas de um ofício, na posição (vaga) dele: `JO<vaga>|<opções>|<vagas>`.

**Quando o jogo manda, pela referência.**
- Ao entrar no jogo: `JS` com todos os ofícios que o personagem tem, depois `JX` e `JO` de cada um.
- Ao subir de nível: `JS` só do ofício que subiu, depois `JN` (o aviso de nível), depois `STATS` e `Ow`, depois `JO` do
  ofício. A ordem do XP (§13.2) continua com o `JX` no fim.

**Lista de habilidades por nível (a conta do jogo).** Para cada ofício, a lista que o jogo monta depende do nível:
- Colheita (lenhador, mineiro, alquimista, camponês): cada habilidade aparece a partir de um nível. A quantidade
  mínima é 1, ou 6 no nível 100 (o jogo soma 5 ao mínimo no topo). A quantidade máxima é uma constante da habilidade
  mais `nível / 5`. O tempo é 12 000 ms menos 100 por nível (no nível do personagem, não acima do mínimo).
- Pesca: as habilidades aparecem em níveis fixos (ver §11). A quantidade é 0 a 1, e o peixe certo 1 a 1. O tempo é o mesmo
  da colheita.
- Criação (as perícias de "criar" do ofício, como a de esvaziar o peixe no pescador): vagas = 2 até o nível 9; depois
  `nível / 20 + 3`; no nível 100, 9. A chance é 50 até o nível 9; depois `54 + (nível / 10 - 1) * 5`; no nível 100, 99.
- Camponês tem uma perícia de "egrenar" com 1 vaga e chance de 100, sempre.

**Ofícios cobertos.** Esta volta porta a lista de cinco ofícios: lenhador (2), mineiro (24), alquimista (26),
camponês (28) e pescador (36); o sapateiro (15), que o NPC de Astrub ensina, entra com as duas perícias de criação, botas (13) e cinto (14). Ofício fora dessa lista não entra no `JS`, mas entra no `JX` e no `JO` (ver pendências).

**Vaga do ofício (`JO`).** A referência põe cada ofício numa vaga. Para ofícios comuns a vaga é a menor livre entre
0, 1 e 2. Para ofícios de magia (identificadores 43 a 50 e 62 a 64) é a menor livre entre 3, 4 e 5. A vaga é dada
quando o ofício é aprendido e não muda depois.

**Opções.** Esta volta manda `JO` com opções 0 e vagas públicas 0 (o padrão da referência). O jogo guarda essas opções
por ofício e o cliente pode mudá-las (a referência responde a uma mudança de opção com `JO`). Não portado: sem
persistência de opções.

**Pendências desta volta**
1. **Ofícios fora da lista**: o `JS` não traz os ofícios que ainda não têm lista portada (fabricação de ofícios de
   armas, de ferramentas e outros). Eles aparecem no `JX` e no `JO`. Porta-se a lista deles em outra volta.
2. **Nível que a lista mostra e o nível que a tabela de coleta exige**: a lista da referência começa algumas perícias
   em outro nível do que a tabela do dado de scripts (§9). Exemplo: a perícia 55 do mineiro começa no nível 50 na
   lista e no 40 na tabela. A execução segue a tabela (§12.4); o `JS` segue a lista. Divergência entre dados do jogo;
   confirmar no jogo oficial.
3. **Quantidade da colheita**: a lista dá mínimo 1 (6 no nível 100) e máximo pela constante mais `nível / 5`; a execução
   (§12, §13.1) dá 1 a `2 + diferença / 5`. Seguimos a lista no `JS` e a execução na colheita. Confirmar.
4. **Opções e vagas públicas**: sem persistência (acima).
5. **`JX` no login**: a referência manda; esta volta também manda, no mesmo lugar do `JS`.

## 16. Aprender o ofício pelo diálogo (volta dlg)

Fecha a pendência §13.6. O ofício é aprendido por uma resposta de diálogo com ação `J` (tabela em `46-formato-de-dados.md`
§6.16). Regras do jogo, em palavras nossas:

### 16.1 Quais ofícios

- Ofícios básicos: 2, 11, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 31, 36, 41, 56, 58, 60, 65.
- Ofícios de magia (especialização), com o ofício base de cada um: 43 (17), 44 (11), 45 (14), 46 (20), 47 (31), 48 (13),
  49 (19), 50 (18), 62 (15), 63 (16), 64 (27).
- Um ofício fora dessas listas não é aprendido pelo diálogo; nada é mandado. O servidor não lê a tabela de ofícios do
  jogo, então a lista é a do próprio jogo.

### 16.2 Checagens, na ordem

1. **Já conhece** o ofício: `Im111`, o diálogo fecha.
2. **Teto de ofícios básicos**: com três ofícios básicos, `Im19`, fecha. A checagem vale para qualquer ofício, inclusive o de
   magia (é o que o jogo faz).
3. **Nível**: todos os ofícios que o personagem tem, básicos e de magia, precisam estar em 30 ou mais. Abaixo disso:
   se a resposta tem pergunta de falha, ela é mostrada; se não tem, `Im18;30` e o diálogo fecha.
4. **Ofício de magia**: com três ofícios de magia, `Im19`, fecha. O ofício base precisa estar aprendido e em 65 ou mais;
   senão `Im111`, fecha.
5. **Aprende**: entra no nível 1 com 0 de experiência. A posição no personagem é a do jogo: básicos nas posições 0 a 2,
   magia nas posições 3 a 5 (o teto de seis).

O teto é seis no total: três básicos e três de magia. Um guia da comunidade sobre o Dofus Retro 1.29 descreve o mesmo
teto; o nível 30 e o 65 não aparecem nele.

### 16.3 Pacotes de um ofício aprendido

Na ordem: `Im02;<ofício>`, `JS` (habilidades do ofício no nível 1, pela lista de §15), `JX<ofício>;1;<piso>;0;<teto>` (o
progresso, pela tabela de experiência), `JO` (a posição do ofício, sem opções), e `OT<ofício>` só se a arma na mão é a
ferramenta do ofício. Depois a pergunta de sucesso, se houver; senão o diálogo fecha.

### 16.4 Pendências desta volta

- **Ofício fora da lista**: um ofício que o administrador deu pelo comando entra na conta do nível mínimo do jogo, mas não
  é visto pelo diálogo; a checagem de nível só olha os ofícios da lista (§16.1).
- **Ofício de magia com três básicos**: o jogo, pelo que a referência mostra, recusa com `Im19`; a comunidade não cita
  isso. Seguimos a referência e deixamos a divergência em aberto.
- **Nível 30 sem pergunta de falha**: a referência tem dois caminhos (o de respostas manda `Im18;30`; o de scripts não
  manda nada). Seguimos o de respostas.
- **Ofício de magia pelo caminho de respostas**: o caminho de respostas do jogo só aprende os básicos; o de magia está
  nos scripts. Aqui os dois valem, com as checagens de §16.2.
- **Persistência**: feita na volta jobs; o ofício é gravado com o personagem (§17).

## 17. Volta jobs: ofícios gravados com o personagem

Fecha a pendência de persistência de §16.4 e a de §12.8 sobre o ofício que se perde. Regras do jogo, em palavras nossas.
A referência grava os ofícios de cada personagem no momento em que o jogo guarda o personagem.

### 17.1 O que o jogo guarda

- Para cada ofício que o personagem conhece: o identificador do ofício e a experiência total dele. Nada mais.
- O nível não é gravado. Ao entrar, o nível sai da experiência pela tabela de ofícios (§13.2): o jogo começa no nível 1
  com 0 de experiência e soma a experiência gravada, subindo de nível quando ela alcança o piso do nível seguinte.
- A vaga do ofício (§15) não é gravada. Ao entrar, os ofícios são aprendidos na ordem em que estavam, e cada um pega a
  menor vaga livre do seu grupo (comuns 0 a 2, magia 3 a 5), como na aprendizagem.
- As opções do ofício e as vagas públicas (`JO`, §15) não são gravadas. O jogo volta com o padrão (opção 0, vagas 0),
  como o `JO` da entrada já manda hoje.

### 17.2 Formato no arquivo de personagens

- Um campo a mais, sempre o último da linha: `j<ofício>,<experiência>;<ofício>,<experiência>`. Campo começa por `j`,
  o que o separa dos campos de lugar e de experiência, que são números.
- Sem o campo, o personagem não tem ofício: as linhas antigas leem igual, e nenhuma linha antiga precisa mudar.
- Com ou sem lugar e experiência, o campo vem depois deles. Uma linha sem lugar e com ofício fica
  `...:cor3:j<ofício>,<experiência>`.
- Os ofícios saem na ordem de vaga, para a leitura conservar as vagas.

### 17.3 Quando grava

- Quando a conexão do personagem fecha, luta ou não, o jogo grava o personagem nesse momento (a referência faz a
  gravação na saída, também quando há luta).
- Junto com as gravações que já existiam (troca de mapa, fim de caminhada, fim de luta, compra e venda). Cada uma
  grava também os ofícios.

### 17.4 Ao iniciar o servidor

- Cada ofício lido é aprendido e recebe a experiência gravada pela mesma soma que o jogo faz ao carregar. Quando a
  tabela de coleta não foi dada (`--gather` ausente), o nível fica 1 e a experiência fica guardada para quando a tabela
  existir.

### 17.5 Pendências desta volta

- **Opções e vagas públicas não gravadas**: a referência não as grava; seguimos. O pedido de gravar opções fica em
  aberto até o jogo oficial mostrar o contrário.
- **Colheita que termina depois da saída**: a experiência do fim da colheita entra no ofício, mas só é gravada na
  próxima gravação (por exemplo, a próxima troca de mapa). Não há gravação no fim da colheita.
- **Limite de seis ofícios no arquivo escrito à mão**: a leitura não recusa um sétimo ofício; o jogo recusa a
  aprendizagem, e o arquivo gravado pelo servidor nunca passa de seis.
- **Ofício dado pelo comando de administrador**: entra no arquivo como os demais.
- **Comunidade**: a busca de fontes de comunidade sobre o sistema de ofícios do Dofus Retro não trouxe o detalhe de
  gravação; a regra segue só a referência.

## 18. Criação de objetos (volta craft)

Criar um objeto numa oficina: o personagem usa a habilidade de criação num objeto interativo do mapa, põe ingredientes
na janela, o jogo sorteia o resultado e entrega o objeto e a experiência do ofício. Mensagens em `retro-protocol`
(`CraftStarted`, `CraftResult`, `TradeItem`), regra em `crates/game-server/src/crafting.rs`, ligação em `session/`.
As receitas vêm da tabela `receitas.txt` (spec 46, §10).

### 18.1 O que o jogo tem por ofício

- Cada ofício tem uma lista de habilidades de criação (a linha `JS`, a mesma usada na coleta; spec 45 §15). A
  criação tem o número de espaços de ingrediente (`a`) e a chance em porcentagem (`d`), que mudam com o nível.
- Espaços: 2 nos níveis 1 a 9; `nível ÷ 20 + 3` nos níveis 10 a 99; 9 no nível 100.
- A chance de base: 50 no nível 1 a 9; `54 + (nível ÷ 10 − 1) × 5` entre os níveis 10 e 99; 99 no nível 100.
- Para criar, o personagem precisa conhecer o ofício (nível 1 ou mais). A habilidade não tem nível mínimo próprio.

### 18.2 Receita

- Uma receita diz: o ofício, a habilidade, o objeto criado e a lista de ingredientes (modelo e quantidade).
- O jogo procura a receita entre as receitas da habilidade, na ordem da tabela, e pega a primeira que bate. Bate quando
  o número de tipos de ingrediente é igual e cada tipo tem a quantidade exata. A quantidade vale como está: não há
  "pelo menos".
- Sem receita que bata, a janela responde que a criação é impossível (`Ec EI`). Nada sai do inventário.

### 18.3 Abrir

- O personagem usa a habilidade no objeto (`GA500<célula>;<habilidade>`, como a coleta). A oficina aceita a
  habilidade quando: o personagem conhece o ofício da habilidade, a habilidade tem receita, o objeto da célula está
  pronto e o personagem não está em luta, em troca, em loja nem em diálogo, nem já criando.
- Aberta, a janela recebe `ECK3|<espaços>;<habilidade>`, com os espaços do nível atual do ofício.
- Sem resposta quando a checagem falha (o mesmo que a coleta).

### 18.4 Pôr e tirar ingredientes

- Pôr: o pacote de troca `EMO+<objeto>|<quantidade>` (o mesmo da troca entre jogadores). O objeto tem de estar na bolsa
  e fora dos equipamentos. A quantidade fica limitada à que a bolsa tem.
- Tirar: `EMO-<objeto>`. O lado do personagem recebe `EMKO+<objeto>|<total>` ou `EMKO-<objeto>`.
- Cada tipo de objeto ocupa um espaço. Com os espaços cheios, pôr um tipo novo não faz nada.
- Nada sai da bolsa ao pôr: a bolsa só muda na criação.

### 18.5 Criar

- O cliente manda `EK` (pronto). O servidor confere os ingredientes: todos têm de estar na bolsa, nas quantidades. Se
  falta algum, responde `EI` e não tira nada.
- Procura a receita. Sem receita, responde `EI` e esvazia a janela, sem tirar nada da bolsa.
- Com receita, sorteia o resultado (ver 18.6) e tira os ingredientes da bolsa, com sucesso ou com falha.
- Sucesso: o objeto criado entra na bolsa (um objeto novo, ou soma numa pilha igual). Resposta: a mudança da pilha
  (`OQ`) ou o objeto novo (`OAKO`), o peso (`Ow`), `Ec K;<modelo>`.
- Falha: `Ec EF` e a notificação `Im0118`, com o peso (`Ow`) depois da tirada.
- Em qualquer resultado, a janela fica aberta e vazia, pronta para pôr de novo. `EV` (ou `EV` do cliente) fecha.

### 18.6 Sorteio

- Ingredientes distintos (tipos, não quantidade) = `k`. Se `k` cabe nos espaços do nível sem o último par (quando
  `k ≤ espaços − 2`), a chance é 100. Senão, é a chance base do nível (18.1).
- O nível 100 sempre dá sucesso. A habilidade 109 também sempre dá sucesso.
- Sorteio: um número de 0 a 100, igual (com a mesma chance de cada número). Sucesso quando o número é menor ou igual à
  chance. Com chance 50, o sucesso sai em 51 de 101 números.
- O sorteio usa uma semente do momento e do personagem; a mesma entrada no mesmo instante dá o mesmo resultado.

### 18.7 Experiência

- A experiência da criação, com ou sem sucesso, é a do número de tipos de ingrediente `k` e do nível: 1 (k=1, nível
  abaixo de 40), 10 (k=2, abaixo de 60), 25 (k=3, de 10 a 79), 50 (k=4, acima de 19), 100 (k=5, acima de 39), 250 (k=6,
  acima de 59), 500 (k=7, acima de 79), 1000 (k=8, acima de 99). Zero nos outros casos e no nível 100.
- A experiência entra no ofício (como na coleta: a mesma regra de subida de nível, `JX` e `JN`).

### 18.8 Ordem dos pacotes

1. Ao abrir: `ECK3`.
2. Ao pôr ou tirar: `EMKO` (só ao personagem; a janela é particular, ninguém mais a vê).
3. Ao criar: a saída dos ingredientes, o objeto ou a pilha, `Ow`, o resultado (`Ec`), depois `JX` (e `JN` e a ficha
   quando sobe de nível, como na coleta).

### 18.9 Fora desta volta (pendente)

- **P1.** Ingredientes sem receita: o jogo tira os ingredientes da bolsa antes de procurar a receita, e a janela fica
  esvaziada com `EI`. Esta volta não faz isso: nada sai da bolsa. Confirmar no jogo antes de portar.
- **P2.** Ingrediente faltando no meio: o jogo tira os que já conferiu e para. Esta volta tira nada (tudo ou nada).
- **P3.** Tempo entre `EK` e o resultado: o jogo espera meio segundo antes de criar. Esta volta cria na hora.
- **P4.** Pôr ingredientes numa janela de criação sozinha: a regra que a volta segue é a de pôr e tirar pelo pacote de
  troca. O jogo ainda não foi visto fazendo isso. Confirmar no jogo.
- **P5.** Os espaços: o jogo não recusa um tipo novo além dos espaços no código de regras; a volta recusa, porque a
  janela tem só esses espaços. Confirmar.
- **P6.** Espaços: uma das regras do jogo dá `nível ÷ 20 + 4` e outra dá `+ 3`. A volta segue a de `+ 3`, como a
  coleta já faz no `JS`. Confirmar qual vale.
- **P7.** A quantidade ao pôr: o jogo limita cada pacote à quantidade da bolsa, não ao total na janela. A volta limita o
  total.
- **P8.** A multiplicação da experiência do ofício (taxa de configuração do servidor) é 1 nesta volta.
- **P9.** Objeto da oficina: o jogo só aceita a criação no objeto que lista a habilidade. A tabela de objetos
  interativos do mapa não tem essa ligação ainda; a volta aceita qualquer objeto pronto de célula interativa.
- **P10.** Animação da oficina (uso e espera de cerca de 55 s) e os pacotes de objeto para os outros do mapa: não
  portados.
- **P11.** O item de assinatura (que grava o nome de quem criou) não é portado.
- **P12.** Ofícios de magia (forgemagia, de runas e de feitiços): outro caminho de criação, fora desta volta.
- **P13.** Refazer a última criação e criar várias vezes seguidas (`R`, `L`): não portados.
- **P14.** Fechar o ateliê por troca de mapa: não é preciso, porque andar fica recusado com a janela aberta.
- **P15.** Chance de sucesso e experiência descritas por guias da comunidade: esses guias falam de outra versão do
  jogo (nível máximo 200 e 8 espaços desde o nível 1). Não usados; vale a regra que a volta segue.

### 18.10 Volta fix: a criação como o jogo a faz (fecha P1, P2, P5, P6 e P7)

Esta volta confere a criação contra o caminho que o jogo roda e troca cinco escolhas nossas por regras do jogo. Onde o
jogo e a volta 18.1 a 18.9 diferem, vale o jogo.

**Pôr e tirar ingredientes (fecha P5 e P7).** O jogo não olha os espaços da janela ao pôr um ingrediente: não há limite
de tipos, e o servidor aceita um tipo além dos espaços. O que ele faz a cada pacote de pôr:
- recusa quantidade zero ou negativa, e recusa o objeto que o personagem não tem;
- corta **a quantidade do pacote** à quantidade que a bolsa tem do objeto (não o total na janela);
- soma o pacote ao que já estava na janela e avisa o total (`EMKO+<objeto>|<total>`).
Por isso, dois pacotes podem juntos passar do que a bolsa tem. Quem decide é a criação: ela confere de novo a
quantidade na hora de tirar da bolsa (ver abaixo) e responde `EI` se faltar.

Ao tirar (`EMO-`), o jogo recusa em silêncio o pacote que pede mais do que a janela tem do objeto (ou um objeto que não
está na janela). Se sobra quantidade, o aviso é `EMKO+<objeto>|<sobra>` (o mesmo de pôr, com o total que ficou), e se não
sobra nada o aviso é `EMKO-<objeto>`. A volta 18.4 mandava `-` mesmo quando sobrava algo; isso era nosso.

**Espaços (fecha P6).** São duas regras, uma para cada coisa:
- a janela abre com `ECK3|<espaços>;<habilidade>`, e os espaços são: nível menor que 10, 2; nível 100, 9; senão,
  `nível ÷ 20 + 4` (divisão inteira);
- a chance de sucesso usa outra conta, `nível menor que 10, 2; nível 100, 9; senão nível ÷ 20 + 3`, e os tipos de
  ingrediente na janela: com até esse número menos dois, a chance é 100; acima disso é a chance base de 18.1.
A volta 18.6 usava a conta de `+ 3` para as duas coisas. Agora a janela abre com `+ 4`, e a chance segue com `+ 3`.

**Ao criar, a ordem do jogo (fecha P1 e P2).** O jogo tira cada ingrediente da bolsa **antes** de procurar a receita, na
ordem dos números dos objetos:
1. Para cada ingrediente: se o objeto não está mais na bolsa, ou a bolsa tem menos do que a janela diz, o jogo manda
   `EI` e **para**. O que já foi tirado dos ingredientes anteriores fica tirado, e a janela não é esvaziada. (A volta
   18.5 não tirava nada: tudo ou nada.)
2. Se a bolsa tem, tira a quantidade: some o objeto (`OR`) se zerou, ou manda a quantidade nova (`OQ`).
3. Depois de tirar todos, manda o peso (`Ow`), e então procura a receita pelos modelos tirados. Quando dois objetos da
   janela são do mesmo modelo, o jogo guarda só o último (o modelo não soma as quantidades).
4. Sem receita: manda `EI`, esvazia a janela, e **os ingredientes continuam tirados**. (A volta 18.5 não tirava.)
5. Com receita: o sorteio, o objeto ou a falha, o resultado e a experiência, como em 18.6 e 18.7.

Os pacotes do caso 1 são: as saídas dos ingredientes já tirados e `EI`. Os do caso 4 são: as saídas, `Ow` e `EI`.

**Fora desta volta.** A janela sem objeto do jogo, o item de assinatura (P11) e o aviso do resultado aos outros do mapa
(P10) seguem fora. Nesta fonte, o caminho de pôr e tirar da criação sozinha está comentado, e o jogo guarda só o bloco
descrito acima como regra; por isso P4 continua pendente.

### 18.11 Volta fix: o meio segundo entre `EK` e o resultado (fecha P3)

Ao receber `EK` com a janela aberta, o jogo não cria na hora: marca a criação e espera 500 ms; só então tira os
ingredientes e manda os pacotes de 18.10. Enquanto espera:
- o jogo não manda nada ao jogador;
- pôr e tirar ingredientes é ignorado, porque o jogo só aceita isso com nenhuma criação marcada;
- um segundo `EK` não marca outra criação (o jogo marcaria outra, que acharia a janela vazia e responderia `EI`; essa
  conta fica fora e é pendência P3b).

Passados os 500 ms, os ingredientes e a janela são os de agora. O servidor guarda o instante da criação marcada na
sessão e a faz no primeiro ciclo do relógio da conexão depois desse instante (a conexão confere a cada 50 ms). Sair da
janela (`EV`) antes disso cancela a criação marcada: o jogo não mostra o que acontece nesse caso (P3c).

**Pendências novas desta seção:** P3b (segundo `EK` na espera), P3c (`EV` na espera), P16 (o jogo aceita pôr na
janela um objeto equipado, pois só pergunta se o personagem o tem; a volta só aceita objeto da bolsa), P17 (o `/` do
script que dá os espaços da janela é de ponto flutuante; seguimos a divisão inteira).

**Testes** (ids e valores inventados): a janela abre com `nível ÷ 20 + 4` espaços (2 abaixo de 10, 9 no 100); a chance
usa `+ 3` (nível 20, 3 tipos: 5 espaços de janela mas total de casas 4, então 100 só até 2 tipos); um tipo além dos
espaços entra; dois pacotes passam juntos da bolsa mas cada um é cortado à bolsa; tirar mais do que há não faz nada,
tirar parte avisa `+` com a sobra, tirar tudo avisa `-`; sem receita os ingredientes saem da bolsa e a resposta é `EI`;
faltando o segundo de três ingredientes, o primeiro sai e o terceiro fica; `EK` não responde antes de 500 ms e responde
no primeiro ciclo depois; pôr ingrediente durante a espera é ignorado; `EV` na espera cancela.

## 19. Uma colheita por vez, bolsa cheia, fuso e opções de ofício `JO` (T270)

- **Uma colheita por vez (fecha §13.4).** A referência deixa a segunda começar; o jogo oficial não deixa o personagem agir
  em dois lugares. Seguimos o segundo: com uma colheita ou pesca em curso, `GA500` de novo não responde nada (como
  qualquer recusa) até o fim da primeira. O estado é `Gathering::busy` (por personagem); sai no fim da ação, mesmo quando a
  tabela perdeu a perícia.
- **Bolsa cheia (fecha §13.5, no sentido da fonte da comunidade).** Com o peso carregado no máximo ou acima (`Ow`),
  `GA500` não começa e o personagem lê o aviso de peso (`texts::BAG_FULL`, em `session/merchant.rs`). A recompensa de uma
  colheita já em curso entra sempre (a referência não checa).
- **Fuso da hora da pesca (§11, pendência 1).** `server_hour_in(relógio, deslocamento)` dá a hora do dia no fuso; a
  constante `SERVER_UTC_OFFSET_HOURS` (0, UTC) é o fuso do servidor até o autor dizer outro. O jogo lê o relógio da máquina.
- **`JO<vaga>|<opções>|<vagas>` do cliente.** O jogo grava as opções do ofício na vaga (bits 1, 2 e 4) e as vagas públicas, e
  responde com o `JO` do que ficou (`JobBook::set_options`). Vaga sem ofício: sem resposta. Só os três bits contam. As
  opções vivem na memória (não gravam no arquivo de personagens, ver spec 49) e voltam em cada `JO` do login e da subida de
  nível.
- **Não portado, sem dado:** peixe raro (0,5% da comunidade; o dado declara a constante e não a usa), distância da vara
  (o caminho antigo do jogo, sem tabela de distâncias por vara) e tempos de reaparecimento de lenhador e mineiro
  (§6, a confirmar no jogo oficial).
- **Testes:** `JobBook::set_options` (mantém opções e vagas, vaga e personagem inexistentes), `JO` pela sessão (bits,
  resposta, vaga sem ofício), segunda colheita recusada e liberada no fim, bolsa cheia, fuso nos dois sentidos.

