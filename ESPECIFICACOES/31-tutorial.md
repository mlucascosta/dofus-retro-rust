# 31. Tutorial: o caminho do personagem novo em Incarnam

Objetivo: jogar, pelo cliente em Rust contra o servidor real, o mesmo caminho que um personagem recém-criado faz no Retro, e anotar cada diferença.

Aqui entram só números (mapa, casa, NPC, missão, objetivo, monstro, item) e o comportamento descrito com palavras próprias.

## 1. O que o Retro chama de tutorial

- **Não há um tutorial guiado separado.** O começo do jogo é a cadeia de missões da ilha inicial; o "tutorial" é seguir essa cadeia.
- O pacote de cenário (`TC<id>|<data>` do servidor; `TV<0|1>|<casa>|<direção>` do cliente) existe, mas no jogo só é usado em minijogos (baús de masmorra, dados). A tabela de cenários do banco guarda minijogos (lutas encenadas), não o começo do personagem. Fica fora deste roteiro; entra num item próprio.

## 2. Onde o personagem nasce

- Ao criar o personagem, o servidor o põe no mapa da estátua da classe, numa casa fixa por classe (a configuração local não força outro mapa).
- Classe de teste do roteiro: **8** (guerreiro corpo a corpo). Nasce no mapa **10294**, casa **309**.
- Nesse mapa há um NPC guia (**875**, casa 461). Diálogo: pergunta 3766 com duas respostas; 3397 fecha, 7659 leva o personagem ao mapa 6825, casa 252.
- Uma casa de saída do mapa (405) teletransporta para 10327, casa 349.
- Nome do personagem de teste: neutro e trocado a cada rodada (ex.: `Ensaio` + número). Nunca o nome da conta.

## 3. A cadeia de missões (ordem do roteiro)

| Passo | Missão | NPC (mapa, casa) | O que pede | Recompensa |
|---|---|---|---|---|
| 1 | 172 | 843 (10295, 427) | Diálogo por classe (classe 8: pergunta 3540, resposta 3135, depois 3557 → 3120 aceita). Vencer **sozinho** 1 monstro do modelo da classe (classe 8: 973). Voltar e falar com 843 (objetivo 713). | 105 XP |
| 2 | 173 | 846 (10290, 169) | 3567 → 3150 → 3568 → 3152 → 3569 → 3154 aceita. Entregar 3 do item 384. Depois descobrir o mapa 10307. | 120 XP + 150 kamas; 25 XP |
| 3 | 174 | 847 (10307, 294) | Vencer sozinho 1 de cada: 976, 974, 971, 980. | 370 XP + item 8536 |
| 4 | 179 | 855 (10307, 251) | Falar, na ordem, com 860, 861 (10281, 401), 862 (10341, 52) e voltar a 855. | 230 XP |
| 5 | 180 | 855 | Exige 179 terminada. Falar com 858 (10286, 269), 859 e 848 (10302, 220); depois de novo com 855. | 150 XP + item 8535 |
| 6 | 181 | 856 (10295, 214) | Falar com 857; entregar 1 do item 8528 a 858. | 50 XP; 75 kamas |
| 7 | 182 | — | Exige 181. Entregar 1 do item 8529 a 859. | 150 XP |
| 8 | 183 | 868 (10337, 225) | Falar com 868. | — |
| 9 | 184 | 869 (10282, 433) | Entregar 6 do item 289 e 6 do item 421 (colheita). | 250 XP + 2× item 6897 + item 8537 |
| 10 | 185 | 870 (10258, 271) | Entregar 4 do item 311. | 75 XP + 25 kamas |
| 11 | 188 | 876 (10331, 236) | Vencer sozinho 1 do modelo 999. | 25 XP |
| 12 | 193 | 884 (10332, 387) | Etapa 365, pergunta 3813. Vencer sozinho 1 do modelo 984 (objetivo 793) e falar de novo com o 884 (objetivo 794). Sem exigência de outra missão. | 55 XP + 1× item 8545 (a chave da primeira masmorra, spec 50 §2). Resultado (teste em cadeia): o recém-nascido joga a 193 de verdade depois das 11 missões (aceita no 884, vence o 984 sozinho andando até ele, volta ao 884), recebe a chave 8545 pela recompensa e entra na primeira sala da masmorra (mapa 10360) pelo guardião 886; a chave é gasta. |

A primeira missão da cadeia que entrega item é a 174 (as missões 172 e 173 só dão experiência e kamas): o item da recompensa é o modelo 8536, quantidade 1. A linha do pacote de dados é a do modelo em `itens.txt`: `8536:10:1:1:1:3:e1#1#0#0#0d0+1` (modelo 8536, tipo 10; fonte: `~/DofusDados/servidor/itens.txt`, linha 7708). O pacote não traz arquivo de recompensas de missão: a recompensa (370 XP + item 8536) vem da tabela do roteiro acima. Nos testes de sessão da 174 (`crates/game-server/src/session/quests.rs`) a bolsa passa a conter `(8536, 1)` ao concluir a missão (`Im021`). O modelo 8536 é vestível: o quinto campo da linha é a lista de posições aceitas (`3`, o cinto; spec 48 §1) e o nível é 1, sem condição (spec 48 §2). O efeito `e1` (id 0xe1 = 225) não está entre os efeitos que dão característica (spec 48 §1: 110, 111, 115, 117 a 119, 123 a 126, 128, 174, 176), então `OM<objeto>|3` é aceito (`OM` e depois `As`), mas a ficha `As` não muda: o bônus da recompensa da 174 é zero para a ficha (teste de sessão em `session/login.rs`).

Os NPC 857, 859 e 860 não estão na lista de mapas de Incarnam do roteiro; o mapa deles será lido do banco na volta que chegar a eles.

No servidor em Rust o começo desse caminho já é jogado num teste de sessão: um personagem recém-criado (`AA`) nasce no mapa de Incarnam, começa a missão 172 pelo diálogo de classe (pergunta 3540), vence sozinho o monstro 973 da classe com o feitiço de classe de nível baixo (dois lançamentos de 3 PA, sem reescrever a vida do monstro) e, ao voltar ao NPC 843, conclui a missão e sobe de nível (spec 41 §26, spec 43).

A missão que exige outra também é jogada de ponta a ponta nesse servidor: num teste de sessão a 181 é concluída de verdade (começa no 856, fala com o 857, entrega 1 do item 8528 ao 858) e só então a 182, que exige a 181, começa no 859, entrega 1 do item 8529 e conclui — a corrente de pré-requisito é provada sem forçar o progresso (spec 41 §26, spec 31 §3).

O mesmo personagem recém-nascido encadeia os oito primeiros elos da tabela numa só sessão: das missões 172, 173, 174, 179, 180, 181 e 182 (sete) até a 183, que começa no 868 (pergunta 3706, resposta 3248) e, ao falar de novo com o 868, conclui a missão (`Im056`) e paga 20 de experiência (`Im08`), sem forçar o progresso (spec 41 §26, spec 31 §3, §18; teste `a_newborn_character_chains_the_first_eight_incarnam_quests`).

O NPC 810 (missão 151) usa o roteiro real do pacote, sem regra escrita no teste: a pergunta 3353 mostra as respostas 2987 (`M151`, começa a missão) e 2988, e a segunda abertura do diálogo marca a conversa 569 (spec 50, T194; teste `character_plays_quest_151_to_the_end_over_sockets`).

A luta da 172 também é provada contra um monstro que joga de verdade: num teste de sessão o 973 tem IA real (ia 1) e toma o seu turno em vez da IA em branco (0) — o personagem de nível baixo sobrevive ao turno do monstro e o derruba com o feitiço de classe, sem reescrever a vida do monstro (spec 31 §3, §11; spec 41 §26; teste `the_seeded_incarnam_catalog_wins_the_172_fight_against_a_monster_that_fights_back`).

A luta da 188 também é provada contra um monstro que joga de verdade: num teste de sessão o 999 tem IA real (ia 1) e toma o seu turno em vez da IA em branco (0) — o personagem de nível baixo sobrevive ao turno do monstro e o derruba com o feitiço de classe, sem reescrever a vida do monstro (spec 31 §3, §18; spec 41 §26; teste `the_seeded_incarnam_catalog_wins_the_188_fight_against_a_monster_that_fights_back`).

A luta da 172 também é provada com o feitiço de nível baixo da classe de teste do roteiro (breed 8, spec 31 §2): num teste de sessão um personagem de breed 8 nasce, começa a 172, vence sozinho o 973 (vida real 9) com três lançamentos de 3 PA do seu feitiço de classe (3 de dano cada, da tabela populada, sem reescrever a vida do monstro) e, ao voltar ao NPC 843, conclui a missão e sobe de nível — o caminho da classe é dirigido pela raça do personagem e pelo feitiço dela, não pela raça 2 usada nos outros testes (spec 41 §26; teste `the_seeded_incarnam_catalog_wins_the_172_fight_with_the_test_class_spell`).

A mesma luta da 172 é provada com a classe de teste do roteiro (breed 8) contra um monstro que joga de verdade: num teste de sessão o 973 tem IA real (ia 1) e toma o seu turno em vez da IA em branco (0) — o personagem de breed 8 sobrevive aos dois turnos do monstro e o derruba com três lançamentos de 3 PA do seu feitiço de classe (3 de dano cada, da tabela populada), sem reescrever a vida do monstro nem a sua (spec 31 §3, §11; spec 41 §26; teste `the_seeded_incarnam_catalog_wins_the_172_fight_with_the_test_class_against_a_monster_that_fights_back`).

