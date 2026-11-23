# dofus-retro-rust

Reescrita do Dofus Retro 1.39.8 em Rust: **o Dofus Retro completo**, como laboratório de estudo. **Só Dofus**: este
noutro repositório (decisão do autor, 23/11/2026).
**Privado. Sem licença: não distribuir.**

## Idioma (regra do autor, 19/11/2026)

- **Código em inglês**: crates, módulos, arquivos, tipos, funções, campos, variáveis, constantes, features, testes,
  opções de linha de comando e todos os comentários, no padrão do ecossistema Rust. Mensagens de commit em inglês.
- **Texto de jogador em português do Brasil**, num lugar só: `retro_game::texts` (o conversor, ferramenta do autor,
  tem `converter::texts`). O cliente abre o idioma `pt` do pacote de dados.
- **Documentos em português**: este README, `PORTE.md` e `ESPECIFICACOES/`. O glossário termo ↔ nome no código está
  em `ESPECIFICACOES/00-glossario.md`.

## Regra das duas salas

| | `the data tools` (ferramentas externas) | `dofus-retro-rust` (este repositório, este) |
|---|---|---|
| Contém | código da Ankama (cliente original) e do the reference (servidor) | só código e texto próprios |
| Uso | ler, medir, sondar, escrever especificações | implementar a partir das especificações |
| Pode entrar aqui? | — | **nada** de código, texto de jogo, mapa, imagem ou trecho original |

- O Rust é escrito a partir de `ESPECIFICACOES/` (formatos, pacotes, regras, fluxos, em palavras próprias) e de
  testes de comportamento contra o servidor e os arquivos reais. **Não** é tradução linha a linha.
  e ActionScript 2 ofuscado não vira Rust idiomático.
- Testes do repositório usam só dados sintéticos gerados no próprio teste. Testes contra arquivos reais ficam atrás
  de variáveis de ambiente e passam sem fazer nada quando elas não existem.
- Ao escrever uma especificação a partir do código original, descreva o comportamento; não cole código nem copie
  nomes ofuscados.

## O que tem

| Pasta | O que é | Estado |
|---|---|---|
| `crates/retro-protocol` | quadros nos dois sentidos, cifra da senha, ids tipados, mensagens de entrada/personagem/mapa/movimento | feito, testado |
| `crates/retro-data` | leitor de SWF, executor do código dos arquivos de dados, idioma, mapa (decifração e células) e os leitores de todos os formatos de destino: PNG, folha de quadros (`folha-2`), sons, gráficos de mapa (peças de cada célula), efeitos, leiautes de tela, documentos, índice do pacote | feito, testado |
| `crates/converter` | `retro-converter`: idioma → JSON, mapas → texto claro, documentos e tutoriais → JSON, índice do pacote de dados (`pacote.json`, com família e falhas) e tabela de completude | pronto; a arte e o som são convertidos pelos conversores da ferramentas externas |
| `crates/retro-game` | núcleo sem janela: grade, caminho e visão (iguais ao servidor), cena (contrato de desenho), compositor por software, animação com eventos, atores, som (escolha), luta, **interface desenhada pelo pacote** (moldes, arte do programa, estilos; tabela de papéis), efeitos de feitiço, janelas do jogo, reserva própria, textos de jogador (`texts`), pacote sintético para testes | feito, testado com pacote sintético |
| `crates/headless-client` | binário que entra, lista, cria, escolhe, entra no mapa e anda (`--walk`); servidor falso para testes | feito; testado contra servidor falso |
| `crates/client` | o jogo com janela: casca leve (winit + softbuffer) atrás da feature `window`, som (rodio) atrás de `sound` | compila aqui e para o Mac; na tela, só o autor |
| `ESPECIFICACOES/` | glossário, protocolo, idioma, mapa, destino dos SWF, folha de quadros, pacote de dados, sons, gráficos de mapa, efeitos, interface e leiautes, mensagens de mapa, caminho e visão, cena e desenho, interface mínima, luta, interface do pacote, personagem, NPC, diálogo e loja, missões, trocas, banco, ofícios, amigos, grupo, emotes, mapa do mundo, guilda | |
| `PORTE.md` | tudo o que falta, em ordem, com critério de pronto | |

## Como rodar

