# 26 — Mapa do mundo (mundo e social, quarta parte)

Onde o personagem está no mundo. Tudo vem do idioma `maps` (`02-idioma.md`); o servidor não participa. Dados em
`retro_data::typed_lang::Maps`, painel em `retro_game::character` (`rows` de `Kind::WorldMap`).

## 1. Dados

- Cada mapa tem uma posição (`x`, `y`) e uma subárea; a subárea pertence a uma área; a área, a uma região (superárea).
- O norte é `y` menor; o leste é `x` maior.
- Vários mapas podem ter a mesma posição (interiores, andares, calabouços). O painel fica com o de menor número.
- Posições só se comparam dentro da mesma região: a mesma posição em outra região é outro lugar.

## 2. Na tela

A janela abre pelo botão do mapa na barra (painel de reserva):

- a posição do mapa atual, a subárea, a área e a região;
- o que há uma posição ao norte, ao sul, a oeste e a leste, pelo nome da subárea (ou "nada");
- os arredores desenhados com marcas, nove por nove posições com o personagem no meio: `[@]` onde ele está, `[ ]`
  onde há mapa, ` . ` onde não há.

Um mapa que o idioma não posiciona mostra só o aviso de que não está no mapa do mundo.

## 3. A conferir e a fazer

- O mapa do mundo ilustrado do original (as imagens das regiões, com rolagem e ampliação), as dicas de lugar, a
  bandeira que o jogador põe e a bússola que o servidor manda (`IC`).
- Marcar onde há passagem de fato: ter mapa na posição vizinha não quer dizer que haja saída para lá.
- Provado com o idioma sintético e conferido num quadro com o idioma real; não depende do servidor.
