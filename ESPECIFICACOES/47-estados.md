# 47 — Estados de lutador

Os estados são marcas que o jogo põe num lutador: uma tabela de número do estado para o número de turnos. Quem tem o
estado é afetado por regras do jogo (por exemplo, não pode ser movido, ou não pode lançar certos feitiços). Esta seção
trata de quatro coisas: a guarda dos estados no lutador, o efeito 950 (põe um estado), o efeito 951 (tira um estado),
e as checagens de lançamento que olham os estados que o feitiço exige ou proíbe.

Os números dos estados são os do jogo. Os nomes entre parênteses são os nomes que a comunidade usa e servem para
leitura; o código guarda só o número.

**Estado: regras não provadas contra o servidor real rodando.** O que está aqui foi conferido só em descrições
de consulta e no comportamento que o servidor já tem; ainda não foi visto num cliente de Dofus Retro.

## 1. O que a comunidade descreve

Uma fonte da comunidade (guia de estados e símbolos do Dofus, em francês) descreve os estados por efeito: "enraciné"
impede o personagem de ser movido ou puxado por "taclar"; "pesanteur" impede teletransporte e troca de lugar com o
alvo; "silencieux" impede de agir, exceto usar PM; "lourd" impede ser carregado. Essas descrições são de estados de
versões mais novas (os nomes e números não batem com os 1 a 11 do jogo retro), então não servem para os números
deste servidor. Para a Retro, a descrição precisa de cada número ainda não foi conferida: fica como pendência (§7).

Também não achamos, na comunidade, a descrição do estado "peureux" (4) nem do "désorienté" (5) em combate retro.

## 2. Números dos estados usados no servidor

| Número | Nome (comunidade) | Uso neste servidor agora |
|---|---|---|
| 1 | saoul (bêbado) | só guardado; sem regra de combate ligada |
| 2 | captura de alma | guardado; o fim de luta com captura não é portado |
| 3 | porteur (carrega) | guardado; sem regra ligada |
| 4 | peureux (medroso) | guardado; sem regra ligada |
| 5 | désorienté | guardado; sem regra ligada |
| 6 | enraciné | guardado; a regra de movimento é pendência (§7) |
| 7 | pesanteur | guardado; sem regra ligada |
| 8 | porté (carregado) | guardado; sem regra ligada |
| 9 | motivação sylvestre | guardado; sem regra ligada |
| 10 | apprivoisement | guardado; sem regra ligada |
| 11 | chevauchant | guardado; sem regra ligada |

Os outros números que o jogo usa em checagens (29, 30, 31 a 38, 300) só aparecem nas pendências (§7).

## 3. Guarda do estado no lutador

Cada lutador tem uma tabela `número do estado → turnos`. Regras:

1. Um estado está presente quando a tabela tem o número com turnos diferentes de 0. Turnos negativos valem a luta
   toda (como os buffs de duração infinita).
2. Pôr um estado com turnos 0 tira o estado (a entrada anterior sai, a nova não entra).
3. Um estado presente só sai quando alguém o tira (951), ou quando o buff que o trouxe expira (§5).

## 4. Efeito 950 (pôr estado)

O terceiro valor da linha do efeito (`terceiro` do feitiço, spec 46) é o número do estado. Se for -1, nada acontece.

Para cada alvo do efeito:

1. O estado é posto com os turnos da linha (regra 3, §3). Com turnos 0, a tabela não guarda nada.
2. O jogo manda o pacote de estado para a luta: `GA950;<lançador>;<alvo>,<estado>,1`, em todos os casos, mesmo com
   turnos 0.
3. Só quando os turnos da linha são maiores que 0, o efeito também vira um buff de 950 no alvo, com os mesmos turnos.
   Esse buff é o que tira o estado quando acaba (§5). Com turnos negativos, o estado fica sem buff e dura a luta toda.
4. O feitiço 139 (altruísmo) pula os alvos de outro time que o lançador. Os outros feitiços não têm filtro.

Os turnos do buff seguem a mesma conta dos outros buffs (spec 43, grupo 4): o código de buff de `local_buff_turns`
já exclui o efeito 950 do acréscimo de turno do próprio lançador.

**Não portado nesta volta (pendência §7):** o ramo do 950 com estados 31 a 34, que põe o estado em todos os
lutadores de um dos times (é o ramo dos feitiços de criatura de Kraken). O feitiço 686 (que tira o escondido) também
fica para depois, porque o escondido não existe aqui.

## 5. Fim do buff de 950 (expiração)

Quando o buff de 950 de um lutador acaba (o contador chega a 0 no fim do turno do lutador), ou quando o lançador do
buff já morreu, o jogo tira o estado do lutador e manda `GA950;<lançador>;<lançador>,<estado>,0`.

O pacote sai no fim do turno, fora de uma sequência de ação (sem número de sequência no `GA`). Ponto de atenção: o pacote, no jogo, põe o id do lançador nos dois campos (ator e alvo), e não o do lutador que perdeu
o estado. Mantemos esse formato, porque é o que o jogo manda. Se um cliente real mostrar o estado errado, o formato
muda. Fica como pendência (§7).

## 6. Efeito 951 (tirar estado)

O número do estado é o terceiro valor da linha. Para cada alvo:

1. Se o alvo não tem o estado, nada acontece (nenhum pacote).
2. Se tem: o estado sai, e o jogo manda `GA950;<lançador>;<alvo>,<estado>,0`.
3. Depois de sair, o jogo tira dos buffs do alvo todos os buffs de 950, não só os do estado tirado. O jogo faz isso com
   um atraso de 1 segundo; nós fazemos na hora (não há relógio no modelo de turnos). Este é um quirk do jogo, e o
   código o mantém: buffs de 950 de outros estados também saem, e esses estados ficam sem buff (duram até um 951).

## 7. Pendências

1. Regras de cada estado no combate (Retro): o jogo bloqueia movimento para o enraizado (6), bloqueia teletransporte e
   troca para os que carregam ou são carregados, e mexe em empurrão e puxão. Nenhuma dessas regras está portada. São a
   próxima rodada, depois dos estados e das checagens.
2. Estados 4 (medroso), 5 (desorientado), 7 (pesanteur), 1 (saoul): sem regra no jogo que o servidor tenha
   confirmado. Ficam só guardados.
3. O ramo do 950 com estados 31 a 34 (todos os lutadores de um time): não portado. Falta confirmar o significado do
   time dele.
4. Feitiço 686 e o escondido: fora desta área.
5. Estados 29, 30, 35 a 38 e 300: são lidos por regras de feitiços específicos (elementos, por exemplo). Não portados.
6. Pacote de estados na entrada de um personagem numa luta em andamento: o jogo reenvia um `GA950` com `,1` para cada
   estado. Não portado nesta rodada.
7. Formato do pacote de expiração (§5): o jogo põe o lançador nos dois campos. Confirmar com um cliente real.
8. Descrição da comunidade para 1 a 11 na versão retro: não localizada. Usamos só os números do jogo.
9. Quirk do §6, passo 3 (remover todos os buffs de 950): mantido por ser o que o jogo faz; confirmar com cliente real.

## 8. Checagens de lançamento pelos estados

Cada nível de feitiço pode ter dois conjuntos (spec 46, `feiticos-alvos.txt`):

- estados necessários: o lançador tem de ter todos;
- estados proibidos: o lançador não pode ter nenhum.

Se o feitiço não tem nenhum dos dois conjuntos (é o caso de toda a tabela hoje), a checagem não recusa nada.

Ordem: a checagem de estado vem antes do custo de PA e das outras. A recusa não leva mensagem `Im`; sai só a recusa
comum de ação (`GA;0`), como nas outras recusas sem mensagem, e nada é gasto. Vale para o lançamento do personagem (`cast`) e para a escolha do monstro (`may_cast_at` e
`monster_may_launch`, que chamam a mesma checagem).

## 9. Testes

Os testes ficam em `crates/game-server/src/fight/` (lutas) e `crates/game-server/src/spells.rs` (leitura da tabela):

- pôr o estado com turnos > 0 o põe com buff, e o pacote sai com `,1`;
- pôr com turnos negativos põe sem buff e o estado dura o fim da luta;
- pôr com turnos 0 não guarda nada, e o pacote sai;
- o buff que acaba tira o estado e manda o pacote de saída;
- o 951 num alvo sem o estado não manda pacote; com o estado, tira e manda o pacote;
- o 951 tira os buffs de 950 do alvo;
- a checagem de necessário e de proibido recusa o lançamento, do personagem e do monstro, sem mensagem;
- a leitura de `feiticos-alvos.txt` com doze campos aceita os dois conjuntos; com quatro ou dez, os conjuntos ficam vazios.
- a checagem recusa o lançamento do personagem que não tem o estado necessário, ou que tem o proibido, sem gastar PA;
- a escolha do monstro não lança o feitiço com o estado proibido e lança com o necessário, quando o tem.

## 10. Enraizado (6) no empurrão e no puxão

Regra do jogo (efeitos 5, empurrão, e 6, puxão): o alvo que tem o estado 6 com turnos diferentes de 0 não se move.
Quando o alvo está enraizado, o jogo não calcula a casa de destino e não manda pacote; o lançamento continua gastando o
que já gasta (PA e a ação), e os outros alvos da mesma área são tratados normalmente.

Este é o único ponto do estado 6 que portamos nesta rodada. Os dois efeitos já existiam, e a checagem entra antes do
cálculo de direção e de casa, para o lutador enraizado não sair do lugar nem gerar `GA;5`.

O puxão do jogo também deixa de fora um monstro de modelo fixo (modelo 556), além do enraizado. Esse modelo não é
portado: fica na pendência §14.

### O que o jogo faz com o enraizado que a comunidade não descreve igual

A comunidade descreve o enraizado como estado que impede o personagem de se mover e de ser taclado. Conferido no código
de referência, o jogo faz outra coisa na caminhada:

- o jogo não bloqueia a caminhada de um lutador enraizado. A checagem de taclagem (que para quem sai de perto de um
  inimigo) só é pulada quando o próprio lutador que anda está enraizado; quem está enraizado ou carregado não tacla o
  outro. A taclagem não está portada no servidor (não há checagem de taclagem em `walk`), então hoje o enraizado anda
  livremente, como qualquer lutador;
- a regra de movimento que a comunidade descreve não aparece no código de referência. Seguimos o código (regra do autor)
  e a diferença fica como pendência (§14).

## 11. Troca de lugar, teleporte e estados de carga (o que o jogo confere)

Esta seção só registra o que o código de referência confere. Nada disso está portado: não existe troca de lugar
(efeito 8) no servidor, e o teleporte (efeito 4) não tem vínculo de carga. Quando a troca for portada, estes são os
pontos a checar, na ordem:

1. Troca (efeito 8): o jogo não troca se o alvo tem o estado 3 (carrega) ou o estado 8 (é carregado). Isso é uma
   checagem por estado sobre o alvo; o estado do lançador não é lido.