```sh
cargo test --workspace                 # tudo, só com dados sintéticos
cargo run -p headless-client -- --help

# no Mac, com o canteiro ligado (~/DofusOffline/jogar.sh):
# conta e senha: as da conta local do jogo offline (ver o LEIA-ME de ~/DofusOffline)
cargo run --release -p headless-client -- --account <conta> --password <senha> --name Provador \
    --client-dir "<pasta do cliente com data/maps>"

# testes contra os arquivos reais (ignorados sem as variáveis):
DOFUS_RETRO_CLIENTE="<pasta do cliente>" DOFUS_RETRO_SERVER_DATA="<server data>/scripts/data" \
DOFUS_RETRO_IDIOMA="<pasta com versions_pt.txt e swf/>" \
    cargo test --release -p retro-data --test real_files -- --nocapture
```

## Jogar no Mac (primeira janela)

```sh
# sem pacote e sem servidor: mundo sintético (blocos próprios), para ver a janela, andar e ouvir os sons inventados
cargo run --release -p client --features window,sound -- --synthetic

# com o pacote de dados e o the reference ligado (~/DofusOffline/jogar.sh):
DOFUS_RETRO_DADOS=~/DofusDados cargo run --release -p client --features window,sound -- \
    --account <conta> --password <senha> --client-dir "<pasta do cliente com data/maps>"
```

O que deve aparecer: tela de entrada (conta e senha; Enter entra), lista de servidores, lista de personagens
(criar: escolher classe, nome, Criar), e o mapa com as figuras animadas; clicar numa célula mostra o caminho e o
personagem anda (corre a partir de 4 células); clicar numa borda com saída troca de mapa; a música do mapa toca;
clicar na faixa do chat embaixo, digitar e Enter fala. `--headless 5 --capture quadro.png` roda sem janela.

**Provado aqui** (Linux, sem janela, sem som): o fluxo inteiro contra o servidor falso e o pacote sintético (teste
`client/tests/headless_window.rs`), caminho e visão iguais ao servidor em 150 mapas reais, desenho por
invariantes, escolha de sons; compilação para `aarch64-apple-darwin` (job `mac-arm64` do CI).
**Só o autor confere na tela**: arte real (posições, pintura das cores, direções das animações), moldes reais das
telas, som de verdade, e o jogo contra o the reference. As regras ainda não conferidas estão marcadas "a conferir" no
código e em `PORTE.md`.

## Ver com a arte do jogo (sem servidor)

O cliente grava quadros em PNG com o pacote de dados real, sem servidor e sem janela: um mapa com um personagem parado
e, com `--fight`, dois quadros de luta (posicionamento, e um turno com o alcance de um feitiço mostrado).

```sh
export DOFUS_RETRO_DADOS=~/DofusDados
cargo run --release -p client -- --shot ~/quadros --map 6825 --fight   # 6825: o mapa de entrada usado na prova C6
# opcionais: --cell <célula do personagem> --sprite <figura, padrão 80> --time <ms do relógio>
```

Grava `tela-entrada.png` e `tela-personagens.png` (telas de entrada **pela interface do pacote**: moldes, arte do
programa e estilos), `mapa-<n>.png` (mapa com a barra de jogo do pacote), `luta-<n>-posicionamento.png` e
`luta-<n>-turno.png` (alcance de um feitiço e um efeito de feitiço tocando no monstro). Sem os moldes no pacote, cada tela
cai na reserva própria (painéis lisos, fonte embutida). O que conferir e as diferenças já conhecidas:
`ESPECIFICACOES/16-interface-do-pacote.md`.

Para a interface do pacote, o pacote precisa da arte do programa com as peças dos moldes, dos moldes completos e dos
estilos — ferramentas novas da ferramentas externas (19/11/2026), em `the data tools/ferramentas/`:

```sh
cd ~/the data tools/ferramentas
python3 -I interface_completa.py interface_completa --cliente "<retroclient>" --pacote ~/DofusDados --ffdec <ffdec-cli.jar>
java -Djava.awt.headless=true -Dapple.awt.UIElement=true -jar <ffdec.jar> -export script /tmp/scripts-loader "<retroclient>/loader.swf"
python3 -I estilos.py /tmp/scripts-loader ~/DofusDados/interface/programa/loader/estilos.json
# fontes do programa em atlas de glifos (texto com as fontes do jogo):
java -Djava.awt.headless=true -Dapple.awt.UIElement=true -jar <ffdec.jar> -export font /tmp/fontes-loader "<retroclient>/loader.swf"
python3 -I fontes.py /tmp/fontes-loader ~/DofusDados/interface/programa/loader/estilos.json ~/DofusDados/interface/programa/loader/fontes
# conferir que os papéis acham componente nos moldes reais (só estrutura):
cd ~/dofus-retro-rust && DOFUS_RETRO_DADOS=~/DofusDados cargo test -p retro-game --test real_templates -- --nocapture
```

