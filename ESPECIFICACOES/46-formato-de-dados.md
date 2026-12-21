# 46. Formato de dados do laboratório

Este documento trata de um ponto que muda o projeto antes de ele ser público: o repositório não pode levar dado do jogo.
Hoje o servidor lê tabelas de texto que um gerador externo, fora do repositório, escreve numa pasta de dados.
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

As tabelas irmãs (`feiticos-criticos.txt`, `feiticos-alvos.txt`, `feiticos-nivel.txt`) só trazem os níveis que `feiticos.txt` traz: o gerador deixa fora o nível sem PA no dump (o feitiço 365, por exemplo) e os leitores recusam a linha de um nível que `feiticos.txt` não tem (volta T166).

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

**`feiticos-nivel.txt`** (opcional) — `SpellTable::with_required_levels`. Três campos, `feitiço:grau:nível`: o nível do personagem que o grau pede; `SB` recusa (`SUE`) o grau cujo nível o personagem não alcançou. Sem a linha, nenhum nível é pedido.

**`feiticos-alvos.txt`** (opcional) — `SpellTable::with_targets` (`spells.rs:346`). Quatro campos, dez com os
seis de comportamento abaixo, ou doze com os dois de estados (abaixo).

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
| `needed states` | números de estado que o lançador tem de ter, separados por `,`, ou `-` (opcional; só com doze campos) | inteiros |
| `forbidden states` | números de estado que o lançador não pode ter, separados por `,`, ou `-` (opcional; só com doze campos) | inteiros |

Os dois campos de estado são opcionais: sem eles (quatro ou dez campos), as listas ficam vazias e a checagem não recusa nada. O leitor é `with_targets` (`spells.rs`), e o uso está na spec 47, §8.

**`feiticos-tipos.txt`** (opcional) — `SpellTable::with_types` (`spells.rs:414`). Dois campos: `spell:type`, com
`type` de 0 a 255. Um feitiço repetido é recusado.

**`feiticos-classe.txt`** — `ClassSpells::parse` (`spells.rs:440`), lido em `spells.rs:488`. Obrigatório (pode ficar
vazio). Quatro campos: `breed` (número da classe), `spell`, `level` e `place` (posição na barra, de 1 a 30). A ordem
das linhas de uma classe é a ordem das posições. Uma linha com quinto campo, `breed:spell:1:126:from`, é um feitiço
aprendido ao chegar ao nível `from` do personagem (posição 126, sem atalho, como o jogo manda); o servidor o inclui na
lista `SL` do personagem desse nível em diante e reenvia a lista quando uma subida de nível o ensina (T125).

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
- `Q<pergunta>:<parâmetros>:<respostas>[:<ifFalse>:<condição>]`: parâmetros separados por `,` (podem ficar vazios), respostas separadas por `;`. `ifFalse` e `condição` vêm juntos (spec 41 §4h); a condição é a da spec 48 §3 e pode ter `:`;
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

Estes dados não vêm do gerador. Desde 27/11 o estado dos jogadores (contas, personagens, ofícios, bolsas, banco de kamas
e de itens, zaaps conhecidos) vive no banco embutido do `--store` (redb, spec 49), e o servidor não o lê nem o grava como
texto. Os textos abaixo só entram pelo `server --import-text DIR`, uma vez (spec 49, §7); não há mais gravação neles.

**Contas** (`accounts.txt`) — `Accounts::parse` (`crates/login-server/src/config.rs`). `conta:senha:apelido`. No banco:
tabela `account`.

**Personagens** (`characters.txt`) — `Characters::parse` (`crates/game-server/src/characters.rs`). Oito, dez ou treze campos:
`conta:nome:classe:sexo:nível:cor1:cor2:cor3`, e opcionalmente `:mapa:célula` e `:xp:kamas:vida`. No banco: tabelas
`character` e `jobs`.

**Inventário e banco** (`inventarios.txt` e `banco.txt`, opcionais) — `Inventories::parse_text` e `BankKamas::parse_text`
(`crates/game-server/src/inventories.rs` e `bank.rs`). Seis campos por objeto: `dono`, `id do objeto`, `modelo`, `quantidade`,
`posição` (vazio para nenhuma) e `efeitos`; o dono `@<conta>` é o banco da conta. No banco: tabelas `item` e `bank`.

### 1.3 Campos que o leitor tem e o gerador ainda não preenche

| Campo ou tabela | Onde está no leitor | Situação | Origem |
|---|---|---|---|
| `terceiro` do efeito (sete campos em `feiticos.txt`) | `parse_effects`, `spells.rs:494` a `:530` | O leitor aceita a forma de sete campos; o gerador não escreve o valor, então `terceiro` vale 0. | Spec 42, R8-N1, pendência 1 |
| Dado do efeito 108 (cura) em `feiticos.txt` | `Dice::parse`, `spells.rs:86`; `middle_jet` em `fight/ai.rs` | Sem o dado, a influência da cura cai para o cálculo atual (`min` e `max`). A troca depende do dado. | Spec 42 §5; spec 44, item 4 do jet da cura |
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

## 6. Importador

Esta seção descreve a ferramenta `retro-importer` (crate `crates/importer`). Ela lê um dump SQL do MySQL que o próprio
usuário possui e escreve as tabelas de §1 e §2. O repositório não guarda dado do jogo: os testes usam SQL sintético
escrito à mão, e a leitura real só roda com a variável `DOFUS_RETRO_SERVER_DATA_DUMP`, que aponta para uma pasta de
saída fora do repositório.

O texto é o contrato. Cada volta de código segue a ordem de §6.8 e só entra no código depois de descrita aqui.

### 6.1 Entrada

- `--dump ARQUIVO`, repetível. Os arquivos são aplicados na ordem dada. O primeiro é a carga inicial; os seguintes
  são scripts de atualização (INSERT, UPDATE, DROP TABLE, CREATE TABLE). Tabelas que o importador não lê são puladas.
- `--out PASTA`. A pasta é criada se faltar. Os arquivos de saída têm o nome e o formato de §1 e §2.
- `--only LISTA`, separada por vírgula. Escolhe as tabelas a escrever (`spells`, `monsters`, `experience`). Sem a
  opção, escreve todas as que já estiverem prontas.

### 6.2 Leitor SQL (volta 1)

O leitor é genérico: não conhece as tabelas do jogo. Ele lê em fluxo, um byte de cada vez a partir de um `BufRead`,
e processa uma instrução de cada vez. A memória cresce só com a maior instrução, nunca com o arquivo inteiro.

Léxico:
- espaços em branco são ignorados;
- comentário de linha começa com `--` ou `#` e vai até o fim da linha;
- comentário de bloco `/* ... */` é ignorado, inclusive o `/*! ... */`;
- identificador entre crases (`` `nome` ``) e palavra solta (`INSERT`, `NULL`) são tokens de palavra;
- cadeia entre aspas simples: `''` dentro dela vale uma aspa; a barra invertida escapa `'`, `"`, `\`, e os
  caracteres `n`, `r`, `t`, `0`, `Z` valem o controle correspondente (`\n`, `\r`, `\t`, byte 0, `\x1a`); qualquer
  outro caractere depois da barra vale ele mesmo;
- número: inteiro com sinal opcional, ou real com ponto e expoente. `NULL` é um valor próprio.

Instruções tratadas:
- `INSERT [INTO] tabela [(colunas)] VALUES (…), (…), …;` acrescenta uma linha por tupla. Sem lista de colunas, a
  ordem vem da definição da tabela.
- `UPDATE tabela SET coluna = valor, … WHERE coluna = valor [AND coluna = valor …];` altera as linhas que casam o
  filtro. O filtro aceita só igualdades ligadas por `AND`, com parênteses opcionais. Outra forma é erro.
- `DROP TABLE tabela;` e `CREATE TABLE tabela (…);` esvaziam a tabela. O `CREATE` também guarda a ordem das colunas:
  cada item do corpo que começa por crase e não é `PRIMARY`, `UNIQUE`, `KEY`, `INDEX` ou `CONSTRAINT` é uma coluna.
- Qualquer outra instrução é pulada até o ponto e vírgula que estiver fora de cadeia.

Erros: o leitor para no primeiro erro e diz o arquivo e a linha (contada no arquivo, a partir de 1). Um `UPDATE` ou
`INSERT` de tabela que o importador lê, com coluna desconhecida ou número de valores diferente, é erro. Tabela não
lida pelo importador não gera erro: a instrução é pulada sem ser interpretada além do necessário.

### 6.3 Feitiços (volta 2)

Fonte: a tabela de feitiços do dump. Cada linha traz o id, o sprite, o texto do sprite, o alvo (a parte normal e a
crítica separadas por `:`), o tipo, os dois textos de estado (lançador precisa ter / não pode ter) e seis textos de
nível. Um nível `-1` nos níveis 5 e 6 quer dizer que o nível não existe; nos níveis 1 a 4 é erro.

Texto de nível: 20 campos no mínimo, separados por `,`. Os campos 0 a 15 são lidos pela posição, e o 19 é a flag de fim de turno, também pela
posição (a referência lê assim, qualquer que seja o tamanho do texto). O penúltimo campo é o nível de personagem exigido (escrito em
`feiticos-nivel.txt`, P-S1, T302). Os campos 11 e 16 e o que fica entre o 16 e o fim não são lidos (T303: o campo 16 não precisa mais ser `-1`; um
texto com vírgula dentro dos efeitos é lido deslocado, exatamente como a referência o lê). PA que não é número vale 6, como na referência. Texto
que a própria referência não consegue ler (menos de 20 campos, ou um número de alcance, taxa, limite, recarga ou nível que não é número) deixa o nível
vazio lá também: não é erro, o nível é deixado de fora e contado como salto esperado (P-S6).

| Índice | Conteúdo | Vai para |
|---|---|---|
| 0 | efeitos normais | `feiticos.txt`, `effects` |
| 1 | efeitos críticos | `feiticos-criticos.txt`, `critical effects` |
| 2 | custo em PA; vazio vale 6 (regra da referência) | `feiticos.txt`, `AP` |
| 3 | alcance mínimo | `min range` |
| 4 | alcance máximo | `max range` |
| 5 | taxa de crítico | `critical rate` |
| 6 | taxa de falha | `failure rate` |
| 7 | só em linha | `feiticos-alvos.txt`, `line only` |
| 8 | precisa de linha de visão | `LOS` |
| 9 | exige célula vazia | `needs empty` |
| 10 | altera o alcance máximo pelo efeito 117 | `modifiable range` |
| 12 | limite por turno | `per turn` |
| 13 | limite por alvo | `per target` |
| 14 | recarga em turnos | `cooldown` |
| 15 | área, dois caracteres por efeito (críticos incluídos); vazio vira `-` | `area` |
| último | a falha encerra o turno | `failure ends turn` |

Flags: só o texto `true` (sem diferenciar maiúsculas) é verdadeiro; qualquer outro texto é falso, como na referência.

Efeitos: cada efeito é `id;min;max;terceiro;turnos;chance;dado` e os efeitos são separados por `|`. O importador troca
`;` por `,`, mantém `|`, e aplica estas regras, todas da referência:
- efeito com cinco valores depois do id (sem campo de dado) recebe o dado `0d0+0`;
- dado escrito como `0` também é `0d0+0`;
- chance que não é número vira `0` (o caso de um dado escrito no lugar da chance);
- item vazio entre `|` é descartado; lista vazia é `-`; `-1` como lista inteira é `-`.

Alvos: `targets` é a parte normal, um número por efeito separado por `,`; a parte depois de `:` é `critical targets`.
Um número que não é número vira `0`, e uma lista vazia também é `0` (referência). Os dois textos de estado do feitiço
vão para os dois últimos campos de `feiticos-alvos.txt` em todos os níveis dele: vazio vira `-`, senão números separados
por `,`.

Escrita, uma linha por nível de cada feitiço:
- `feiticos.txt`: `spell:level:AP:min:max:LOS:effects`;
- `feiticos-criticos.txt`: nove campos; o texto do sprite vem da coluna de sprite do feitiço, e `-` quando vazio;
- `feiticos-alvos.txt`: doze campos: `spell:level:area:targets:line:empty:perTurn:perTarget:cooldown:modifiable:needed:forbidden`;
- `feiticos-tipos.txt`: `spell:type`, uma linha por feitiço. Tipo negativo é "sem tipo" e não tem linha (P-S7).
- `feiticos-classe.txt`: escrito vazio, porque o servidor lê o arquivo e o dump não traz a tabela de classe (P-S2).

Um tipo acima de 255 é erro, e o feitiço repetido é erro. Qualquer erro impede a escrita de todos os arquivos de feitiço.

### 6.4 Monstros e graus (volta 3)

Fonte: a tabela de monstros do dump. Cada linha traz o id, o nome, o número do sprite, o alinhamento, e listas por grau
separadas por `|` (nível e resistências; atributos; feitiços; vida; PA e PM; iniciativa; experiência). Traz também
campos do monstro inteiro: cores, o texto de dano e invocação, a IA, o dinheiro mínimo e máximo, e as marcas de captura,
de chefe e de arquimonstro.

Cada grau é um item da lista de graus, no formato `nível@r1;r2;…;r7`. O grau `n` (de 1 a 12, a partir de 1) pega o
item `n` de cada lista separada por `|`. Se faltar item em alguma lista para um grau, o grau é pulado e aparece no
relatório como erro.

- `monstros.txt`: `monstro:grau:sprite:tamanho:cor1:cor2:cor3:nível:ia`. O tamanho é `90 + 5 × grau`, regra de
  tamanho de grau que o código de referência do laboratório aplica. A cor `-1` quer dizer sem cor e passa como está
  (o leitor de cor aceita `-1`; ver P2 abaixo). A IA é a do monstro, entre 0 e 255.
- `monstros-fichas.txt`: `monstro:grau:nível:vida:PA:PM:iniciativa:r1..r7:spells:c1..c5:i1..i4`, separado por `:`;
  dentro de cada campo, `,` separa os valores. Resistências: o item `r1;…;r7` vira `r1,…,r7`. Feitiços: `spell@level;…`
  vira `spell@level,…`; `-1` vira vazio. `c1..c5` vêm da lista de atributos do grau (cinco valores). `i1..i4` vêm do
  texto de dano e invocação do monstro (quatro valores separados por `;`, trocados por `,`).
- `monstros-recompensas.txt`: `monstro:grau:xp:kamas-min:kamas-max`. O `xp` vem da lista de experiência do grau; kamas
  vêm do monstro. Mínimo maior que máximo é erro.

### 6.5 Experiência (volta 4)

A tabela de experiência do personagem não está no dump: o script de atualização que a removia (`DROP TABLE`) a
substituiu por uma tabela nos dados de script. A volta 4 a lê dali (§6.11, que fecha P-S3). A experiência de ofício
já sai pela mesma leitura, em `experiencia-oficios.txt` (§8).

### 6.6 Aplicação das atualizações

O dump de raiz é a versão posterior à maioria das atualizações; os scripts de atualização aplicam mudanças pontuais.
Os testes de §6.8 comparam a saída com o dump sozinho e com o dump mais os scripts. Se as duas saídas forem iguais
para as tabelas lidas, a ordem fica registrada aqui; se não forem, a ordem de `--dump` decide e o relatório lista o
que mudou.

### 6.7 Relatório e recusa

O importador imprime um resumo por tabela (linhas lidas, linhas escritas, grau ou feitiço pulado com motivo) e sai com
código `1` quando há erro. Com erro, não grava o arquivo afetado. Uma verificação final, quando a volta 2 entrar, chama
os leitores do servidor sobre a saída e recusa se algum falhar.

### 6.8 Ordem de trabalho e status

| Volta | Escopo | Status |
|---|---|---|
| 1 | Leitor SQL genérico com testes sintéticos (§6.2) | feita |
| 2 | Feitiços: `feiticos*.txt` com `feiticos-classe.txt` vazio (§6.3) | feita; o servidor carrega a saída real |
| 3 | Monstros e graus, com recompensas (§6.4 e §6.10) | feita no imp3; o servidor carrega a saída real, menos o grupo de mapas (P-S4) |
| 4 | Experiência do personagem (§6.5 e §6.11) | feita no imp3; fecha P-S3 |
| 5 | Linha de comando com tabelas de script (§6.12) | feita no imp3 |

### 6.9 Pendências

- **P-S1 (resolvida, T302).** O nível exigido do personagem (penúltimo campo do texto de nível) sai em `feiticos-nivel.txt`, uma linha
  `feitiço:grau:nível` por nível escrito (a tabela que o servidor já lia; `SB` recusa o grau que o personagem ainda não alcança).
- **P-S2.** Achar a tabela que liga classe a feitiço, para escrever `feiticos-classe.txt`.
- **P-S3 (resolvida).** Experiência: a curva do personagem é lida da tabela literal dos dados de script, sem fórmula (§6.11).
- **P-S4 (resolvida, T302).** Grupos de mapa e perícias de coleta saíram nas voltas próprias; os drops saem agora em `drops.txt` (§34).
- **P-S6 (resolvida, T303).** Os 57 níveis do dump, em que os efeitos têm vírgula entre grupos, passam a ser lidos pela posição, como a
  referência os lê. Só fica de fora o nível que a própria referência não lê (menos de 20 campos, ou número que não lê), contado como
  salto esperado; no dump real não há nenhum.
- **P-S7.** Tipo negativo do feitiço (há `-1` e `-2` no dump) é tratado como "sem tipo". O código de referência guarda o
  tipo mas nenhuma regra desta tabela o lê. Confirmar.
- **P-S8 (resolvida).** O formato aceita sprite negativo (`-1` = lançamento sem animação) e efeito de id negativo (um
  efeito que o jogo não aplica: o servidor o lê como id 0 e ele guarda a posição, porque zona e alvo de cada efeito
  são contados pela posição). Alvos além do último efeito são ignorados; uma zona curta deixa os últimos efeitos sem
  zona, e o jogo os pula; um tipo de feitiço sem níveis é guardado e nunca consultado. Com isso, o servidor carrega a
  saída real do importador.
- **P-S5.** A pasta de checagem local (fora do repositório) recebe a saída do dump real. O teste de carga do servidor
  roda só com a variável `DOFUS_RETRO_SERVER_DATA_DUMP` definida e nunca entra no conjunto padrão de testes.

## 7. Leitor das tabelas de dados de script (volta 1 do imp2)

Os scripts de dados do jogo (os que definem perícias, objetos, animações e a tabela de XP) são texto em uma linguagem de
script. O importador (§4, item 3) precisa ler deles só os valores, sem rodar o código. Esta seção fixa o que o leitor lê,
o que pula e o que devolve. O leitor fica num módulo próprio do importador (`scripts.rs`) e não depende de biblioteca em C.

**O que lê** (só literais e nomes):
- tabelas `{...}` com campo por nome (`id=6`), campo por chave (`[ESTADO.PRONTO] = ...`) e posicional (`{6000, 10000}`);
- textos entre aspas simples ou duplas, com as barras de escape comuns (`\n`, `\t`, `\\`, `\"`, `\'`);
- números inteiros e decimais, com sinal de menos, e `true`, `false`, `nil`;
- comentários `-- ...` e `--[[ ... ]]`, inclusive os `---@` de anotação;
- atribuições `local nome = valor` (valem para o arquivo onde estão) e `nome = valor` (globais, valem para os arquivos
  lidos depois na mesma ordem);