A mesma luta, com a ficha e o feitiço de nível baixo da tabela (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `973:1:1571:100:-1:-1:-1:1` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1` (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1); `feiticos-classe.txt` `8:143:1:1`; `feiticos.txt` `143:1:4:1:1:1:100,1,2|5,1,-1` (4 PA, alcance 1, 1 a 2 de dano neutro) e `259:1:3:1:1:0:100,1,5` (o ataque do monstro, alcance 1). O mapa 10295 não fixa a casa do grupo (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 973 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida (spec 31 §2, §3, §11; teste `the_test_class_walks_the_fight_grid_to_the_973_and_wins_172`).

O mesmo caminho, do começo ao fim, com um personagem recém-nascido: um personagem novo (breed 8) é criado na conta, nasce no mapa de Incarnam, começa a 172 pelo diálogo de classe (pergunta 3540) e anda, na grade da luta, até a casa em que o 973 (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; `monstros.txt` `973:1:1571:100:-1:-1:-1:1`, `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`) foi colocado, sem reescrever a casa nem a vida do monstro; derruba-o com o 143 (1 a 2 de dano por lançamento, 4 PA) e, ao voltar ao NPC 843, conclui a 172 e sobe de nível — nada aqui é número escolhido no teste (spec 31 §2, §3, §52; teste `the_newborn_walks_to_the_real_973_and_wins_172_to_level_two`).

A primeira luta da 174 (um 976 sozinho) usa a ficha e o mesmo feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `976:1:1567:100:-1:-1:-1:5` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1` (vida 25, 4 PA, 2 PM, feitiços 212 e 213 no nível 1); `feiticos.txt` `212:1:3:1:5:1:101,1,-1|96,1,2` e `213:1:3:1:1:1:97,2,4`; o feitiço da classe 8 continua o 143 acima. O mapa 10338 não fixa a casa do grupo (`grupos-mapas.txt` começa `10338:3:1:0:5:` e lista `976,1` entre os candidatos, sem `@casa`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 976 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida; o objetivo 1741 fica feito e os outros três da 174 continuam abertos (spec 31 §3, §14; teste `the_test_class_walks_the_fight_grid_to_the_976_and_marks_174`).

A segunda luta da 174 (um 974 sozinho) usa a ficha e o mesmo feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `974:1:1572:100:-1:-1:-1:1` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1` (vida 10, 3 PA, 5 PM, feitiço 325 no nível 1); `feiticos.txt` `325:1:3:1:1:1:97,1,5` (3 PA, alcance 1, 1 a 5 de dano de terra); o feitiço da classe 8 continua o 143 acima. O mapa 10288 não fixa a casa do grupo (`grupos-mapas.txt` `10288:3:1:0:5:982,1|972,1|974,1|973,1`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 974 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida; o objetivo 1742 fica feito e os outros três da 174 continuam abertos (spec 31 §3, §14; teste `the_test_class_walks_the_fight_grid_to_the_974_and_marks_174`).

A terceira luta da 174 (um 971 sozinho) usa a ficha e o mesmo feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `971:1:1566:100:-1:-1:-1:3` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1` (vida 20, 5 PA, 3 PM, feitiço 247 no nível 1); `feiticos.txt` `247:1:3:1:1:1:97,1,4` (3 PA, alcance 1, 1 a 4 de dano de terra); o feitiço da classe 8 continua o 143 acima. O mapa 10277 não fixa a casa do grupo (`grupos-mapas.txt` `10277:3:1:0:5:972,4|972,5|972,3|971,4|973,3|972,1|973,2|972,2|973,5|971,2|971,3|984,5|971,1`, com `971,1` entre os candidatos, sem `@casa`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 971 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida; o objetivo 1743 fica feito e os outros três da 174 continuam abertos (spec 31 §3, §14; teste `the_test_class_walks_the_fight_grid_to_the_971_and_marks_174`).

A quarta luta da 174 (um 980 sozinho) usa a ficha e o mesmo feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `980:1:1561:100:-1:-1:-1:4` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1` (vida 10, 4 PA, 3 PM, feitiços 220 e 219 no nível 1); `feiticos.txt` `220:1:4:1:1:1:100,2,5|101,1,-1|127,1,-1` (4 PA, alcance 1, 2 a 5 de dano neutro) e `219:1:4:1:3:1:97,3,-1` (4 PA, alcance 1 a 3, dano de terra com mínimo 3 e máximo -1 na linha); o feitiço da classe 8 continua o 143 acima. O mapa 10303 não fixa a casa do grupo (`grupos-mapas.txt` começa `10303:3:1:0:5:` e lista `980,1` entre os candidatos, sem `@casa`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 980 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida; o objetivo 1744 fica feito e os outros três da 174 continuam abertos (spec 31 §3, §14; teste `the_test_class_walks_the_fight_grid_to_the_980_and_marks_174`).

A luta da 188 (um 999 sozinho) usa a ficha e o mesmo feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `999:1:1219:100:-1:-1:-1:1:0` (9 campos; o nono, a IA, é 0: passiva, como no servidor de referência); `monstros-fichas.txt` `999:1:1:10:0:0:0:0,0,0,0,0,0,0:` (vida 10, 0 PA, 0 PM, campo de feitiços vazio); `monstros-recompensas.txt` `999:1:0:0:0`; o feitiço da classe 8 continua o 143 acima. O mapa 10327, o da luta na §18, não tem linha em `grupos-mapas.txt` e nenhum grupo lista o 999, então a casa não vem da tabela. Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 999 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida; o objetivo 778, o único da etapa, fica feito, a missão fica concluída na hora da vitória (`Im056`) e paga os 25 de experiência (`Im08`), sem falar de novo com o 876 (spec 31 §3, §18; teste `the_test_class_walks_the_fight_grid_to_the_999_and_wins_188`).

A luta de grupo da 174 também é provada contra monstros que jogam de verdade: num teste de sessão os quatro (976, 974, 971 e 980) têm IA real (ia 1) e tomam o seu turno em vez da IA em branco (0) — o personagem de nível baixo sobrevive aos turnos dos monstros e derruba um por turno com o feitiço de classe, sem reescrever a vida dos monstros (spec 31 §3, §14; spec 41 §26; teste `the_seeded_incarnam_catalog_wins_the_174_fight_against_monsters_that_fight_back`).

A cadeia também é provada de ponta a ponta num só personagem recém-nascido: num teste de sessão um personagem novo (AA) nasce em Incarnam, começa a 172 pelo diálogo de classe, vence o 973 sozinho com o feitiço de classe real (sem reescrever a vida), conclui a 172 subindo de nível e, na mesma sessão, começa a 173 no NPC 846, entrega 3 do item 384 (120 XP + 150 kamas), passa para a etapa seguinte e descobre o 10307 a pé, concluindo a 173; ainda na mesma sessão, já no 10307, começa a 174 no NPC 847 (resposta de aceita, `Im054`), vence o grupo dos quatro monstros com o feitiço de classe de nível baixo e conclui a 174 (370 XP + item 8536); com a 174 concluída, começa a 179 no NPC 855 (pergunta 3636, resposta 3208), fala com os guardas 860, 861 e 862 e volta ao 855, concluindo a 179 (230 XP); com a 179 concluída, começa a 180 no 855 (pergunta 3637, resposta 3240, que exige a 179), fala com 858, 859 e 848 e volta ao 855, concluindo a 180 (150 XP + item 8535); com a 180 concluída, começa a 181 no 856 (pergunta 3646, resposta 9101), fala com o 857 e entrega 1 do item 8528 ao 858, concluindo a 181 (50 XP + 75 kamas), provando que a corrente de missões continua de verdade num só personagem até o sexto elo, sem forçar o progresso (spec 31 §3, §11, §13, §14, §16, §17; spec 41 §26; teste `a_newborn_character_chains_the_first_six_incarnam_quests`).

## 4. Protocolo usado em cada passo

- Criar personagem: `AA` (já no cliente). Entrar: `AS`, `GC1`.
- Andar e trocar de mapa: `GA001` com o caminho; troca de mapa pela casa de saída, `GKK`, depois `GDM`/`GDK` do novo mapa.
- Falar com NPC: `DC<id do ator no mapa>` → servidor responde `DCK<id>` e `DQ<pergunta>|<respostas>`; responder `DR<pergunta>|<resposta>`; fechar `DV`.
- Missões: `QL` lista; `QS<id>` passos; o servidor avisa progresso com mensagens de informação (`Im`) e manda a lista ao pedir.
- Luta: igual à especificação 30 (`GA`, `GKK`, `GT`, `GE`).
- Colheita e entrega: especificação 28 e diálogo de entrega do NPC.

## 5. Bloqueios conhecidos no canteiro

- **Monstros não aparecem** no servidor real (o carregamento dos grupos de monstros no mapa está desligado). Os passos 1, 3 e 11 dependem de vencer monstros: até isso mudar, o roteiro registra "bloqueado pelo servidor" e segue para o próximo passo que não depende de luta. A luta encenada do mapa 10277 (especificação 30) continua sendo a prova de luta.
- Itens a entregar (384, 289, 421, 311, 8528, 8529) vêm de monstros ou de colheita; sem monstros, só a colheita pode ser provada.

## 6. Como o roteiro registra

- Para cada passo: mapa e casa ao começar, mensagens enviadas, mensagens recebidas, mensagens que o cliente não entendeu (com amostra) e o resultado (feito, bloqueado, falhou).
- O cliente visual grava um quadro PNG por passo em `~/quadros/tutorial/<nn>-<passo>.png`, com o mesmo desenho da janela, sem abrir janela.
- Diferença em relação ao jogo oficial: qualquer mensagem não entendida, qualquer diálogo que não abre, qualquer missão cujo estado não aparece na janela de missões.

## 7. Gravação sem janela (feito)

- `client --headless SEG --enter --record PASTA [--every MS]`: roda o cliente sem abrir janela; `--enter` confirma sozinho a entrada, o servidor e o personagem (de novo a cada 3 s enquanto a tela não muda, para o servidor que ainda inicia); `--record` grava um PNG do mesmo quadro da janela a cada mudança de passo e, com `--every`, também a cada MS milissegundos (0 = só por passo); no fim, um quadro `-fim`.
- O passo é nomeado pela tela, o mapa, a pergunta do diálogo aberto e a fase e a vez da luta (ex.: `0005-game-mapa10277.png`, `game-mapa10295-pergunta3540`).

## 8. Diferenças achadas e corrigidas

- **Mensagens do servidor (`Im`) saíam cruas** no chat ("189", "0152 (...)"). O primeiro dígito do código é o tipo (0 informação, 1 erro, 2 JxJ) e o resto o número; o texto vem do idioma principal pela chave do tipo e do número, com `%1`, `%2`... trocados pelos parâmetros separados por `~`, sem marcação e em uma linha só. Sem texto conhecido, fica o código cru.
- **O servidor no ar ficava fora da tela**: a tela tem cinco lugares e a lista vinha com os fechados antes. Agora os servidores no ar vêm primeiro (sem mudar a ordem entre eles) e o escolhido por padrão é um que aceita a entrada.

## 9. Roteiro no cliente (feito para o começo)

- `client --headless SEG --enter --character NOME --script tutorial --record PASTA`: joga como jogador, só com cliques (casa do mapa, NPC, caixa da resposta no balão), uma tentativa a cada 2 s no máximo, 30 s por passo. Registra cada tentativa, cada passo cumprido e todo o tráfego (`>` enviado, `<` recebido); no fim, as mensagens não entendidas.
- Retoma de onde o personagem está: no mapa de uma saída, começa nela; no mapa a que uma saída leva, depois dela.
- O começo do tutorial (classe 8): saídas 10294 (casa 405) → 10327 (434) → 10273 (459) → 10337 (447) → 10258 (463) → 10295; falar com o NPC 843; responder 3135 à pergunta 3540 e 3120 à 3557; o diálogo fecha.
- Chegada real no mapa 10295: casa 218 (saída 10258 casa 463; tabela de saídas do pacote).
- **Provado contra o servidor real (23/11):** as cinco trocas de mapa e o diálogo inteiro; o servidor respondeu `Im054;172` (missão 172 começada) e tirou a marca de missão do NPC (`GX-|<ator>`).
- **Achado:** o mapa 10295 tem grupos de monstros (entre eles o modelo 973, alvo da missão da classe 8). Os monstros não aparecem em todos os mapas, mas aparecem neste; a luta do passo 1 é possível (a §5 vale para os mapas sem grupos).

## 10. Mais diferenças achadas e corrigidas

- `GX<clipe>|<ator>` (ou `-` no lugar do clipe) não era entendido: é o clipe extra sobre o NPC (as marcas de missão), que também vem no campo depois dos acessórios no `GM` do NPC. Agora o ator guarda o clipe e a mensagem o troca. O desenho da marca saiu na seção 21c.
- O chat do HUD mostrava as linhas mais antigas e cortava a mais nova (o aviso da missão começada não aparecia). A área de chat agora mostra as últimas linhas que cabem.

## 11. Luta da missão 172 e volta ao NPC (feito)

- Passo `Fight { monster }`: clica no grupo que tem o monstro; na luta, pronto no posicionamento e, na vez, o feitiço que alcança o inimigo mais perto, senão um passo na direção dele, senão passa; termina quando o mapa volta, com vitória ou derrota no registro. Passo `Leave`: clica no X do balão. `--from N` começa no passo N.
- **Provado contra o servidor real (23/11):** o personagem de classe 8 venceu o monstro 973 sozinho no mapa 10295 (o servidor mandou o objetivo cumprido, `Im055;172`, e o desafio cumprido, `GdOK21`); depois falou com o NPC 843, que respondeu com a fala final, e o servidor terminou a missão (`Im056;172`) com 105 de XP (`Im08;105`) e subiu o personagem ao nível 2 (`AN2`).

## 12. Diferenças achadas nesta parte e corrigidas

- **Clique num grupo de monstros não fazia nada** (o caminho até a casa ocupada falhava). Agora leva o personagem até o grupo, na casa dele ou na vizinha mais perto; o servidor começa a luta.
- **Depois do fim da luta o mapa não voltava**: o servidor espera o cliente criar o jogo de novo (`GC1`) depois do `GE`. O cliente agora manda `GC1` ao receber o fim de uma luta sua; o servidor falso passou a fazer igual (o mapa só volta depois do `GC`). O estado guarda a última luta terminada (`last_fight`), para o resultado não se perder quando o mapa chega junto do fim.
- **Marcas de plural nas mensagens** (`ponto{~ps}`): o número da mensagem decide; `{~p…}` só no plural, `{~s…}` só no singular, `{~f…}` some.
- **`AN<nível>` não era entendido**: guarda o nível novo e põe no chat o texto de nível novo do idioma (o jogo oficial abre um quadro; aqui é uma linha).
- **O roteiro clicava de novo na casa de saída com o personagem parado nela**, o que é um clique no próprio personagem e abre os Emotes (era o caso da volta anterior). O roteiro não clica mais na casa em que já está.

## 13. Missão 173 (em andamento)

- O item 384 da missão cai do monstro 971 (os grupos de Incarnam são sorteados por mapa entre os monstros que cada mapa aceita; o 971 entra nos mapas 10277, 10278, 10280, 10281, 10282, 10286, 10287, 10293 e outros).
- Passo `Collect { monster, item, count }`: luta uma vez atrás da outra até a bolsa ter a quantidade; sem grupo do monstro no mapa, luta contra o menor grupo (até dois monstros) de outro tipo, para o mapa repor grupos; se o personagem está na casa do grupo, primeiro sai dela (clicar ali seria clicar nele mesmo).
- Queda real da lã no 971 (`drops.txt`, `monstro:item:ação:condição:teto:chances por grau`): `971:384:-1::0:60,65,70,75,80`, ou seja 60 % no grau 1. Teste de cliente (`newborn_breed_8_plays_quest_173_to_the_end_over_sockets`): com a semente fixa do sorteio, o personagem de classe 8 precisa de 4 lutas contra grupos do 971 no mapa 10286 para ter as três lãs; o caminho de ida ao mapa 10307 é a cadeia real 10290 → 10286 → 10282 → 10281 → 10306 → 10307 (sem saída direta) e o diálogo do 846 é 3567/3150 → 3568/3152 → 3569/3154. A resposta que avança a etapa de descobrir o mapa (`A173`) não tem número real no teste (o servidor de referência avança sem resposta de diálogo); o teste usa o número sintético 9102. T189: o roteiro real do 846 no pacote (`bring:173;ask:3571`) avança a etapa ao entregar a lã, então o 9102 é só do teste e não falta dado real; o descobrir do 10307 já é real (coordenada 5,1, objetivo 750, igual ao script da referência).
- Rotas: 10295 → 10288 (casa 26) → 10290 (115); 10290 → 10286 (24) → 10282 (115) → 10281 (231) → 10306 (405) → 10307 (260); volta 10286 → 10290 (459).
- **Provado contra o servidor real (23/11):** caminho até o NPC 846, diálogo inteiro (3567/3150 → 3568/3152 → 3569/3154) e missão começada (`Im054;173`); caminho até o mapa 10307. Três lutas vencidas seguidas no mapa 10286 contra grupos de dois monstros (972 e 973), com itens ganhos; a quarta perdida. **Não provado:** o item 384 — nenhum grupo com o 971 apareceu no 10286 nesse tempo.
- **Erro do roteiro corrigido:** a retomada pulava um passo que não era saída (o `Collect`) quando o personagem estava num mapa de onde parte uma saída mais adiante. Agora só uma viagem que não começa no mapa atual é avançada.

- **Segunda tentativa (23/11): missão 173 concluída.** O `Collect` ganhou uma ronda de mapas (`roam`: 10286 → 10282 → 10281 → 10282 → 10286): sem grupo do monstro no mapa, vai para o próximo da ronda em vez de lutar contra outro grupo. Em duas lutas vencidas contra grupos com o 971 vieram as três lãs; a entrega no NPC 846 tirou os itens (`Im022;3~384`), cumpriu o objetivo e deu 150 kamas (`Im045;150`); a chegada ao mapa 10307 terminou a missão (`Im056;173`). O personagem subiu ao nível 3.
- A retomada passou a valer a cada passo: uma saída que não começa no mapa atual pula para a primeira saída adiante que começa nele ou leva a ele (a ronda pode terminar em qualquer mapa dela).
- **Aberto:** depois de uma derrota o servidor devolve o personagem ao mapa da estátua da classe, e o roteiro não tem o caminho de lá de volta (só pelo começo do tutorial).

## 14. Missões 174 (aceita) e 179 (concluída)

- 174: NPC 847 (10307, casa 294), pergunta 3573 → resposta 3156 (o pacote de dados só tem esse par; 3158, 3575 e 3159 não constam); o servidor confirma (`Im054;174`). As quatro lutas (monstros 976, 974, 971 e 980, cada um sozinho) ficam para outra volta.
- 179: NPC 855 (10307, casa 251), pergunta 3636 → resposta 3208. Guardas: 860 no mapa 10317 (casa 183), 861 no 10281 (casa 401), 862 no 10341 (casa 52); cada um responde com uma fala sem respostas e cumpre o objetivo (`Im055;179`); de volta ao 855, a missão termina (`Im056;179`). Rotas: 10307 → 10308 (376) → 10309 (455) → 10314 (453) → 10317 (451); volta 10317 → 10314 (16) → 10309 (18) → 10308 (20) → 10307 (363) → 10306 (247) → 10281 (392); 10281 → 10306 (405) → 10311 (455) → 10312 (456) → 10332 (453) → 10333 (452) → 10341 (457); volta 10341 → 10333 (22) → 10332 (17) → 10312 (18) → 10311 (19) → 10306 (20) → 10307 (260).
- **Provado contra o servidor real (23/11):** as 22 trocas de mapa, as quatro conversas e a missão 179 concluída; a 174 aceita.
- **Erro do roteiro corrigido:** uma resposta contava como dada sem diálogo aberto (com a conversa anterior pulada, as respostas "passavam" em 0 ms). Agora só conta depois do clique nela.

## 15. Lutas da missão 174 (em andamento)

- Os quatro monstros ficam em regiões diferentes: 980 em 10303 e 10306 a 10314; 971 em 10277 a 10293; 974 em 10288, 10290, 10295 e 10338 a 10351; 976 em 10338 a 10351. O roteiro passa por cada região com um passo `Hunt { monster, roam }`: luta só contra grupos com o monstro, roda pela ronda de mapas quando não há nenhum e termina com a primeira luta vencida contra um deles.
- **Achado:** os grupos de um mapa só mudam quando um deles é derrotado; rodar pelos mapas não traz grupo novo. Depois de uma volta inteira sem o alvo, o `Hunt` (e o `Collect`) luta contra o menor grupo do mapa para forçar a reposição.
- **Diferença corrigida:** o clique num grupo de monstros parava ao lado dele (o caminho mais curto entre a casa do grupo e as vizinhas), e o servidor só começa a luta quando o personagem pisa na casa do grupo. Agora o caminho vai até a casa do grupo; a vizinha só quando não há caminho até ela.
- **Não provado:** a luta contra o grupo do 970 começou e foi perdida (o personagem de nível 3 só tem feitiço corpo a corpo e o monstro fica longe). Nenhum dos quatro monstros foi vencido ainda.

- **Personagem de teste forte (pedido do autor, 23/11):** o personagem de classe 8 passou ao nível 200 pelo console de administrador do servidor (`BA<linha>`, nova mensagem do cliente; `headless-client --admin`), que aprende os feitiços da classe; pelo banco local, com o servidor parado: feitiços no nível 6 na barra, força 499 e 101 nos outros atributos, catorze itens de ponta vestidos (amuleto, dois anéis, cinto, botas, chapéu, capa, arma e seis Dofus) com cada atributo no máximo do modelo (penalidades no mínimo, dano da arma como no modelo), ponto de volta no mapa 10307.
- **Provado contra o servidor real:** com ele, as lutas contra o 980, o 971 e o 974 foram vencidas (`Im055;174` em cada uma). O 976 não apareceu nos mapas 10338 e 10339 em dez lutas de reposição (todas vencidas); falta procurá-lo nos outros mapas dele (10343, 10346, 10348, 10351).
- **Diferenças corrigidas:** o cliente não respeitava os limites do feitiço (lançamentos por turno, por alvo e espera entre turnos), que o jogo oficial usa para apagar o feitiço; agora a luta conta os lançamentos confirmados no meu turno e recusa antes de mandar. O roteiro prefere feitiços de dano, tenta cada feitiço no máximo duas vezes por turno e passa a vez depois de doze ações (um feitiço recusado pelo servidor era repetido para sempre).
- **Mensagem não entendida:** `OS+<n>|<itens>|<efeitos>` (bônus de conjunto de itens).
- **976 (23/11, segunda volta):** em duas voltas o 976 não apareceu nos mapas dele. Decisão: no canteiro, o roteiro pede um grupo pelo console de administrador (passo `Console("SPAWN 976,1,1")`, só no servidor de teste; a linha espera o mapa e o personagem parado). A luta foi vencida e o NPC 847 respondeu com a fala de missão concluída (3578). A mensagem de conclusão (`Im056;174`) não apareceu nesta rodada; o banco do servidor real não guarda missões na tabela de missões do personagem, então a conclusão fica confirmada só pela fala do NPC.
- **Diferença corrigida:** a resposta do console (`BAT<tipo>[|..||]<texto>`) não era entendida; agora vai para o chat.

A luta de um 972 sozinho usa a ficha e o mesmo feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `972:1:1570:100:-1:-1:-1:1` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1` (vida 15, 4 PA, 2 PM, feitiços 249 e 259 no nível 1); `feiticos.txt` `249:1:4:1:2:1:101,1,-1` e `259:1:3:1:1:0:100,1,5`; o feitiço da classe 8 continua o 143 acima. O mapa 10295 não fixa a casa do grupo (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`, com `972,1` entre os candidatos, sem `@casa`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 972 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida (spec 31 §3, §15; teste `the_test_class_walks_the_fight_grid_to_the_972_and_wins`).

A luta de um 982 sozinho segue o mesmo roteiro do 972, com a ficha e o feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `982:1:1564:100:-1:-1:-1:1` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1` (vida 10, 4 PA, 3 PM, feitiço 213 no nível 1); `feiticos.txt` `213:1:3:1:1:1:97,2,4`; `monstros-recompensas.txt` `982:1:50:50:70`; o feitiço da classe 8 continua o 143 acima (`feiticos-classe.txt` `8:143:1:1`). O mapa 10295 não fixa a casa do grupo (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`, com `982,1` entre os candidatos, sem `@casa`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 982 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida (spec 31 §3, §15; teste `the_test_class_walks_the_fight_grid_to_the_982_and_wins`).

A luta de um 984 sozinho segue o mesmo roteiro do 972, com a ficha e o feitiço de nível baixo (spec 41 §4l, §4m; spec 44 §1). Fontes, grau 1: `monstros.txt` `984:1:1573:100:-1:-1:-1:10` (8 campos, sem IA: a IA fica 0); `monstros-fichas.txt` `984:1:10:80:6:4:35:2,2,-10,-10,2,32,32:202@1,253@1` (vida 80, 6 PA, 4 PM, feitiços 202 e 253 no nível 1); `feiticos.txt` `202:1:4:1:1:1:100,4,9` e `253:1:3:1:5:1:112,6,15`; `monstros-recompensas.txt` `984:1:900:50:90`; o feitiço da classe 8 continua o 143 acima (`feiticos-classe.txt` `8:143:1:1`). O mapa 10286 não fixa a casa do grupo (`grupos-mapas.txt` `10286:3:1:0:5:973,3|973,2|972,4|972,3|972,2|972,5|984,1|973,4|973,1|972,1|971,2|971,5|971,3|971,4|973,5|971,1`, com `984,1` entre os candidatos, sem `@casa`). Num teste de sessão o personagem de breed 8 anda, na grade da luta, até a casa em que o 984 foi colocado (a casa do monstro não é reescrita) e o derruba com o 143, sem reescrever a vida (spec 31 §3, §15; teste `the_test_class_walks_the_fight_grid_to_the_984_and_wins`).

A IA do 973 da ficha: `monstros.txt` não traz o nono campo, então a IA fica 0 (o *fallback* que não joga, spec 44 §1). No servidor de referência o 973 recebe **IA 1**: o grau traz o modelo, e o modelo do 973 traz o número 1 (spec 44 §1). Por isso o 973 da ficha usa a IA 1 na luta (nono campo `ia`, spec 44 §1), com a ficha real (vida 15, 4 PA, 2 PM, feitiços 250 e 259 no nível 1; `monstros-fichas.txt` `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`) e o tipo do feitiço 259 (ataque, tipo 0) de `feiticos-tipos.txt` (spec 44 §28). Num teste de sessão o 973 toma o seu turno e lança o 259 (1 a 5 de dano, `feiticos.txt` `259:1:3:1:1:0:100,1,5`) contra o personagem, que anda até ele pela grade da luta e o derruba com o 143, sem reescrever a casa nem a vida do monstro (spec 31 §3, §11; teste `the_test_class_walks_the_fight_grid_to_the_973_and_wins_172`).

A mesma IA vale para os monstros 976, 974, 971 e 980 da 174 (§14) e o 999 da 188 (§18): no servidor de referência cada um recebe **IA 1** (o grau traz o modelo, e o modelo traz o número 1, spec 44 §1), então cada ficha usa a IA 1 na luta (nono campo `ia`, spec 44 §1), com a ficha e o feitiço de nível baixo reais (spec 41 §4l, §4m). Uma linha de dado por monstro, grau 1: `monstros.txt` `976:1:1567:100:-1:-1:-1:5:1` (ficha `976:1:5:25:4:2:20:5,-9,-9,10,1,0,0:212@1,213@1`); `974:1:1572:100:-1:-1:-1:1:1` (ficha `974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1`); `971:1:1566:100:-1:-1:-1:3:1` (ficha `971:1:3:20:5:3:10:0,0,0,0,0,1,1:247@1`); `980:1:1561:100:-1:-1:-1:4:1` (ficha `980:1:4:10:4:3:10:5,-10,5,-10,5,0,0:220@1,219@1`); `999:1:1219:100:-1:-1:-1:1:1` (ficha `999:1:1:10:0:0:0:0,0,0,0,0,0,0:`, sem feitiço). Num teste de sessão cada um toma o seu turno em vez da IA em branco (0), e o personagem anda até ele pela grade da luta (spec 31 §3, §14, §18; teste `the_sheets_976_974_971_980_and_999_take_their_turn`).

A luta de grupo do mapa 10295 (`grupos-mapas.txt` `10295:3:1:0:5:974,1|973,1|972,1|982,1`, com os quatro entre os candidatos, sem `@casa`) também é provada: num teste de sessão um personagem recém-nascido (breed 8, nível 1) anda até o grupo pela grade da luta e luta contra os quatro; no servidor de referência cada um recebe **IA 1** (nono campo `ia`, spec 44 §1; spec 31 §165, §167), com as fichas reais (grau 1: `974:1:1:10:3:5:0:10,10,0,0,-10,1,1:325@1`; `973:1:1:15:4:2:15:2,-10,-8,-8,2,0,0:250@1,259@1`; `972:1:1:15:4:2:15:2,1,-5,-5,1,0,0:249@1,259@1`; `982:1:1:10:4:3:0:-10,1,1,-5,2,2,2:213@1`) e o feitiço de classe 8 continua o 143 acima. O personagem de nível 1 **perde** a luta (o teste afirma a derrota: `GE`, a perda de 10 de energia do nível 1 e 1 ponto de vida restante; spec 41 §15), sem reescrever a vida nem a casa dos monstros. **O que falta para vencer:** mais **nível** (a vida e os PA sobem com o nível, spec 41 §4n), um **feitiço** mais forte (o 143 faz só 1 a 2 de dano por lançamento, 4 PA) e **itens** de equipamento (bônus de vida e de atributos, spec 48) — nada disso o personagem recém-nascido tem (spec 31 §3, §15; teste `the_test_class_walks_the_fight_grid_to_the_10295_group_and_loses`).

**Nível mínimo para vencer o grupo (T022):** um teste de sessão leva o personagem de classe 8 do nível 3 ao nível desejado lutando contra o 973 sozinho (regra de XP da spec 41 §4n, com o grupo reposto entre as lutas), gasta todo o capital em vitalidade (`AB11`, spec 42 §3) e um ponto de feitiço no 143 (`SB143`, nível 2 como a spec 41 §4l cita; do nível 3 do 143 não há linha citada) e luta o grupo do 10295 sem mexer em vida nem casa. **No nível 4 ele vence** (o nível 3 perde, como acima): o nível mínimo é 4. Com a vida recuperada entre as lutas pela regra da spec 41 §15b (o relógio do teste avança 10 minutos entre uma luta e outra, em pé), os níveis 5, 6, 7 e 8 também vencem (resultado do teste: 4 a 8, todos vencem). O grupo repõe numa casa livre, nunca na casa do personagem (spec 41 §25). A tabela de XP do teste é a real (`experiencia.txt`, spec 41 §4n): o personagem parte do piso de 650 XP do nível 3 e precisa de 1500 para o nível 4.

## 16. Missão 180 (concluída)

- NPC 855 (10307): pergunta 3637 → resposta 3240 (fala 3681 sem respostas; fecha pelo X). Pessoas a visitar: 858 (10286, casa 269), 848 (10302, casa 220; duas falas seguidas), 859 (10317, casa 208); de volta ao 855, missão concluída com um item de recompensa.
- **Provado contra o servidor real (23/11):** `Im054;180`, três `Im055;180`, `Im021;1~8535` e `Im056;180`.
- **Achado:** no mapa 10302, o servidor corta o caminho antes da casa 281, que tem um objeto de cenário (gráfico 2895) sem a marca de interativo, mas que o servidor conta como obstáculo, e depois recusa o mesmo caminho (`GA;0`). O cliente oficial, que também anda pelo campo de movimento da casa, cairia no mesmo corte; o cliente não muda. O roteiro, como um jogador, faz um desvio por uma casa a três passos depois de três tentativas sem sair do lugar.
- **Diferenças corrigidas:** `OS` (bônus de conjunto: peças vestidas e efeitos em vigor, por conjunto) agora é entendido; as mensagens de item recebido ou perdido e de missão nova, atualizada ou concluída mostram o nome do item e da missão em vez do número.

## 17. Missão 181 (concluída)

- NPC 856 (10295, casa 214): 3646 → 3213, 3647 → 3216, 3648 → 3217, 3649 → 3218, 3650 → 3219, 3651 → 3221, 3652 → 3222 (aceita). NPC 857 (10297, casa 220): 3655 → 3223, 3656 → 3224, 3657 → 3226 (entrega a receita, item 8528). NPC 858 (10286): a receita sai da bolsa e a missão termina.
- **Provado contra o servidor real (23/11):** `Im054;181`, `Im021;1~8528`, `Im022;1~8528`, `Im045;75`, `Im056;181`.
- **Achado:** o servidor para o personagem em qualquer casa de saída que o caminho atravesse e o leva para o mapa dela (no 10286, a casa 225 leva a Astrub). O roteiro tem a lista das casas de saída dos mapas da ilha (só números) e, quando o caminho direto passa por uma saída que não é a do passo, clica antes numa casa de um caminho que as evita.
- **Diferença corrigida:** `IC<x>|<y>` (bússola apontando o mapa seguinte; `IC|` apaga) agora é entendida e guardada.
- **Anotado:** o mapa 10337 (missão 183) não tem caminho pelas saídas do lado leste da ilha; só pelo oeste (estátuas). Para o canteiro, usar o `TP` do console.

## 18. Missões 183 e 188 (concluídas)

- O lado oeste da ilha (mapas 10273, 10327, 10331, 10337 e as estátuas) não se alcança pelas saídas do lado leste (várias saídas de lá são de mão única). No canteiro, o roteiro usa o `TP` do console de administrador para ir a 10337, 10331 e 10327.
- 183: NPC 868 (10337, casa 225): 3706 → 3248 (começa), 3707 → 3249, 3708 → 3251, 3709 → 3253 (termina, com 20 de XP). O 868 tem roteiro: o roteiro pergunta 3706 sem olhar as condições das linhas do pacote (sozinhas, `QE!=183` e `QT==183` levariam o personagem novo à 3707, sem começar a missão); `NPC` e `Ce` nas condições do pacote só valem em mapas fora de Incarnam (NPCs 439, 748 e 754).
- 188: NPC 876 (10331, casa 236; também em 10327, casa 277) começa a missão ao falar (3771 → 3398); vencer sozinho o 999 (grupo fixo de 10327, casa 308, grau 5, `grupos-fixos.txt`; objetivo real 778, o único da etapa 358); a vitória conclui a missão (055, 056) e paga os 25 XP, sem objetivo de falar (o pacote não tem nenhum, nem a referência marca um); de volta ao 876, a fala de concluída (3773). Os mapas 10327 e 10331 trazem células de fim de movimento que teletransportam; 10331 tem saída real vinda de 10300 (casa 434).
- **Provado contra o servidor real (23/11):** `Im054;183`, `Im055;183`, `Im056;183`, `Im054;188`, `Im055;188`, `Im056;188`.
- **Roteiro:** um `Hunt` sem ronda luta logo contra o menor grupo quando o alvo não está no mapa (antes ficava parado).

## 19. Entregas 182, 184 e 185 (concluídas)

- 182: depois da 181, o NPC 857 (10297) tem outra conversa: 3660 → 3227, 3661 → 3229, 3662 → 3230, 3663 → 3231; entrega o item 8529 e começa a missão. O NPC 859 (10317, casa 208) recebe o item e responde 3666 (resposta 3232 fecha). Rota 10297 → 10344 → 10343 → 10338 → 10332 → 10319 → 10317.
- 184: NPC 869 (10282, casa 433): 3710 → 3262, 3724 → 3269, 3723 → 3263, 3725 → 3266 (aceita). Entregar 6 do 289 e 6 do 421; recompensa: 2 do 6897 e 1 do 8537.
- 185: NPC 870 (10258, casa 271): 3718 → 3258 (aceita). Entregar 4 do 311; ao falar de novo, 3719 → 3259.
- **Decisão (canteiro):** os itens da 184 e da 185 vêm de colheita com profissões que o personagem de teste não tem; o console de teste os dá (`ITEM`) e a entrega é jogada. A colheita contra o servidor real continua não provada.
- **Provado contra o servidor real (23/11):** `Im054/055/056` das três missões, com os itens saindo da bolsa (`Im022`) e as recompensas (`Im021`, `Im045`). O desvio do roteiro destravou um caminho cortado no caminho para o 10317.

## 20. Últimas missões da ilha

- 189: NPC 879 (10354, casa 241): 3791 → 3328, 3792 → 3330 (aceita, `Im054;189`); o objetivo é ter um amigo na conta. O pedido de amizade a um personagem da mesma conta é recusado (`FAEf`) e o NPC responde 3795; **não fecha** no canteiro sem uma segunda conta. No servidor em Rust (volta T112): uma etapa (361, objetivo 782 `Later`, 20 de XP, sem pergunta); a resposta 3330 começa a missão sem exigir amigo (como o script de referência) e o diálogo seguinte, com `friends:1` (regra `open:189+friends:1`), marca o objetivo e mostra 3793; sem amigo mostra 3795 e a missão fica aberta. Teste de socket com duas contas: `newborn_breed_8_plays_quest_189_with_a_friend_over_sockets`.
- 191: NPC 880 (10303, casa 225): 3798 → 3335, 3801 → 3333; o próprio NPC começa a luta contra o 1002. Vencida; `Im056;191`. No catálogo do servidor (volta T062): uma etapa (363) com o objetivo 786, vencer um 1002 sozinho, 500 de XP e o item 8534; o nível mínimo do jogo não é verificado.
- 193: NPC 884 (10332, casa 387): 3813 → 3349; o NPC começa a luta contra o 984. Vencida; ao falar de novo (3815), `Im056;193`.
- 198: vazia no servidor (marcada como a fazer); fora.
- 199: NPC 887 (10304, casa 283): 3832 → 3363; entregar 2 do 884 (pelo console de teste); `Im056;199`, 75 kamas.
- 200: NPC 891 (10273, casa 222, lado oeste, pelo `TP`): 3850 → 3389, 3851 → 3391, 3852 → 3393, 3853 → 3394; `Im056;200`. No catálogo do servidor (volta T062): uma etapa (373, pergunta 3854) com o objetivo 811, que só o roteiro do NPC 891 conclui (`obj:200:811`), e 10 XP de recompensa.
- **Achado:** a saída do mapa 10280 para o 10303 (casa 347) cai numa casa que o mapa do cliente não deixa andar; o roteiro vai pelo 10306 (casa 22).
- Passo novo do roteiro: `Friend(nome)` pede amizade como a janela de amigos.

## 21a. Diferenças de tela corrigidas (voltas 52 e 53)

- A marca `//` da frente dos nomes de subárea sai ao ler o idioma (`player_name`, em `retro-data/src/typed_lang.rs`); o topo da tela mostra "Incarnam (Saída do Templo) [0,3]" no mapa 10295. A emote que o idioma não nomeia (32) fica com rótulo vazio em vez de `[texto 32]` (`emote_name`, em `retro-game/src/character.rs`). Testes novos nos dois crates.
- Linhas longas do chat quebram em várias linhas dentro da largura da caixa, e as mais novas continuam embaixo (`break_line` e o desenho do `ChatArea`, em `retro-game/src/template.rs`; a janela de linhas do chat passou de 5 para 20, em `retro-game/src/ui.rs`). Teste novo em `retro-game/tests/real_server_differences.rs`.
- Vida com quatro dígitos na barra de jogo: a caixa do rótulo da vida (texto editável do coração) é mais larga que a arte do coração, então o número saía da figura. Agora a largura da arte mais larga do coração (`clipe`, no molde `Heart`, função `art_width` em `retro-game/src/template.rs`) limita a caixa, centrada no coração (`Fill::Width`, `narrow`, preenchido em `game_bar_from_pack` de `retro-game/src/ui.rs`); o rótulo então desce de tamanho pela regra de `fit_size`. Teste em `retro-game/tests/real_server_differences.rs` (`the_life_number_is_kept_within_the_heart_art`). Quadro conferido: o número de 3311 cabe no coração em tamanho 15.

- Quadrado vermelho em volta do coração (volta 60, mapa 10295): a arte do coração tem a forma de uma máscara (o clipe `simbolo-1260`, com `mascara_ate` 7 no molde `Heart`), e a máscara era só uma caixa. O preenchimento vermelho é o retângulo de arte "Rectangle" (cor 216,1,1, escala 0,4 × -0,36 no molde), que saía pelos cantos. Agora a máscara com arte vale pela forma da arte: cada peça sob ela só aparece onde a arte da máscara é opaca (`Piece.shape` em `retro-game/src/scene.rs`, leitura no `silhouette` de `retro-game/src/compositor.rs`; a máscara se monta em `template` de `retro-game/src/template.rs`, com `art_piece` separado de `art`). A altura do preenchimento segue a vida: o jogo põe `Fill::Gauge` (vida atual / máxima) no papel `Role::Gauge(gauge::LIFE)`, no caminho `_hHeart/@5` (`retro-game/src/ui_roles.rs`, preenchido em `game_bar_from_pack` de `retro-game/src/ui.rs`), e a arte da barra cresce a partir da base. Teste: `a_silhouette_hides_the_piece_where_its_art_is_transparent` em `retro-game/src/compositor.rs`. Quadro volta 61 conferido: o coração sai inteiro vermelho, sem cantos, e o 3311 continua dentro dele. Não provado: a altura pela vida (nenhum quadro sem servidor tem vida parcial) e a barra parcial num teste sintético. (Os dois foram provados na volta 63, logo abaixo.)

- Altura pela vida, volta 63: o preenchimento do coração é um molde composto (`Rectangle` com um filho de arte), e o `Fill::Gauge` só valia para peça de arte direta, então a vida parcial não mudava a altura. Agora o composto que recebe o `Fill::Gauge` no próprio caminho cresce a partir da base: a arte escala em torno da borda da base (embaixo, quando a escala é negativa) e a base não sai do lugar (`gauge_piece` e o campo `gauge` do `Pass`, em `retro-game/src/template.rs`). Teste `the_heart_fill_grows_from_its_base` em `retro-game/tests/real_server_differences.rs`. Quadro de luta com 1200 de 3311 (`luta-10295-turno.png`, em `~/quadros/volta63`, quadro de mapa sem mudança): o vermelho ocupa as últimas ~13 de ~36 linhas do coração e o topo fica dourado. Não provado em quadro real: 0% e 100%.

- Tela de entrada e escolha de servidor (volta 67, sem servidor ligado): o botão "Registrar" saía desalinhado do botão OK. A faixa laranja (`_mcSubscribe`) é um quadro só, sem outro quadro em que pousar, e o molde não confere a âncora dela (`ancora_conferida` falso): desenhada, a faixa fica 46 pixels à esquerda do rótulo. Como "Registrar" é a oferta de cadastro do site, e o jogo offline não tem para onde mandar o jogador, a faixa e o rótulo ficam escondidos (`UI_Login` em `retro-game/src/ui_roles.rs`; o texto saiu de `texts.rs`). Teste `login_hides_the_registrar_offer` em `retro-game/tests/pack_ui.rs`. Na escolha de servidor, clicar num cartão vazio (sem servidor) tirava a marcação do servidor escolhido, e "Selecionar" não fazia nada: agora o clique no cartão vazio não muda a escolha (`click` em `retro-game/src/ui.rs`). Teste `servers_are_chosen_by_the_card_box` no mesmo arquivo. Não feito: duplo clique para entrar (o núcleo entra só com "Selecionar"); o botão "Criar um personagem" aparece na tela de servidor mas não tem papel nela.

## 21a-2. Entrada, servidores e criação (volta 68)

- **Registrar.** A oferta volta a aparecer na tela de entrada: é o botão de criar conta, e o autor quer que exista. A faixa `_mcSubscribe` (um quadro só, folha `simbolo-798`, âncora não conferida) saía 46 px à esquerda do rótulo, porque o pacote desenha a peça deslocada pela âncora. O deslocamento medido é `REGISTER_BAND_SHIFT` em `retro-game/src/ui_roles.rs`, aplicado por `Fill::Shift` em `retro-game/src/template.rs`: a faixa fica centrada sob o rótulo e o texto aparece em cima dela (quadro `tela-entrada.png`). O clique no botão só guarda a intenção (`register_requested`). **Pendente, decisão do autor:** criar conta no jogo offline (não há site).
- **Vantagens da Assinatura** continua na tela de entrada, como pediu o autor.
- **Marca de servidor.** A marca vai ao primeiro servidor disponível (estado 1), na ordem que o servidor manda, e não ao primeiro da lista; o servidor salvo só vale se estiver disponível (`first_online` e `AccountServers` em `retro-game/src/ui.rs`). Clicar num cartão fechado não muda a marca, e "Selecionar" num fechado não pede entrada (`server_click`, `select_server`).
- **Duplo clique.** Dois cliques no mesmo cartão disponível em até 400 ms entram, como "Selecionar" (`DOUBLE_CLICK_MS` e `event_at`; a casca usa `event`, com o relógio real).
- **Criar um personagem.** Com um servidor disponível marcado, o botão escolhe esse servidor e, quando a lista de personagens chega, abre a criação (`create_after_select`, em `CharacterList`). Num servidor fechado não pede nada.
- **Ilustração dos cartões.** O pacote de interface em `~/DofusDados` não traz as artes dos servidores: não há pasta de artes de servidores, e `interface/clips` tem só `challenges`. Por isso os cartões saem sem figura. Não feito: extrair essas artes do cliente oficial e conferir o id de cada uma.
- Testes em `retro-game/tests/pack_ui.rs`: `login_keeps_the_registrar_band_under_its_label`, `registrar_click_keeps_the_intention`, `the_server_list_opens_on_the_first_one_up`, `a_closed_server_card_cannot_be_chosen`, `a_double_click_on_a_server_enters_it_in_time_only`, `create_character_opens_the_creation_after_the_chosen_server`, `create_character_on_a_closed_server_asks_for_nothing`. `servers_are_chosen_by_the_card_box` foi ajustado ao cartão fechado que não recebe a marca.

## 21. Diferenças anotadas, ainda abertas

- Nenhuma aberta nesta seção. O quadro de subida de nível foi feito (ver 21d).

## 21d. Quadro de novo nível (24/11)

- **De onde vem.** `AN<nível>` (`LevelUp`): o estado guarda o nível em `level_up` e o cliente abre o quadro até o botão
  "OK" ser clicado. A linha no chat continua como antes.
- **Molde.** O pacote não tem molde próprio de subida de nível (conferido por nome: nada com `Level`, `Up`, `Gain`,
  `NewLevel`, `Popup`). Há o molde genérico `UI_AskOk` (botão OK), mas o cliente ainda não o abre em janela. Então o
  quadro é desenhado à mão (`dialog::draw_level_up`), na caixa do diálogo, com o título e o botão do `texts.rs` e o
  texto do `NEW_LEVEL` do idioma (com `%1` trocado pelo nível e os parágrafos mantidos). **O jogo oficial usa outra arte.**
- **Clique.** O botão "OK" fecha o quadro. Um clique fora dele segue o caminho normal (o quadro não tranca a tela).
- **Quadro.** `mapa-10295.png` com um NPC de teste ao lado do personagem, lido com recorte ampliado: a última linha verde do "!" fica na linha 174 e a primeira linha de arte da cabeça na 177; entre elas, duas linhas vazias (175 e 176). Antes deste ajuste, a primeira versão (só o topo visível) deixava três linhas vazias, porque a base da marca ainda contava a linha transparente de baixo do próprio quadro.
  do quadro, então os outros quadros não mudam (o teste `tests/shot.rs` ganhou o nome `nivel.png`).
- **Teste.** `real_server_differences.rs::a_new_level_opens_a_box_that_its_ok_button_closes`.
- **Não feito.** Não visto contra o servidor real; o jogo oficial pode mostrar um quadro com outra arte e outra posição.

## 22. Colheita contra o servidor real (volta 56)

- Números usados: NPC 849 no mapa 10302 (casa 293); perguntas e respostas 3596→3182, 3597→3185, 3599→3190; console
  `TP 10302 18` para chegar ao NPC; mapa com trigo 10312 (trigo nas casas 65, 78 a 81, 94, 110, 123, 136 a 139, 153,
  168, 182, 196), `TP 10312 77` (casa andável ao lado do trigo); habilidade 45 (ofício 28); item do trigo 289.
- Passos novos no roteiro: `Console`, `Talk`, três `Answer`, `Leave`, `Console`, `Harvest { item: 289, count: 3 }`.
  O `Harvest` clica na casa de objeto mais perto que o personagem sabe usar agora e espera a bolsa ter a quantidade.
- Resultado contra o servidor real:
  - Ofício aprendido: "Você aprendeu a profissão: 28." e "Você recebeu 1 'Gadanha de Fazendeiro Aprendiz'" (quadro
    `~/quadros/volta56/0012-game-mapa10312.png`).
  - O `TP` funcionou nos dois mapas. O `JS` do servidor traz o ofício 28 com a habilidade 45.
  - A caminhada até a casa do trigo foi aceita (`GA0`), mas o pedido `GA500 78;45` não teve resposta de colheita: o
    servidor não mandou o `GA` de tipo 501 (começo do uso), só um `BN`, e nenhum trigo entrou na bolsa.
  - Hipótese mais provável: o servidor exige a ferramenta (a gadanha) equipada, e o cliente ainda não sabe equipar
    item (não há mensagem de mover item para a fenda de arma). Não foi provada: não há como ver a regra do servidor.
- Volta 57: passo `Goal::Equip { model: 8540, position: 1 }` (gadanha na posição da arma) provado contra o servidor real:
  o cliente pede `OM70|1`, o servidor confirma com `OM70|1` e devolve a espada para a bolsa (`OM23|`). Passo feito em
  42 ms. Teste no servidor falso (`equip_wears_the_bag_item_at_the_position`) passa.
- Colheita ainda não provada na volta 57: o `TP 10312 77` não rodou porque o mapa 10312 não carrega do pacote de
  dados (`mapas/10312_*.txt` não lê o `mapData`, e o mesmo vale para os outros mapas testados). Sem mapa, o `Console`
  não sai e o `Harvest` não começa. Próximo passo: refazer o pacote de dados com os mapas decifrados e repetir o
  `Harvest` a partir do passo 258 (TP) do roteiro.
- Na colheita, o servidor mandou quatro mensagens que o cliente não entendia: `EW` (artesão público de uma profissão
  ligado ou desligado), `JO` (opções e lugares públicos de uma profissão), `OT` (ferramenta de profissão na mão) e `Oa`
  (o que um ator veste).
- As quatro agora são lidas e escritas de volta, e o estado guarda cada uma (`public_craftsman`, `job_options`,
  `job_tool` e os acessórios do ator).
- O `Oa` troca os acessórios do ator do mesmo jeito que o `GM` os lê; a tela ainda não mostra nada disso.
- Testes novos em `crates/retro-game/tests/real_server_differences.rs`.

## 21b. Ilustração dos servidores (23/11)

- O perfil `ilustracoes` gerou `ilustracoes/<sub>/<n>/` no pacote; os servidores estão em `ilustracoes/servers/<id>`.
- Cada cartão da tela de servidores desenha a ilustração do seu servidor na caixa `GAPILoader` (`_css<i>/GAPILoader#0`, em `ui_roles.rs`), por `windows::server_art` (frame 0 da animação `raiz`, origem no canto da caixa, sem centralizar nem escalar).
- Quadro com o pacote real: 601, 612, 613 e 614 com arte; 616 sem arte e sem figura.
- `client --shot ... --only servidores` grava só os quadros cujo nome contém a palavra (o quadro ainda é calculado por inteiro).
- Destaque do cartão escolhido: o `clipe#1` do molde `ChooseServerSprite` (`ui_roles::SERVER_SLOT_HIGHLIGHT`) aparece só no cartão escolhido; os outros o escondem (`ui_roles::server_card_hides`, com teste). A moldura fina amarela antiga saiu. Quadro com o pacote real: o 601 escolhido mostra a borda verde do molde, os demais não.

## 21c. Marca de missão sobre o NPC (24/11)

- **De onde vem.** O `GM` do NPC traz, depois dos acessórios, o clipe extra (`GX<clipe>|<ator>` troca depois; `GX-|<ator>` tira). No servidor real, a tabela de missões dá três números: 4 (missão simples disponível, "!" verde), 6 (missão da conta, "!" roxo) e 7 (missão repetível, "!" azul). O servidor só manda marca para missão que o jogador ainda pode aceitar; ao aceitá-la, a marca some (`GX-`). Não há "?" de entrega neste servidor: a interrogação do Retro não aparece aqui.
- **Arte.** O clipe 4 é `clips/extra/4.swf` do cliente oficial (uma animação `raiz`, 60 quadros por segundo, quadros repetidos). Convertido com o perfil `interface` (`--so clips/extra`) para `~/DofusDados/interface/clips/extra/<n>` (família `icones`). Os clipes 0 a 3, 8 a 10 são ícones de ofício, não marcas; o 5 (estrela branca com "!" azul) não é usado pelo servidor.
- **Desenho.** `render2d::quest_mark`: a marca fica centrada sobre o NPC. O ponto de medida não é o quadro da figura, que tem margem transparente acima da cabeça, e sim a primeira linha com arte visível (`Resources::visible_rows`: alfa acima de 16, medida uma vez por quadro e guardada no cache). A base da marca também conta só até a última linha visível do seu próprio quadro, e fica 2 pixels acima da cabeça. Sem figura, cai sobre a casa. Só para `ActorKind::Npc` com clipe. A marca usa o relógio do ator, então pisca no ritmo da animação.
- **Testes.** `retro-game/tests/quest_mark.rs`: NPC com clipe 4 tem uma peça da marca, centrada e 2 pixels acima da figura; NPC sem clipe não tem; `GX4|-1` põe a marca e `GX-|-1` tira. Pacote sintético ganhou `interface/clips/extra/4` (um quadro).
- **Quadro.** `mapa-10295.png` com um NPC de teste ao lado do personagem: o "!" verde aparece sobre a cabeça do NPC e não sobre o personagem (que tem o nome escrito). A marca fica um pouco alta (cerca de 6 pixels visíveis), aceitável para o primeiro passo.
- **Não feito.** Ainda não foi visto contra o servidor real (a marca de uma missão disponível de verdade); cores roxa e azul só pelo código do servidor, não pelo quadro; o "?" de entrega não existe neste servidor.

**Masmorra com o grupo real (T098):** o teste `newborn_breed_8_walks_the_first_dungeon_with_the_pack_groups_over_sockets` leva o personagem de classe 8 ao nível 14 lutando nos grupos reais de Incarnam, gasta o capital em força e os pontos de feitiço no 141 (`SB141`, custo igual ao nível atual; o nível 5 custa 3 PA e dá dois lançamentos por turno, o nível 4 custa 4 PA e dá um) e vence as salas 10360 e 10361 pelo socket com os dados reais; a sala 10362 ainda perde nos níveis 14 e 16. A tabela `feiticos.txt` não traz nível mínimo de personagem por nível de feitiço, então o servidor não impõe essa regra.

## 23. Saída de Incarnam para Astrub (T137)

- **Achado:** o mapa 666 é um mapa de moderação e nada leva a ele; a ligação `666:268>7411:311` é só do comando do console `ASTRUB`. A ligação `10286:225>2196:328` está certa (vem do script do mapa 10286; 2196 é um mapa de Astrub, não erro do conversor).
- **Saída real 1, por NPC:** o NPC 888 (mapa 10318, casa 198) leva o personagem, na resposta 3373 da pergunta 3840, à estátua de classe em Astrub (um destino por classe; classe 8: 7427 casa 267). A resposta é uma ação complexa (`X`) no `dialogos.txt`, por isso o gerador de roteiros passou a emitir uma regra `breed:<classe>` com `tp:` por classe em `roteiros-npc.txt` (12 regras, NPC 888). A posição salva e a animação de saída não são reproduzidas.
- **Saída real 2, por casa:** em 10318, as casas 198 e 320 levam a 7395:371 (Astrub); em 7395, a casa 260 leva a 7411:262 (mapa do zaap). Ao chegar a 10318 pela casa 320 o personagem já está numa casa de saída: é preciso sair dela e voltar.
- **Provado pela rede:** `newborn_breed_8_walks_the_real_exits_from_incarnam_to_astrub_7411_over_sockets` (do mapa de nascimento a 7411 só pelas saídas reais, sem console) e `newborn_breed_8_leaves_incarnam_through_npc_888_over_sockets` (a resposta 3373 leva a 7427).
- **Luta em Astrub (T142):** `newborn_wins_a_real_astrub_group_with_xp_and_drop_over_sockets` sai de 7411 pela saída real 22, entra em 7410 e vence o grupo mais fraco da linha real (491 grau 2, 491 grau 5 e 236 grau 5) com o feitiço 141 no nível 5 (estado a que a caminhada da masmorra chega; um personagem de nível 1 perde para todo grupo de 7410). O fim da luta traz experiência e objeto e a mochila recebe `OAKO` ou `OQ`.

## 24. Missões em lote no motor (T273, 17/12)

O teste `the_real_pack_quests_play_to_the_end_at_the_engine_level` (crate `game-server`, só com `DOFUS_RETRO_DADOS`) monta o catálogo como o servidor (as missões escritas à mão, depois `missoes.txt`) e joga as 362 missões do começo ao fim chamando o motor direto (`begin`, `talk`, `deliver`, `defeat`, `arrive`, `answer`, `complete`, `advance`), sem soquete: os itens vêm dados, os grupos de monstros contam como derrotados e um objetivo de roteiro (`Complete` em `roteiros-npc.txt`) conta como cumprido pelo roteiro. Roda em menos de um segundo. Resultado: **320 de 362 cumpridas**.

Mudanças do motor que levaram de 3 a 320 (a primeira medição, sem os tipos novos, deu 168):

- **Tipo 12 (almas) e tipo 2 (mostrar item)**: o gerador `gerar_missoes.py` passou a escrever `souls:<npc>:<monstro>:<qtd>` e `show:<npc>:<modelo>:<qtd>` (antes saíam `later:12` e `later:2`, 655 objetivos). `BringSouls` e `Show` entram em `ObjectiveKind`; `deliver` cumpre os dois. `Show` aparece em `due_items` com `keep` (a bolsa só precisa ter o item, nada sai dela; a sessão confere). `BringSouls` não aparece em `due_items`: o jogo ainda não tem pedra da alma na bolsa (spec 48), então a sessão não cumpre esse tipo.
- **Objetivo genérico (tipo 0) sem regra própria** (347 no pacote; a referência só os cumpre por roteiros que o pacote não traz): passa a abrir o diálogo com um NPC (`OnOpen`), escolhido assim: o NPC que o texto do objetivo cita (nomes e textos lidos em `idioma/npc_pt.json` e `idioma/quests_pt.json` na partida, por `GenericHints`; nada disso fica no repositório; vale o nome inteiro, o mais longo, ou uma palavra de nome que no máximo quatro NPCs dividem); senão o NPC do objetivo mais próximo da missão (a mesma etapa, as seguintes, as anteriores); senão o NPC que o texto da missão e dos objetivos mais cita; senão o NPC que dá a missão (campo da linha `Q`). Objetivo que um roteiro de NPC completa (`Complete`) não é tocado. Sem nenhum NPC, fica `Generic` e não cumpre.
- Comportamento novo, ainda sem teste de sessão: as missões do pacote com objetivo genérico passam a cumprir o objetivo ao abrir o diálogo com o NPC escolhido.

**As 42 missões que o motor ainda não cumpre, por causa**

- Objetivo genérico sem NPC em nenhum texto nem na missão (12): 6, 63, 70, 78, 83, 86, 211, 222, 271, 401, 470, 492.
- Descobrir lugar só por texto, sem coordenada nem mapa no pacote (21): 18, 42, 134, 137, 153, 158, 161, 177, 208, 246, 248, 259, 264, 265, 270, 276, 278, 286, 299, 310, 490. Resolver pede ligar o texto ao mapa (nome de mapa ou subárea no arquivo de idioma) ou uma regra por objetivo como em `discover_stand_in`.
- Escolta (tipo 10, sem NPC nem mapa no pacote; só as coordenadas do texto) (4): 31, 99, 120, 274.
- Duelo (tipo 11, sem dados) (2): 104, 105.
- Falar sem NPC (tipo 1 com número 0) (2): 101, 129.
- Matar por lista de monstros (tipo 6 com mais de um par) (1): 130.

**T288 (18/12): 17 das 42 passam a cumprir, 337 de 362.** As causas e a regra de cada uma:

- **Objetivo genérico sem NPC no texto do objetivo** (6, 63, 70, 78, 83, 86, 211, 222, 271, 401, 470, 492): `GenericHints` passa a ler também a descrição da etapa (`quests_pt.json`, campo `d` da etapa) para achar o NPC, o da própria etapa primeiro e depois o mais citado da missão. Isso cumpre 70, 83, 86 e 211 (a descrição da etapa cita o NPC). 271 (objetivo 1086): a descrição cita o estrategista em minúsculas, então a regra é do objetivo (`OnOpen` do NPC 969). 6: os dois `discover` sem coordenada (189, 190) valem o mapa do NPC 450 (7573), que os textos do objetivo citam; os `later:0` e o `later:2` (objetivo 248, mostrar item de modelo 0) caem no NPC 450. Quando a missão não cita NPC nenhum (63, 78, 222, 401, 470, 492) o objetivo passa a valer **abrir diálogo com qualquer NPC** (`ObjectiveKind::OnAnyOpen`, no lugar de ficar parado em `Generic`): o jogo de referência os cumpre por roteiros que o pacote não traz, então é o stand-in mais fraco e fica listado aqui.
- **Falar, mostrar ou entregar sem NPC no dump** (`later:1`, `later:2`, `later:3`: 101, 129): lidos como genéricos e resolvidos pelo mesmo caminho (NPC que a etapa cita, vizinho, mais citado, quem dá, qualquer um).
- **Lista de monstros com mais de um par** (130, objetivo 468): o pacote guarda só o tipo; os pares (776/1, 777/1, 778/1) vêm do arquivo de idioma na partida (`GenericHints::pairs`) e viram `ObjectiveKind::DefeatAll`: uma luta ganha tem de matar todos os pares, com a contagem.
- **Duelo** (tipo 11, 104 e 105): `ObjectiveKind::Duel`, cumprido por `QuestBooks::duel_won`, chamado quando o personagem ganha um duelo contra outro (`GA` de desafio, tipo de luta 0), sem sair da luta. O pacote não diz contra quem; o stand-in vale qualquer duelo vencido.

**T291 (18/12): as 25 que faltavam passam a cumprir, 362 de 362.** Regras:

- **Descobrir lugar só por texto** (21 missões, 23 objetivos de tipo 4): `GenericHints` lê o texto de cada objetivo de tipo 4 (`quests_pt.json`) e as subáreas que têm mapa (`maps_pt.json`; as de nome com `//` não são lugar). `place_for` liga o texto à subárea: o nome inteiro igual vence; senão cada palavra de quatro letras ou mais do texto (peso 6), da descrição da etapa (2) e do título da missão (1) que também está num nome de subárea soma o peso dividido pelo número de subáreas que a têm, e a maior soma (de pelo menos 1) vence, desempate pela subárea de menor número. O objetivo vira `ObjectiveKind::DiscoverSub(subárea)`, cumprido por `QuestBooks::arrive` ao chegar a qualquer mapa da subárea (`set_subareas`, `load_subareas`, ligado no servidor). 15 objetivos acharam subárea. Os 8 cujo texto não nomeia lugar (por exemplo 208, 246, 299, 310, 490) viram `ObjectiveKind::DiscoverAnyMap`, cumprido por qualquer troca de mapa: é o stand-in mais fraco e fica listado aqui. A ligação por palavras é um palpite de dado, não a regra do jogo de referência, que cumpre esses objetivos por roteiros que o pacote não traz.
- **Escolta** (tipo 10: 31, 99, 120, 274): o arquivo de idioma dá as coordenadas de destino em 31 (7,-18), 120 (-30,-53 e 3,-2) e 274 (-23,38); o objetivo vira `ObjectiveKind::Escort { x, y }`, cumprido ao chegar ao mapa dessas coordenadas (como `DiscoverAt`). A 99 não traz coordenada e vira `DiscoverAnyMap`. O NPC que acompanha existe no motor (`escort.rs`: `WalkingNpc`, `Escorts`, rota com passos, `GA` de movimento, seguir o personagem e trocar de mapa com ele) e desde a T293 está ligado à sessão (spec 41 §39): o NPC aparece no mapa, anda atrás do personagem e some ao chegar.

Teste: `a_place_in_words_is_tied_to_a_sub_area_and_an_escort_to_its_coordinates`, os quatro de `escort` e o lote (`done >= 362`; imprime quantos objetivos ficaram por subárea, por qualquer mapa e por escolta).
