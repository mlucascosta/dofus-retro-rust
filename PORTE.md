# PORTE — o que falta para o Dofus Retro 1.39.8 jogável em Rust

Inventário do porte, em ordem proposta. Cada item tem **critério de pronto** (o teste que fecha o item) e **estado**.
Regra de método: ver `README.md` (duas salas). Fonte do inventário: dossiês do cliente (03) e do servidor (02 e 02b),
que ficam fora deste repositório.

Estados: **feito** (com teste), **parcial**, **a fazer**.

## Ordem proposta

Primeiro um cliente em Rust que fala com o servidor the reference de verdade (o servidor Java continua sendo a referência
de comportamento), até jogar Incarnam inteiro. Só depois o servidor em Rust, sistema por sistema, testado contra as
mesmas sondas. Assim cada lado é provado contra o original e nunca os dois mudam ao mesmo tempo.

| Fase | Entrega | Critério de saída |
|---|---|---|
| A | Protocolo de entrada + dados + cliente sem tela | `cliente-sem-tela` passa contra o the reference no Mac (feito contra servidor falso aqui) |
| B | Ver o mapa: janela que desenha células, chão e objetos com arte própria de teste | mapa 10354 (ou qualquer) desenhado com as células nos lugares certos |
| C | Andar e trocar de mapa no cliente Rust | percorrer 6825 → 6824 → 6826 sem queda, como a sonda Python |
| D | Figuras animadas | personagem andando nas 8 direções com folha de quadros |
| E | Interface mínima: entrada, servidores, personagens, criação, chat | entrar e criar personagem só pela janela Rust |
| F | Luta PvM básica | ganhar uma luta contra um monstro em Incarnam pelo cliente Rust |
| G | Resto do cliente (inventário, NPCs, missões, trocas...) | jogar Incarnam inteiro só no cliente Rust |
| H | Servidor em Rust, sistema por sistema | cada sistema passa nas mesmas sondas que o the reference |

## Cliente

| # | Item | Critério de pronto | Estado |
|---|---|---|---|
| C1 | Enquadramento nos dois sentidos | pacote partido, UTF-8 partido, várias linhas por pacote, limite de tamanho | **feito** (`retro-protocolo::quadro`) |
| C2 | Cifra da senha | ida e volta; exemplo calculado à mão | **feito** |
| C3 | Mensagens de entrada, lista, criação, escolha, mapa | ida e volta de cada uma; desconhecidas preservadas | **feito** |
| C4 | Movimento (`GA001`, `GA..;1`, `GKK`, `GKE`, `GA;0`) | ida e volta; códigos de célula e direção | **feito** (só mensagens) |
| C5 | Cliente sem tela (entrada até o mapa) | igual ao `provar_jogo.py`: 7 passos, código de saída | **feito** contra servidor falso; **falta rodar no Mac contra o the reference** |
| C6 | Movimento no cliente sem tela (andar e trocar de mapa) | sonda Rust repete a `sonda_passo.py`: 6825 → 6824 sem queda | a fazer |
| C7 | Mensagens de mapa: `GM` (atores), `GDF` (objetos), `GDO`, `As` (atributos), `Ow`, `SL`, `Im`, chat | ida e volta com amostras sintéticas; leitura de captura real sem erro | a fazer |
| C8 | Leitor de SWF e do código dos arquivos de dados | os 532 arquivos de idioma e os 9.460 mapas abrem | **feito** (`retro-dados`) |
| C9 | Idioma tipado: feitiços, itens, monstros, mapas, classes, diálogos (um tipo de cada vez) | cada tipo vira estrutura com campos nomeados; conta de entradas bate com o dossiê | parcial (valores genéricos; tipos a fazer) |
| C10 | Mapa: decifração e células | 9.245 mapas reais decifram com a chave do servidor | **feito** |
| C11 | Caminho (A* em grade losango, diagonais, células andáveis, altura) | mesmo caminho que o servidor aceita em 1.000 pares de células sorteados | a fazer |
| C12 | Linha de visão e zonas de feitiço | igual ao servidor em casos sorteados | a fazer |
| C13 | Desenho do mapa (fundo, chão, objetos, ordem de profundidade) | mapa de teste com arte própria; posições conferidas com o cliente original lado a lado | a fazer |
| C14 | Figuras animadas: ler a figura (animações, quadros, peças, casas de cor) | JSON com nomes de animação e quadros de uma figura sintética e de uma real | a fazer (ver item 4 do pedido; ferramenta Python do autor já faz em parte) |
| C15 | Figuras: desenhar (vetor → imagem) e pintar pelas casas de cor | personagem 80 desenhado e pintado igual ao original, a olho do autor | a fazer |
| C16 | Montaria (camadas da frente e de trás), equipamentos encaixados | cavaleiro na montaria 7002 | a fazer |
| C17 | Interface: entrada, servidores, personagens, criação | entrar e criar pela janela | a fazer |
| C18 | Interface de jogo: barra, chat, mapa do mundo, inventário, feitiços, atributos | cada tela com teste de interação | a fazer |
| C19 | Interface de luta: posicionamento, linha do tempo, PA/PM, alcance | luta completa pela janela | a fazer |
| C20 | NPC, diálogo, missões, trocas, banco, ofícios | cada tela contra o servidor | a fazer |
| C21 | Som: efeitos e músicas pelo índice do idioma `audio` | toca a música do mapa | a fazer |

