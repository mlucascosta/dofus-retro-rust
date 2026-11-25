# 46. Formato de dados do laboratório

Este documento trata de um ponto que muda o projeto antes de ele ser público: o repositório não pode levar dado do jogo.
Hoje o servidor lê tabelas de texto que um gerador externo (em Python, fora do repositório) escreve numa pasta de dados.
A regra nova é: o laboratório define o próprio formato, documentado aqui; quem produz os arquivos é um importador em Rust
que lê os dados do próprio usuário, e o repositório guarda só o formato, o validador e uma amostra sintética inventada.

Esta rodada não tem código. O texto tem quatro partes: o inventário do que o servidor lê hoje (§1), a proposta de
formato (§2), a amostra sintética para testes (§3) e a ordem de trabalho (§4). Ao fim há a lista de pendências (§5).

Convenções: "leitor" é a função que lê o arquivo, com `arquivo.rs:linha` do nosso repositório. "Obrigatório" quer dizer
que a ausência do arquivo recusa o servidor (com a pasta dada); sem a pasta, a tabela fica vazia. Os nomes dos campos
são os da tabela de cada arquivo, e o validador usa esses mesmos nomes.

## 1. Inventário do que o servidor lê hoje

### 1.1 Tabelas de dados

Os caminhos vêm das opções de linha de comando (`--spells DIR`, `--monsters DIR`, `--items FILE`, `--shops FILE`,
`--npcs FILE`, `--dialogs FILE`, `--map-keys FILE`, `--exits FILE`, `--pack DIR`). O binário `server`
(`crates/server/src/main.rs:76` a `:86`) aceita todas; o binário `game-server` aceita as de mapa, item, loja, NPC,
diálogo e monstro (`crates/game-server/src/main.rs:62` a `:77`), mas não `--spells`.

**`feiticos.txt`** — leitor `SpellTable::parse` (`crates/game-server/src/spells.rs:236`), carregado por `spells::load`
(`spells.rs:472`, linha de leitura em `:478`). Obrigatório. Uma linha por feitiço e nível (nível de 1 a 6).

| Campo | Significado | Tipo |
|---|---|---|
| `spell` | número do feitiço | inteiro sem sinal |
| `level` | nível, de 1 a 6 | inteiro |
| `AP` | custo em PA | inteiro |
| `min range` | alcance mínimo | inteiro |
| `max range` | alcance máximo | inteiro |
| `LOS` | precisa de linha de visão: `1` sim, `0` não | flag |
| `effects` | efeitos separados por `\|`, ou `-` para nenhum | texto |

Cada efeito é `id,min,max,turnos,chance,dado` (seis campos, forma que o gerador escreve) ou
`id,min,max,terceiro,turnos,chance,dado` (sete campos). `id`, `min`, `max`, `terceiro`, `turnos` e `chance` são
inteiros; `min` e `max` podem ser listas com `:` (efeito 181). `dado` é `<n>d<faces>+<soma>` ou `0d0+0` (sem dado).
Os leitores estão em `parse_effects` (`spells.rs:494`) e `Dice::parse` (`spells.rs:86`). Sem o terceiro campo, o valor
`terceiro` é 0.

**`feiticos-criticos.txt`** (opcional) — `SpellTable::with_criticals` (`spells.rs:296`). Uma linha por feitiço e nível,
com nove campos separados por `:` (só os oito primeiros `:` separam, porque os efeitos críticos podem ter `:`).

| Campo | Significado | Tipo |
|---|---|---|
| `spell`, `level` | feitiço e nível (o par precisa existir em `feiticos.txt`) | inteiros |
| `critical rate` | taxa de crítico | inteiro |
| `failure rate` | taxa de falha | inteiro |
| `failure ends turn` | a falha encerra o turno | flag |
| `sprite` | número do sprite | inteiro |
| `sprite infos` | texto do sprite, ou `-` | texto |
| `critical targets` | número de alvos por efeito crítico, separados por `,`, ou `-` | inteiros |
| `critical effects` | efeitos críticos, mesma sintaxe de `effects` | texto |

