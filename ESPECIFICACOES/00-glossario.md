# 00 — Glossário: termos das especificações ↔ nomes no código

Regra do autor (19/11/2026): textos de jogador e documentos em português do Brasil; o código Rust (crates, módulos,
arquivos, tipos, funções, campos, variáveis, constantes, features, testes, opções de linha de comando e comentários)
em inglês, no padrão do ecossistema. As especificações continuam em português e citam os nomes do código em inglês.
Esta tabela liga os dois. Os nomes dos formatos e as chaves dos arquivos do pacote de dados (`folha-2`, `sons-1`,
`quadros`, `casas_de_cor`...) **não** mudaram: são contrato com os conversores da ferramentas externas (ver `PORTE.md`).

## Crates e binários

| Antes (português) | Agora (código) | O que é |
|---|---|---|
| `retro-protocolo` | `retro-protocol` | protocolo de rede |
| `retro-dados` | `retro-data` | leitores de arquivos e formatos de destino |
| `retro-jogo` | `retro-game` | núcleo sem janela |
| `cliente-sem-tela` | `headless-client` | cliente sem tela (binário de prova) e servidor falso |
| `cliente` | `client` | o jogo com janela |
| `conversor` (binário `retro-conversor`) | `converter` (binário `retro-converter`) | conversores de SWF |
| feature `janela` / `som` | feature `window` / `sound` | janela leve e áudio do `client` |

## Termos

| Termo nas especificações | Nome no código |
|---|---|
| ação (de jogo) | action (`GameAction`) |
| alfabeto (64 símbolos) | alphabet (`ALPHABET`) |
| âncora | anchor |
| animação | animation (`Animation`, `SheetAnimation`, `Animator`) |
| área, subárea, superárea | area, subarea, superarea |
| rig (ferramentas externas) | harness |
| ator, ator no mapa | actor (`Actor`, `MapActor`) |
| atributos (`As`) | stats (`Stats`, `Stat`) |
| bilhete | ticket (`Ticket`) |
| boneco (figura do personagem) | avatar |
| caixa (de componente na tela) | widget (`Widget`) |
| camada | layer (`Layer`, `MapLayer`) |
| caminho (de movimento) | path (`MovePath`; módulo `pathfinding` para a busca) |
| carga (pods) | pods |
| casa de cor | color slot (`color_slots`, `point_slot`) |
| casca | shell |
| cavaleiro | rider |
| célula | cell (`Cell`, `CellId`, `GridCell`) |
| cena (2D) | scene (`Scene`); tradução 2D: `render2d` |
| cena lógica | logical scene (`LogicalScene`, `LogicalActor`, módulo `logical`) |
| chão | ground |
| chave (do mapa, do login) | key (`MapKey`, `LoginKey`) |
| cifra | cipher |
| classe | breed (`BreedId`, `Breed`) |
| compositor por software | software compositor (`CpuCompositor`) |
| conferir (caminho, como o servidor) | check (`pathfinding::check`, `PathCheck`) |
| conta, senha | account, password |
| cor-chave da máscara | mask key color (`mask_keys`) |
| desenhista (quem desenha a cena) | painter (`Painter`) |
| desenho (item da cena) | drawing (`Drawing`) |
| destino (formatos de destino) | destination (módulo `destination`) |
| direção | direction (`Direction`) |
| efeito | effect (`Effect`) |
| encaixe (de acessório) | attachment (`Attachment`) |
| entrada (tela de) | login screen (`Screen::Input`) |
| espelho, espelhado | flip, flipped |
| estado do jogo | game state (`GameState`) |
| feitiço | spell (`Spell`) |
| luta, lutador, posicionamento, turno | fight (`FightState`), fighter (`Fighter`), placement (`FightPhase::Placement`), turn |
| alcance, alcançáveis | range (`castable`), reachable cells (`reachable`) |
| figura | sprite (`Sprite`, `SpriteId`) |
| fila (de entrada) | queue |
| folha (de quadros) | sheet (`FrameSheet`, módulo `sheet`) |
| giro | rotation |
| grade | grid (`Grid`) |
| gráficos de mapa | map graphics (`MapGraphics`, `map_pieces`) |
| idioma, idioma tipado | lang (`LangFile`), typed lang (`GameLang`, módulo `typed_lang`) |
| inclinação | slope |
| lugar (do ator: célula ou entre duas) | place (`ActorPlace`) |
| leiaute, molde | layout (`Layout`, `ScreenLayout`), template |
| linha de visão | line of sight (`line_of_sight`, módulo `sight`) |
| mapa claro | plain map (`PlainMap`) |
| máscara | mask |
| monstro, grau, raça, super-raça | monster (`Monster`), grade (`MonsterGrade`), race, super race (`MonsterRace`) |
| montaria | mount (`Mount`) |
| não jogável (NPC) | NPC (`Npc`, `Npcs`) |
| nível de feitiço | spell level (`SpellLevel`, `SpellEffect`) |
| núcleo | core |
| pacote de dados | data pack (`DataPack`, módulo `pack`) |
| papel (de componente) | role (`Role`) |
| passo | step (`Step`) |
| PA / PM | AP / MP |
| peça (da cena, do mapa) | piece (`Piece`, `MapPiece`) |
| pergunta, resposta (diálogo) | question, answer (`Dialogs`) |
| personagem | character (`Character`, `CharacterId`) |
| profundidade | depth |
| quadro (de animação) | frame |
| quadro (enquadramento de rede) | frame (`FrameReader`, módulo `frame`) |
| recorte | crop |
| recursos (pacote aberto) | resources (`Resources`) |
| regra de pintura | paint rule (`PAINT_RULE`) |
| relatório (da prova) | report (`Report`) |
| este repositório / ferramentas externas | this repository / external tools |
| servidor falso | fake server (`FakeServer`) |
| sexo | gender (`Gender`) |
| som, índice de sons, trilha do mapa | sound, sound index (`SoundIndex`), map track (`map_track`) |
| sonda (de passo) | probe |
| tela | screen (`Screen`) |
| textos de jogador | texts (`retro_game::texts`) |
| tipo de ator | actor kind (`ActorKind`) |
| vendedor | merchant |
| zona (de feitiço) | zone (`Zone`, `ZoneShape`) |
| molde (de tela), componente composto | template (`Layout`, módulo `template`), composite |
| caminho (de componente no molde) | path (`Placed::path`) |
| preenchimento (o que o jogo põe no componente) | fill (`Fill`, `Fills`) |
| tabela de papéis | role table (módulo `ui_roles`, `ScreenTemplate`) |
| peça parada (do molde) | static piece (`arte`) |
| pele (de botão) | skin (`backgroundUp`) |
| estilo | style (`Styles`, `estilos-1`) |
| transformação de cor | color transform (`ColorTransform`, `Piece::tint`) |
| efeito tocando (na cena) | active effect (`ActiveEffect`, módulo `effects`) |
| janela (do jogo) | window (módulo `windows`, `Window`, `Kind`) |
| apelido | nickname (`Screen::Nickname`, `ChooseNickname`) |
| reserva (interface própria) | reserve |