2. Troca: o jogo também não troca se o lançador ou o alvo estão ligados por carga (quem carrega, quem é carregado). Esse
   vínculo é outra coisa que o estado: é o que o efeito 50 (carregar) põe. Não portado.
3. Troca dos feitiços 438 (troca com aliado, só do mesmo time), 445 (troca com inimigo, só de outro time) e 449 (desvio):
   o jogo não troca se o alvo está enraizado (6). Nos outros feitiços do efeito 8 o enraizado não impede a troca.
4. Teleporte (efeito 4): o código de referência não lê estado nenhum para o teleporte. Ele só recusa quando o lançador
   está ligado por carga (carregando ou carregado), e quando o turno do efeito é maior que 1. Como o vínculo de carga não
   está portado, o teleporte do servidor não recusa por carga, e isso é pendência (§14).
5. Pesanteur (7): o código de referência define a constante, mas não há nenhuma checagem que a leia. Pela regra do autor
   não se cria regra: o estado 7 segue só guardado (§2).

## 12. Estados na entrada numa luta em andamento

No código de referência, um personagem que volta a uma luta em andamento (reconexão) recebe, só ele, a lista de estados
de cada lutador da luta. A ordem é a dos times: primeiro o time 1 (monstros), depois o time 0 (personagens), e dentro de
cada time a ordem da lista. Para cada estado que o lutador tem, o pacote sai com o número de ação 7, o lançador igual ao
próprio lutador, o alvo igual ao lutador e o estado com `,1`: `GA7;950;<lutador>;<lutador>,<estado>,1`.

No servidor, o mesmo pacote sai pelo helper `Fight::resent_states`, que devolve as mensagens só para quem entra. Ele
ainda não é chamado: hoje o servidor recusa qualquer entrada numa luta já começada (`JoinRefusal::Started`), e não há
reconexão. Essa recusa é regra nossa, não do jogo (o código de referência aceita a reconexão numa luta ativa). Ligar o
helper a uma reconexão, ou tirar a recusa, fica como pendência (§14).

## 13. Ramo 950 para os estados 31 a 34 (pendente)

O código de referência tem um ramo para os estados 31, 32, 33 e 34: põe o estado em todos os lutadores do time 1,
qualquer que seja o time de quem lança, e ignora os alvos do feitiço. Põe também um buff de 950 em cada um, com os
turnos da linha, mesmo quando os turnos são 0 (no ramo comum o buff só existe com turnos acima de 0).

Não portamos este ramo, porque duas coisas não estão claras e, pela regra do autor, a dúvida fica de fora:

1. Se o time 1 é sempre o dos monstros, ou se o significado do time depende de quem lança. A referência só lê o time 1,
   então a regra literal seria aplicar a todos os monstros, mesmo quando um personagem lança. Não sabemos se o jogo faz
   isso ou se é um atalho do código.
2. Um buff com 0 turnos: o ramo comum do 950 não cria buff com 0 turnos. Não sabemos se o buff de 0 turnos, no motor de
   buffs do servidor, dura o mesmo que no jogo.

O ramo 31 a 34 fica como pendência (§14), com essas duas dúvidas.

## 14. Pendências desta rodada

1. Enraizado (6) e caminhada: o código de referência não bloqueia a caminhada do enraizado; a comunidade diz que ele não
   anda. Seguimos o código: o servidor não bloqueia. Confirmar com um cliente real.
2. Enraizado (6) e taclagem: a checagem de taclagem não está portada. Quando for, o lutador enraizado não é taclado, e
   quem está enraizado ou carregado não tacla ninguém (regra do código de referência).
3. Puxão e o modelo 556: o código de referência também não puxa um monstro de modelo 556. Não portado.
4. Troca (efeito 8) inteira: não portada. Regras em §11, mais a ordem dos alvos e as armadilhas que a troca dispara.
   Não portamos a troca nesta rodada porque ela é um movimento novo, não só uma checagem de estado.
5. Vínculo de carga (efeito 50, carregar): não portado. Sem ele, o teleporte e a troca não podem recusar por carga.
6. Pesanteur (7): a comunidade diz que impede teleporte e troca; o código de referência não lê o estado 7. Seguimos o
   código (sem regra). Confirmar com um cliente real.
7. Ramo 950 de 31 a 34: pendente (§13).
8. Entrada numa luta em andamento: o helper `Fight::resent_states` existe, mas não é ligado; falta a reconexão, e a
   recusa de entrada numa luta começada é regra nossa (§12).

## 15. Testes desta rodada

Em `crates/game-server/src/fight/`:

- o empurrão não move o alvo enraizado, e não manda pacote;
- o puxão não move o alvo enraizado, e não manda pacote;
- o empurrão e o puxão continuam a mover um alvo que não está enraizado (já cobertos pelos testes de empurrão e puxão);
- o helper de entrada manda, para cada lutador, um `GA7;950` com `,1` por estado, na ordem do time 1 e depois do time 0;
  com nenhum estado, não manda nada.

## 16. Taclagem ao sair de uma casa (volta TK1)

Regra do jogo: quando o lutador que tem o turno pede um caminho, o jogo olha os inimigos vivos nas quatro casas
diagonais da casa em que ele está agora (`b`, `d`, `f`, `h`, nessa ordem). Para cada um desses inimigo, na ordem, o
jogo sorteia um número de 0 a 99 e compara com a chance de taclagem (`formulas::tackle_chance`, spec 42, com a
agilidade total dos dois). Se o sorteio for maior que a chance, a taclagem acontece e o movimento para ali. Se não
for, o inimigo não taclou e o jogo passa ao próximo vizinho. Quando um inimigo taclou, os outros vizinhos não são
sorteados.