**`feiticos-alvos.txt`** (opcional) — `SpellTable::with_targets` (`spells.rs:346`). Quatro campos, ou dez com os
seis de comportamento abaixo.

| Campo | Significado | Tipo |
|---|---|---|
| `spell`, `level` | feitiço e nível | inteiros |
| `area` | dois caracteres por efeito (críticos incluídos), ou `-` | texto |
| `targets` | um número por efeito, separados por `,`, ou `-` | inteiros |
| `line only` | só lança em linha (5º campo, só com dez campos) | flag |
| `needs empty` | exige célula vazia | flag |
| `per turn` | limite por turno | inteiro |
| `per target` | limite por alvo | inteiro |
| `cooldown` | recarga em turnos | inteiro |
| `modifiable range` | o alcance máximo soma o efeito 117 do lançador | flag |

**`feiticos-tipos.txt`** (opcional) — `SpellTable::with_types` (`spells.rs:414`). Dois campos: `spell:type`, com
`type` de 0 a 255. Um feitiço repetido é recusado.

**`feiticos-classe.txt`** — `ClassSpells::parse` (`spells.rs:440`), lido em `spells.rs:488`. Obrigatório (pode ficar
vazio). Quatro campos: `breed` (número da classe), `spell`, `level` e `place` (posição na barra, de 1 a 30). A ordem
das linhas de uma classe é a ordem das posições.

**`monstros.txt`** — `Table::parse` (`crates/game-server/src/monsters.rs:193`), carregado por `Table::load`
(`monsters.rs:265`, leitura em `:273`). Obrigatório. Oito campos, ou nove com o nono opcional.

| Campo | Significado | Tipo |
|---|---|---|
| `monster` | número do monstro | inteiro |
| `grade` | grau, de 1 a 12 | inteiro |
| `figure` | figura (sprite) | inteiro |
| `size` | escala do sprite em percentual, maior que zero | inteiro |
| `color1`, `color2`, `color3` | cores em hexadecimal | texto |
| `level` | nível | inteiro |
| `ia` (nono, opcional) | número da IA do grau; sem ele, `0` (não portada) | inteiro de 0 a 255 |

**`grupos-mapas.txt`** — segunda parte de `Table::parse` (`monsters.rs:193`). Obrigatório. Seis campos:

| Campo | Significado | Tipo |
|---|---|---|
| `map` | número do mapa | inteiro |
| `groups` | número de grupos; `-1` quando não há o dado | inteiro |
| `minSize`, `fixedSize`, `maxSize` | tamanhos do grupo; `-1` quando não há o dado | inteiros |
| `candidates` | pares `monster,grade` separados por `\|`; cada um precisa existir em `monstros.txt` | texto |

Só um grupo por mapa é colocado hoje (o cabeçalho de `monsters.rs:9` a `:10` diz isso).

**`monstros-fichas.txt`** — `Table::with_sheets` (`monsters.rs:357`). Obrigatório para cada grau de `monstros.txt`.
Nove campos, ou onze com os dois opcionais.

| Campo | Significado | Tipo |
|---|---|---|
| `monster`, `grade` | monstro e grau (precisam existir em `monstros.txt`) | inteiros |
| `level`, `life`, `AP`, `MP`, `initiative` | ficha | inteiros |
| `r1..r7` | sete resistências, separadas por `,` | inteiros |
| `spells` | `spell@level` separados por `,`, ou vazio | texto |
| `c1..c5` (décimo, opcional) | força, sabedoria, inteligência, sorte, agilidade | cinco inteiros separados por `,` |
| `i1..i4` (undécimo, opcional) | dano, dano percentual, cura (efeito 178), invocação | quatro inteiros separados por `,` |

**`monstros-recompensas.txt`** (opcional) — `Table::with_rewards` (`monsters.rs:288`). Cinco campos: `monster`,
`grade`, `xp`, `kamas-min`, `kamas-max` (o máximo não pode ser menor que o mínimo). Linha de grau sem ficha é pulada.

