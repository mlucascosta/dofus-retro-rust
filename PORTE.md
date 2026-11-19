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
| C13 | Desenho do mapa (fundo, chão, objetos, ordem de profundidade) | mapa de teste com arte própria; posições conferidas com o cliente original lado a lado | parcial (`grafico_de_mapa::pecas_do_mapa`: peças, posição, giro, escala, quadro fixo e ordem, com teste sintético; janela a fazer) |
| C14 | Figuras animadas: formato de destino (folha + máscara + metadados) e leitor | leitor com teste sintético; conversor cobrindo todas as animações das 1.112 figuras | **feito** (`folha::FolhaDeQuadros`, `folha-2`; perfil `figuras` com todas as animações, âncora exata, eventos, encaixes) — falta rodar no Mac |
| C15 | Figuras: desenhar (vetor → imagem) e pintar pelas casas de cor | personagem 80 desenhado e pintado igual ao original, a olho do autor | a fazer |
| C16 | Montaria (camadas da frente e de trás), equipamentos encaixados | cavaleiro na montaria 7002 | parcial (dados: camadas e encaixes por quadro na folha; desenho a fazer) |
| C17 | Interface: entrada, servidores, personagens, criação | entrar e criar pela janela | a fazer |
| C18 | Interface de jogo: barra, chat, mapa do mundo, inventário, feitiços, atributos | cada tela com teste de interação | a fazer |
| C19 | Interface de luta: posicionamento, linha do tempo, PA/PM, alcance | luta completa pela janela | a fazer |
| C20 | NPC, diálogo, missões, trocas, banco, ofícios | cada tela contra o servidor | a fazer |
| C21 | Som: efeitos e músicas pelo índice do idioma `audio` | toca a música do mapa | parcial (extração, índice `sons-1`, `trilha_do_mapa` feitos; reprodução a fazer) |
| C22 | Pacote de dados: conversores de todas as famílias de SWF | `retro-conversor indice` sem nenhuma entrada pendente | **feito** aqui (17 de 17 famílias com conversor, leitor e medição); falta rodar no Mac (`gerar_pacote_de_dados.sh`) |

## Destino de cada SWF

Regra do autor: nenhum `.swf` pode ser necessário para rodar o jogo em Rust (ver `ESPECIFICACOES/04-destino-dos-swf.md`).
Contagens reais da pasta do cliente 1.39.8 (19.513 `.swf`) e da pasta de idioma (532). Conversores: idioma, mapas e
documentos no `retro-conversor` (este repositório, só código próprio); todo o resto em
`the data tools/ferramentas/conversao/` (motor genérico + um perfil por família; ver o README de lá). O
destino é o pacote de dados (`ESPECIFICACOES/06-pacote-de-dados.md`), fora de qualquer repositório; no fim,
`retro-conversor completude <pacote>` dá a tabela por família.

Medição: 19/11/2026, nuvem (Linux, 2 núcleos, um processo), nos arquivos reais do cliente local; cada saída foi medida
e apagada (nada convertido foi guardado nem olhado). "Âncora" = âncoras conferidas / animações. Tempo no Mac:
`the data tools/README.md`.

