# 30 — Prova contra o servidor de referência

O cliente sem janela (`headless-client`) faz pela rede o que o jogo faz e diz, passo a passo, o que passou. Contra o
servidor falso ele roda nos testes; contra o servidor de referência, só no canteiro local (127.0.0.1), à mão.

## 1. O que a prova faz

1. Login: versão, conta, senha cifrada, fila, lista de servidores, escolha do servidor (tentando de novo enquanto o
   jogo não se anunciou ao login).
2. Jogo: entrada com o bilhete, lista de personagens, criação se o nome não existe, escolha, criação do jogo, mapa,
   conteúdo do mapa e, com a pasta do cliente, decifragem do arquivo do mapa com a chave recebida.
3. Caminhada (`--walk`): pede o caminho, espera o aviso, avisa o fim da ação (`GKK`) e acompanha a troca de mapa. Um
   passo cujo destino é a própria célula é pulado: o servidor de referência derruba a conexão com caminho vazio.
4. Luta (`--fight`): anda até um grupo de monstros do mapa, ou segue a luta que começou no caminho (uma célula com
   roteiro, um grupo agressivo); fica pronto (`GR1`) e, em cada turno seu, luta: enquanto tiver PA, lança o primeiro
   feitiço do personagem que alcança o inimigo vivo mais perto (alcance, linha e visão pelas regras do estado da luta
   do jogo, com os níveis do idioma do pacote); quando nenhum alcança, anda com os PM para a casa alcançável mais
   perto dele; quando não há mais o que fazer, passa a vez (`Gt`). Confirma os movimentos e as ações (`GKK`) até o fim
   (`GE`) ou o tempo máximo (`--fight-time`, padrão 240 s), e diz quantos feitiços lançou, quantas vezes andou, se
   ganhou (todos os inimigos mortos), quanta vida os inimigos perderam e com quanta ficou.
5. No fim, as mensagens que o cliente não entendeu: as primeiras letras, quantas vieram e a primeira delas como veio.

## 2. O que já passou contra o servidor de referência (23/11/2026)

Tudo dos passos 1 a 4, inclusive duas lutas inteiras em Incarnam (mapa 10277): a luta começa ao andar de 324 para 317,
o personagem de nível 1 passa 18 turnos e perde; o servidor o devolve ao ponto de partida (mapa 10294).

Mensagens que chegaram e o cliente passou a ler: a lista de emotes com a máscara em número com sinal
(`eL-2147483648|0`), `GDO` vazio (nenhum objeto no chão), aviso do servidor (`cs`, vai ao chat sem as marcas de HTML),
regeneração de vida (`ILS` intervalo, `ILF` vida recuperada), canais do chat (`cC+`/`cC-`) e o texto de política que o
servidor manda ao conectar (`<?xml ...`).

Depois, as que faltavam (todas conferidas numa luta inteira, sem nenhuma mensagem não entendida):

| Mensagem | O que é | Onde fica |
|---|---|---|
| `AR<letras>` | direitos da conta | só lida |
| `FO+` / `FO-` | se o jogador é avisado quando um amigo conecta | só lida |
| `Rx<n>` | parte da experiência que vai para a montaria | só lida |
| `ZS<n>` | lado do alinhamento (0 neutro, 1 e 2 as duas cidades) | só lida |
| `al|<subárea>;<lado>|…` | o lado que domina cada subárea conquistável | só lida |
| `am<subárea>|<lado>|<n>` | uma subárea mudou de lado (vem dezenas de vezes) | só lida |
| `GIE<efeito>;<lutador>;…` | efeito que dura sobre um lutador (valores, texto, turnos restantes, feitiço) | estado da luta |
| `Gd<desafio>;…` | desafio da luta mostrado | estado da luta |
| `GdOK<desafio>` / `GdKO<desafio>` | desafio cumprido ou perdido | estado da luta |
| `Gf<lutador>|<casa>` | aponta a casa de um lutador (alvo de desafio, lutador clicado) | só lida |

## 3. A conferir e a fazer

- Mostrar na tela os efeitos sobre os lutadores e os desafios (hoje só guardados), e usar o lado das subáreas no mapa
  do mundo.
- Contra o servidor de referência (23/11), com `--fight-time 900`: a luta acabou no 6º turno; o personagem de nível 1
  lançou 5 feitiços, andou 2 vezes e tirou 30 de vida dos inimigos, mas morreu (0 de 48). Os feitiços acertam. Falta
  um personagem que ganhe (mais nível, ou escolher o alvo mais fraco).
- Lutar de verdade (lançar feitiço, andar) em vez de só passar a vez.
- No canteiro: os grupos de monstros não aparecem nos mapas (a criação deles na partida está desligada no servidor),
  e o login e o jogo escutam em todas as interfaces, não só em 127.0.0.1.
