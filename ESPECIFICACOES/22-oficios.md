# 22 — Ofícios (C20, sexta parte)

Os ofícios do personagem: quais tem, em que nível, e o que cada um sabe fazer. Escrito a partir do comportamento do
servidor de referência e dos idiomas `jobs`, `skills` e `crafts`. Mensagens em `retro-protocol` (`inventory`:
`JobSkills`, `JobSkill`, `JobProgress`), estado em `retro_game::state` (`jobs`), painel em `retro_game::character`.

## 1. Mensagens

O servidor manda os ofícios junto com a ficha, ao entrar no jogo, e de novo quando algo muda.

| Mensagem | O que diz |
|---|---|
| `JS\|<ofício>;<habilidade>~a~b~c~d,...\|...` | as habilidades de cada ofício |
| `JX\|<ofício>;<nível>;<piso>;<experiência>;<teto>;\|...` | nível e experiência de cada ofício |
| `JN<ofício>\|<nível>` | o ofício subiu para esse nível |
| `JO<posição>\|<opções>\|...` | opções do ateliê público (não lida ainda) |
| `JR<ofício>` | o ofício foi esquecido (não lida ainda) |

Os quatro números de uma habilidade:

- **Colheita**: `a` e `b` são o mínimo e o máximo que ela dá; `d`, o tempo que leva, em milissegundos.
- **Criação**: `a` é o número de espaços de ingrediente; `b` é 0; `d`, a chance de sucesso em porcentagem.

`piso` e `teto` são a experiência em que o nível começa e em que o próximo começa.

## 2. Textos

- `jobs` (`J`): nome de cada ofício (`n`) e o gráfico do seu ícone (`g`).
- `skills` (`SK`): cada habilidade com a sua descrição (`d`), o ofício (`j`) e o objeto do mapa em que é usada (`io`).
- `crafts` (`CR`): as receitas, por item criado: lista de ingredientes e quantidades. **Não lida ainda.**

## 3. Na tela

O painel de ofícios abre pelo título "Meus ofícios" da janela de atributos. Painel de reserva: cada ofício com nível e
experiência dentro do nível, e embaixo as habilidades, cada uma com o que dá e em quanto tempo, ou quantos espaços
tem e a chance.

## 4. A conferir e a fazer

- Usar a habilidade num objeto do mapa (colher), com a espera e o resultado.
- A tela de criação com os espaços de ingrediente e a receita (`crafts`), e as trocas de ateliê.
- Os ofícios nos espaços da janela de atributos, com os ícones, e o painel do ofício pelo molde.
- Esquecer ofício (`JR`), opções de ateliê (`JO`), livro de artesãos.
- Provado contra o servidor falso (um ofício com duas habilidades); contra o the reference, não.