- alvos com ponto ou colchete (`Objeto.Nome = ...`, `TABELA[1] = 0`);
- nomes já definidos (`TABELA_XP`, `ESTADO.PRONTO`), que valem o valor guardado. Nome não definido vale `desconhecido`,
  sem erro: quem usa o valor é que decide se isso basta.

**O que não executa**: chamadas de função (de registro de objeto, de animação, de perícia) ficam registradas como dado,
com o nome e os argumentos já avaliados, na ordem em que aparecem. O importador interpreta essas chamadas; o leitor não
faz nada com elas.

**O que pula**: definições de função (`function ... end`, `local function`), blocos `for`, `while`, `if` e `do` (até o
`end` correspondente), e qualquer expressão fora da lista acima (operadores como `+`, `..`, `and`). Um comando que não
se lê vira um aviso com a linha; o leitor segue no próximo comando que começa numa linha nova, no mesmo nível. Erro de
texto (aspas sem fechar) recusa o arquivo inteiro.

**Limite conhecido**: o leitor não executa funções, então um valor que só existe depois de uma chamada de função não é
lido: vale `desconhecido`.

**Pendências desta volta**
- Os arquivos de dado vêm de uma cópia do jogo fora do repositório: o importador decide quais arquivos carregar e em
  que ordem. A ordem vai ser confirmada no script de inicialização do próprio jogo.
- O valor `-1` como cor (P2) não é tratado aqui; o leitor só lê o número.

## 8. Arquivos de coleta gerados pelo importador (volta 2 do imp2)

O importador lê as tabelas de ofício do jogo com o leitor da §7 e escreve quatro arquivos de texto. Os nomes e a
forma são propostos aqui; a spec 45 fecha o conteúdo. Nenhum deles tem comentário: uma linha por registro, campos
separados por `:`, sem espaço.

**`coleta-pericias.txt`**: `skill:job:object:min_level:item:xp:respawn_min:respawn_max`
- `skill`: número da perícia de coleta (o que o cliente manda em `GA500`).
- `job`: número do ofício (lenhador 2, mineiro 24, alquimista 26, fazendeiro 28).
- `object`: número do objeto interativo que traz a perícia na própria lista de perícias (o objeto da célula é quem
  decide se a perícia vale, não a tabela do ofício).
- `min_level`, `item`, `xp`, `respawn_min`, `respawn_max`: os campos da lista do ofício.
- Uma linha por par (perícia, objeto). Uma perícia que aparece duas vezes no mesmo ofício fica só com a última
  registrada, como o jogo faz (§5, P5). Uma perícia sem objeto no jogo não gera linha; o importador avisa.
- Ordenado por perícia e depois por objeto.

**`ferramentas-oficios.txt`**: `job:type:N` ou `job:none`
- `type:N` é o tipo de arma que o ofício exige (lenhador 19, mineiro 21, fazendeiro 22).
- `none` quer dizer que a coleta não confere ferramenta. É o caso do alquimista: a lista de ids dele entra no craft, mas
  na coleta o jogo só copia o tipo e um campo de id único, que a lista não preenche (spec 45, §9, pendência 3).

**`animacoes-coleta.txt`**: `graphic:object:in_use_ms:readying_ms`
- `graphic`: o gráfico do objeto no mapa (o número que o mapa traz na camada de objetos).
- `object`: o objeto interativo que o gráfico representa (tabela de gráficos do jogo).
- `in_use_ms`: duração da troca para `inuse`; `readying_ms`: duração da troca para `readying`.
- Só entram gráficos de objetos que têm linha em `coleta-pericias.txt`. Se o gráfico tem duas animações, vale a última.
- Quando a animação não tem duração num dos dois quadros, a linha não é escrita e o importador avisa.

**`experiencia-oficios.txt`**: `level:xp`
- A mesma forma de `experiencia.txt` (§1.1), lida pelo mesmo leitor. Níveis de 1 a 100, `xp` é a experiência total
  que o nível exige (a mesma convenção da tabela de personagem).

**Pendências desta volta**
- **P10.** O alquimista não tem conferência de ferramenta na coleta (spec 45, §9, pendência 3).
- **P11.** As listas de reaparecimento e de recompensa do lenhador têm um comentário de "corrigir" no próprio dado; a
  tabela sai como está, e a conferência no jogo fica para depois.
- **P12.** O pescador fica fora de `coleta-pericias.txt`: as perícias dele têm outra regra (chance de sucesso e tempo
  pela metade no acerto) que ainda não foi portada.
- **P13.** Os itens e objetos que a tabela cita não são conferidos contra `itens.txt` nesta volta (a validação entre arquivos é da §2.5).
- **P14.** Nomes de objeto que não batem com a lista de perícias (spec 45, §9, pendência 6). O gerador segue a lista do
  objeto e avisa cada caso; a tabela só deve ser usada depois da conferência no jogo.
- **P15.** Objeto sem tempo de animação (spec 45, §9, pendência 7): o gerador avisa.

## 9. Pesca no formato de coleta (volta 1 do pescador)

**P12 (§8) fechada no formato.** O pescador entra em `coleta-pericias.txt`, na mesma tabela da coleta, com um tipo de
regra próprio. Assim a pesca não fica num arquivo à parte.

**Campos a mais, opcionais, em `coleta-pericias.txt`.** A pesca tem regras que a linha de 8 campos não guarda (lista de
itens, lista de varas e o tipo de regra). Em vez de um arquivo novo, a linha ganha três campos no fim. As linhas
antigas, com 8 campos, continuam valendo: o leitor aceita de 8 a 11 campos.

`skill:job:object:min_level:item:xp:respawn_min:respawn_max[:kind[:items[:rods]]]`
- `kind`: `fish` (pesca comum: chance de acerto, tempo pela metade no acerto) ou `fish-sure` (pesca que sempre acerta,
  o peixe certo). Sem o campo, a linha é de coleta (regra da spec 45 §2 a §3).
- `items`: lista de ids de item separada por vírgula, sem espaço; é a lista que o jogo sorteia. Sem o campo, ou com o
  campo vazio, vale o `item` da linha. Na linha de pesca, o campo `item` traz o primeiro da lista.
- `rods`: lista de ids de vara separada por vírgula. Uma linha de pesca precisa dela. Nas linhas de coleta, sem o campo,
  a ferramenta vem do ofício (`ferramentas-oficios.txt`).
- O leitor recusa uma linha `fish` ou `fish-sure` sem `rods`, e um `kind` que não seja um dos três.

**Escrita pelo importador.** O importador escreve os campos novos só nas linhas de pesca. As linhas de coleta saem com
8 campos, como antes, e os testes da §8 seguem valendo.

**Pendências desta volta**
- **P16.** Ordem de leitura do dado. Os arquivos de pesca e de coleta usam nomes locais iguais (a lista de perícias e a
  de varas). A leitura guarda só o último valor de cada nome, então o arquivo da pesca tem que ser o último entre os
  que definem esses nomes. O importador confere pelo campo do dado e avisa se a pesca não aparecer. Ajustar quando a
  leitura tiver escopo por arquivo.