A taclagem que acontece manda, nesta ordem, três pacotes e não manda `GA;0`:

1. `GA;104;<lutador>;` (a mensagem de taclagem);
2. `GA;129;<lutador>;<lutador>,-<PM>`, com o PM do lutador (zero se estava negativo) e depois o PM do lutador vai a zero;
3. `GA;102;<lutador>;<lutador>,-<perda>`, com a perda de PA, que é o PA atual vezes a chance, dividido por 100 com a
   divisão inteira que corta para zero, e tomado sem sinal. O PA do lutador desce por essa perda, sem piso em zero.

Nada anda e nenhum caminho é validado. A checagem roda antes da validação do caminho: um caminho que não cabe no PM
ainda tem o sorteio. Um caminho vazio nem entra na checagem.

Quem não é sorteado:

- o lutador que anda, se estiver enraizado (estado 6): nenhuma checagem, nenhum sorteio, nenhum pacote;
- um vizinho que está enraizado (6) ou carregado (8): não é sorteado e não tacla ninguém.

Um vizinho com o estado 3 (carregando) continua sendo sorteado: o jogo não o poupa.

Chance fora de 0 a 99: uma chance de 99 ou mais nunca leva à taclagem, porque o sorteio não passa de 99; uma chance negativa
leva sempre à taclagem, porque o sorteio nunca fica abaixo de 0. A perda de PA sai sem sinal, pelo valor absoluto.

Sorteio: o jogo usa um sorteio sem semente. Nós tiramos o número de uma semente da luta, do número da ação e de uma
constante só da taclagem; as chances e a ordem dos vizinhos são as do jogo.

O que a comunidade descreve de outro jeito: a comunidade descreve um tacle sem sorteio, em que quem foge perde uma
fração fixa de PA e PM, calculada pela fuga de quem foge e pelo tacle de quem tacla. O código de referência sorteia.
Seguimos o código (regra do autor). A diferença fica como pendência (§18).

Diferença com o §10 e o §11: o §10 dizia que a taclagem não estava portada. A partir desta volta ela está, na
caminhada do próprio lutador (`Fight::walk`). A regra do §11 ("quem está enraizado ou carregado não tacla o outro") só
vale para o vizinho sorteado: o lutador que anda carregado (8) ainda tacla, porque o código só olha o estado do
lutador que anda para o enraizado.

## 17. Troca de lugar (efeito 8) (volta TK2)

Regra do jogo: o efeito 8 troca a casa do lançador com a de um alvo. Só o primeiro alvo da lista de alvos do efeito é
considerado; os outros alvos da mesma área não são tratados. A troca é recusada, sem nenhum pacote, nesta ordem:

1. o alvo tem o estado 3 (carregando) ou o estado 8 (carregado);
2. o feitiço é o 438 e o alvo está enraizado (6), ou o alvo não é do mesmo time do lançador;
3. o feitiço é o 445 e o alvo está enraizado (6), ou o alvo é do mesmo time do lançador;
4. o feitiço é o 449 e o alvo está enraizado (6).

Outros feitiços do efeito 8 não passam por nenhuma das checagens 2 a 4: o time e o enraizado não contam para eles. O
estado do lançador não é lido em nenhum caso.

Quando não há recusa, as casas trocam: o alvo vai para a casa do lançador e o lançador para a casa do alvo. Saem dois
pacotes, nesta ordem, ambos com a forma de teletransporte (`GA;4`), sem número de ação:

1. `GA;4;<lançador>;<alvo>,<casa antiga do lançador>`;
2. `GA;4;<lançador>;<lançador>,<casa antiga do alvo>`.

Se o alvo for o próprio lançador, as duas casas são a mesma: saem os dois pacotes e nada muda de lugar.

Não portado nesta volta:

- as armadilhas que a troca dispara: o servidor não tem armadilha (o que o jogo faz com elas fica como pendência);
- o vínculo de carga entre o lançador e o alvo (o jogo também recusa a troca quando um deles está ligado por carga; é o
  que o efeito 50 põe, §11 item 2 e §14 item 5).

## 18. Pendências destas voltas (TK1 e TK2)

1. Sorteio da taclagem: o jogo sorteia (código de referência), a comunidade descreve uma perda fixa sem sorteio. Seguimos
   o código. Confirmar com um cliente real.
2. Parada no meio do caminho ao lado de um inimigo: o jogo para o caminho na casa em que um inimigo fica vizinho, sem
   sorteio. Não portado. Dúvidas da leitura: (a) o corte no meio de um segmento devolve um número negativo de passos, e
   pelo código o PM do lutador sobe com ele; não sabemos se é o que o jogo faz de fato; (b) a checagem de vizinhos
   recusa a parada quando os quatro vizinhos são inimigos (o jogo devolve "sem inimigo" nesse caso). Quando for portada,
   a parada é o corte do caminho, não a recusa.
3. Taclagem dos monstros: o código de referência usa a mesma checagem quando um monstro anda. Não portada aqui: o
   movimento dos monstros é outro caminho do servidor (spec 44).
4. Lutador que anda carregado (8): o código não o poupa da taclagem, mas o §11 diz o contrário. Seguimos o código.
   Confirmar com um cliente real.
