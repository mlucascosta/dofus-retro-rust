# 28 — Colheita em objeto interativo (ofícios, segunda parte)

Usar uma habilidade de ofício num objeto do mapa (árvore, cereal, minério, peixe): pedir, esperar, receber. Escrito a
partir do comportamento do servidor de referência e dos dados do idioma. Mensagens em `retro-protocol` (`map::SkillUse`,
`map::object_state`), estado em `retro_game::state` (`object_skills`, `pending_skill`, `gathering`), tipo do idioma em
`retro_data::typed_lang::InteractiveObjects`.

## 1. O que é um objeto interativo

- O idioma `interactiveobjects` tem duas tabelas: os **tipos de objeto** (nome, lista de habilidades que ele aceita,
  tipo) e a ligação **gráfico → tipo**. O gráfico é o da segunda camada de objeto da casa do mapa.
- Uma casa é de um objeto interativo quando o gráfico da segunda camada está na tabela. O nome e as habilidades vêm do
  tipo.
- O estado de cada objeto chega pelo `GDF|casa;quadro;interativo`. Os quadros: 1 pronto, 2 travado (alguém começou a
  usar), 3 em uso (a animação de colher), 4 gasto, 5 voltando. Sem `GDF` para a casa, o objeto está pronto.

## 2. Pedido

- `GA500<casa>;<habilidade>`: o cliente pede para usar a habilidade no objeto da casa.
- O cliente só pede quando: o objeto está pronto (quadro 1 e não marcado como não interativo) e uma das habilidades do
  objeto está entre as habilidades dos ofícios do personagem (as que chegaram no `JS`).
- O personagem precisa estar ao lado. Se não está, o cliente anda até a casa andável vizinha de caminho mais curto e
  só manda o pedido quando a caminhada acaba (depois do `GKK` da caminhada).
- Um pedido que o servidor não aceita (sem o ofício, nível baixo, ferramenta errada, objeto já usado) **não tem
  resposta**: nada acontece.

## 3. Uso

- O servidor trava o objeto (`GDF` quadro 2) e avisa o começo com uma ação de jogo do tipo 501:
  `GA<ação>;501;<ator>;<casa>,<tempo em ms>[,<animação do ator>]`. No servidor de referência a ação vem com número 0.
- O tempo-base é de 12 s e cai 0,1 s por nível de ofício acima do mínimo da habilidade.
- Enquanto o tempo corre, o personagem não anda: cliques no mapa não fazem nada.
- Acabado o tempo, o cliente manda `GKK<ação>`. É esse aviso que faz o servidor entregar.

## 4. Resultado

- Itens: `OAKO` (pilha nova) ou `OQ` (mais da pilha), e os pods.
- `IQ<ator>|<quantidade>`: quanto veio, para mostrar sobre a cabeça do ator.
- `JX`: a experiência do ofício; `JN` quando sobe de nível (já tratados em `22-oficios.md`).
- O objeto passa por "em uso" (quadro 3) e fica "gasto" (quadro 4); depois de um tempo sorteado volta (quadro 5 e
  então pronto), para todos no mapa.
- Quantidade no servidor de referência: de 1 a 2 + (níveis acima do mínimo ÷ 5), sorteada.

## 5. No cliente em Rust

- Clique numa casa de objeto com habilidade utilizável: anda (se preciso) e pede. Sem habilidade utilizável, a casa é
  só um obstáculo.
- O começo do uso e a quantidade recebida viram avisos do jogo; os avisos do jogo agora entram na caixa do chat, como
  linhas sem autor (antes ficavam só no estado).
- Servidor falso: a árvore do mapa sintético (gráfico 10) aceita a habilidade 6, leva 4 s, dá 2 do item 100 e 10 de
  experiência, e fica gasta até o fim da sessão.

## 6. A conferir e a fazer

- Menu de habilidades do objeto (o original abre um menu com todas, as indisponíveis apagadas); hoje a primeira
  utilizável é usada direto.
- Desenho do objeto por quadro (travado, em uso, gasto, voltando) e animação do personagem colhendo.
- Número sobre a cabeça (`IQ`) desenhado no mapa; hoje é linha no chat.
- Habilidades que qualquer um tem (zaap, porta, poço, guardar posição) e as de criação (bancada): fora desta parte.
- Ferramenta equipada e nível mínimo: o cliente não confere, deixa o servidor decidir.
- Interromper a colheita (`GKE`) e o que outro jogador vê.
- Nada disto foi provado contra o servidor real.