- **P17.** A linha de pesca usa a hora do relógio do servidor (spec 45 §11, pendência 1). Fuso fica para o relógio do jogo.
- **P18.** A constante de peixe raro do dado não é usada. Não portada (spec 45 §11, pendência 3).
- **P19.** Distância da vara (spec 45 §11, pendência 4). A linha não traz distância; fica para depois.
- **P20.** Tabela de peixes por nível: o dado traz a lista de itens, sem nível do peixe. Segue o dado.
- **P21.** A regra de acerto certo do peixe certo (perícia 136) está no corpo de uma função de chance, que o leitor da §7 não
  lê. O importador marca `fish-sure` por esse número, à mão. Se a regra mudar no dado, a marca tem que mudar junto.
- **P22.** Dois objetos de pesca não têm animação no dado: o objeto 100 (peixe certo, gráfico 7544) e o objeto 99 (sombra
  estranha, gráfico 7543). Não há animação registrada para esses gráficos; o importador avisa (como P15). Sem o tempo,
  a troca não volta sozinha: pendente o que o jogo faz.

**Leitura real (conferida em 27/11).** O importador leu o dado de scripts do jogo, com os arquivos de animação, de
ofícios e de objetos, e a pesca por último. Saíram 10 linhas de pesca (nove `fish`, uma `fish-sure`), cada uma com a
lista de itens e de varas do dado; o leitor de coleta do servidor abriu os quatro arquivos sem erro. Os avisos de
pesca são só os de P22; o objeto 39 segue com o aviso de P15.

## 6.10 Monstros, graus, fichas e recompensas (volta 3 do imp3)

Fonte: a tabela de monstros, lida do dump e das atualizações na ordem de `--dump` (§6.6). Lê estas colunas: `id`,
`gfxID`, `grades`, `colors`, `stats`, `statsInfos`, `spells`, `pdvs`, `points`, `inits`, `minKamas`, `maxKamas`,
`exps` e `AI_Type`. Não são lidas `name`, `align`, `capturable`, `type`, `aggroDistance`, `isBoss` e `isArchmonster`
(P-M2). A distância de agressão (`aggroDistance`) não é lida pelo importador; o conversor da sala suja a grava em
`monstros-agressao.txt` (`monstro:distancia`, só maiores que zero), lida pelo servidor de jogo (spec 41 §27).

**Itens e graus.** Cada lista por grau tem um item por grau, separados por `|`. O item `n` (de 1 a 12) de `grades`
é `nível@r1;…;r7`; o item `n` de `stats`, `spells`, `pdvs`, `points`, `inits` e `exps` é o resto do grau `n`. Itens
além do 12º são ignorados.

As regras abaixo são as da referência (leitura por item, com os mesmos valores de reserva), porque o dump real tem
graus mal formados e o servidor de referência os lê assim:
- **Grau deixado de fora** (aviso no relatório, sem erro): o item de `grades` tem `@` e está errado, ou não tem `@`
  e não é vazio (por exemplo `-1`, que é só a marca de grau inexistente e sai sem aviso); o nível não é
  número inteiro não negativo; há menos de sete resistências (quatro a seis também são deixadas de fora, porque a
  referência falha nelas); `stats` do item não tem cinco números (o que vem depois do quinto é ignorado); a lista
  `spells` não tem o item (exceto quando a coluna é vazia, `-1` ou `||||`, caso em que o grau não tem feitiço).
- **Feitiço fora da tabela de feitiços**: o par `spell@nível` só fica se a tabela de feitiços (§6.3) tem esse feitiço
  nesse nível. O par que não existe sai do grau com aviso, e os outros ficam. A referência também os deixa de fora, sem
  aviso, porque o feitiço ou o nível não existe para ela. Par que não lê como dois números sai também, com aviso.
  Vazio ou `-1` é sem feitiço. Como a tabela de feitiços deixa de fora os níveis de P-S6, um par desses sai aqui
  também (P-M6).
- **Valor de reserva** (aviso no relatório): `pdvs` não lê, então vida e iniciativa valem `1`; a iniciativa só é
  lida quando a vida é lida. `points` não lê, então PA e PM valem `3` e a experiência vale `10`; a experiência só é
  lida quando PA e PM são lidos, e ela vale `10` quando não lê.
- **Erro** (impede a escrita dos três arquivos de monstro, §6.7): `id` ou `gfxID` que não é número; `id` repetido;
  `AI_Type` fora de 0 a 255; cor que não é hexadecimal nem `-1`; mínimo de kamas maior que o máximo; `statsInfos` com
  menos de quatro números (quatro valores são lidos, o que vier depois é ignorado).

**Numeração.** O grau que sai no arquivo é contado a partir de 1 entre os graus escritos, sem buraco: um grau deixado
de fora não ocupa número, e o seguinte pega o número dele. Isso é a regra da referência. Assim o grau de saída não é
necessariamente o item de origem.

**Saídas** (uma linha por grau escrito):
- `monstros.txt`: `monstro:grau:gfxID:tamanho:cor1:cor2:cor3:nível:ia`. Tamanho é `90 + 5 × grau`, com o grau de
  saída. `ia` é `AI_Type` do monstro.
- `monstros-fichas.txt`: `monstro:grau:nível:vida:PA:PM:iniciativa:r1,…,r7:spells:c1,…,c5:i1,…,i4`. `spells` sai
  como `spell@nível,…`. Os números `i1..i4` vêm de `statsInfos`: dano, dano percentual, cura, invocação.
- `monstros-recompensas.txt`: `monstro:grau:xp:kamas-min:kamas-max`. Kamas vêm do monstro.

Os três arquivos saem juntos ou não saem. Um monstro sem grau escrito não entra em nenhum deles.

**Pendências desta volta**
- **P-M1.** O servidor ainda exige `grupos-mapas.txt` ao carregar `monstros.txt`. Ele não é escrito nesta rodada (P-S4).
  O teste de carga lê os três arquivos de monstro com os leitores de partes, sem esse arquivo, e diz isso.
- **P-M2.** Campos de captura, de chefe, de arquimonstro e o tipo do monstro (`type`) não são escritos.
- **P-M6.** Pares de feitiço de monstro que apontam para níveis de feitiço deixados de fora pela §6.3 (P-S6) também saem
  por falta de feitiço; quando P-S6 for resolvida, esses pares voltam sem mudança de código.
- **P-M4.** A referência troca a sabedoria do monstro pelo sexto valor de resistência vezes três, quando há sete
  resistências. O importador escreve `c1..c5` e `r1..r7` como estão; a regra fica para a volta do servidor que aplica
  os atributos de monstro.
- **P-M5.** A referência tem uma forma curta de resistência (uma, duas ou três entradas, com vírgulas e com efeitos
  próprios). A forma de sete valores da §6.10 não a representa; os graus que a usam são deixados de fora. Confirmar
  com o dono do dado o que esses graus são.

## 6.11 Experiência do personagem (volta 4 do imp3)

Fonte: a tabela `PlayerLevelExp` dos dados de script, que é uma lista literal de valores. Essa é a origem da curva
(P-S3, fechada): o importador lê os valores e não calcula fórmula alguma.

Regras:
- o item `n` da lista é a experiência total que o nível `n` exige. O nível 1 vale o primeiro item (zero). A
  convenção é a mesma de `experiencia.txt` (§1.1);
- a lista tem de ter o mesmo tamanho que `MaxPlayerLevel` (200 no jogo); qualquer outro tamanho é erro;
- cada valor é inteiro, sem sinal de menos, e nunca cai em relação ao anterior; a queda é erro;
- sem a tabela, ou com ela sem ser lista, é erro.

Saída: `experiencia.txt`, uma linha `nível:xp` por nível, de 1 até o máximo. Ela é escrita só se todas as regras
passarem.

## 6.12 Linha de comando com as tabelas de script (volta 5 do imp3)

**Entrada nova: `--scripts ARQUIVO`.** O arquivo é o de inicialização dos scripts de dados do usuário; os caminhos que
ele carrega são relativos à pasta dele. O importador lê esse arquivo e segue a ordem dele:
- cada carga de um arquivo (`requireReload`) lê esse arquivo;
- cada carga de pasta (`loadPack`) lê todos os arquivos de script da pasta, por ordem de nome (P-I1);
- as chamadas do arquivo de inicialização são dados, não são executadas (§7).

**Tabelas.** `--only` aceita `spells`, `monsters`, `experience` e `gathering`. Sem `--only`, escreve todas as que têm
entrada: `--dump` dá `spells` e `monsters`; `--scripts` dá `experience` e `gathering`. Pedir uma tabela sem a entrada
dela é erro de uso.

- `experience`: `experiencia.txt` (§6.11).
- `gathering`: `coleta-pericias.txt`, `ferramentas-oficios.txt`, `animacoes-coleta.txt` e `experiencia-oficios.txt`
  (§8). A experiência de ofício é a tabela `JobLevelExp` do mesmo leitor.

**Erros.** Cada tabela é escrita ou recusada por conta própria. Uma tabela com erro não grava nenhum dos arquivos dela,
mas as outras continuam. Se alguma tabela teve erro, o comando sai com código `1`.

**Pendências desta volta**
- **P-I1.** A ordem dos arquivos de uma pasta carregada inteira (`loadPack`) é a de nome. Confirmar com o jogo; a
  ordem de `requireReload` é a do arquivo de inicialização.
- **P-I2.** O comando não aceita escolher a origem da experiência: a tabela de script é a única. Se outra origem for
  preciso, nova volta.

## 6.13 Relatório das voltas do imp3

Feito com o dump real do laboratório (raiz e as atualizações 05 a 09), fora do repositório:

- **Monstros (§6.10).** 1349 monstros e 6825 graus escritos. Sem erro. Avisos (129): 89 pares de feitiço que a tabela de
  feitiços não tem (18 feitiços distintos, quase todos sem o nível pedido); 22 graus sem item de atributos; 11 sem item
  de feitiços; 4 com iniciativa de reserva (monstros 242 a 245, lista de iniciativa com cinco valores); 3 na forma curta
  de resistência (P-M5).
- **Atualizações (§6.6).** A saída do dump sozinho e a do dump mais as atualizações são idênticas nos três arquivos de
  monstro. As atualizações de monstro do dump real não mudam a saída.
- **Experiência (§6.11).** 200 níveis, de 0 a 7407232000, sem queda.
- **Ofícios (§8).** 42 linhas de perícia, 4 ferramentas, 39 animações, 100 níveis de ofício. Avisos do próprio dado:
  perícias repetidas, objetos sem animação e objetos que a lista nomeia de outro jeito; ficam para a conferência de §8.
- **Linha de comando (§6.12).** Um comando escreve as cinco tabelas, com saída 0.
- **Carga no servidor.** O teste de carga (`DOFUS_RETRO_SERVER_DATA_DUMP`) lê feitiços, níveis e monstros com os leitores do
  servidor. Os monstros são lidos sem `grupos-mapas.txt` (P-M1), por isso a parte de grupos fica de fora do teste.

## 6.14 Grupos de monstros dos mapas (volta 1 do imp4)

Fonte: a tabela `maps` do dump, lida depois das atualizações (§6.6). Ela dá, por mapa, o número de grupos (`numgroup`),
o tamanho mínimo (`minSize`), o tamanho fixo (`fixSize`), o tamanho máximo (`maxSize`) e a lista de candidatos
(`monsters`, pares `monstro,grau` separados por `|`). A numeração dos graus vem de `monstros.txt` (§6.10): o importador
guarda, para cada grau escrito, o número de saída que ele recebeu.

**Formato de saída** (o que o leitor do servidor já espera): uma linha por mapa,
`mapa:grupos:tamanhoMin:tamanhoFixo:tamanhoMax:monstro,grau|monstro,grau`. Os quatro números saem como estão no dump.

Regras:
- **Candidato.** Cada par de `monsters` vira `monstro,grau` com o número de saída do grau (não o do dump). Vazio e
  espaços são ignorados. Par que não lê como dois números sai com aviso. Par cujo grau não foi escrito em `monstros.txt`
  (por erro de grau, ou por ser acima de 12) sai com aviso e os outros ficam. A referência também deixa esse par de
  fora, sem aviso, porque o monstro ou o grau não existe para ela.
- **Mapa sem candidato.** Se nenhum par sobra, o mapa sai com aviso e sem linha. A referência também não cria grupo
  nesse caso.
- **Erro** (impede a escrita deste arquivo, §6.7): a tabela `maps` ou uma das colunas lidas não existe; `id`,
  `numgroup`, `minSize`, `fixSize` ou `maxSize` que não é número inteiro; `id` repetido; a tabela de monstros tem erro
  (sem ela não há numeração dos graus, e o relatório diz isso).
- **Numeração de mapas.** A ordem das linhas é a do `id`, crescente.

**Saída:** `grupos-mapas.txt`, uma linha por mapa com candidato. A tabela entra no `--only` como `groups`; sem `--only`,
ela é escrita junto com `spells` e `monsters` quando há `--dump`. Ela precisa de `monsters` na mesma execução, para a
numeração dos graus, mesmo que `monsters` não seja escrita nela.