| # | Família | Arquivos | Formato (espec.) | Conversor | Leitor Rust (teste sintético) | Medição nos reais | Pronto |
|---|---|---|---|---|---|---|---|
| 1 | `data/maps` (mapas) | 9.460 | mapa claro (03) | `retro-conversor mapas` + `importar-mapas` | `MapaClaro` (sinteticos, destino) | 9.245 com a chave do servidor; os outros 215 pela ferramentas externas (9.460 de 9.460 em 20,9 s) | **sim** |
| 2 | idioma (`lang/swf`) | 532 | `idioma-1` (02) | `retro-conversor idioma` | `idioma_de_json` | 266 vigentes em 2,5 s | **sim** |
| 3 | `audio/musics.swf` | 1 (42 sons) | `sons-1` (07) | perfil `sons` | `som::IndiceDeSons`, `duracao_mp3`, `trilha_do_mapa` (formatos) | 42 de 42, 88,2 MB, 0,7 s | **sim** |
| 4 | `audio/effects.swf` | 1 (905 sons) | `sons-1` (07) | perfil `sons` | idem | 905 de 905 (766 numerados + 139 só com nome), 10,8 MB, 0,1 s | **sim** |
| 5 | `clips/sprites` (figuras, `accessories`, `chevauchor`) | 1.112 | `folha-2` com eventos, encaixes, camadas (05) | perfil `figuras` | `folha::FolhaDeQuadros` (formatos) | amostra de 27 (estratificada por número de quadros, inclui `accessories` e `chevauchor`; 62.718 quadros = 3 % do total de 2.055.180): 27 de 27; âncora 1.193/1.193; 994 eventos; 2.981 trilhas de encaixe; 48 % dos quadros eram repetidos e foram gravados uma vez; 1 figura com forma que derruba o JPEXS (8 de 16 animações com quadros faltando, marcados); 195 MB; 20 min. Estimativa para as 1.112: ~6,5 GB e ~11 h aqui (um processo) | **sim** (medição completa: no Mac) |
| 6 | `clips/items` | 5.669 | `folha-2` (+ máscara nas 172 pintadas) (05) | perfil `itens` | `FolhaDeQuadros` | 5.663 de 5.669; 6 falhas (4 derrubam o JPEXS, 2 sem nada desenhável); 14.006 quadros = 14.006 do arquivo; âncora 6.422/6.442; 207 MB; ~9 min | **sim** |
| 7 | `clips/spells` (274 animações + 541 ícones) | 815 | `folha-2` + `efeito-1` (09) | perfil `feiticos` | `FolhaDeQuadros`, `efeito::Efeito` | 815 de 815; 20.384 quadros = arquivo; âncora 1.075/1.075; 1.344 eventos; 68 MB; 4 min 19 s. Tipos: 541 ícones, 83 linha do tempo, 35 orientados, 156 partículas | **sim** (comportamento `orientado`/`particulas` é do motor) |
| 8 | `clips/artworks/big` | 775 | `folha-2` zoom 1 (10) | perfil `ilustracoes` | `FolhaDeQuadros` | 1.156 de 1.160 (as duas linhas); 4 falhas: 3 travam o JPEXS (cortados pelo limite de tempo) e 1 sem nada desenhável; 1.627 quadros = arquivo; âncora 1.422/1.422; 104 com máscara; 44 MB; ~5 min de trabalho + ~8 min nas travas | **sim** |
| 9 | `clips/artworks/` `mini`, `faces`, `servers`, `breeds`, `illu`, `symbols` | 385 | `folha-2` (zoom por subpasta) | perfil `ilustracoes` | `FolhaDeQuadros` | (somado na linha 8) | **sim** |
| 10 | `clips/gfx` (chão e objetos) e `clips/maps` (fundos) | 15 + 5 | `folha-2` por arquivo, uma animação por número (08) | perfil `graficos` | `grafico_de_mapa` (`pecas_do_mapa`, `GraficosDeMapa`) | 20 de 20; 7.540 símbolos; 21.660 quadros = arquivo; âncora em todos; 228 MB; 8 min 20 s | **sim** |
| 11 | `clips/` soltos (`ground`, `objects`, `cells`, `circle`, `flag`...) | 16 | `folha-2` (10) | perfil `interface` | `FolhaDeQuadros` | 16 de 16; 452 quadros = arquivo; âncora 104/104; 1,1 MB; 3 s | **sim** |
| 12 | `clips/emblems` | 151 | `folha-2` | perfil `interface` | `FolhaDeQuadros` | 151 de 151; 151 quadros; âncora 151/151; 0,2 MB; 12 s | **sim** |
| 13 | `clips/challenges`, `jobs`, `alignments`, `smileys`, `emotes`, `gifts`, `extra`, `auras` | 194 | `folha-2` (+ `efeito-1` nas auras) | perfil `interface` | `FolhaDeQuadros`, `Efeito` | 194 de 194; 380 quadros = arquivo; âncora 254/254; auras: 2 linha do tempo, 2 partículas; 2,1 MB; 27 s | **sim** |
| 14 | `clips/cinematics` | 11 | `folha-2` + `fluxo.mp3` + `efeito-1` | perfil `interface` | `FolhaDeQuadros`, `Efeito` | 11 de 11; 8.309 quadros = arquivo; âncora 40/40; 4.289 quadros repetidos gravados uma vez; nenhum som em fluxo de verdade (16 cabeçalhos vazios: o som vem por eventos); 11 de 11 são `linha_do_tempo`; 1,33 GB; 48 min | **sim** |
| 15 | `data/docs` (776 documentos + 32 imagens) | 808 | `documento-1` (10); imagens em `folha-2` | `retro-conversor documentos`; imagens no perfil `interface` | `documento_de_json` (conversor) | 776 de 776 em 0,2 s (com tutoriais); 32 imagens: 32 de 32, 58 quadros, 2 MB, 19 s | **sim** |
| 16 | `data/tutorials` | 91 | `documento-1` (10) | `retro-conversor documentos` | `documento_de_json` | 91 de 91 | **sim** |
| 17 | programa: `loader.swf`, `preloader.swf`, `modules/core.swf`, `modules/soma.swf` | 4 | arte em `folha-2` + `leiaute-1` por tela (10); o código vira o motor | perfil `interface` (arte e moldes); perfil `moldes` (só leiautes) | `leiaute::Leiaute` | 4 de 4; `loader`: 1.009 símbolos de arte, 3.214 quadros = arquivo, âncora 1.008/1.009, 4,3 MB, 295 moldes de tela (3.264 componentes), 20 s; os outros três quase só código | **sim** (conversão); o comportamento é o porte inteiro |