**`drops.txt`** (opcional) — `Table::with_drops` (`monsters.rs:318`). Seis campos: `monster`, `item` (modelo),
`action` (`-1` sempre; `-2` uma vez por luta; as outras pedem ofício ou condição que o servidor ainda não lê),
`condition` (não é lido), `ceil` (prospecção mínima) e `chances` (cinco percentuais, um por grau de 1 a 5, separados
por `,`). O leitor guarda a chance em milésimos de percentual (doc de `DropRule`, `monsters.rs:90`).

**`experiencia.txt`** — `Levels::load` (`crates/game-server/src/experience.rs:19`), lido de `--monsters`
(`crates/server/src/main.rs:114`). Obrigatório quando a pasta é dada: sem o arquivo, a leitura recusa
(`experience.rs:23` a `:24`). Uma linha `level:xp`, níveis em ordem a partir de 1, experiência que não cai
(`experience.rs:28`). É a tabela de personagem, não a de ofício.

**`itens.txt`** — `ItemTable::parse` (`crates/game-server/src/items.rs:31`), carregado por `ItemTable::load`
(`items.rs:65`), via `--items`. Obrigatório quando dado. Sete campos: `model`, `type`, `level`, `weight`, `price`,
`positions` (posições de equipamento separadas por `,`; vazio quando não é equipamento) e `effects` (texto do efeito
base, sem tradução). Não há nome: o nome vem do pacote de idioma do cliente.

**`lojas.txt`** — `Shops::parse` (`crates/game-server/src/shops.rs:16`), via `--shops`. Uma linha por NPC que vende:
`npc:item,item,...`. O preço vem de `itens.txt`. NPC sem linha não vende nada (`shops.rs:3` a `:4`).

**`npcs.txt`** — `Npcs::parse` (`crates/game-server/src/npcs.rs:24`), via `--npcs`. Doze campos:
`map`, `cell`, `direction` (0 a 7), `model`, `figure`, `size`, `sex`, `color1..3` (hexadecimal), `accessories`
(hexadecimal separado por `,`, ou vazio) e `extraClip`. O NPC vira um ator de id negativo, na ordem do arquivo
(`npcs.rs:6` a `:7`).

**`dialogos`** — `Dialogs::parse` (`crates/game-server/src/dialogs.rs:42`), via `--dialogs`. Só ids; os textos estão no
pacote de idioma. Três tipos de linha, com `#` para comentário:
- `N<modelo>:<pergunta>`: primeira pergunta do modelo de NPC;
- `Q<pergunta>:<parâmetros>:<respostas>`: parâmetros separados por `,` (podem ficar vazios), respostas separadas por `;`;
- `R<resposta>:<ação>`: `P<pergunta>` mostra outra pergunta, `F` fecha, `X` é ação complexa ainda não feita (fecha também).

**`mapas/<id>_<data>.txt`** (pacote de mapas, `--pack DIR`) — `Resources::map` (`crates/retro-game/src/resources.rs:148`),
o nome é lido em `maps::parse_name` (`crates/game-server/src/maps.rs:177`) e o texto em `PlainMap::read`
(`crates/retro-data/src/destination.rs:125`). Linhas `campo = valor` para `id`, `width`, `height`, mais
`backgroundNum`, `ambianceId`, `musicId`, `bOutdoor` e `capabilities`, e uma linha `mapData = ` com dez símbolos por
célula (`read_cells`, `crates/retro-data/src/map.rs:284`). Quem escreve é o conversor do repositório
(`crates/converter`), a partir dos arquivos do cliente do usuário, não o gerador externo.

**Chaves dos mapas** — `parse_keys` (`maps.rs:185`), via `--map-keys`. Uma linha `map:chave`.

**Saídas entre mapas** — `parse_exits` (`maps.rs:208`), via `--exits`. Uma linha `map:célula>map:célula [lado]`, com
lado `top`, `bottom`, `left` ou `right`. Uma célula não pode ter duas saídas. Não há gerador para este arquivo; a origem
dele é pendência (§5).