**Pendências desta volta**
- **P-M1 (parte fechada).** O arquivo é escrito e o servidor o lê junto com `monstros.txt`. Ficam de fora os grupos
  de posição fixa, que a tabela `mobgroups_fix` do dump dá (mapa, célula, composição por monstro,grau e nível, e tempo de
  reaparecimento). O formato acima não tem campo de célula nem de composição fixa; isso pede uma extensão do formato,
  com o servidor e com esta seção. Pendente como **P-G1**.
- **P-G2.** Número de grupos zero ou `-1`. A referência não cria grupo quando o número é zero (e também não quando é
  menor que um). O servidor, hoje, põe um grupo quando o número é menor que um. O importador escreve o número do dump
  como está, e a decisão fica com o servidor. Divergência do servidor, para uma volta dele.
- **P-G3.** Tamanho fixo. A referência sorteia o tamanho dos grupos que surgem nos mapas entre `minSize` e `maxSize`,
  e não usa `fixSize` nesse sorteio. Além disso, o tamanho do grupo só é tomado como dado quando fica entre 1 e 8; fora
  disso ela sorteia outro. O servidor usa `fixSize` sempre que ele é pelo menos um, até 12. Divergência do servidor,
  para uma volta dele.
- **P-G4.** Origem dos dados. A referência lê o número de grupos, o tamanho e a lista de candidatos dos scripts de
  dados de mapa, não da tabela `maps` do dump. Este importador usa a tabela do
  dump, que é o dado que o dono tem. Os dois podem diferir; confirmar com o dono do dado qual vale.
- **P-G6.** Grau do candidato. No dump real, a segunda parte de cada candidato (`monstro,grau`) é a posição do grau
  na lista do monstro em 19 560 dos 114 373 pares. Nos outros 94 813 o número não existe como grau: o monstro 287, por
  exemplo, tem graus 1 a 5 e os candidatos dele são 60, 65, 70, 75 e 80, que são os níveis dos graus. A referência
  também deixa esses pares de fora (o grau é a posição, a partir de 1), então a saída segue a referência. A
  consequência é grande: 3 124 mapas ficam sem nenhum candidato e não têm linha, de 9 360 mapas do dump. Confirmar com o
  dono do dado se a coluna guarda nível para esses monstros; se guardar, a conversão muda, e isso se resolve junto com
  P-G4.
- **P-G5.** Monstros extras. A referência acrescenta monstros ao grupo por sorteio, com chance por monstro, e esses
  monstros não estão no dump. Fica de fora.

**Resultado com o dump real (laboratório, fora do repositório).** Com o dump e as atualizações 05 a 09: 1594 mapas com
linha e 19 560 candidatos escritos. Monstros: 1349 monstros e 6825 graus, como em §6.13. Os 114 373 pares do campo
`monsters` dão 19 560 candidatos escritos e 94 813 deixados de fora (P-G6). A carga completa de monstros do servidor
(`monstros.txt` com `grupos-mapas.txt`) passa no teste de carga com a saída real.

## 6.15 Sabedoria do monstro e formas de resistência (volta 2 do imp4)

**P-M4 (fechada).** A regra é a da referência: quando o grau tem resistências em forma de sete valores, a sabedoria do
grau vale o sexto valor de resistência vezes três, e o valor que vinha da lista de características é trocado. O servidor
já a aplica no cálculo dos atributos do grau (`FightStats::of_monster_grade`, no crate do servidor), vinda da volta de
fichas de monstro. O importador continua escrevendo `c1..c5` e `r1..r7` como estão. O teste de
`crates/game-server/src/monsters.rs` (ficha com características e números, e ficha sem os dois campos) confirma o valor:
com o sexto valor igual a 6, a sabedoria dá 18, com ou sem característica.

**P-M2 (fica pendente).** Campos de captura, de chefe, de arquimonstro e o tipo do monstro não entram no formato de
`monstros.txt` (oito ou nove campos) e o servidor não os lê. Escrevê-los pede primeiro uma extensão do formato, com o
servidor, e esta seção. Sem uso no servidor, não há o que escrever.

**P-M5 (fica pendente).** A forma curta de resistência (uma, duas ou três entradas) não cabe no formato de sete valores
do servidor, e a referência dá a essas entradas um sentido próprio que o servidor ainda não modela. Os três graus
do dump que a usam continuam fora, como em §6.10, até o dono do dado confirmar o que eles são.

## 6.16 Grupos pelos scripts de mapa (volta 3 do imp4)

Esta seção fecha **P-G4**, **P-G6** e a parte de dados de **P-G1**; §6.14 fica como histórico. **P-G2** e **P-G3** são do
servidor e estão em `41-servidor-jogo.md`, §14b.

**Fonte (P-G4).** Os grupos saem dos scripts de mapa carregados pelo arquivo de inicialização (`--scripts`), e não da
tabela `maps` do dump. Cada mapa é um `MapDef(id, ...)` seguido de atribuições ao mesmo nome local, como
`map.mobGroupsCount = 3`. O que o script não atribui vale o padrão do jogo para o mapa: **3** grupos, tamanho mínimo
**1**, tamanho máximo **8**, nenhum candidato e nenhum grupo fixo. A tabela `maps` do dump continua no dump, mas o
importador não a lê para grupos. Ela ainda é necessária para numerar os graus, pelos monstros (§6.10).

**Regras que o importador segue** (o jogo faz assim):
- **Número de grupos** (`mobGroupsCount`). Zero ou menos não cria grupo aleatório. O importador escreve o número como
  está; o servidor decide (§11 de `41-servidor-jogo.md`).
- **Candidatos** (`allowedMobGrades`, pares `monstro, grau`). O grau é o número que o jogo dá ao grau do monstro, que é a
  posição do grau na lista do monstro, a partir de 1 (§6.10). Um par cujo grau não foi escrito em `monstros.txt` sai com
  aviso e os outros ficam. A lista do script vale para todo mapa de script, com os pares repetidos (cada entrada é
  uma chance do sorteio); um mapa de script sem a lista não tem candidato.
- **Tamanho** (`mobGroupsMinSize`, `mobGroupsMaxSize`). Vai como está. Os scripts não têm tamanho fixo para grupo
  aleatório: o campo `tamanhoFixo` sai `-1`.
- **Grupo fixo** (`staticGroups`). Cada item é uma célula e uma lista de `monstro, {graus}`. Cada monstro entra com um
  dos graus da sua lista, sorteado com a mesma chance para cada grau. Célula `-1` quer dizer casa livre sorteada
  na carga. Um monstro sem grau escrito em `monstros.txt` sai com aviso; um grupo sem monstro sai com aviso.

**Formato de saída.** A linha dos grupos aleatórios continua com seis campos. Foi acrescentado um sétimo campo, opcional,
para os grupos fixos (quem lê sem ele trata o mapa como antes):

`mapa:grupos:tamanhoMin:tamanhoFixo:tamanhoMax:monstro,grau|monstro,grau[:grupos fixos]`

- Grupos fixos: `celula@monstro,grau,grau|monstro,grau;celula@...`. Dentro de um grupo, cada monstro leva a lista de
  graus (os números de saída); os grupos são separados por `;`, e cada um começa pela célula.
- Mapa sem candidato e sem grupo fixo: sem linha, com aviso. Mapa com grupo fixo e sem candidato: linha com o sexto
  campo vazio.

**Erros** (impedem a escrita de `grupos-mapas.txt`): o arquivo de inicialização não se lê; um `MapDef` sem id
numérico; um id repetido; nenhum `MapDef` nos scripts; `mobGroupsCount`, `mobGroupsMinSize` ou `mobGroupsMaxSize` que
não é número inteiro; `allowedMobGrades` ou `staticGroups` que não é lista; um item de grupo fixo sem célula ou sem lista
de monstros; a tabela de monstros tem erro (sem ela não há numeração de graus).

**Leitura das pastas de scripts.** O carregamento de uma pasta (`loadPack`) passa também pelas subpastas, como o jogo.
Antes, só os arquivos do topo entravam, e os 9 066 mapas (todos em subpastas) não eram lidos. Experiência e coleta
saem iguais com a leitura nova (conferido com a saída anterior).

**Grau do candidato (P-G6).** O número que os scripts dão ao grau é a posição do grau na lista do monstro (a partir de
1), a mesma numeração do jogo (ele lê o grau com `get(grau)` sobre os graus numerados de 1 em diante). Os valores
de nível do dump (60, 65, 70...) não aparecem nos scripts. Por isso o problema de P-G6 deixa de existir para a saída:
a conversão feita a partir do dump é substituída pela leitura dos scripts. Resultado com os scripts reais: ver abaixo.

**Pendências desta volta**
- **P-G1 (parte aberta).** O formato lê e escreve o grupo fixo, mas o servidor ainda não o põe no mapa (fica na
  próxima volta do servidor). Fica de fora o tempo de reaparecimento de grupo fixo, que os scripts não trazem.
- **P-G5 (fica pendente).** Monstros extras do mapa não estão nos scripts de mapa; continuam fora.
- **Alinhamento (pendente, nova).** O jogo só sorteia, para grupo aleatório, monstro de alinhamento neutro, e um grupo
  sem nenhum candidato neutro fica vazio e não aparece. `monstros.txt` não traz o alinhamento; fica pendente até ele
  entrar no formato, com esta seção.
- **Grupo fixo no limite de grupos (pendente, nova).** Ao conferir o limite de grupos do mapa, o jogo soma os grupos
  fixos duas vezes. O servidor não modela isso ainda; fica para a volta de grupo fixo no servidor.

**Resultado com os scripts reais (laboratório, fora do repositório).** Scripts de mapa de 9 066 arquivos, com o dump
(e as atualizações 05 a 09) para os monstros: 4 750 linhas, 136 652 candidatos e 40 grupos fixos em 25 linhas (7 campos).
Ficam de fora 4 316 mapas sem candidato e sem grupo fixo (o script não os define). Entre as linhas: 15 mapas com
número de grupos zero (o servidor não põe grupo neles, §11 de `41-servidor-jogo.md`); nenhuma com número negativo; todos
os tamanhos ficam entre 1 e 8, e nenhum mínimo passa do máximo.

**Graus dos scripts (P-G6, resposta).** Os graus de `allowedMobGrades` são posições na lista do monstro, de 1 a 5, com 20
pares de grau 7. Não há nível (60, 65...) nesses pares. Saem 24 candidatos de fora, todos do monstro 2795: o dump dá a ele
um só grau, e os scripts pedem os graus 2 a 5. O jogo também deixa esses fora, porque a lista de candidatos descarta o
grau que não existe para o monstro. A saída com o dump antigo (1594 mapas, 19 560 candidatos) saía de outra lista, por
isso a diferença grande.

## 6.17 Ações das respostas de diálogo (volta 1 do dlg)

Estende a linha `R` do arquivo `dialogos` (lista acima, em "dialogos"), sem mudar as linhas que já existem. Continuam válidas `R<resposta>:P<pergunta>`,
`R<resposta>:F` e `R<resposta>:X`. A linha `R` tem `<resposta>:<ação>`; a ação é uma destas:

| Ação | Formato | Campos opcionais | Efeito |
|---|---|---|---|
| mostrar pergunta | `P<pergunta>` | não | mostra a pergunta |
| fechar | `F` | não | fecha |
| ação complexa | `X` | não | fecha (ainda não feita) |
| aprender ofício | `J<ofício>[,<sucesso>[,<falha>]]` | `sucesso` e `falha` são números de pergunta | §16 de `45-coleta.md` |
| itens | `G<item>,<quantidade>` | não | dá (acima de zero) ou tira (abaixo de zero) |
| kamas | `K<quantia>` | não | soma; negativo tira |
| teleporte | `T<mapa>,<célula>` | não | pendente: fecha como `X` |
| começar missão | `M<missão>` | não | começa na primeira etapa (`Im054;<missão>`) e fecha (spec 41 §26) |
| avançar missão | `A<missão>` | não | passa para a etapa seguinte quando os objetivos da atual estão feitos; fecha, sem `Im` (spec 41 §26) |
| alinhamento | `Y<lado>[,<trocar>]` | `trocar` é `1` para trocar de lado | o personagem neutro entra no lado `1`, `2` ou `3`; com `trocar` `1` também quem já tem lado; manda `ZC` e a ficha; fecha (spec 41 §28) |

Exemplos (números inventados): `R9201:J2` aprende o ofício 2 e fecha; `R9202:J14,9209,9210` aprende o 14 e mostra a
pergunta 9209, ou mostra 9210 se o nível não basta; `R9203:G9101,3` dá 3 do item 9101; `R9204:G9101,-2` tira 2;
`R9205:K-50` tira 50 kamas; `R9206:M1` começa a missão 1; `R9207:A1` avança a missão 1 para a etapa seguinte; `R9208:Y1` põe um personagem neutro no lado 1.

Regras de leitura:

