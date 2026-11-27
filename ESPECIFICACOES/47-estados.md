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

Os testes ficam em `crates/game-server/src/fight.rs` (lutas) e `crates/game-server/src/spells.rs` (leitura da tabela):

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

Em `crates/game-server/src/fight.rs`:

- o empurrão não move o alvo enraizado, e não manda pacote;
- o puxão não move o alvo enraizado, e não manda pacote;
- o empurrão e o puxão continuam a mover um alvo que não está enraizado (já cobertos pelos testes de empurrão e puxão);
- o helper de entrada manda, para cada lutador, um `GA7;950` com `,1` por estado, na ordem do time 1 e depois do time 0;
  com nenhum estado, não manda nada.
