# 31. Tutorial: o caminho do personagem novo em Incarnam

Objetivo: jogar, pelo cliente em Rust contra o the reference local, o mesmo caminho que um personagem recém-criado faz no Retro, e anotar cada diferença.

Fonte: leitura do servidor de referência (roteiros de mapas, NPC e missões) e do banco local. Nada de código, texto ou nome do jogo entra aqui; só números (mapa, casa, NPC, missão, objetivo, monstro, item) e o comportamento descrito com palavras próprias.

## 1. O que o Retro chama de tutorial

- **Não há um tutorial guiado separado.** O começo do jogo é a cadeia de missões da ilha inicial; o "tutorial" é seguir essa cadeia.
- O pacote de cenário (`TC<id>|<data>` do servidor; `TV<0|1>|<casa>|<direção>` do cliente) existe, mas no servidor de referência só é usado em minijogos (baús de masmorra, dados). A tabela de cenários do banco guarda minijogos (lutas encenadas), não o começo do personagem. Fica fora deste roteiro; entra num item próprio.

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

Os NPC 857, 859 e 860 não estão na lista de mapas de Incarnam dos roteiros; o mapa deles será lido do banco na volta que chegar a eles.

## 4. Protocolo usado em cada passo

- Criar personagem: `AA` (já no cliente). Entrar: `AS`, `GC1`.
- Andar e trocar de mapa: `GA001` com o caminho; troca de mapa pela casa de saída, `GKK`, depois `GDM`/`GDK` do novo mapa.
- Falar com NPC: `DC<id do ator no mapa>` → servidor responde `DCK<id>` e `DQ<pergunta>|<respostas>`; responder `DR<pergunta>|<resposta>`; fechar `DV`.
- Missões: `QL` lista; `QS<id>` passos; o servidor avisa progresso com mensagens de informação (`Im`) e manda a lista ao pedir.
- Luta: igual à especificação 30 (`GA`, `GKK`, `GT`, `GE`).
- Colheita e entrega: especificação 28 e diálogo de entrega do NPC.

## 5. Bloqueios conhecidos no canteiro

- **Monstros não aparecem** no the reference local (o carregamento dos grupos de monstros no mapa está desligado). Os passos 1, 3 e 11 dependem de vencer monstros: até isso mudar, o roteiro registra "bloqueado pelo servidor" e segue para o próximo passo que não depende de luta. A luta encenada do mapa 10277 (especificação 30) continua sendo a prova de luta.
- Itens a entregar (384, 289, 421, 311, 8528, 8529) vêm de monstros ou de colheita; sem monstros, só a colheita pode ser provada.

## 6. Como o roteiro registra

- Para cada passo: mapa e casa ao começar, mensagens enviadas, mensagens recebidas, mensagens que o cliente não entendeu (com amostra) e o resultado (feito, bloqueado, falhou).
- O cliente visual grava um quadro PNG por passo em `~/quadros/tutorial/<nn>-<passo>.png`, com o mesmo desenho da janela, sem abrir janela.
- Diferença em relação ao original: qualquer mensagem não entendida, qualquer diálogo que não abre, qualquer missão cujo estado não aparece na janela de missões.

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
- **Provado contra o the reference (23/11):** as cinco trocas de mapa e o diálogo inteiro; o servidor respondeu `Im054;172` (missão 172 começada) e tirou a marca de missão do NPC (`GX-|<ator>`).
- **Achado:** o mapa 10295 tem grupos de monstros (entre eles o modelo 973, alvo da missão da classe 8). Os monstros não aparecem em todos os mapas, mas aparecem neste; a luta do passo 1 é possível (a §5 vale para os mapas sem grupos).

## 10. Mais diferenças achadas e corrigidas

- `GX<clipe>|<ator>` (ou `-` no lugar do clipe) não era entendido: é o clipe extra sobre o NPC (as marcas de missão), que também vem no campo depois dos acessórios no `GM` do NPC. Agora o ator guarda o clipe e a mensagem o troca. O desenho da marca ainda falta.
- O chat do HUD mostrava as linhas mais antigas e cortava a mais nova (o aviso da missão começada não aparecia). A área de chat agora mostra as últimas linhas que cabem.

## 11. Luta da missão 172 e volta ao NPC (feito)

- Passo `Fight { monster }`: clica no grupo que tem o monstro; na luta, pronto no posicionamento e, na vez, o feitiço que alcança o inimigo mais perto, senão um passo na direção dele, senão passa; termina quando o mapa volta, com vitória ou derrota no registro. Passo `Leave`: clica no X do balão. `--from N` começa no passo N.
- **Provado contra o the reference (23/11):** o personagem de classe 8 venceu o monstro 973 sozinho no mapa 10295 (o servidor mandou o objetivo cumprido, `Im055;172`, e o desafio cumprido, `GdOK21`); depois falou com o NPC 843, que respondeu com a fala final, e o servidor terminou a missão (`Im056;172`) com 105 de XP (`Im08;105`) e subiu o personagem ao nível 2 (`AN2`).

## 12. Diferenças achadas nesta parte e corrigidas

- **Clique num grupo de monstros não fazia nada** (o caminho até a casa ocupada falhava). Agora leva o personagem até o grupo, na casa dele ou na vizinha mais perto; o servidor começa a luta.
- **Depois do fim da luta o mapa não voltava**: o servidor de referência espera o cliente criar o jogo de novo (`GC1`) depois do `GE`. O cliente agora manda `GC1` ao receber o fim de uma luta sua; o servidor falso passou a fazer igual (o mapa só volta depois do `GC`). O estado guarda a última luta terminada (`last_fight`), para o resultado não se perder quando o mapa chega junto do fim.
- **Marcas de plural nas mensagens** (`ponto{~ps}`): o número da mensagem decide; `{~p…}` só no plural, `{~s…}` só no singular, `{~f…}` some.
- **`AN<nível>` não era entendido**: guarda o nível novo e põe no chat o texto de nível novo do idioma (o original abre um quadro; aqui é uma linha).
- **O roteiro clicava de novo na casa de saída com o personagem parado nela**, o que é um clique no próprio personagem e abre os Emotes (era o caso da volta anterior). O roteiro não clica mais na casa em que já está.

## 13. Diferenças anotadas, ainda abertas

- Linhas longas do chat passam da borda em vez de quebrar.
- Marca de missão sobre o NPC (clipe extra) não é desenhada.
- O nome da subárea aparece com `//` na frente no topo da tela (o idioma marca assim alguns nomes).
- A janela de Emotes mostra `[texto 32]` numa linha.
- As mensagens de missão saem com o número da missão (`Missão atualizada : 172`); o original provavelmente põe o nome da missão. A conferir.
- Subida de nível sem o quadro próprio (só a linha no chat).