**Início** — `parse_start` (`maps.rs:245`), via `--start MAP:CELL`. Não é arquivo.

### 1.2 Estado gravado pelo servidor (não é dado do jogo)

Estes arquivos são lidos e gravados pelo servidor durante a partida. Ficam na pasta de dados, mas não vêm do gerador.

**Contas** — `Accounts::parse` (`crates/login-server/src/config.rs:20`), via `--accounts`. `conta:senha:apelido`.

**Personagens** (`--characters`) — `characters.rs:84`. Oito, dez ou treze campos:
`conta:nome:classe:sexo:nível:cor1:cor2:cor3`, e opcionalmente `:mapa:célula` e `:xp:kamas:vida`. Gravado de volta
(`characters.rs:49` a `:50`; lugares guardados em `:159`).

**Inventário** (`inventarios.txt`, ao lado dos personagens) — `Inventories::parse` (`crates/game-server/src/inventories.rs:28`),
carregado em `:60` e gravado em `:152`. Seis campos: `dono`, `id do objeto`, `modelo`, `quantidade`, `posição`
(vazio para nenhuma) e `efeitos`.

### 1.3 Campos que o leitor tem e o gerador ainda não preenche

| Campo ou tabela | Onde está no leitor | Situação | Origem |
|---|---|---|---|
| `terceiro` do efeito (sete campos em `feiticos.txt`) | `parse_effects`, `spells.rs:494` a `:530` | O leitor aceita a forma de sete campos; o gerador não escreve o valor, então `terceiro` vale 0. | Spec 42, R8-N1, pendência 1 |
| Dado do efeito 108 (cura) em `feiticos.txt` | `Dice::parse`, `spells.rs:86`; `middle_jet` em `fight.rs` | Sem o dado, a influência da cura cai para o cálculo atual (`min` e `max`). A troca depende do dado. | Spec 42 §5; spec 44, item 4 do jet da cura |
| Nono campo `ia` em `monstros.txt` | `monsters.rs:193` a `:200` | O leitor aceita. A spec 44 registra que a tabela trazia oito campos e pede que o gerador exporte a IA. Não confirmado se já exporta. | Spec 44, seção de caminho |
| Tabela de perícias de coleta (id, ofício, objeto ou gráfico, nível mínimo, item, XP, reaparecimento mínimo e máximo) | nenhum leitor; `jobs.rs:1` a `:4` diz que o dado gerado não traz | Falta. | Spec 45, §4, item 1 |
| Ferramenta por ofício | nenhum leitor | Falta. | Spec 45, §4, item 2 |
| Tempos de animação por gráfico (`in_use`, `readying`) | nenhum leitor | Falta. | Spec 45, §4, item 3 |
| XP da tabela de ofício | nenhum; `experiencia.txt` é a de personagem | Falta. | Spec 45, §4, item 4 |
| `groups`, `minSize`, `fixedSize`, `maxSize` em `grupos-mapas.txt` | `monsters.rs:193` | Chegam como `-1` quando não há o dado. | Cabeçalho de `monsters.rs:4` a `:10` |
| Campos `c1..c5` e `i1..i4` em `monstros-fichas.txt` | `monsters.rs:357` | Opcionais. Não confirmado se o gerador os escreve. | Leitor |

### 1.4 Observações da leitura

- O cabeçalho de `shops.rs:2` diz `npc model:item model,item model`, com espaços, mas o leitor usa `npc:item,item`
  (`shops.rs:19` a `:24`). Vale a forma do leitor; o cabeçalho deve ser corrigido.
- O cabeçalho de `monsters.rs:4` e o de `npcs.rs:3` dizem que `-1` é "nenhuma" cor, mas a leitura de cor usa
  `Color::from_hex` (`monsters.rs:219`). Não confirmado se `-1` passa. Conferir antes do validador.