**Caminho completo: 17 de 17 famílias** (formato especificado, conversor que roda na família inteira e escreve no
pacote com entrada no índice, leitor em Rust com teste sintético, medição nos arquivos reais). Só as figuras foram
medidas por amostra (27 de 1.112; o resto leva ~11 h aqui); a conta completa sai no Mac, com a tabela de completude.

Índice do pacote: `retro-conversor indice` lista cada `.swf` do cliente (com a família), cada idioma convertido e
cada som (pelo `sons/sons.json`, 947); marca `convertido`, `falhou` (com o motivo, do registro dos conversores) ou
`pendente`. `retro-conversor completude` imprime a tabela por família.

### O que o motor precisa reimplementar (o que era código nos SWF)

Levantado nas conversões (ferramentas externas), para virar especificação e código próprio:

| O que | Onde aparece | O que já está em dado | O que é do motor |
|---|---|---|---|
| Pintura pelas cores do personagem | 460 figuras, 172 itens, 104 ilustrações, 3 feitiços | máscara por casa de cor (`folha-2`) | regra de mistura cor × desenho (C15; a conferir com o cliente aberto) |
| Sons por quadro | 853 figuras com pedidos de som; 1.344 eventos nos feitiços; itens e cinemáticas | eventos `som` com id do índice (`05`, `07`) | tocar no quadro certo; nomes sem som (dedução: o programa ignora) |
| Fim de animação, parada, remoção | figuras, feitiços | eventos `fim`, `parar`, `remover` | trocar de animação / encerrar efeito |
| Acessórios encaixados | 265 figuras pedem acessório por casa e direção | encaixes por quadro (posição + matriz) | ligar item → símbolo do acessório (idioma `items` + servidor) e desenhar no encaixe |
| Montaria | 86 cavaleiros + montarias com `_Front`/`_Back` | camada `frente`/`tras` | desenhar trás, cavaleiro, frente |
| Objetos de mapa com início sorteado | gráficos de mapa (`aleatorio`) | marca `aleatorio` por número | sortear o quadro inicial |
| Chão inclinado, giro e espelho de célula | todos os mapas | regras em `08`; `pecas_do_mapa` | desenhar com a transformação (C13) |
| Música, ambiente, música de luta | mapas, idioma `audio`/`maps` | `trilha_do_mapa`, índice de sons e ambientes (`07`) | tocar; sortear esporádicos; escolha da música de luta (não achada) |
| Efeitos orientados (35) e de partículas (156 + 2 auras) | feitiços, auras | tipo, entradas, clipes criados (`09`) | executor de efeitos: posicionar por origem/destino, girar, criar e mover partículas |
| Telas (295 moldes) | `loader.swf` | leiaute de cada tela (`10`) | comportamento de cada componente e tela (C17–C20) |
| Documentos e tutoriais | 776 + 91 | campos em `documento-1` | tela de livro/carta (marcação simples) e executor de roteiro de tutorial |
| Cinemáticas | 11 | quadros e eventos de som (sem som contínuo) | tocar em ordem, com os sons nos quadros certos |
| Programa (`loader`, `core`, `soma`) | — | constantes e moldes | o jogo inteiro (seção Cliente) |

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

1. **Pacote no Mac**: `PARALELO=5 bash ferramentas/gerar_pacote_de_dados.sh` no original (~1 h 30 min a 3 h);
   conferir a tabela de completude e mandar os números para cá (substituem a amostra das figuras).
2. **C13 com arte de verdade**: janela que desenha um mapa a partir de `pecas_do_mapa` + `GraficosDeMapa` (decodificar
   as páginas com `png::ler`), conferida lado a lado com o cliente original.
3. **C5/C6 no Mac**: `cliente-sem-tela` contra o the reference e movimento (6825 → 6824), base de C11 (caminho).