## Opções de linha de comando

| Antes | Agora |
|---|---|
| `--conta`, `--senha` | `--account`, `--password` |
| `--servidor`, `--nome`, `--classe`, `--sexo`, `--versao` | `--server`, `--name`, `--breed`, `--gender`, `--version` |
| `--cliente` | `--client-dir` |
| `--pacote` | `--pack` |
| `--sintetico` | `--synthetic` |
| `--sem-janela`, `--captura` | `--headless`, `--capture` |
| (novo) | `--shot`, `--map`, `--cell`, `--sprite`, `--fight`, `--time` (quadros sem servidor; desde 19/11 também `tela-entrada.png` e `tela-personagens.png` pela interface do pacote) |
| `--andar`, `--tempo-por-celula` | `--walk`, `--time-per-cell` |
| `--tempo`, `--espera`, `--host-do-login` | `--timeout`, `--wait`, `--use-login-host` |
| `retro-conversor idioma, mapas, importar-mapas, documentos, indice, completude` | `retro-converter lang, maps, import-maps, docs, index, completeness` (os nomes antigos ainda funcionam) |

As variáveis de ambiente não mudaram: `DOFUS_RETRO_DADOS`, `DOFUS_RETRO_SERVER_DATA`, `DOFUS_RETRO_RIG`,
`DOFUS_RETRO_CAPTURA`, `DOFUS_RETRO_CLIENTE`, `DOFUS_RETRO_IDIOMA`, `DOFUS_RETRO_QUADROS`.