- O cabeçalho de `spells.rs:4` diz que `feiticos.txt` é de "25/11" e aceita os seis campos do efeito. Isso confirma a forma
  que o gerador escreve hoje.

## 2. Proposta de formato

### 2.1 Princípios

1. O formato do laboratório é o texto que os leitores já aceitam. Nenhuma linha válida hoje muda de sentido.
2. Campo opcional ausente recebe o mesmo valor que o leitor usa hoje (§2.4).
3. Os dados ficam numa pasta fora do repositório. O repositório guarda o formato (este texto), o validador e a
   amostra sintética (§3). Nenhum arquivo de dado entra no git.
4. O importador é o único produtor dos arquivos. O gerador externo sai de uso quando o importador cobrir as mesmas tabelas.

### 2.2 Versão

Um arquivo `formato.txt` na raiz da pasta de dados, com a linha `formato:1`. Nenhum leitor abre esse arquivo, então
ele não afeta o servidor de hoje. O validador lê a versão: sem o arquivo, avisa e assume `1`.

A versão sobe quando uma linha muda de forma de modo incompatível (campo removido, campo obrigatório novo, troca de
separador). Um campo opcional novo não sobe a versão, porque o leitor antigo ignora o que não conhece, desde que o
campo novo esteja no fim da linha.

### 2.3 O que muda, por arquivo

| Arquivo | Muda? | Detalhe |
|---|---|---|
| `feiticos.txt`, `feiticos-criticos.txt`, `feiticos-alvos.txt`, `feiticos-tipos.txt`, `feiticos-classe.txt` | Não no formato | O gerador (ou o importador) passa a preencher o terceiro valor e o dado da cura quando existirem (§1.3). |
| `monstros.txt`, `grupos-mapas.txt`, `monstros-fichas.txt`, `monstros-recompensas.txt`, `drops.txt` | Não no formato | Preencher `ia` (nono campo). `-1` continua sendo "sem dado". |
| `experiencia.txt`, `itens.txt`, `lojas.txt`, `npcs.txt`, `dialogos` | Não | Só corrigir o cabeçalho de `lojas.txt` (§1.4). |
| `mapas/<id>_<data>.txt`, `--map-keys`, `--exits` | Não | Mesmo texto. Ver §2.6. |
| `formato.txt` | Novo | Linha `formato:1`. |
| `coleta-pericias.txt` | Novo, proposto | Oito campos: `skill:job:object:min_level:item:xp:respawn_min:respawn_max`. Só proposta; a spec 45 decide o conteúdo. |
| `experiencia-oficios.txt` | Novo, proposto | Mesma forma de `experiencia.txt` (`level:xp`), lida pelo mesmo `Levels::parse` (`experience.rs:28`). |

Nada mais muda. A ferramenta de ofício e os tempos de animação ficam de fora até a spec 45 fechar a forma deles.

### 2.4 Valor de campo opcional ausente

| Campo | Ausente | Efeito | Leitor |
|---|---|---|---|
| `ia` de `monstros.txt` | `0` | Não portada; usa o comportamento atual. | `monsters.rs:77` |
| `monstros-recompensas.txt` (linha) | Recompensa zero | Sem XP nem kamas. | `monsters.rs:81` a `:86` |
| `drops.txt` (linha) | Lista vazia | Sem drop. | `monsters.rs:119` |
| Campos `c1..c5` e `i1..i4` | `None` | Usa as características e números padrão. | `monsters.rs:115` a `:117` |
| `feiticos-criticos.txt` (linha) | Valores padrão do resultado | Sem crítico nem falha especiais. | `spells.rs:131` a `:135` |
| `feiticos-alvos.txt` (linha) | Área e alvos vazios; flags falsas; contagens zero (os padrões de `feiticos.txt`) | Comportamento padrão do feitiço. | `spells.rs:266` a `:282` |
| `feiticos-tipos.txt` (linha) | Sem tipo | Feitiço sem tipo. | `spells.rs:191` |
| Dado do efeito (`0d0+0` ou ausente) | Sem dado | `effect.dice` é `None`. | `Dice::is_none`, `spells.rs:93` |
| `terceiro` do efeito | `0` | Igual ao leitor atual. | Spec 42, R8-N1 |
| Classe sem linha em `feiticos-classe.txt` | Lista vazia | Sem feitiços iniciais. | `spells.rs:465` |
| `lojas.txt` (NPC sem linha) | Nada à venda | | `shops.rs:3` a `:4` |
| `grupos-mapas.txt` (`-1`) | Sem dado | Um grupo só, como hoje. | `monsters.rs:8` a `:10` |
| `experiencia.txt` ausente com pasta dada | Erro | O leitor recusa (`experience.rs:23`). Não há valor padrão. | |
| Arquivo opcional ausente | Não é erro | O leitor usa o valor vazio da tabela. | `spells.rs:478` a `:486` |