5. Desafios: o jogo chama os desafios do lutador depois de uma taclagem que acontece. Não portado; o servidor não tem
   essa parte dos desafios.
6. Armadilhas e vínculo de carga na troca (§17): não portados.
7. PA negativo: com agilidade negativa a perda pode passar do PA. Portamos sem piso em zero, como o jogo; confirmar se o
   cliente mostra PA negativo.

## 19. Testes destas voltas

Em `crates/game-server/src/fight/`, na caminhada:

- o lutador parado entre inimigos com chance de sempre falhar: tacla no primeiro sorteio, perde PA e PM nos pacotes
  `104`, `129` e `102`, e não anda;
- com chance que nunca falha, o caminho anda e nenhum pacote de taclagem sai;
- com sorteio semeado, a taclagem acontece exatamente quando o sorteio passa da chance;
- o lutador enraizado anda sem nenhum sorteio, mesmo com chance de sempre falhar;
- um inimigo enraizado ou carregado não é sorteado e não tacla.

Na troca (efeito 8):

- a troca 438 só com aliado; a 445 só com inimigo; a 449 e as duas primeiras recusadas no alvo enraizado;
- alvo com estado 3 ou 8 recusado para qualquer feitiço;
- os dois pacotes saem na ordem do §17, e as casas trocam.

## 20. Invisibilidade não é estado (rodada inv, volta 1)

A invisibilidade (efeito 150) não entra na tabela de estados. É um buff com turnos, como os outros: o efeito 951 não a tira,
e o efeito 950 não a põe. Quem é oculto é quem tem o buff 150 (spec 43 R11). O estado 6 e os estados de carga (3 e 8) não
mudam por causa dela.

**Testes desta volta (em `crates/game-server/src/fight/`):**

- o efeito 150 com turnos põe o buff no alvo, e o pacote sai com `turnos-1`; o lutador passa a ser oculto;
- o efeito 150 num alvo já oculto não manda pacote e não põe segundo buff;
- o efeito 150 num alvo segurado não manda pacote e não põe o buff; quem carrega ainda recebe o feitiço em si;
- o efeito 150 com turnos 0 não põe nada;
- os feitiços 525, 546, 547 e 548 põem o buff no lançador por 3 turnos, sem alvo, com pacote `,2`;
- o oculto que lança um feitiço comum recebe `Gf` com a célula dele e continua oculto;
- o golpe corpo a corpo (feitiço 0) do oculto o revela: pacote `GA;150` com o próprio lutador e `GIC`;
- o dano instantâneo (91 a 100) do oculto o revela antes do dano; o feitiço 66 não revela;
- o dano com turnos acima de 0 não revela;
- o desfazer (132) num alvo oculto o revela;
- o fim do buff tira o oculto, com `GA;150` do lançador do buff e `GIC`;
- a lista de estado (`GTM`) manda célula `-1` para o oculto;
- o monstro oculto que anda não manda caminho (o MP sai).

**Pendências desta seção:** as da spec 43 R11 (efeito 202, feitiço 686, espectador, caminho para outros jogadores,
cliente real).

## 21. Taclagem do monstro que anda (volta TK2)

Regra do jogo: o movimento do monstro passa pela mesma checagem de taclagem do §16 que o movimento do personagem. Não há
caminho especial para o monstro: quando o caminho dele sai de uma casa com inimigos vivos nas diagonais, o jogo sorteia
na mesma ordem (`b`, `d`, `f`, `h`), com a mesma chance de `formulas::tackle_chance` e com as mesmas quatro regras de
quem não é sorteado (o lutador enraizado, o vizinho enraizado ou carregado).

O que sai quando há taclagem é o mesmo do §16: `GA;104`, `GA;129` (o PM do monstro vai a zero) e `GA;102` (a perda de
PA pela chance). Sem `GA;0` e sem pacote de movimento. O monstro não anda.

Para a IA, o movimento cortado conta como movimento recusado: a rotina que pediu o caminho recebe "não andou". Com isso:

- o PM do monstro fica zero, e as rotinas de movimento dele conferem o PM antes de montar o caminho (como o jogo faz);
  então, no mesmo turno, uma nova tentativa de andar não sorteia de novo e não manda pacote;
- a IA segue pela próxima opção do seu turno (o passo conta, a fase não muda pelo corte), como já fazia com o movimento
  recusado;
- o movimento que não é cortado segue como antes: um caminho vazio não entra na checagem.

A ordem é a do §16: a taclagem vem antes da validação do caminho, e o PM só é conferido depois dela. As rotinas de
aproximação e de volta em volta do alvo conferem o PM antes de montar o caminho, e isso fica antes do sorteio, como no
código de referência.

Sorteio: a semente é a da luta, o número da ação e a constante só da taclagem, como no §16. Cada checagem passa a usar
também um contador de checagens da luta, para que duas checagens no mesmo número de ação (um monstro que anda duas vezes
no mesmo turno) não repitam o mesmo sorteio. A primeira checagem da luta usa a mesma conta do §16, então nada muda para
ela. O contador é só da taclagem; não ocupa número de ação.

O que a comunidade descreve de outro jeito: um devblog de março de 2011, de uma versão do jogo posterior à de referência,
diz que a taclagem passou a ser determinística (a perda é uma fração calculada de antemão) e que os monstros também são
afetados pela nova regra. Não há sorteio nesse texto. Seguimos o código de referência, que sorteia (regra do autor). A
diferença fica como pendência (§23).

Não portado nesta volta:

