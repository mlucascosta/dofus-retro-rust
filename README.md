# dofus-retro-rust

(decisão do autor, 18/11/2026). **Privado. Sem licença: não distribuir.**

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
| `crates/retro-protocolo` | quadros nos dois sentidos, cifra da senha, ids tipados, mensagens de entrada/personagem/mapa/movimento | feito, testado |
| `crates/retro-dados` | leitor de SWF, executor do código dos arquivos de dados, idioma, mapa (decifração e células) | feito, testado |
| `crates/conversor` | `retro-conversor`: idioma → JSON, mapas → texto claro, índice do pacote de dados (`pacote.json`) | idioma e mapas prontos; demais famílias pendentes |
| `crates/cliente-sem-tela` | binário que entra, lista, cria, escolhe e entra no mapa; com `--cliente`, decifra o arquivo do mapa | feito; testado contra servidor falso |
| `ESPECIFICACOES/` | protocolo, idioma, mapa, destino dos SWF, figura, pacote de dados | |
| `PORTE.md` | tudo o que falta, em ordem, com critério de pronto | |

## Como rodar

```sh
cargo test --workspace                 # tudo, só com dados sintéticos
cargo run -p cliente-sem-tela -- --help

# no Mac, com o canteiro ligado (~/DofusOffline/jogar.sh):
cargo run --release -p cliente-sem-tela -- --conta tester --senha tester --nome Provador \
    --cliente "<pasta do cliente com data/maps>"

# testes contra os arquivos reais (ignorados sem as variáveis):
DOFUS_RETRO_CLIENTE="<pasta do cliente>" DOFUS_RETRO_SERVER_DATA="<server data>/scripts/data" \
DOFUS_RETRO_IDIOMA="<pasta com versions_pt.txt e swf/>" \
    cargo test --release -p retro-dados --test arquivos_reais -- --nocapture
```

## Pacote de dados (arte, som e dados do jogo original)

O jogo em Rust não abre nenhum `.swf`. Tudo o que é visual e sonoro, e todos os dados, vêm de uma pasta gerada no
computador do autor (`retro-conversor` e o roteiro `gerar_pacote_de_dados.sh` da ferramentas externas), **fora de qualquer
repositório**, indicada por `DOFUS_RETRO_DADOS`. Ver `ESPECIFICACOES/06-pacote-de-dados.md`.

Requer Rust 1.85 ou mais novo. Dependências externas: `flate2` (zlib) e `serde_json` (formatos de destino).
