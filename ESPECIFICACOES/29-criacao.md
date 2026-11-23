# 29 — Criação na bancada (ofícios, terceira parte)

Fazer um item numa bancada com uma habilidade de criação: abrir, pôr ingredientes, pedir, receber. Escrito a partir
do comportamento do servidor de referência e dos dados do idioma. Mensagens em `retro-protocol`
(`inventory::CraftResult`, `EXCHANGE_CRAFT`), estado em `retro_game::state` (`craft`), painel em
`retro_game::character` (`craft_rows`, `recipe_for`), receitas em `retro_data::typed_lang` (`recipes`,
`Skill::craftable`).

## 1. Dados do idioma

- `skills`: uma habilidade de criação traz a lista dos modelos de item que ela faz.
- `crafts`: para cada modelo de item, os ingredientes (modelo e quantidade).
- `interactiveobjects`: a bancada é um objeto interativo como os outros (`28-colheita.md`); a habilidade de criação
  está na lista de habilidades do tipo de objeto.

## 2. Abrir

- O pedido é o mesmo da colheita: `GA500<casa>;<habilidade>`, ao lado do objeto.
- O servidor responde abrindo uma troca do tipo 3: `ECK3|<espaços>;<habilidade>`. Os espaços são quantos
  ingredientes diferentes cabem: 2 abaixo do nível 10 do ofício, depois 4 + nível ÷ 20, e 9 no nível 100.
- A bancada em si é animada para todos no mapa por `GDF` (em uso, e depois de um tempo voltando).

## 3. Ingredientes

- `EMO+<item>|<quantidade>` põe, `EMO-<item>|<quantidade>` tira (as mesmas mensagens da troca entre jogadores).
- O servidor confirma com `EMKO+<item>|<total posto>` ou `EMKO-<item>`.
- Nada sai da bolsa enquanto a criação não é pedida.

## 4. Criar

- `EK` pede a criação com o que está posto.
- O servidor procura uma receita da habilidade com exatamente esses ingredientes e quantidades.
  - Não há: `EcEI`; nada se perde.
  - Há: sorteia o sucesso pela chance do nível do ofício e do número de ingredientes (nível 100 sempre acerta).
    - Sucesso: os ingredientes saem (`OQ`/`OR`), o item entra (`OAKO` ou `OQ`), `EmKO+<item>|1|<modelo>|<efeitos>`
      mostra o que foi feito, `EcK;<modelo>` fecha a tentativa.
    - Falha: os ingredientes saem, `EcEF`.
  - Nos dois casos vêm a experiência do ofício (`JX`) e um balão sobre o personagem para o mapa
    (`IO<ator>|+<modelo>`, `-<modelo>` ou `-`).
- Depois de uma tentativa que correu, a bancada fica vazia.
- `EV` fecha a bancada.

## 5. No cliente em Rust

- A resposta `ECK3|…` abre o painel "Bancada" (painel de reserva): a habilidade e a contagem de ingredientes, o que
  está posto (com "Tirar"), a receita que o idioma reconhece para esses ingredientes, a linha "Criar", o resultado da
  última tentativa, e a bolsa (com "Pôr"). Cada clique põe ou tira uma unidade.
- O resultado também vira aviso no chat.
- Servidor falso: a bancada do mapa sintético (gráfico 13) aceita a habilidade 7, tem 2 espaços e conhece uma
  receita (2 do item 100 fazem 1 do item 101, 5 de experiência); nunca falha.

## 5b. A bancada pelo molde do pacote

Com o pacote real a bancada é desenhada pelo molde `UI_Craft` (o painel de reserva fica para pacote sem o molde):

- No alto à direita, a faixa escura com a habilidade e quantos ingredientes estão postos; embaixo dela, a bolsa (só o
  que ainda não foi posto) com os kamas. À esquerda, o visor do item escolhido.
- Embaixo, a grade comprida dos ingredientes: uma fileira de casas quadradas, tantas quantas cabem (doze no molde).
- No canto de baixo à esquerda, a casa do resultado: com ingredientes postos, o item que a receita do idioma
  reconhece; sem ingredientes, o último item feito. A marca d'água da casa some quando ela tem item. Ao lado, uma
  palavra sobre a última tentativa ("Criado", "Falhou", "Nada a criar").
- Primeiro clique escolhe o item, o segundo no mesmo item e na mesma grade põe uma unidade (da bolsa) ou tira uma
  (da bancada). Uma escolha feita numa grade não vale na outra.
- "Criar" só aparece, e só responde, com ingrediente posto; manda `EK`. Fechar sai da bancada (`EV`).

Regra geral das grades de itens que saiu daqui: uma grade tem quatro colunas, a não ser que seja baixa demais para
quatro casas ou estreita demais (menos de 30 pontos por casa); aí as casas são quadradas, da altura da grade.

## 6. A conferir e a fazer

- No molde: livro de receitas (o painel grande da esquerda, escondido), botões de repetir, filtros por tipo.

- Janela pelo molde do pacote (`UI_Craft`): grade de ingredientes, grade da bolsa, item feito com ícone.
- Lista das receitas da habilidade para escolher (o original tem o livro de receitas do ofício).
- Repetir a criação (várias de uma vez), assinar o item, criação segura entre dois jogadores, forjamagia.
- Balão `IO` sobre o personagem e mensagens `Im` do resultado.
- A chance de sucesso mostrada ao jogador.
- Nada disto foi provado contra o servidor real.