- Um número de quantidade, de quantia ou de missão que não lê, ou uma quantidade igual a zero, recusa a linha com o número dela.
- Uma ação `J`, `G` ou `K` sem campos obrigatórios recusa a linha.
- Uma linha `R` com ação que não está na tabela acima é recusada com o número, como as outras linhas que não entende.
- O gerador deve escrever `X` para as respostas que fazem banco, loja ou outra ação não listada.
- Mapeamento do gerador (da ação de origem da resposta, com o primeiro campo antes de `;`): dar objeto `id,quantidade` vira `G<id>,<quantidade>`; kamas vira `K<quantia>`; aprender ofício vira `J<ofício>`; começar missão vira `M<missão>`; avançar etapa de missão (`missão;etapa`) vira `A<missão>`. Quantidade ou quantia zero, ou que não lê, e qualquer outro tipo (teleporte, masmorra, loja, banco...) ficam `X`. Quando a resposta tem mais de uma ação de origem, o gerador junta as que entende com `+`, na ordem da origem, com a pergunta (`P`) por último. Pacote real: 363 respostas `X` antes, 301 depois.
- **Várias ações numa resposta.** `R<resposta>:<ação>+<ação>...`: cada parte é uma das ações da tabela e uma parte vazia ou que não lê recusa a linha. O servidor roda `G`, `K`, `J` (sem pergunta de sucesso ou de falha), `M` e `A` na ordem, com os avisos de cada uma indo antes da resposta; a última parte decide como o diálogo segue (`P` mostra a pergunta, as outras fecham como sempre). Exemplo (números inventados): `R9210:M1+P9211` começa a missão 1 e mostra a pergunta 9211. Partes que não são `G`, `K`, `J`, `M` ou `A` fora da última posição são ignoradas. Do que o gerador não entende (teleporte, masmorra...), sai só o que sobra; se nada sobra, vale `X`.
- **Pergunta alcançada só pelo `ifFalse`.** O gerador segue o `ifFalse` das perguntas com condição e escreve a linha `Q` delas (as de 3653, 3654, 3660 a 3664 e 3707 a 3709 do pacote real faltavam por isso). A linha `Q` leva `:<ifFalse>:<condição>` quando a pergunta tem condição e `ifFalse`. A condição sai já normalizada para a forma que o servidor lê: `=` vira `==`, `!` vira `!=`, `~` vira `==`, `&` vira `&&` e `|` vira `||` (o que já tem dois caracteres fica); `QE!182` sai `QE!=182` e `QEt=745` sai `QEt==745`. O servidor lê `==`, `!=`, `&&` e `||` (e ainda `&`, `|`) e `QEt==<etapa>` vale quando o personagem está nessa etapa de uma missão em andamento (`QEt!=` nunca vale). Tipo de condição que o servidor não conhece (`NPC`, `Ce`) fica como está e a condição não vale. Pacote real: 1 035 linhas `Q`, 885 `R`, 296 `X`; 41 linhas `Q` com condição, 3 delas com tipo desconhecido.

## 6.18 Alinhamento do monstro (volta 1 do grp2)

Fonte: a coluna `align` da tabela `monsters` do dump, que é do monstro. O importador escreve o mesmo valor em cada um dos
graus do monstro. Pelo jogo, `-1` é o alinhamento neutro; os outros valores (`1`, `2`, `3`, e o que
mais o dump trouxer) saem como estão, sem interpretação. Valor que não é número inteiro faz o
monstro sair com erro, como já acontece com a IA ou com as cores (§6.10).

**Formato de `monstros.txt`.** Entra um décimo campo, opcional, depois da IA:

`monstro:grau:figura:tamanho:cor1:cor2:cor3:nível:ia:alinhamento`

- Linha com oito campos (sem IA) ou nove (com IA, sem alinhamento) continua sendo lida. O alinhamento que falta é `-1`
  (neutro), que é o valor que o jogo usa para os monstros de grupo aleatório.
- O importador escreve sempre os dez campos.

**Regra do jogo para grupo aleatório (o servidor segue).**
- O sorteio de um grupo aleatório tira só entre os candidatos de alinhamento neutro (`-1`), com a mesma chance para cada
  um deles.
- Um mapa sem nenhum candidato neutro não recebe grupo aleatório: o jogo não cria grupo vazio, e o mapa fica como um
  mapa sem candidato (sem grupo aleatório; os grupos fixos, quando houver, não dependem disso).
- O alinhamento não muda o tamanho do grupo nem a conta de grupos do mapa. Só filtra quem pode ser sorteado.

**Grupo fixo.** O jogo não filtra os monstros de grupo fixo por alinhamento: cada monstro sai da própria lista de graus.
O alinhamento vale só para o sorteio aleatório.

**Pendências desta volta**
- **P-A1 (feito em 18/12).** Depois dos grupos neutros o servidor cria um grupo de guarda bontariano e um brakmariano, dos candidatos de alinhamento 1 e 2 do mapa, cada um só abaixo do limite de grupos (o fixo conta dobrado); ids depois dos fixos (`monsters::guard_alignments`). Como o neutro enche o limite, a guarda só aparece em mapa sem candidato neutro. Texto antigo:  O jogo também cria grupos de guarda bontariano e brakmariano (um grupo de cada, tirado dos
  candidatos de alinhamento 1 e 2 do mapa), além dos grupos neutros. O servidor ainda não cria esses grupos: o formato
  não diz quais mapas têm guarda, e a guarda também passa pelo limite de grupos do mapa, que só fica
  completo com o grupo fixo (§6.19). Fica para depois.
- **P-A2 (pendente).** O jogo troca o alinhamento do grupo pelo do monstro sorteado (no sorteio aleatório, o neutro
  sempre é o do grupo, então não há efeito hoje). Sem efeito enquanto só o neutro é sorteado.
- **P-A3 (pendente).** Valor de alinhamento fora do conjunto que o jogo conhece (por exemplo `0`) não tem regra
  registrada aqui. Ele é guardado e não sorteia em grupo aleatório, porque só `-1` sorteia.

## 6.19 Grupos fixos no mapa e tempo de volta (volta 2 do grp2)

Esta seção fecha **P-G1** (a parte de dados e a de formato). A colocação no mapa está em `41-servidor-jogo.md` §17.

**Fonte do tempo.** Um grupo fixo volta depois de vencido, em outra composição, quando passa o seu tempo de reaparecimento.
O tempo vem da tabela `mobgroups_fix` do dump, coluna `Timer` (em milissegundos), pelo par (mapa, célula). Os scripts de
mapa não trazem tempo. Quando o dump não tem linha para o par, o importador usa **30 000 ms**, que é o valor padrão da
coluna `Timer` no esquema do jogo. Essa é a única fonte de tempo padrão que o jogo traz; ver P-G1c.
- Tabela `mobgroups_fix` ausente no dump: aviso, e todo grupo fixo sai com 30 000 ms.
- Coluna `mapid`, `cellid` ou `Timer` ausente, valor que não é número inteiro, ou `Timer` negativo: erro, e
  `grupos-mapas.txt` não é escrito. A chave é (mapa, célula); a tabela tem a chave primária dela, então não há par repetido.

**Formato.** O sétimo campo de `grupos-mapas.txt` ganha o tempo em cada item, depois da lista de monstros:

`mapa:grupos:tamanhoMin:tamanhoFixo:tamanhoMax:monstro,grau|monstro,grau:celula@monstro,grau,grau|monstro,grau!tempo;celula@...`

- `!tempo` é o tempo do grupo em milissegundos, sempre escrito pelo importador.
- Linha antiga, sem `!tempo`, continua lida: o servidor usa 30 000 ms.
- Célula `-1` continua querendo dizer casa livre sorteada na colocação. Para ela não há linha em `mobgroups_fix` (o par
  não existe), então sai com o padrão.
- As regras de candidato, de grau e de monstro sem grau (§6.16) não mudam.

**Regras que o servidor segue.**
- **Limite de grupos.** O jogo soma os grupos fixos duas vezes ao conferir o limite do mapa: uma vez na lista de grupos
  e outra na lista de grupos fixos. Com `F` grupos fixos colocados e `N` o número de grupos do mapa: se `2F` é pelo menos
  `N`, o mapa não recebe grupo aleatório; senão, recebe `N` grupos aleatórios (até 50, como antes), sem conferir o limite de
  novo. O total do mapa é o número de aleatórios mais `F`.
- **Ordem.** O jogo põe os grupos fixos no carregamento, antes dos aleatórios. O servidor os sorteia primeiro, com as
  células dadas ou sorteadas, e os aleatórios usam as casas que sobram.
- **Grau de cada monstro.** Cada monstro sai com um dos graus da sua lista, cada um com a mesma chance.
- **Orientação.** O grupo fixo recebe orientação ímpar (1, 3, 5 ou 7), sorteada; o mapa 11095 usa 3, como no jogo.
- **Volta.** Vencido um grupo fixo, ele volta depois do tempo em outra composição (os graus são sorteados de novo), como o
  jogo faz ao respawnar. Um grupo que não ficou com monstro não é colocado e não conta no limite.

**Pendências desta volta**
- **P-G1 (fechada).** Dados (tempo do dump, padrão de 30 000 ms) e formato (`!tempo`) estão aqui; a colocação e o limite
  estão em `41-servidor-jogo.md` §17.
- **P-G1b (pendente).** No jogo, o tempo de um grupo fixo de célula sorteada (`-1`) é procurado pela célula sorteada, que
  não tem linha em `mobgroups_fix`. Pelo que o código do jogo faz, esse grupo não volta nunca. Aqui ele volta com o padrão
  de 30 000 ms, porque o dono pediu o padrão do jogo quando o dado não traz o tempo. Confirmar com o dono.
- **P-G1c (pendente).** O mesmo vale para um grupo de célula dada sem linha em `mobgroups_fix` (o caso dos scripts que não
  têm par no dump): o jogo não acha tempo e não traz o grupo de volta. Aqui ele volta com 30 000 ms. Confirmar com o dono
  se o padrão vale, ou se o grupo deve ficar vencido.
- **P-G7 (pendente, do servidor).** A orientação dos grupos aleatórios hoje sorteia de 0 a 7; o jogo dá só ímpar. Os
  grupos fixos já seguem o jogo; os aleatórios ficam para volta própria, para não mudar a saída de hoje sem teste.
- **Casas distintas (regra do servidor, §4i).** O servidor não deixa dois grupos na mesma casa. O jogo não confere isso
  na colocação; fica como regra nossa até o dono decidir.
- **Alinhamento e guardas (P-A1, §6.18).** Os grupos de guarda bontariano e brakmariano continuam fora.

## 6.20 Grupos fixos com casa real (`grupos-fixos.txt`, volta T081)

A tabela `mobgroups_fix` do dump traz os grupos fixos das salas de masmorra (por exemplo 10360 a 10363, spec 50 §3), com a
casa, a composição e o tempo de volta; o servidor de referência não lê essa tabela. O que ele põe nos mapas é o
`staticGroups` dos scripts de mapa e das masmorras (T165): o gerador das tabelas do servidor (`gerar_tabelas_servidor.py`,
fora do repositório) soma esses grupos aos da tabela, e o do script vale mais que o da tabela na mesma (mapa, casa), com os
graus escritos no script (o tempo de volta é o da tabela, ou 30000 se a casa não estava nela). O gerador também dá os
candidatos de `allowedMobGrades` ao mapa que a coluna de monstros do dump deixou sem nenhum (71 mapas). O arquivo é à parte,
**opcional**: sem ele o servidor se comporta como antes.

**Formato.** Uma linha por (mapa, casa), só números: `mapa:casa:monstro,grau,grau|monstro,grau:tempo`.
- `casa` é a casa real do grupo (nunca `-1`); `tempo` é o tempo de volta em milissegundos (coluna `Timer` do dump).
- A coluna de composição do dump é `monstro,nivelMin,nivelMax` por monstro. O gerador troca cada monstro pelos graus dele
  cujo nível (`monstros.txt`) cai na faixa. Monstro sem grau na faixa fica de fora; grupo sem monstro, também.
- Todo `monstro,grau` precisa ter linha em `monstros.txt` (mesma verificação do §6.19).
- Resultado com o dump atual: 386 grupos. Salas 10360 a 10363 (a 10364 é o tesouro e não tem grupo):

```
10360:238:978,1|982,1,2,3|975,1,2|974,1,2,3:30000
10361:256:981,1,2|998,1,2,3|979,1,2|971,1|970,1|980,1:30000
10362:373:983,1|977,2,3|976,1,2|984,1,2,3|972,3,4:30000
10363:213:971,1,2|996,1|1001,1,2,3,4,5|983,1|978,1|981,1|980,1,2:30000
```

**O servidor** (`Table::with_fixed_groups`) lê as linhas depois de `grupos-mapas.txt` e põe cada grupo entre os grupos
fixos do mapa, na casa dada e com o tempo dado. Mapa sem linha em `grupos-mapas.txt` ganha uma só com os grupos fixos
(zero grupos aleatórios, sem candidatos). Grupo já existente na mesma casa do mesmo mapa é trocado pelo do arquivo. Linha
que não lê é recusada com o número dela (`grupos-fixos line N`). A volta segue §6.19 e `41-servidor-jogo.md` §21.

## 6.21 Custos de capital por classe (`custos-capital.txt`, volta T089)