### 2.5 Erros do validador

Cada erro sai numa linha no formato `arquivo:linha:campo: mensagem`, por exemplo
`monstros.txt:12:level: não é número`. Para erros entre arquivos (um `monster,grade` de `grupos-mapas.txt` sem ficha),
a linha é a do arquivo que referencia, e o campo é o da referência.

- Todos os erros são listados, não só o primeiro. Os leitores continuam recusando na primeira falha com o número da linha.
- Código de saída `0` sem erro e `1` com erro. Ausência de arquivo obrigatório é erro; ausência de opcional é aviso.
- Aviso e erro saem no mesmo formato; o aviso começa com `aviso:` antes da mensagem.
- Nomes de campo são os da tabela de §1.1, para que o erro aponte o mesmo campo que a documentação.

Verificações entre arquivos: cada `monster,grade` de `grupos-mapas.txt` tem ficha e linha em `monstros.txt`; cada
ficha tem linha em `monstros.txt`; cada nível de `feiticos-criticos.txt`, `feiticos-alvos.txt` e `feiticos-tipos.txt`
existe em `feiticos.txt`; cada feitiço de `feiticos-classe.txt` existe; cada item citado por `drops.txt` ou
`lojas.txt` existe em `itens.txt`, quando esse arquivo está na pasta (senão, aviso); cada mapa de `--map-keys`,
`--exits` e `--start` existe no pacote.

### 2.6 Mapas

O pacote `mapas/<id>_<data>.txt` não muda. O validador confere: `id` bate com o nome do arquivo; `mapData` tem dez
símbolos por célula, todos do alfabeto de `map.rs`; e o número de células é o produto de `width` por `height`
(regra a confirmar, §5). O conversor do repositório continua sendo a forma de gerar o pacote. O importador deve
reaproveitá-lo ou dizer por que não.

## 3. Amostra sintética para testes

Todos os números e nomes são inventados. A amostra não copia nenhum dado do jogo e não serve de referência para
valores reais. Ela tem: um mapa, dois monstros, três feitiços e uma perícia de coleta. Os ids usam faixas longe das
reais. Ela fica numa pasta de teste no repositório, com `formato.txt`.

- **Mapa** `900001`, data `0101000000`, 2 por 2 células: quatro células de dez símbolos, geradas pelo teste.
- **Monstros** `9001` (oito campos, sem IA) e `9002` (nove campos, IA `1`), ambos no grau 1.
- **Feitiços** `9101` (dano neutro, nível 1), `9102` (cura, nível 1, dado `1d3+0`) e `9103` (sem efeito, nível 1).
- **Perícia de coleta** `9201` (ofício `7`, objeto `9301`, nível mínimo 1, item `9401`, XP 10, reaparecimento de 30 a 60).

Conteúdo dos arquivos (cada linha segue o formato de §1):