`interface_completa.py` precisa de `moldes_completos.py` (mesma pasta) e do motor de conversão (`conversao/`, ao lado ou
em `the data tools/ferramentas/conversao`). Os ícones de feitiço vêm do perfil `feiticos`
(`feiticos/icons/<n>`).

O que o pacote precisa ter para um mapa e uma figura: o mapa claro (`mapas/<n>_<data>.txt`), as folhas de gráficos de
mapa (`graficos-de-mapa/`), a folha da figura (`figuras/80`) e, para o rótulo e os feitiços, o idioma (`idioma/`). Com
o conversor deste repositório saem o idioma, os mapas e o índice:

```sh
cargo build --release -p converter
./target/release/retro-converter lang "<cliente>/data/lang" ~/DofusDados
./target/release/retro-converter maps "<cliente>/data/maps" "<servidor>/scripts/data" ~/DofusDados
./target/release/retro-converter index "<cliente>" ~/DofusDados pt
```

As folhas (gráficos de mapa e figuras) saem dos conversores por perfil da ferramentas externas (perfis `graficos` e `figuras`,
`ESPECIFICACOES/04` e `PORTE.md`). **Na cópia da ferramentas externas que esta máquina vê, `gerar_pacote_de_dados.sh` não aceita
subconjunto** (roda todas as etapas, cada uma pulando o que já existe), ainda chama `retro-conversor`/`-p conversor`
(nomes antigos) e não tem as etapas por perfil; a pasta `ferramentas/conversao/` citada no `PORTE.md` não está nesta
cópia. O comando exato de cada perfil está no README de lá; não foi conferido aqui.

## Conversor (pacote de dados)

```sh
cargo build --release -p converter     # binário target/release/retro-converter
retro-converter lang <pasta com versions_*.txt e swf/> <pacote>
retro-converter maps <pasta data/maps> <scripts/data do servidor> <pacote>
retro-converter import-maps <pasta com mapas claros> <pacote>
retro-converter docs <pasta do cliente> <pacote>
retro-converter index <pasta do cliente> <pacote> [pt]
retro-converter completeness <pacote>
```

Os nomes antigos (`idioma`, `mapas`, `importar-mapas`, `documentos`, `indice`, `completude`) continuam aceitos. O
roteiro `gerar_pacote_de_dados.sh` da ferramentas externas chama `target/release/retro-conversor` e `cargo build -p conversor`:
precisa trocar para `retro-converter` e `-p converter` (ver `PORTE.md`).

## Duas cascas

O núcleo (`retro-game`) não sabe de janela; a **cena** é o único contrato com quem desenha
(`ESPECIFICACOES/13-cena-e-desenho.md`).

- **Casca leve** (`crates/client`, feito): winit + softbuffer, desenha com o compositor por software do núcleo.
  Rodar: comandos acima. Verificado aqui: compila (Linux e Mac) e roda sem janela.
- **Casca Bevy** (primeiro passo, `PORTE.md` C24, `ESPECIFICACOES/33-casca-bevy.md`): crate `shells/bevy`, fora dos
  membros padrão do workspace (`cargo test` dele é separado). Mostra o quadro do núcleo como sprite em tela cheia; sem
  entrada de mouse e teclado, sem quadro por frame e sem som ainda.
- Decisão do autor: depois do porte, o gráfico vai para semi 3D (cenário 3D, câmera isométrica fixa, personagens com
  cel shading), provavelmente numa casca Bevy.

## Pacote de dados (arte, som e dados do jogo original)

O jogo em Rust não abre nenhum `.swf`. Tudo o que é visual e sonoro, e todos os dados, vêm de uma pasta gerada no
computador do autor (`retro-converter` e o roteiro `gerar_pacote_de_dados.sh` da ferramentas externas), **fora de qualquer
repositório**, indicada por `DOFUS_RETRO_DADOS`. Ver `ESPECIFICACOES/06-pacote-de-dados.md`.

Requer Rust 1.85 ou mais novo. Dependências externas: `flate2` (zlib, também para PNG), `serde_json` (formatos de
destino), `font8x8` (texto da interface); só no `client`, atrás de features: `winit`, `softbuffer`, `rodio`.