Cada classe tem, para cada atributo base, faixas do valor base atual do atributo; cada faixa diz quantos pontos de
capital um gasto custa e quantos pontos de atributo ele dá. O gerador das tabelas do servidor
(`gerar_custos_capital.py`, fora do repositório) lê a tabela de classes do cliente (campos `b10` a `b15`) e escreve este
arquivo **opcional**, na pasta das tabelas de monstros (`--monsters`). Sem ele só a vitalidade sobe, como antes.

**Formato.** Uma linha por classe e atributo: `classe:atributo:limiar,custo,ganho;limiar,custo,ganho`.
- `atributo` é o número do `AB`: 10 força, 11 vitalidade, 12 sabedoria, 13 sorte, 14 agilidade, 15 inteligência.
- `limiar` é o valor base a partir do qual a faixa vale (a primeira começa em 0, os limiares sobem); `custo` e `ganho`
  são inteiros maiores que zero. O cliente escreve só `[limiar, custo]` quando o ganho é 1.
- Linha com outra forma, classe e atributo repetidos ou limiares que não sobem: o arquivo é recusado com o número da linha.

Exemplo, inteligência da classe 8 (custo 1 até 19 pontos, 2 de 20 a 39, 3 de 40 a 59, 4 de 60 a 79, 5 de 80 em diante):

```
8:15:0,1,1;20,2,1;40,3,1;60,4,1;80,5,1
```

A única faixa com ganho maior que 1 é a vitalidade da classe 11 (`11:11:0,1,2`: um ponto de capital dá dois de vitalidade).

**O servidor** (`BoostCosts`) trata `AB<atributo>` de força, sabedoria, sorte, agilidade e inteligência: acha a faixa do
valor base atual do atributo (a última com limiar menor ou igual a ele), recusa sem resposta se o capital for menor que o
custo (ou se a classe e o atributo não tiverem linha, ou em luta), e senão gasta o custo, soma o ganho ao valor base e
responde a ficha (`As`) com a parte base do atributo. O valor base é guardado no registro do personagem no banco (versão
6 do registro: seis números na ordem dos grupos da ficha `As`, com a vitalidade comprada na casa 1; um registro antigo carrega com
zeros); a linha de texto do personagem não o guarda. A vitalidade segue a regra de sempre (um ponto por um, fora a classe 11)
e não lê o arquivo. Os pontos de característica e de magia **ainda não gastos** são guardados no registro (versão 7: dois números a mais, `capital` e `spell_points`; um registro mais antigo carrega com zeros), de modo que sair do jogo com pontos sobrando não os perde (T229). No começo da luta, o valor base de força, sabedoria, sorte, agilidade e inteligência soma-se ao que os
objetos vestidos dão (`FightStats` do herói), então a inteligência comprada aumenta o dano de fogo pela fórmula de sempre.

## 10. Receitas de ofício (volta craft)

A criação de objetos (spec 45, §18) lê as receitas de um arquivo de texto. O importador o escreve a partir das tabelas
do jogo; o servidor o lê. Nenhum dado real entra no repositório: a amostra é sintética.

### 10.1 Arquivo `receitas.txt`

- Fica na mesma pasta dos textos de coleta (`--gather`, §8). Sem o arquivo, a oficina não cria nada, e o servidor
  sobe mesmo assim.
- Uma linha por (ofício, habilidade, objeto criado):
  `ofício:habilidade:objeto:modelo*quantidade;modelo*quantidade`
- Campos separados por `:`; ingredientes separados por `;`, com `*` entre modelo e quantidade. Sem comentário, sem
  espaço, sem linha em branco no meio.
- A ordem das linhas vale: a criação usa a primeira receita da habilidade que bate com os ingredientes (spec 45, §18.2).
  O importador grava na ordem da lista do ofício e, dentro dela, na ordem da habilidade.
- Um modelo aparece uma vez por receita. Quantidade 1 ou mais.
- Erro de forma (campo a menos, número que não é número, quantidade zero, modelo repetido na mesma receita): o servidor
  recusa o arquivo inteiro e sai com erro, como a coleta.

Amostra (sintética, sem dado real):

```
2:101:9001:9101*1;9102*2
2:101:9003:9101*3
```

### 10.2 Entrada do importador

- Comando: `--only recipes` com um `--dump` (sem `--scripts`). A tabela `jobs_data` (colunas `id` e `crafts`) e a
  tabela `crafts` (colunas `id` e `craft`) precisam estar no dump. Sem alguma das duas: erro, nada é escrito.
- A coluna `crafts` de `jobs_data` tem os segmentos `habilidade;objeto,objeto,...` separados por `|`. Dá a lista de
  objetos de cada habilidade, na ordem.
- A coluna `craft` de `crafts` tem `modelo*quantidade` separados por `;`, por objeto criado.
- **Bancadas** (`bancadas-oficios.txt`, escrito por `--only gathering` junto com a coleta): uma linha por gráfico de
  objeto de oficina, `gráfico:objeto:perícia,perícia,...`, lida dos objetos de ferramenta de ofício e da tabela de
  gráficos. O servidor, havendo o arquivo, só abre a oficina se o gráfico da célula oferece a perícia; sem o arquivo,
  qualquer célula interativa serve.

### 10.3 Regras de leitura

- Segmento de habilidade ilegível: aviso, e o segmento é pulado. A mesma regra vale para um número ilegível dentro da
  lista.
- Objeto da lista sem receita em `crafts`: aviso, e a linha não é escrita (o jogo também não cria esse objeto).
- Receita ilegível, com quantidade zero ou com modelo repetido: aviso, e a receita não é escrita. O jogo não cria por
  ela, porque a conta de ingredientes nunca bate.
- Saída: `receitas.txt` na pasta de `--out`, com o resumo (número de receitas e de avisos) no relatório.

### 10.4 Pendências

- **P-R1.** A lista de objetos das oficinas (a parte antes do `;` da coluna `skills` de `jobs_data`) não sai ainda:
  a ligação entre a célula do mapa e o objeto interativo não está nas tabelas (spec 45, §18.9, P9).
- **P-R2.** Um objeto que aparece em duas habilidades (ou em dois ofícios) gera uma linha por par, na ordem da lista.
  A ordem entre elas não foi confirmada no jogo.
- **P-R3.** Ofícios de magia (forgemagia e afins) têm outro caminho; as linhas deles saem no arquivo, mas o servidor
  não as usa ainda (spec 45, §18.9, P12).

## 11. Tabela de zaaps (volta zp)

A lista de zaaps (spec 41, §24) precisa de um lugar por mapa com zaap: a célula do zaap e as coordenadas e a superárea
do mapa, para calcular o custo e para filtrar a lista. O importador os tira dos scripts de mapa e das tabelas de
setor do dump de login; o servidor lê o arquivo. Nenhum dado real entra no repositório: a amostra é sintética.

### 11.1 Arquivo `zaaps.txt`

- Fica na pasta de `--out`, como os outros textos. Sem o arquivo, o servidor sobe e nenhum mapa tem zaap.
- Uma linha por mapa com zaap, em ordem crescente de mapa:
  `mapa:célula:x:y:superárea`
- Campos separados por `:`, todos inteiros, sem espaço e sem linha em branco no meio. `x` e `y` podem ser negativos.
- Um mapa aparece uma vez. Célula negativa não é zaap: o mapa não entra no arquivo.
- Erro de forma (campo a menos, número que não é número, mapa repetido): o servidor recusa o arquivo inteiro e sai com
  erro, como as receitas.

Amostra (sintética, sem dado real):

```
1001:282:-3:5:2
1100:330:4:-2:2
```

### 11.2 Entrada do importador

- Comando: `--only zaaps` com `--scripts` (a pasta de dados de mapa, com o arquivo de entrada) e `--dump` do login.
  Sem `--only`, o importador escolhe `zaaps` quando as duas entradas são dadas.
- Do dump de login vêm as tabelas `world_base_sub_areas` (colunas `id` e `area`) e `world_base_areas` (colunas `id` e
  `superarea`). Sem alguma delas: erro, nada é escrito.
- Dos scripts de mapa vêm as chamadas de criação de mapa (`MapDef`): o primeiro argumento é o mapa, o 7º e o 8º são
  `x` e `y`, o 9º é o setor do mapa. A célula de zaap é o campo `zaapCell` que o script põe no mapa. Um mapa sem esse
  campo não tem zaap.
- A superárea do mapa é a do setor: setor → área (`world_base_sub_areas.area`) → superárea (`world_base_areas`).

### 11.3 Regras de leitura

- Mapa sem setor ou com setor sem área no dump: aviso, e o mapa é pulado (o servidor não sabe em que superárea ele
  está, então não o lista).
- Célula ou coordenada que não é número inteiro: aviso, e o mapa é pulado.
- Mapa que aparece em duas chamadas de criação: erro, e nada é escrito para zaaps.
- Nenhuma chamada de criação de mapa nos scripts: erro, como os grupos. Chamadas sem zaap: arquivo vazio, com o
  resumo "0 zaaps".
- Saída: `zaaps.txt` na pasta de `--out`, com o resumo (número de zaaps e de avisos) no relatório.

### 11.4 Leitura pelo servidor

- O servidor lê `zaaps.txt` da pasta dos textos de coleta (`--gather`, como as receitas). Sem a pasta ou sem o arquivo,
  a tabela fica vazia. Linha com erro de forma: o servidor sai com erro, como as receitas.
- Para cada mapa, o servidor guarda a célula, as coordenadas e a superárea. O mapa de destino de uma viagem e o mapa
  em que o personagem está precisam estar na tabela para a lista e o custo existirem.

### 11.5 Pendências

- **P-Z-T1.** A célula da tabela vem do script de mapa (campo `zaapCell`), que é o que o jogo usa para o destino da
  viagem. O objeto interativo de zaap do mapa não entra na conta; se a célula do objeto e a do script diferirem em
  algum mapa, a diferença fica para conferir.
- **P-Z-T2.** Zaapis (objeto pequeno com alinhamento, tabela `zaapi`) não entram em `zaaps.txt`: vão para `zaapi.txt`,
  `mapa:alinhamento`, gravado pelo mesmo passo `zaaps` do importador (spec 41, §24, "Zaapi").

## 27. Roteiros de NPC (volta T058)

Arquivo opcional `roteiros-npc.txt`, lido por `scripts::Scripts::parse` (`crates/game-server/src/scripts.rs`) via `--scripts FILE` (nos binários `game-server` e `server`). Arquivo ausente: sem roteiros. Linha com erro de forma: o servidor sai com erro e o número da linha. Linhas vazias e linhas iniciadas por `#` são ignoradas. Semântica na spec 41 §4h2.

Uma linha por regra, quatro campos separados por `|`, só números e as palavras abaixo. As regras do mesmo NPC valem na ordem do arquivo.

```
<npc>|<estado>|<resposta>|<passos>
```

| Campo | Valores |
|---|---|
| `npc` | modelo do NPC (o nome numérico do NPC, como em `N<modelo>` de `dialogos`) |
| `estado` | `-` (qualquer), `avail:<missão>`, `open:<missão>`, `done:<missão>`, `todo:<missão>:<objetivo>`, `has:<missão>:<objetivo>`, `step:<missão>:<etapa>`, `breed:<classe>`, `item:<modelo>` (a bolsa tem ao menos um), `friends:<n>` (a conta do personagem tem ao menos `n` amigos, spec 23 §4); várias condições juntas por `+` (todas valem) e `!` na frente de uma nega (`open:181+has:181:1811+!has:181:1812`) |
| `resposta` | `-` (qualquer), `0` (conversa recém-aberta) ou o número da resposta clicada |
| `passos` | lista separada por `;` de `ask:<pergunta>[:<resp>,<resp>...]`, `quest:<missão>`, `bring:<missão>`, `end`, `obj:<missão>:<objetivo>`, `take:<modelo>:<quantidade>`, `xp:<pontos>`, `tp:<mapa>:<célula>`, `give:<modelo>:<quantidade>`, `compass:<x>:<y>`, `fight:<monstro>:<grau>[,<monstro>:<grau>...]`, `ask:<pergunta>:<resp>,...:name`, `ask:<pergunta>:<resp>=<modelo>,...:held` (mostra só as respostas cujo modelo de item a bolsa tem, na ordem dada: o quadro de procurados do 606, volta T164), `end`, e no máximo um `else` (só depois de um `bring` ou `take`), cujos passos seguintes rodam se ele falhar |

Os números de objetivo e de etapa são os do catálogo de missões do servidor (`quests::incarnam`), que usa números próprios em vários casos; o gerador traduz os do jogo de referência por uma tabela. Exemplo com os estados e passos novos (volta T061): `848|open:180+todo:180:1803|0|obj:180:1803;ask:3683` completa o objetivo e mostra a fala de agradecimento; `858|open:181+has:181:1811+!has:181:1812|0|take:8528:1;obj:181:1812;ask:3659;else;ask:3659` tira o item, completa e fala, ou só fala se faltar; `868|open:183|3250|xp:5;obj:183:1831;end` dá experiência, completa e encerra; `872|-|3286|tp:10302:296` encerra e leva ao mapa.