- o invisível: o texto da comunidade diz que o invisível não tacla; o código de referência não tem essa exceção na
  checagem do movimento. Fica como pendência; o efeito 150 é de outra volta.

## 22. Teste da troca pelo caminho de lançamento (volta TK2)

O §17 diz que só o primeiro alvo da lista de alvos é trocado. Até aqui esse ponto era coberto só pela troca direta
(`swap`), sem passar pelo lançamento. Esta volta prova o caminho real: `Fight::cast`, com uma tabela de feitiço
com o efeito 8 e uma área que pega dois inimigos. O caso: dois inimigos na área, o primeiro na ordem da luta é trocado
com o lançador e o segundo não se mexe. Nenhum pacote do segundo alvo sai.

Nota: o pedido desta volta citava o "item 8 do §18". O §18 tem sete itens; o teste aqui é o que o §17 descreve e o
§19 não cobria pelo lançamento.

## 23. Pendências das voltas TK2 (taclagem do monstro e teste da troca)

1. Sorteio da taclagem (também no monstro): o jogo sorteia (código de referência); a comunidade descreve um tacle
   determinístico (devblog de 2011, versão posterior). Seguimos o código. Confirmar com um cliente real.
2. Número de ação nos pacotes de taclagem do monstro: no código de referência o pacote leva o número da ação do
   movimento, que é zero para a IA e um contador para o personagem. Nosso protocolo não tem a forma `GA;0;104`; todos os
   pacotes de taclagem saem sem número, como no §16. Confirmar com um cliente real.
3. Invisível e taclagem: a comunidade diz que o invisível não tacla; o código sorteia para qualquer lutador que anda.
   Não portado (o efeito 150 é de outra volta).
4. Parada no caminho do monstro ao lado de um inimigo e cortes por armadilha: não portados (mesma pendência do §18.2).
5. Desafios: o jogo chama os desafios depois de uma taclagem que acontece. Não portado (mesma pendência do §18.5).
6. Lutador que anda carregado (8) e taclagem: o monstro que anda carregado é sorteado como o personagem, pelo §16
   (pendência 4 do §18 vale também para ele).

## 24. Estados de carga e o vínculo de carregar (volta CA1)

Carregar (efeito 50) põe dois estados, e o jogo também guarda um vínculo entre os dois lutadores. O estado do carregador
é o 3 e o do carregado é o 8. Os números são os da tabela da §2; o vínculo não é estado, é o que liga um ao outro (é
o que o efeito 51 e os ganchos de andar, morte e teleporte usam).

**Regras desta volta.**

1. Os dois estados são postos com turnos 1 (a tabela guarda só a presença). Eles não são buffs: não entram na lista de
   buffs de 950 e não expiram sozinhos. Só saem pelo efeito 51, pelos ganchos da §25, ou pelo efeito 951.
2. O vínculo liga um carregador a um carregado. Um lutador carregado não tem vínculo de carregador, e um carregador não
   tem vínculo de carregado enquanto não carrega.
3. Carregado fica na célula do carregador, mas não entra na lista de lutadores de célula: não é alvo de feitiço por
   célula, não conta na zona de um feitiço e não conta na checagem de célula livre. Quando sai do carregar, volta a
   contar.
4. O efeito 951 tira o estado (3 ou 8) e não mexe no vínculo, como no código de referência. Por isso o estado e o
   vínculo podem ficar diferentes depois de um 951. Nesta volta o servidor segue a mesma regra.
5. O efeito 50 e o 51 seguem a spec 43 R12: quem põe, o pacote de cada um e as checagens do alvo.

**O que o carregado faz na lista de estados.** Os estados 3 e 8 vão na lista de estados (`GTM`) como os outros estados
(a checagem de tabela da §3 vale). Não há nenhum buff a mais.

**Como fica no servidor.** `Fighter` ganha `carrying` (o carregado de quem carrega) e `carried_by` (o carregador de
quem é carregado), e `template` (o modelo do monstro, para a checagem de invocação estática). `Fight::carry` põe os
estados e o vínculo; `Fight::throw` os tira e põe o carregado na célula. Os dois são chamados por `apply_spell`.

**Testes desta volta (luta, em `crates/game-server/src/fight/`):**

- o efeito 50 põe o estado 3 no lançador e o 8 no alvo, leva o alvo para a célula do lançador e manda os três pacotes
  na ordem da R12;
- o efeito 50 sem alvo na célula não manda nada;
- o efeito 50 num alvo com o estado 6 não manda nada e não liga ninguém;
- o efeito 50 num alvo que é invocação estática (modelo 282) não manda nada e não liga ninguém;
- o carregado não aparece na busca de alvo por célula nem na zona de um feitiço (a checagem de célula livre também o
  ignora);
- o efeito 51 na célula livre e andável solta o carregado, tira os estados e manda os dois pacotes de tirar e o `GA;51`
  com a célula em número;
- o efeito 51 numa célula ocupada por um lutador vivo, ou sem célula andável, não manda nada e não solta;
- o efeito 51 sem carregado não manda nada;
- o efeito 951 num carregador tira o estado 3 e o vínculo fica (regra 4).

**Pendências desta seção:**

1. Estado "pesado" (a comunidade diz que impede ser carregado): o código confere o estado 6 e não o estado "pesado";
   fica a nota. O servidor segue o código.
2. Os pontos da R12 (armadilhas, lançador já ligado, lançador na própria célula, carregado morto) ficam como pendências
   daquela seção.
3. Efeitos de deslocamento (empurrar e puxar) num carregador: o código de referência solta o carregado. Não portado
   nesta volta (fica para a volta CA2 ou depois).

