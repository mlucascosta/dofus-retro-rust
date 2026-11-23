# 20 — Troca entre jogadores (C20, quarta parte)

Dois jogadores no mesmo mapa trocam itens e kamas. Escrito a partir do comportamento do servidor de referência.
Mensagens em `retro-protocol` (`inventory::TradeItem`, `client`, `server`), estado em `retro_game::state` (`trade`),
painel em `retro_game::character` (`trade_rows`).

## 1. Mensagens

| Mensagem | Sentido | O que diz |
|---|---|---|
| `ER1\|<jogador>` | cliente | pede a troca (tipo 1) com esse jogador |
| `ERK<quem pediu>\|<a quem>\|1` | servidor | o pedido foi feito; os dois recebem |
| `ERE<motivo>` | servidor | o pedido não pôde ser feito (ocupado, longe, ausente) |
| `EA` | cliente | aceita o pedido |
| `EV` | cliente | recusa o pedido ou sai da troca |
| `ECK1` | servidor | a troca abriu (para os dois) |
| `EMO+<item>\|<quantidade>` / `EMO-<item>\|<quantidade>` | cliente | põe ou tira essa quantidade de um item |
| `EMG<kamas>` | cliente | define os kamas oferecidos |
| `EMKO+<item>\|<total>` / `EMKO-<item>` | servidor | o meu lado: o item agora tem esse total na troca / saiu |
| `EmKO+<item>\|<total>\|<modelo>\|<efeitos>` / `EmKO-<item>` | servidor | o lado do outro (vem o modelo, para saber o que é) |
| `EMKG<kamas>` / `EmKG<kamas>` | servidor | kamas do meu lado / do outro |
| `EK` | cliente | confirma a troca como está (ou desfaz a confirmação) |
| `EK<0\|1><jogador>` | servidor | esse jogador confirmou (1) ou não (0) |
| `EVa` | servidor | a troca foi feita |
| `EV` | servidor | a troca acabou sem ser feita |

- A quantidade nas mensagens do servidor é o **total** do item na troca, não o que acabou de entrar.
- Qualquer mudança (item ou kamas, de qualquer lado) desfaz a confirmação dos dois: o servidor manda `EK0` de cada um.
- Com os dois confirmados o servidor faz a troca: tira e dá os itens (`OR`, `OQ`, `OAKO`), manda a ficha nova (`As`),
  a carga (`Ow`) e `EVa`.
- O servidor não deixa oferecer mais do que se tem, nem item vestido.

## 2. Na tela

- Fora de luta, clicar na célula de outro jogador abre um menu ao lado dele; "Trocar" pede a troca.
- O painel abre com o pedido: quem recebeu vê "aceitar" e "recusar"; quem pediu espera (e pode cancelar).
- Aberta a troca (painel de reserva): os meus kamas na troca (cada clique soma 10; "zerar"), cada item da bolsa com
  quanto dele está na troca ("pôr" e "tirar", um por clique), a oferta do outro (kamas e itens), e a linha de quem
  está pronto ("confirmar" ou "desfazer", e "sair").
- O painel fecha quando o servidor encerra a troca, feita ou não.

## 2b. A troca pelo molde do pacote

Com o pacote real, a troca já aberta (`ECK1`) é desenhada pelo molde `UI_Exchange`; enquanto ela é só pedida, o
painel de reserva mostra a pergunta (o original usa uma caixa própria):

- No alto à esquerda, o visor do item escolhido. Embaixo dele, a oferta do outro lado, numa grade, com os kamas dele;
  quando ele confirma, a grade dele ganha uma moldura.
- No alto à direita, a minha bolsa (o que ainda não foi oferecido) e os meus kamas menos os oferecidos. Embaixo, a
  minha oferta, numa grade, com os kamas oferecidos.
- O primeiro clique numa casa escolhe o item. O segundo clique, na bolsa, põe uma unidade na oferta (`EMO+`); na minha
  oferta, tira uma (`EMO-`). A oferta do outro lado só se olha.
- Clique nos meus kamas põe mais 10 na oferta (`EMK` com o total); clique nos kamas oferecidos tira tudo (`EMK0`).
- O botão "Confirmar" manda `EK`; depois de confirmar, ele mostra "Desfazer". Fechar sai da troca (`EV`).

## 3. A conferir e a fazer

- No molde: a espera do original antes de poder confirmar, o quadro que pisca, o botão de conversa privada, os
  filtros por tipo, quantas colunas têm as grades de troca (hoje quatro, como as outras grades).
- Quantidade livre (hoje é uma unidade por clique e kamas de 10 em 10).
- Outras ações do menu de jogador (grupo, amigo, desafio, mensagem privada).
- Provado contra o servidor falso (um vizinho que aceita, oferece e confirma); contra o the reference com dois clientes, não.