Primitivas da volta T062: `857|open:181+has:181:1811+!item:8528|0|give:8528:1;compass:1:1;ask:3653` põe o item na bolsa (só quando ela ainda não o tem, pelo estado `!item`), aponta a bússola do cliente para as coordenadas do mundo (`IC<x>|<y>`) e fala; `880|-|3333|fight:1002:2` encerra o diálogo e começa a luta contra um monstro do grau dado (`524|avail:43|1878|quest:43;fight:469:2,469:3,469:4`: uma lista separada por vírgulas põe um inimigo de cada modelo e grau, T151, missão 43 no mapa 7423); `875|-|0|ask:3766:3397,7659:name` mostra a pergunta com o nome do personagem como parâmetro (`DQ3766;<nome>|3397;7659`; `ask:<pergunta>::name` é a forma sem respostas). A bússola leva coordenadas porque o servidor não tem posição de mapa; o gerador as lê do idioma `maps`.

Exemplo (NPC 870, missão 185):

```
870|avail:185|0|ask:3718:3258,3257
870|avail:185|3257|end
870|avail:185|3258|quest:185;end
870|open:185|-|bring:185;ask:3719:3259;else;ask:3720
870|-|3259|end
870|done:185|-|ask:3721
```

## 28. Tabela de missões (volta T070)

Arquivo opcional `missoes.txt`, lido por `quests::parse_table` (`crates/game-server/src/quests.rs`) via `--quests FILE` no `game-server`. Arquivo ausente: só o catálogo escrito à mão (`quests::incarnam`). Quando uma missão está nos dois, vale a do catálogo à mão (`QuestTable::merge_missing`). Linha com erro de forma: o servidor sai com erro e o número da linha. Linhas vazias e iniciadas por `#` são ignoradas. Só números e palavras nossas; nenhum texto.

Três tipos de linha, em ordem: uma `Q` abre a missão, cada `S` abaixo dela é uma etapa (na ordem do arquivo, vizinhas entre si) e cada `O` abaixo da `S` é um objetivo dessa etapa.

```
Q<missão>:<npc>:<condição>
S<etapa>:<xp>:<kamas>:<modelo/qtd,...>:<pergunta>
O<objetivo>:talk:<npc>
O<objetivo>:bring:<npc>:<modelo>:<qtd>
O<objetivo>:defeat:<monstro>:<qtd>
O<objetivo>:discover[:<x>:<y>]
O<objetivo>:escort:<x>:<y>
O<objetivo>:later:<tipo>
```

`npc` é o NPC de início (0 = nenhum) e `condição` o texto de condição da tabela de origem, guardado como veio (pode ter `:`, por isso é o último campo). O início pela tabela `missoes-inicio.txt` lê essa condição (secção 28.1); a resposta de diálogo `M` não a lê. `pergunta` é a pergunta de diálogo da ação `1|<pergunta>` da etapa, vazia se não há. `talk` (tipo 1), `bring` (tipo 3) e `defeat` (tipo 6, sozinho) são os tipos que o servidor cumpre. `discover` (tipo 4) não traz número de mapa na tabela, só as coordenadas do mundo quando o objetivo as tem. Com coordenadas, o servidor lê `DiscoverAt { x, y }`: o objetivo se cumpre ao chegar, por troca de mapa, a qualquer mapa nessas coordenadas, e, quando se sabe a superárea dos dois mapas, na mesma superárea do mapa de onde o personagem veio (1,5 existe em Incarnam e em Amakna). As posições dos mapas (x, y, superárea) vêm do idioma `maps` (`maps_pt.json`) via `--map-positions FILE` (`quests::load_positions`); sem o arquivo, nenhum `DiscoverAt` se cumpre. `discover` sem campos continua `later`. `later` guarda o tipo da origem e não é cumprido ainda. O tipo 9 (voltar a falar com um NPC) traz o NPC na mesma coluna do tipo 1 (objetivo 784: NPC 878), então o gerador o escreve como `talk:<npc>` e o servidor o cumpre ao falar com esse NPC, como qualquer `talk` (a missão 190 abre e fecha). Só um tipo 9 sem NPC sairia `later:9`; na tabela atual nenhum. Missão sem etapa conhecida não é escrita.

Exemplo (missão 173):

```
Q173:0:
S332:120:150::
O720:bring:846:384:3
S346:25:0::
O750:discover:5:1
```

O gerador é `ferramentas/servidor/gerar_missoes.py` (sala suja). Diferenças já vistas contra o catálogo à mão: ele usa o número da missão como número da etapa e números de objetivo próprios, e põe `Discover(10307)` onde o arquivo tem `discover` sem mapa.

### 28.1. Missões sem início (`missoes-inicio.txt`)

Regra deste porte, decisão do autor em 20/12/2026. Não é regra da referência. O gerador `ferramentas/servidor/gerar_inicio_missoes.py` (sala suja, linhas 1–10 e 23–57) lista as missões que o diálogo (`M`), o roteiro (`quest:`) e os documentos (`missao:`) não começam; o comentário do arquivo diz que o servidor de referência não as inicia. O porte as inicia.

Arquivo irmão de `missoes.txt`, lido por `QuestOpenings::load`. Ausente: nada começa por esta regra. Linha vazia ou `#` é ignorada. Formato: `<missão>:npc:<modelo>` ou `<missão>:auto`. Missão repetida ou linha que não lê: o servidor recusa o arquivo com o número da linha. A ordem do arquivo é a ordem da escolha.

- `npc`: abrir o diálogo desse modelo começa no máximo uma missão da tabela, a primeira na ordem do arquivo que ainda não começou, não está feita, e cuja condição da linha `Q` vale. Um modelo que já dá missão pelo diálogo não começa nenhuma desta tabela: resposta alcançável com ação `M<missão>` em `dialogos.txt`, ou passo `quest:` em `roteiros-npc.txt` desse NPC. Esses NPCs ficam exatamente como já estavam. A conversa que começa a missão `npc` não cumpre objetivo nenhum dela; falar de novo, depois, é que cumpre um objetivo de falar com esse NPC.
- `auto`: a missão começa quando o jogador faz algo que conta para um objetivo da primeira etapa (matar, chegar a um mapa, duelo, resposta), e essa mesma ação conta. Começar não termina a missão na mesma ação, salvo se a etapa tem só esse objetivo. Várias `auto` que a mesma ação cumpre começam todas, na ordem do arquivo. Numa conversa, `npc` e `auto` disputam o mesmo único lugar. Um objetivo genérico que o catálogo cumpre ao abrir qualquer diálogo (missões 6, 63, 78, 222, 401 e 492) não começa a missão: a primeira conversa começaria as seis e a 63 pagaria 3000 de experiência na hora. Chegar a qualquer mapa também não começa a missão.
- A condição da linha `Q` é lida só neste início. Vazia permite. Um texto que o leitor de condições não lê não permite. A resposta `M` do diálogo não lê essa condição. O nível mínimo da missão também vale.

## 29. Documentos e placas (volta T171)

`documentos.txt`, na pasta das tabelas do servidor, gerado por `ferramentas/servidor/gerar_tabelas_servidor.py` dos scripts de mapa (`onObjectUseOpenDocument`) e de `Wanted.lua` (`startFromDocHref`). Uma linha por fato, `#` é comentário:

- `placa:<mapa>:<casa>:<documento>:<data>`: o objeto da casa abre o documento (14 placas: 13 no 7460, 1 no 7411).
- `missao:<missão>:<documento>`: o link do documento pode começar a missão (11 missões do quadro do 606).

O servidor lê com `Documents::parse` (`crates/game-server/src/documents.rs`); linha malformada ou casa repetida recusa o arquivo. Sem o arquivo não há placa.

## 30. As doze tabelas que faltavam (volta T264)

O importador (`retro-importer --only catalogs`, `crates/importer/src/catalogs.rs`) lê doze tabelas do dump e grava um arquivo por tabela. Uma tabela ausente ou sem a coluna esperada não é gravada; as outras seguem. Uma linha que não lê fica de fora, com aviso. Colunas de nome não são gravadas. O servidor (`catalogs::Catalog::load`, pasta `--gather`) lê cada arquivo: arquivo ausente vale vazio, linha ruim recusa o arquivo. Id repetido recusa o arquivo onde o id é único (desafios, morfos, esquemas, tutorial, anúncios). Nada disto muda a luta, o mapa ou o objeto: os arquivos só ficam carregados.

`mercados.txt` continua o arquivo de seis campos que `Markets` já lia (`mapa:categorias:taxa:nível:anúncios:horas`). O importador grava o mesmo formato e fica com a primeira linha de um mapa. Os anúncios vivos continuam no registro; `anuncios-mercado.txt` é só a semente.

| Arquivo | Campos |
|---|---|
| `bandidos.txt` | mobs:mapas:tempo (listas com vírgula; tempo em milissegundos) |
| `desafios.txt` | id:xp:drop:por monstro:condições (a luta sorteia desta tabela; o motor não guarda tabela própria) |
| `acoes-fim-luta.txt` | mapa:tipo:ação:args:cond (args e cond sem `:`; o mesmo mapa pode repetir) |
| `monstros-extras.txt` | monstro:superáreas:subáreas:chance (área vazia vale; chance `-1` fica) |
| `morfos.txt` | id:gfx:feitiços:args (`0` não tem lista; senão texto `@` e números; gfx pode ser `-1`) |
| `grupos-heroicos.txt` | id:mapa:casa:grupo:objetos:estrelas (grupo é `monstro,nível,nível` separado por `;`) |
| `grupos-heroicos-fixos.txt` | mapa:casa:grupo:objetos (a origem não tem estrelas) |
| `acoes-objeto.txt` | modelo:tipo:args (várias linhas do mesmo modelo; args pode ter `:`) |
| `esquemas-luta.txt` | id:casas (times com `|`; cada casa são dois símbolos do caminho) |
| `tutorial.txt` | id:início:prêmio1:prêmio2:prêmio3:prêmio4:fim |
| `anuncios-mercado.txt` | id:mapa:dono:preço:quantidade:item:data (a data é o último campo e pode ter `:`) |

Amostra sintética de `monstros-extras.txt`: `253::4,5:-1`.

Como o jogo aplica cada uma está em §32. Ainda de fora: gerador de saídas (P6). A fila `.auction` não é uma destas doze. A checagem de contagem contra o dump saiu na T302 (§34).

## 31. Posição e subárea dos mapas (volta T283)

`retro-importer --only catalogs` também grava `mapas-posicao.txt`, uma linha `mapa:x:y:subárea` por mapa, lida da coluna `mappos`
(`x,y,subárea`) da tabela `maps` do dump (a primeira linha de cada mapa vale; posição que não lê fica de fora, com aviso;
subárea 0 quer dizer sem subárea). O servidor lê o arquivo na pasta `--gather` (`collectors::load_map_positions`): arquivo
ausente vale vazio, linha ruim recusa o arquivo. Serve ao limite de um coletor por subárea da guilda (spec 53 §6.5), às
coordenadas dos avisos do coletor e da lista de casas e ao `LISTMAP` (spec 51). Comando para regenerar no pacote:
`retro-importer --only catalogs --dump 04-game.sql --dump 05-update_game_16.04.23.sql ... --out ~/DofusDados/servidor` (os
mesmos dumps das outras tabelas do banco, na ordem 04 a 09).

## 32. Tabela de subáreas (volta T284)

`retro-importer --only catalogs` também grava `subareas.txt`, uma linha `subárea:área:conquistável:lado:vizinhas` por subárea
da tabela `world_base_sub_areas` do dump de login (número, área, e `nearest_sub_areas`, os números das subáreas vizinhas
separados por vírgula, vazio para nenhuma), juntada com `subarea_data` do dump do jogo (`alignement` é o lado de partida;
`conquistable` com valor 0 quer dizer conquistável, e vira `1` no arquivo; subárea sem linha lá não é conquistável e não tem
lado). A primeira linha de uma subárea vale; linha que não lê fica de fora, com aviso. O servidor lê o arquivo na pasta
`--gather` (`Conquest::load`): arquivo ausente vale vazio (a conquista começa vazia e a área do mapa faz de subárea, como
antes), linha ruim recusa o arquivo. **Comando para regenerar no pacote** (o dump de login entra além dos do jogo, porque a
tabela de subáreas e vizinhas mora nele):
`retro-importer --only catalogs --dump 02-login.sql --dump 04-game.sql --dump 05-update_game_16.04.23.sql ... --out ~/DofusDados/servidor`
(ordem 02, 04 a 09, os mesmos dumps das outras tabelas). Regenerar também reescreve `mapas-posicao.txt`, que é a ligação
do mapa com a subárea.

## 33. Como o jogo aplica as tabelas do §30 (volta T286)

As tabelas deixam de só carregar: cada uma muda o jogo. `Catalog` continua guardado em `Presence::catalog`; a pasta `--gather` é lida
também antes da tabela de monstros (`Table::with_catalog`), porque três tabelas põem monstros nos mapas.

- **Desafios (`desafios.txt`).** A luta sorteia o desafio da tabela que recebe (`Fight::with_challenge_table`, linhas
  `(id, xp, drop, por monstro, condições)`); sem tabela não sorteia, e a tabela fixa de 46 linhas saiu do motor (ficou só nos testes).
  As condições e o bônus por monstro do grupo valem como antes.