## 25. Ganchos do vínculo de carregar: andar, morte e teleporte (volta CA2)

O vínculo da §24 muda em quatro momentos do jogo. Os quatro estão no código de referência; a comunidade não descreve
esses detalhes, então a regra vem só do código.

1. **Carregador anda.** O carregado segue o carregador até a célula nova, mas só se o carregador tem o estado 3 e o
   carregado tem o estado 8 (o jogo confere os dois, não só o vínculo). Nenhum pacote sai para o carregado; o gasto de
   PM segue o normal. Vale para o lutador que anda pela vez dele e para o monstro que anda pela IA.
2. **Carregado anda.** O vínculo se corta quando o passo é aceito. Não corta quando o caminho é recusado (PM que não
   chega, célula inválida) nem quando a taclagem corta o passo. Pacotes, nesta ordem: o caminho (`GA<n>;1`), depois
   `GA;950;<carregador>;<carregador>,3,0`, depois `GA;950;<carregado>;<carregado>,8,0`, e por último o PM (`GA;129`). O
   carregado anda como sempre, a partir da célula do carregador.
3. **Carregador morre por dano.** Quando o dano leva a vida do carregador a 0, o carregado perde o estado 8 e o vínculo,
   e fica na célula onde o carregador caiu. Pacotes: `GA<n>;950;<carregado>;<carregado>,8,0` e depois
   `GA<n>;950;<carregador>;<carregador>,3,0`. O jogo só libera se o carregador ainda tem o estado 3: um carregador que
   perdeu o estado (951, §24 regra 4) não libera ninguém, e o vínculo fica.
4. **Carregado morre.** O jogo não faz nada: sem pacote e sem desfazer o vínculo. Não portado como regra própria
   (ver §26).
5. **Teleporte (efeito 4) do lançador.** Recusa sem mandar nada quando o lançador carrega alguém ou está carregado (o
   vínculo, não o estado). Só isso vem nesta volta: a checagem de turnos do teleporte não entra aqui.

**Como fica no servidor.** `Fight::walk` (o lutador) e `Fight::walk_steps` (o monstro que anda pela IA) chamam
`leave_carrier` (o carregado que anda corta o vínculo e devolve os dois pacotes) e `drag_carried` (o carregador leva o
carregado, com a conferência dos dois estados). `Fight::free_dead_carriers` roda depois de cada dano da aplicação de
efeito (os efeitos de dano 91 a 100, instantâneos ou com turnos, passam por ali), e solta os carregados dos carregadores
mortos. `Fight::teleport` recusa com o vínculo.

**Testes desta volta (luta, em `crates/game-server/src/fight/`):**

- o carregador que anda leva o carregado para a célula nova, sem pacote para o carregado;
- o carregador sem o estado 8 no carregado não leva o carregado (a conferência dos dois estados);
- o carregado que anda corta o vínculo: caminho, depois os dois 950 com 0 (o carregador primeiro), depois o PM; os dois
  estados saem;
- o carregado com caminho recusado (sem PM) mantém o vínculo e nada sai;
- o carregador morto por dano solta o carregado na célula dele, com os pacotes de 8 e depois de 3, nessa ordem;
- o carregador que perdeu o estado 3 não solta ninguém quando morre (regra 3);
- o carregado que morre não solta nada e o vínculo fica (regra 4, pendência);
- o teleporte do lançador que carrega ou está carregado não sai do lugar e não manda nada.

**Pendências desta seção:**

1. Morte do carregado (regra 4): o código de referência não desfaz o vínculo. O porte literal deixa o carregador ligado a
   um lutador morto; um lançamento de 51 depois disso põe o morto de volta numa célula (o jogo faz o mesmo, pelo código).
   Fica como pendência para conferir no cliente real.
2. Deslocamento (empurrar e puxar) do carregador: o código de referência solta o carregado nesses efeitos, com
   `GA;950` com 0 para os dois e um `GA;51` do carregador com a célula antiga. Não portado nesta volta: o carregado
   fica ligado e acompanha o carregador só nos passos. Pendência, junto com os efeitos de deslocamento.
3. Troca (efeito 8): o servidor recusa pelos estados 3 e 8 (spec 47 §17); o código de referência recusa pelo vínculo.
   As duas regras só diferem depois de um 951 (o estado sai e o vínculo fica). Pendência fora desta área.
4. Buscas por célula da IA de outras áreas (escolha de inimigo e de alvo de feitiço do monstro) ainda podem achar o
   carregado, que está na célula do carregador. Pendência da área da IA.

## 26. Nota sobre o estado "pesado" e resumo das pendências de carregar (volta CA2)

**Nota (estado "pesado" da comunidade).** A comunidade diz que um estado "pesado" impede ser carregado. No código de
referência, o que impede o carregar (efeito 50) é o estado 6 (enraizado). Não há checagem de nenhum outro estado para
carregar, e a tabela de estados deste servidor (§2) não tem estado "pesado" com número próprio. Seguimos o código: o
estado 6 bloqueia o carregar, e o nome "pesado" fica como nota, sem regra. O efeito 51 não confere o estado 6 do
carregado (a checagem está desligada no código).

**Resumo das pendências de carregar (§24 a §26):**