```
# formato.txt
formato:1

# feiticos.txt
9101:1:3:1:4:1:100,4,6,0,0,0d0+0
9102:1:3:1:3:1:108,2,4,0,0,1d3+0
9103:1:2:0:0:1:-

# feiticos-classe.txt
90:9101:1:1
90:9102:1:2
90:9103:1:3

# monstros.txt
9001:1:9001:100:112233:445566:778899:1
9002:1:9002:100:112233:445566:778899:2:1

# monstros-fichas.txt
9001:1:1:20:4:3:0:10,10,10,10,10,10,10:-
9002:1:2:30:5:2:1:5,5,5,5,5,5,5:9101@1:0,0,0,0,0:0,0,0,0

# grupos-mapas.txt
900001:1:1:1:2:9001,1|9002,1

# monstros-recompensas.txt
9001:1:5:1:3

# drops.txt
9001:20001:-1:0:0:1000,1000,0,0,0

# experiencia.txt
1:0
2:100
3:300

# coleta-pericias.txt (proposto, §2.3)
9201:7:9301:1:9401:10:30:60
```

Notas sobre a amostra:
- Os feitiços do exemplo usam o efeito 100 (dano neutro) e o 108 (cura), que são os números que o servidor já reconhece.
  O efeito 108 traz dado `1d3+0` para testar o campo de dado.
- A linha `drops.txt` cita o item `20001`, que não existe na amostra. O validador deve dar aviso, não erro, quando
  `itens.txt` não está na pasta.
- A perícia cita o item `9401` e o objeto `9301`, que também não estão na amostra. O mesmo aviso vale.
- A amostra não tem `itens.txt`, `lojas.txt`, `npcs.txt`, `dialogos` nem o pacote de mapa. Esses ficam para a volta 2,
  se precisarem de teste próprio.

## 4. Ordem de trabalho

Cada item é uma volta própria, com teste, commit e gates. Nenhum dado do usuário entra no repositório em nenhuma volta.

1. **Validador.** Ferramenta de linha de comando que lê uma pasta de dados e segue §2.2 a §2.6. Usa as mesmas regras
   de campo dos leitores (sem copiar regras em dois lugares: a volta decide se extrai os campos ou chama os leitores).
   Testes com a amostra de §3 (deve passar) e com linhas erradas, uma por regra (cada uma deve sair com
   `arquivo:linha:campo`).
2. **Fixtures sintéticas.** Criar a pasta de §3 no repositório, com os mesmos bytes, e fazer os leitores atuais
   carregarem a amostra nos testes do servidor. O validador roda sobre a mesma pasta nos testes.
3. **Importador.** Ferramenta em Rust que recebe, por argumento, a pasta dos dados do usuário (fora do repositório, nunca
   versionada), lê os arquivos de origem e escreve o formato de §2. Ao fim, roda o validador sobre a saída e recusa
   escrever se houver erro. Cobre primeiro as tabelas de §1.1 que o gerador já cobre e, depois, as de §1.3.

Ordem entre 2 e 3: a amostra vem antes do importador, porque o importador é testado contra ela.

## 5. Pendências

- **P1.** Confirmar com a saída real do gerador quais campos de §1.3 ele já escreve (`ia`, dado da cura, terceiro valor, `c1..c5`, `i1..i4`).
- **P2.** Decidir o significado de `-1` para cor em `monstros.txt` e `npcs.txt`. O leitor de cor não aceita `-1` (§1.4).
- **P3.** Corrigir o cabeçalho de `lojas.txt` (`shops.rs:2`).
- **P4.** A spec 45 fecha o conteúdo de `coleta-pericias.txt`, a ferramenta por ofício, os tempos de animação e a tabela de XP de ofício (§2.3).
- **P5.** A perícia `161` aparece duas vezes no mineiro (spec 45, §6). A tabela gerada tem que dizer qual vale.
- **P6.** A origem do arquivo de saídas (`--exits`) não tem gerador. Definir quem o escreve.
- **P7.** Confirmar que o número de células de `mapData` é `width` vezes `height` antes de a regra entrar no validador (§2.6).
- **P8.** Decidir se o importador reaproveita o conversor do repositório para o pacote de mapas, ou se o substitui.
- **P9.** O validador repete ou chama as regras dos leitores (§4, item 1). Decidir na volta 1.