- **Bandidos (`bandidos.txt`, a última linha).** Cada mapa da lista ganha um grupo fixo adormecido com todos os monstros da linha
  (o último dos fixos, célula sorteada ao acordar; não tira vaga dos grupos aleatórios do mapa). `Presence::arm_bandits` o põe
  para dormir; `Presence::bandit_pop`, chamada pelo relógio dos grupos (`respawn_groups`), o acorda num mapa da lista quando não há
  nenhum de pé e passou o tempo da última aparição mais 6 a 18 horas (o mesmo número para a mesma aparição; tempo `0` ou menos
  aparece logo). Vencido, volta a dormir; só o relógio dos bandidos o acorda (`bandits::Bandits`). O instante da última aparição
  não é gravado: ao reiniciar vale o `tempo` do arquivo.
- **Monstros extras (`monstros-extras.txt`).** Para cada linha, um mapa das subáreas dela (com grupos aleatórios e sem grupo fixo) é
  sorteado pelo número do monstro, e o primeiro grupo aleatório desse mapa leva o monstro em toda geração; chance acima de zero dá o
  monstro também a cada grupo aleatório dos mapas da subárea, essa porcentagem das vezes. A tabela não tem linha com superárea.
- **Grupos heroicos e fixos (`grupos-heroicos*.txt`).** Grupo fixo na célula da linha; cada membro toma os graus cujo nível está entre os
  dois níveis da linha; não volta depois de vencido. Os números de objeto são de um mundo só e não são usados; as estrelas
  também não.
- **Esquemas de luta (`esquemas-luta.txt`).** Mapa com monstros e sem casas próprias (`posicoes-luta.txt` manda onde tem linha) toma as
  casas de um esquema de dois times, escolhido pelo número do mapa, se as casas andam na grade de 479 células
  (`MapIndex::with_schema_places`).
- **Ação de fim de luta (`acoes-fim-luta.txt`).** Ao concluir a luta, cada vencedor que ficou até o fim roda as linhas do mapa da luta e
  do tipo dela (0 duelo, 1 agressão, 4 monstros, 5 coletor) cuja condição vale, na ordem da tabela: 0 e 2 teletransporte, 4 kamas,
  5 objetos, 7 ponto de salvamento, 24 e 25 morfo e volta, 40 e 42 começa e adianta missão. Número fora dessa lista não faz nada.
- **Ação de objeto (`acoes-objeto.txt`).** `OU` de um modelo que tem linhas roda os tipos delas (separados por `;`, argumentos por `|`):
  0 teletransporte, 1 ponto de salvamento, 2 kamas, 26 objetos; gasta um objeto. Desde a T302 também 6 (aprende o feitiço, no grau 6 no
  mapa 10129 e no 1 nos outros; recusa o feitiço que não existe ou que já se sabe), 9 (esquece um ofício; recusa o que não se sabe, `Im149<ofício>`
  e `JR<ofício>`), 13 (aprende o emote; recusa o conhecido), 14 (aprende o ofício, com as regras do mestre de ofício, e o 27 pede o objeto 966 na bolsa)
  e 24 (teletransporta só quem tem lado e só para mapa cuja subárea o lado detém). Recusa não gasta o objeto e para os tipos seguintes. Os tipos 22
  e 23 (prisma) são atendidos antes da tabela (`prism_place`, `prism_recall`). O 25 (grupo de monstros) não é lido: a referência lê o grupo depois
  de um `@` que nenhuma das 50 linhas do pacote traz. Os outros tipos não fazem nada ainda; o consumível sem linha segue pelo efeito de vida e energia
  do próprio objeto.
- **Morfos (`morfos.txt`).** A ação 24 (`morfo <id>`) é o morfo completo (T301, `catalog_actions::wear_full_morph`): troca a figura do personagem pela do morfo (`Presence::show_morph`, guardada em
  memória, vale na entrada do mapa e avisa o mapa), guarda no personagem (`Character::full_morph`) a lista de feitiços do morfo (`Morph::spell_list`: o lugar é uma letra do alfabeto de 64, `_` sem lugar, ou número decimal quando tem mais de um caractere ou a letra passa de 30) e, quando a linha tem as doze características (`Morph::imposed_stats`: vida, PA, PM, vitalidade, sabedoria, terra, fogo, água, ar, iniciativa, marca de ficha própria, marca de masmorra), a ficha imposta; manda `SL` e `As` novos. Com a ficha própria os objetos não contam, a vida fica cheia, a iniciativa soma as características e a prospecção é 100. Fantasma recusa com `Im1185`. A 25 e `UNFULLMORPH` devolvem figura, feitiços (a lista da classe nunca foi tocada) e ficha. O morfo fica só na memória (a referência o grava no personagem) e a marca de masmorra não encerra o morfo no fim da luta ainda; ficha com marca 0 não muda a ficha.

Dentro da pasta do pacote falta ainda a semente de anúncios (`anuncios-mercado.txt`, vazia no dump; o campo do objeto aponta para um objeto
guardado que o laboratório não importa, então não há como pôr a linha no mercado). O pacote `T` ficou como cena de roteiro (§34). As ações `W` (casar) e `D` (divórcio) do sacerdote vêm do gerador de diálogos: o tipo 102 da resposta vira `W` e o 103 vira `D`
(`acao_resposta` de `gerar_tabelas_servidor.py`); o pacote só as tem depois de gerar `dialogos.txt` de novo.

## 34. Drops, nível exigido, checagem de contagem e cena de roteiro (volta T302)

**`feiticos-nivel.txt`.** `retro-importer --only spells` grava `feitiço:grau:nível`, o nível de personagem que o grau pede (o penúltimo campo do
texto do grau), uma linha para cada grau escrito em `feiticos.txt`. O servidor já a lia (`SpellTable::with_required_levels`).

**`drops.txt`.** `retro-importer --only drops` (precisa de `--dump`; lê também a tabela de monstros e a de modelos de item) grava
`monstro:objeto:ação:condição:teto:chance1,...,chance5`, uma linha por monstro com ficha e por objeto com modelo; as linhas próprias do
monstro vêm antes das do monstro 0 (valem para todos). Ação `-1` sempre, `-2` uma vez por luta, as outras com a condição depois de `:`. Uma
linha repetida (mesmo monstro e objeto) vale a última. Quando um arquivo posterior do dump refaz a tabela (`DROP TABLE`), a linha de ação 1 com
nível 0 (que não é de caçador) volta à ação de antes do refazer, ou vira sorteio comum (`-1`) se for nova. A tabela de antes é guardada pelo
leitor (`Store::before_drop`). No dump real: 3.987 linhas lidas, 3.950 mantidas (2 sem modelo de item, 35 de monstro sem ficha), 22.822 linhas
escritas, 3.804 corrigidas pelo refazer. Todas as linhas do arquivo do pacote que a Rust escreve são iguais; o pacote tem 581 linhas a mais, todas
de monstros sem ficha na Rust (ver abaixo).

**`--check`.** `retro-importer --dump ... [--scripts ...] --check` lê as mesmas tabelas e imprime, para cada tabela do dump com arquivo de uma linha
por linha, quantas linhas leu, quantas escreveu e se perdeu alguma (`check: <tabela> read N written M ok|DROPS k`), e no fim as que perdem. Não
conta as regras de item (o arquivo guarda só o item que tem regra), as receitas (duas tabelas juntas) nem as tabelas de script. Desde a T303 a
linha traz também os **saltos esperados** (`expected skips N (motivo)`): linhas que a própria referência deixa de fora, que não contam como perda.
No fim da T302 o dump real tinha 10 tabelas com perda; a T303 achou a causa de cada uma (§35). Estado atual: nenhuma tabela perde linhas.
Comparação com o pacote em §35.

**Cena de roteiro (`TC`, `TV`).** O servidor manda `TC<cena>|<data>`; o cliente toca a cena e responde `TV<0 ou 1>|<casa>|<direção>`; o servidor põe o
personagem na casa e, se foi até o fim, segue o roteiro. O jogo de referência só inicia cena por roteiro (a chamada do tutorial de começo de jogo
está comentada): o roteiro dos quatro ferreiros das masmorras (modelos 1278 a 1281). `DC` neles manda a pergunta 7674 com as respostas 7695 e 7696; a
7695 acaba o diálogo e toca a cena dos dados (94 a 97); dado ganho dá o objeto 11525, `Im0207` e toca a cena do baú (98 a 101); baú ganho leva o
personagem ao mapa 1113, casa 199. A 7696 leva ao mesmo mapa sem cena. Cena não ganha não leva a lugar nenhum. Código: `session/scenario.rs`.

## 35. Perdas do `--check`: causa de cada tabela (volta T303)

No dump real (9 arquivos de `db-init`, em ordem) a T302 mostrava 10 tabelas que perdiam linhas. Cada uma foi lida contra o que a referência faz com a tabela;
o importador passa a guardar tudo o que a referência guarda, e o que a referência também deixa de fora vira **salto esperado** na saída do `--check`,
com o motivo. Resultado do `--check` depois da volta: nenhuma tabela perde linhas; três têm saltos esperados.

| Tabela | Causa | Resultado |
|---|---|---|
| sorts levels (57) | o importador exigia `-1` no campo 16; a referência não lê esse campo e lê o nível pela posição, com a vírgula deslocando os campos (e PA que não lê vale 6) | corrigido: 10.915 de 10.915 |
| monsters (39) | monstros com a lista de graus vazia: a referência cria um modelo vazio que nenhuma luta usa, e os arquivos escrevem monstros por grau | salto esperado: 39 |
| monsters grades (130) | 94 itens de grau sem `@` (marcador), 22 sem item de ficha, 11 sem item de feitiço e 3 de forma curta que a referência também não lê (`1@`): a referência deixa o grau de fora | salto esperado: 130 (a forma curta que a referência lê, P-M5, continua pendente e **não** é salto esperado; não há caso no dump) |
| drops (37) | 2 de objeto sem modelo (a referência também pula) e 35 de monstro sem grau (modelo vazio, ver acima) | salto esperado: 37 |
| pets (1) | o ganho de um familiar tem um terceiro campo depois de `|` (`d6|368#369|757`); a referência lê só os dois primeiros | corrigido: o terceiro campo sai da linha escrita, porque o leitor do servidor o recusa |
| world_base_trunks (12) | o importador recusava número menor que 1; a referência aceita qualquer número, e o dump tem os baús de número -1 a -12, sem casa | corrigido: o importador escreve o número como está; o leitor do servidor guarda o número negativo como seu complemento de dois (nunca colide com os que o jogo cria) |
| extra_monster (1) | lista de subáreas com vírgula no fim (`8,71,`); a referência corta o item vazio do fim | corrigido: o item vazio do fim é descartado em toda lista de números |
| full_morphs (4) | quebra de linha ou espaço no fim do texto de feitiços (ids 7, 8, 9 e 12) | corrigido: o texto é aparado |
| objectsactions (23) | 22 linhas de tipo `-1` (efeito vazio da referência) e 1 com quebra de linha nos argumentos | corrigido: o tipo `-1` é aceito (o leitor do servidor também; nenhum passo sai dele, e o objeto continua pelos efeitos próprios) e a quebra de linha do fim é aparada |
| schemafights (1) | quebra de linha no fim do código de casas (id 34) | corrigido: o texto é aparado |

**Comparação com o pacote do servidor** (arquivos regenerados em pasta própria, sem a linha de cabeçalho `#` do pacote): só ganham linhas, sem perder nenhuma,
`acoes-objeto.txt` (1.132 → 1.155), `baus.txt` (331 → 343), `esquemas-luta.txt` (81 → 82), `familiares.txt` (137 → 138), `monstros-extras.txt` (317 → 318) e
`morfos.txt` (22 → 26). Mudam de forma (a Rust escreve o formato da spec, o pacote o do conversor em Python) `feiticos.txt`, `feiticos-criticos.txt`,
`feiticos-alvos.txt`, `feiticos-nivel.txt` (10.805 → 10.915), `monstros.txt`, `monstros-fichas.txt` e `monstros-recompensas.txt` (6.825 graus), `drops.txt`
(23.403 → 22.822) e `grupos-mapas.txt` (4.742 → 5.031). O `feiticos-classe.txt` sai vazio na Rust (P-S2) e o `masmorras.txt` do pacote tem edições
de voltas seguintes: não se substituem. `mercados.txt`, `experiencia.txt` e `feiticos-tipos.txt` têm os mesmos dados e só perdem o cabeçalho.

## Feitiços regenerados pelo importador em Rust (20/12/2026)

As tabelas `feiticos.txt`, `feiticos-criticos.txt`, `feiticos-alvos.txt` e `feiticos-nivel.txt` do pacote vinham do
gerador antigo em Python, que só guardava duração, chance e dados quando o efeito do dump tinha os sete campos, e nunca
guardava o terceiro valor. Efeito com seis campos (sem dados) perdia a duração: 1.735 níveis tinham alguma diferença
real, e os 305 efeitos 950/951 perdiam o número do estado. As quatro tabelas agora saem de
`retro-importer --only spells --dump 04-game.sql ... --dump 09-...sql --out <pasta à parte>` (efeito
`id,min,max,terceiro,turnos,chance,dados`); `feiticos-classe.txt` continua vindo do pacote antigo (o importador o grava
vazio). Prova: os testes de `game-server` e `server` passaram com as tabelas novas antes da troca (2.050, nenhuma falha).