1. Armadilhas ao cair do efeito 51 (spec 43 R12, pendência 1): o servidor ainda não tem armadilhas no movimento.
2. Lançador que já carrega, ao lançar o 50: o jogo não confere; o porte literal troca o vínculo (spec 43 R12, pend. 2).
3. Lançador como primeiro lutador da própria célula: o servidor não liga o lançador a si mesmo (spec 43 R12, pend. 3).
4. Carregado morto (§25 regra 4 e pendência 1).
5. Deslocamento do carregador (§25 pendência 2).
6. Troca do efeito 8 pelo vínculo (§25 pendência 3).
7. Buscas por célula da IA (§25 pendência 4).
8. Teleporte: a checagem de turnos do efeito 4 segue fora desta volta.

**Testes desta volta:** os da §25.

## 27. Empurrão, puxão, troca e buscas da IA com o carregado (volta CA3)

Esta volta fecha três pontos do vínculo de carregar que estavam pendentes na §25 e na §24.

**Regras.**

1. **Empurrão ou puxão de um carregador solta o carregado.** Quando o alvo que se move tem um carregado e o movimento
   acontece (o alvo não está enraizado e há célula na direção), o carregado cai na célula de onde o carregador saiu.
   O carregado perde o estado 8, o carregador perde o estado 3, e o vínculo é cortado. Pacotes, nesta ordem: o
   movimento (`GA;5`, com o lançador como emissor no puxão e o alvo no empurrão, como já é), depois `GA;950` do
   carregador com 0 no estado 3, depois `GA;950` do carregado com 0 no estado 8, e por último `GA;51` do carregador com a
   célula antiga (em número). É a mesma sequência do efeito 51, com a célula antiga no lugar da célula de queda.
2. **Empurrão ou puxão sem movimento não solta ninguém.** Quando o alvo fica no lugar (enraizado, célula sem direção ou
   célula ocupada), nada sai e o vínculo fica.
3. **Buscas por célula da IA ignoram o carregado.** No código de referência o carregado sai da lista de lutadores da
   célula; só o carregador fica nela. Por isso toda busca da IA que acha um lutador por célula pula o carregado: a
   busca de inimigo no entorno de uma célula, a checagem de célula ocupada na escolha de célula e a escolha de célula
   livre no caminho. Como o carregado sempre está na célula do carregador, a checagem de ocupação dava o mesmo resultado
   antes; o que muda é o lutador achado, que passa a ser sempre o carregador.
4. **Troca (efeito 8) pelo vínculo.** O jogo confere duas coisas: o alvo não ter o estado 3 nem o 8 (como o servidor já
   conferia), e nenhum dos dois, lançador e alvo, estar ligado a outro lutador (carregando ou carregado). A diferença com
   a regra só-de-estado aparece depois de um 951 (§24, regra 4): o estado do carregador sai, o vínculo fica, e o jogo
   recusa a troca pelo vínculo. O mesmo vale para o lançador que carrega ou está carregado, o que o servidor não
   conferia antes.

**O que muda no servidor.** `Fight::displace_target` (empurrão e puxão) solta o carregado depois do movimento, pelo
mesmo caminho do efeito 51 (`Fight::set_down`, que o efeito 51 também passa a usar), e em seguida confere as armadilhas
da célula da queda no carregado (spec 43 R12). `Fight::swap` recusa pelo vínculo
dos dois lutadores, além dos estados. A busca de inimigo por célula (`Fight::enemy_fighter_around`) e as outras buscas
de célula da IA pulam o lutador que está carregado.

**Testes desta volta (luta, em `crates/game-server/src/fight/`):**

- o empurrão de um carregador leva o carregador para a célula nova e solta o carregado na célula antiga, com os pacotes
  de movimento, 950 do carregador, 950 do carregado e 51, nessa ordem; os dois estados e o vínculo saem;
- o puxão de um carregador faz o mesmo, com o lançador como emissor do movimento;
- o carregador enraizado não é empurrado nem puxado e não solta o carregado (o vínculo fica);
- a busca de inimigo por célula não acha o carregado (o lutador achado é o carregador, ou nenhum);
- a troca é recusada quando o lançador carrega, quando o lançador está carregado, e quando o alvo carregava e perdeu
  o estado num 951 (o vínculo ainda existe);
- os testes antigos da troca com o estado 3 ou 8 e sem vínculo continuam valendo;
- o empurrão de um carregador solta o carregado numa célula com armadilha, e a armadilha dispara nele depois do `GA;51`
  (o carregador, que já saiu da célula, não leva o golpe).

**Pendências desta seção:**

1. Escolha de inimigo e de alvo pela distância (`nearest_foe`, a lista de alvos do monstro): o servidor escolhe pela lista
   de lutadores, não pela célula, e não muda. Não está claro, pelo código, se o carregado entra nessa lista do jogo
   quando o alvo é escolhido pela distância. Fica pendente para conferir no cliente real.
2. Lançador que já carrega, ao lançar o 50 (spec 43 R12, pendência 2): o código não confere e o vínculo antigo fica
   solto. A regra não é clara o bastante para portar; segue pendente.
3. Lançador como primeiro lutador da própria célula (spec 43 R12, pendência 3): o código liga o lançador a si mesmo.
   Segue pendente.
4. Carregado morto (§25, regra 4 e pendência 1): o código não desfaz o vínculo; o carregador segue ligado a um morto, e o
   morto é solto na célula quando o carregador morre. Não é claro o bastante para portar; segue pendente.
5. Armadilhas na célula de queda: feitas (spec 43 R12). A nota do estado "pesado" (§26) segue como está.
6. Carregado como alvo de empurrão ou puxão: não acontece no servidor, porque o alvo de zona e o de célula pulam o
   carregado. Não há regra a portar.
