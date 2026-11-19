# dofus-retro-rust

(decisão do autor, 18/11/2026). **Privado. Sem licença: não distribuir.**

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
| `crates/retro-game` | núcleo sem janela: grade, caminho e visão (iguais ao servidor), cena (contrato de desenho), compositor por software, animação com eventos, atores, som (escolha), interface mínima, textos de jogador (`texts`), pacote sintético para testes | feito, testado com pacote sintético |
| `crates/headless-client` | binário que entra, lista, cria, escolhe, entra no mapa e anda (`--walk`); servidor falso para testes | feito; testado contra servidor falso |
| `crates/client` | o jogo com janela: casca leve (winit + softbuffer) atrás da feature `window`, som (rodio) atrás de `sound` | compila aqui e para o Mac; na tela, só o autor |
| `ESPECIFICACOES/` | glossário, protocolo, idioma, mapa, destino dos SWF, folha de quadros, pacote de dados, sons, gráficos de mapa, efeitos, interface e leiautes, mensagens de mapa, caminho e visão, cena e desenho, interface mínima | |
| `PORTE.md` | tudo o que falta, em ordem, com critério de pronto | |

## Como rodar

```sh
cargo test --workspace                 # tudo, só com dados sintéticos
cargo run -p headless-client -- --help

# no Mac, com o canteiro ligado (~/DofusOffline/jogar.sh):
cargo run --release -p headless-client -- --account tester --password tester --name Provador \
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
    --account tester --password tester --client-dir "<pasta do cliente com data/maps>"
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
- **Casca Bevy** (a fazer, `PORTE.md` C24): crate separado, fora dos membros padrão do workspace, que consome a
  cena. Ainda não existe; quando existir, aqui só se confere a compilação.
- Decisão do autor: depois do porte, o gráfico vai para semi 3D (cenário 3D, câmera isométrica fixa, personagens com
  cel shading), provavelmente numa casca Bevy.

## Pacote de dados (arte, som e dados do jogo original)

O jogo em Rust não abre nenhum `.swf`. Tudo o que é visual e sonoro, e todos os dados, vêm de uma pasta gerada no
computador do autor (`retro-converter` e o roteiro `gerar_pacote_de_dados.sh` da ferramentas externas), **fora de qualquer
repositório**, indicada por `DOFUS_RETRO_DADOS`. Ver `ESPECIFICACOES/06-pacote-de-dados.md`.

Requer Rust 1.85 ou mais novo. Dependências externas: `flate2` (zlib, também para PNG), `serde_json` (formatos de
destino), `font8x8` (texto da interface); só no `client`, atrás de features: `winit`, `softbuffer`, `rodio`.