## Servidor (sistemas do dossiê 02)

O servidor em Rust só começa na fase H. Até lá o the reference é a referência e os testes do cliente rodam contra ele.

| # | Sistema | Critério de pronto | Estado |
|---|---|---|---|
| S1 | Login (contas, chave, senha, fila, servidores, bilhete) | `cliente-sem-tela` e o cliente original entram nele | a fazer |
| S2 | Rede do jogo e sessões (bilhete, lista, criação, escolha) | idem, até `ASK` | a fazer |
| S3 | Mundo: carga dos mapas (Lua → formato próprio), células, saídas | 9.346 mapas, 23.629 saídas, nenhuma para mapa ausente | a fazer |
| S4 | Movimento e caminho no servidor, troca de mapa, ações de célula | sonda de passo igual à do the reference | a fazer |
| S5 | Personagens e classes (12 + as do autor), atributos, níveis, XP | criação e subida de nível iguais | a fazer |
| S6 | Fórmulas (dano, resistência, esquiva, cura, XP, drop) | tabelas de casos contra o Java | a fazer |
| S7 | Feitiços e efeitos (~180 efeitos) | cada efeito com caso de teste | a fazer |
| S8 | Luta (tipos, posicionamento, turnos, fim, ganhos), armadilhas, invocações, desafios | luta PvM gravada igual à do the reference | a fazer |
| S9 | IA dos monstros (25 modelos) | mesmas decisões em cenários fixos | a fazer |
| S10 | Monstros, grupos e reaparecimento | contagem e tempos | a fazer |
| S11 | Itens, conjuntos, forjamagia, condições | uso e equipamento iguais | a fazer |
| S12 | Inventário, banco, trocas, mercados, leilão | troca entre dois clientes | a fazer |
| S13 | Ofícios e colheita | colher e fabricar | a fazer |
| S14 | NPCs, diálogos, missões (motor Lua ou substituto) | missões de Astrub e Incarnam | a fazer |
| S15 | Mascotes, montarias e cercados | alimentar e montar | a fazer |
| S16 | Guildas, coletores, casas, baús | criar guilda e casa | a fazer |
| S17 | Alinhamento, conquista, PvP, prismas | agressão e honra | a fazer |
| S18 | Masmorras | entrar e sair de uma masmorra | a fazer |
| S19 | Comandos de administrador e de jogador | comandos usados no canteiro | a fazer |
| S20 | Gravação (substituir MyISAM sem transação) | queda no meio não deixa estado parcial | a fazer |

## Próximos três itens

1. **C5 no Mac**: rodar `cliente-sem-tela` contra o the reference do canteiro (`cargo run -p cliente-sem-tela -- --cliente ~/DofusOffline/...`) e corrigir o que divergir do servidor falso.
2. **C6**: movimento e troca de mapa no cliente sem tela, repetindo a `sonda_passo.py` (6825 → 6824), com servidor falso aqui e the reference no Mac.
3. **C11**: caminho em grade losango, testado contra o que o servidor aceita, base de C13 (desenho) e da luta.
