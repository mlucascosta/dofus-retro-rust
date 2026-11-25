# 33. Casca Bevy

Especificação própria. Trata da segunda casca (`PORTE.md`, C24), a que mostra o quadro do núcleo com Bevy em vez de
winit + softbuffer. Vale junto com `13-cena-e-desenho.md`.

## 1. Onde mora

- Crate `shells/bevy` (nome `bevy-shell`), **fora do workspace principal**: tem o seu próprio `[workspace]` vazio, então
  `cargo test --workspace` na raiz nunca compila o Bevy. Depende de `retro-game`, `retro-data` e do crate `client`
  (sem features: o `App` do cliente leve, sem janela nem som) por caminho relativo.
- Bevy 0.15 (0.15.3 no Cargo.lock) com `default-features = false` e só: `bevy_asset`, `bevy_core_pipeline`,
  `bevy_render`, `bevy_sprite`, `bevy_window`, `bevy_winit` (o mouse e o teclado vêm com o `bevy_winit`). Sem 3D, áudio,
  interface ou leitor de imagens: o quadro já vem em memória, em RGBA.
- Pasta `shells/bevy/target` fora do git (`.gitignore`). Ela ocupa cerca de 2,8 GB depois de compilar.
- Fora do CI do repositório: o CI só conhece o workspace principal. Compilar a casca é manual, aqui.

## 2. O que a casca faz agora

- **Núcleo vivo**: a trait `Core` (`step`, `event`, `frame`) é implementada por `client::app::App`, o mesmo objeto que a
  casca leve roda. Ele fica como recurso não-`Send` (`CoreHandle`), porque o `App` tem um toca-sons `Box<dyn ...>`.
- **Quadro por tique** (`step_and_draw`): dá o relógio ao núcleo (`step`), pega o quadro (`frame`) e copia os pixels
  para a imagem que já está na tela (`FrameImage`, atualizada por `copy_frame`, sem criar imagem nova).
- **Entrada** (`forward_input`), na ordem: movimento do cursor (`Event::Pointer`), clique do botão esquerdo
  (`Event::Click`, no último ponto do cursor) e teclas.
  - Cursor e clique passam por `window_to_frame(cursor, janela, quadro)`: função pura com a escala da câmera `AutoMin`
    (a maior escala que cabe, centrada). Barras laterais ou superiores e fora da imagem devolvem `None`.
  - Teclas (`key_event`, por `KeyCode`): `Enter` e `NumpadEnter` → `Confirm`; `Backspace` → `Backspace`; `Tab` →
    `NextField`; `Space` → `Text(' ')`. As outras teclas mandam os caracteres de `logical_key` (`Key::Character`),
    sem controles, como `Text(c)`. Só o pressionar conta (não a soltura).
- `build_app(headless, core)`: com janela, `DefaultPlugins` (janela de 742 × 556 na abertura) e a câmera 2D
  `AutoMin`; sem janela (`headless = true`), `MinimalPlugins`, `AssetPlugin`, `InputPlugin` e o evento do cursor, só para
  testes.
- `main` (com janela): lê `DOFUS_RETRO_DADOS` (pasta do pacote, obrigatória), abre o núcleo sem servidor, na tela de
  entrada. Não é executado nas verificações de desenvolvimento: abre janela.
- `frame_from_pack(pasta, mapa)` continua existindo (o quadro do `--shot`), sem uso no `main`.

## 3. O que falta

1. **Mapa local**: o `main` abre a tela de entrada. Para abrir um mapa do pacote é preciso o mesmo que o `--shot` monta
   (personagem, estado de mapa e tela de jogo); ainda não foi feito nem testado.
2. **Som**: a casca leve toca os comandos do núcleo com `rodio`; a Bevy ainda não toca nada.
3. **Atlas por página e máscara de cor**: o núcleo hoje entrega um quadro pronto. Quando a cena for desenhada em
   peças pela placa de vídeo (sprites com atlas por página, máscara de cor como material), isso entra aqui, sem mexer no
   núcleo.
4. **Verificação visual**: é do autor (não há captura de tela nem janela nas verificações).

## 4. Modo roteirizado (sem janela)

- `bevy-shell --play ROTEIRO [--record PASTA] [--every MS] [--login ENDERECO] [--account CONTA] [--password SENHA]`
  (com `DOFUS_RETRO_DADOS`). Monta o `App` do Bevy com `build_app(true, ...)` (sem janela nem render), abre uma janela
  falsa de 742 × 556 com `PrimaryWindow` só para a entrada e manda cada ação pelos eventos que `forward_input` lê.
- Roteiro, uma ação por linha (linhas vazias e `#` são ignoradas): `wait MS`, `click X Y` (pontos do quadro),
  `key Enter|Tab|Backspace|Space`, `type TEXTO` (`$CONTA` e `$SENHA` valem o que veio na linha de comando, para o
  roteiro não guardar a conta), `shot NOME` (grava `PASTA/NN-NOME.png`, NN é a ordem do quadro). Com `--every MS`, grava
  um quadro a cada MS durante os `wait` (`NN-tempo-<ms>.png`).
- Erro de roteiro diz a linha (`linha N: ...`) e sai antes de abrir o servidor.
- Módulo `shells/bevy/src/play.rs` (testes com núcleo que só registra eventos: análise, clique chega em ponto do
  quadro, teclas e texto, `$CONTA` sem flag, `wait`, `shot` e `--every`).
- Jogado em 23/11 contra o servidor real local (mesmo Mac, conta de teste): tela de login (clique em OK), lista de
  servidores (601), personagens (Provador), mapa de Incarnam (Campos), clique numa casa do chão. Cada passo foi
  conferido pelo quadro gravado. Uma tentativa recusou o bilhete do jogo ("O jogo recusou o bilhete"); na seguinte
  passou, sem mudança de código.
- Animação: entre os quadros de `--every 150`, a região do personagem muda ao andar (cinco quadros de 0,5 s ao longo da
  trilha, com o nome e as casas destacadas); parado, só mudam partes do fundo (grama e plantas).
- Não feito: inventário e NPC (faltaram o botão e a coordenada no quadro); a conta do autor não foi tocada.

## 5. Como se testa

- `cargo test` dentro de `shells/bevy` (8 testes, sem janela): montagem com quadro de tamanho do núcleo; cada tique
  atualiza a mesma imagem (sem criar outra); `window_to_frame` (centro, cantos, fora, barras laterais, janela com outra
  escala e janela sem área); entrada chegando ao núcleo falso (cursor, clique, Enter, letra) e clique numa barra que não
  chega; mapeamento das teclas de comando.
- `cargo clippy --all-targets` dentro de `shells/bevy`: sem avisos.
- `cargo build --release` dentro de `shells/bevy`: compila (há um aviso de futuro do crate `block`, dependência do Bevy).
- Compilação da primeira vez: cerca de 45 s no Mac (ocorreu sem janela, só com `cargo build`).
- A verificação visual é do autor: rodar com `DOFUS_RETRO_DADOS` apontando para a pasta do pacote.
