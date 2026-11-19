# 11 — Mensagens do mapa e movimento (C6, C7)

Implementação: `retro_protocol::map` e `retro_protocol::server` (tipos), `headless_client` (passos),
`headless_client::fake_server` (mundo sintético). Fonte: comportamento do servidor de referência (the reference) e da
sonda de passo; nada copiado.

## Regra de leitura tolerante

Cada item guarda os campos como vieram; os campos tipados são lidos deles por métodos. Assim `escrever(ler(x)) == x`
mesmo com campos que este cliente não entende, e um campo ilegível vira "nenhum" sem derrubar a mensagem. Item de
lista que não se deixa ler fica cru (`ActorChange::Raw`); mensagem que não se deixa ler vira `Unknown`
(`read_or_raw`).

## Atores: `GM|<item>|<item>...`

Item: `+<campos>` entra, `~<campos>` muda, `-<id>` sai. Campos separados por `;`:

| Índice | Campo |
|---|---|
| 0 | célula |
| 1 | direção (0 a 7) |
| 2 | bônus (estrelas do grupo de monstros; 0 nos outros) |
| 3 | id do ator (negativo para não jogáveis e monstros) |
| 4 | nome (personagem), modelo (não jogável) ou números dos monstros separados por vírgula (grupo) |
| 5 | tipo: classe (> 0, personagem; pode vir `classe,título`), -1 / -2 lutador, -3 grupo de monstros, -4 não jogável, -5 vendedor, outros negativos (coletor, prisma, montaria em cercado...) |
| 6 | figura com escala: `figura^escala` ou `figura^largura x altura` (porcento); várias separadas por vírgula (grupo de monstros; mascote que segue o personagem) |

Depois do índice 6, por tipo:

- **personagem**: 7 sexo; 8 alinhamento (`alinhamento,0,grau,nível+id[,1]`); 9 a 11 cores (hexadecimal, `-1` =
  nenhuma); 12 acessórios (`arma,chapéu,capa,mascote,escudo`, números de item em hexadecimal; item vivo traz
  `número~tipo~aparência`); 13 aura (0, 1 ou 2); 14 emote; 15 tempo do emote; 16 e 17 guilda (nome, brasão) ou
  vazios; 18 velocidade/restrição; 19 montaria (cores da montaria; vazio a pé); 20 morto; 21 vazio (o item termina
  com `;`).
- **não jogável**: 7 sexo; 8 a 10 cores; 11 acessórios; 12 clipe extra; 13 ilustração própria.
- **vendedor**: 7 a 9 cores; 10 acessórios; depois, campos da loja.
- **grupo de monstros**: 7 níveis (vírgulas); depois, por monstro, `cores` e `0,0,0,0`.

## Objetos: `GDF`, `GDO`

- `GDF|<célula;estado;interativo>|...`: estado (quadro) do objeto interativo da célula; `interativo` é 1 ou 0 e pode
  faltar.
- `GDO+<célula;item;extra>` objeto posto no chão; `GDO-<célula>` tirado.
- `fC<n>`: número de lutas no mapa.

## Personagem: `As`, `Ow`, `SL`

- `As<grupo>|<grupo>|...`, grupos com números separados por vírgula: 0 experiência (atual, mínimo do nível, mínimo do
  próximo); 1 kamas; 2 capital; 3 pontos de feitiço; 4 alinhamento (`a~a,nível,grau,honra,desonra,asas`); 5 vida
  (atual, máxima); 6 energia (atual, máxima); 7 iniciativa; 8 prospecção; 9 PA e 10 PM (base, equipamento, dons,
  efeitos, total); 11 a 16 força, vitalidade, sabedoria, sorte, agilidade, inteligência (base, equipamento, dons,
  efeitos); depois alcance, invocações, danos, curas, críticos, esquivas e resistências, que ficam como vieram.
- `Ow<usados>|<máximo>`: carga.
- `SL<id~nível~posição>;...`: feitiços; posição em hexadecimal, 1 a 30 = na barra, outro número = fora da barra.
  (`SLo+`/`SLo-` são outra mensagem e ficam desconhecidas.)

## Informação e chat

- `Im<código>[;<parâmetros>]`: texto do idioma pelo código (o primeiro dígito é o tipo); parâmetros separados por
  `~`.
- `cMK<canal>|<id>|<nome>|<texto>[|<extra>...]`: chat; canal vazio = mapa.
- Cliente: `BM<canal>|<texto>|` (canal `*` = mapa).

## Movimento e troca de mapa (o que o servidor de referência faz)

1. O cliente manda `GA001<caminho>`: só os trechos (direção + célula do fim de cada trecho reto), sem a célula de
   partida.
2. O servidor confere (ver `12-caminho-e-visao.md`). Destino que não anda: `GA;0`. Caminho válido ou cortado: manda
   a todos do mapa `GA<ação>;1;<id>;a<célula de partida><caminho>` (a primeira "passada" é a direção 0 com a célula
   de partida). Caminho inválido: o mesmo aviso, com um trecho que não sai do lugar.
3. O cliente anima e, ao terminar, manda `GKK<ação>` (ou `GKE<ação>|<célula>` se parou antes).
4. Se a célula final tem ação de fim de movimento (saída de mapa), o servidor tira o ator (`GM|-<id>`) e manda
   `GDM|<mapa>|<data>|<chave>`; o cliente carrega o mapa e pede `GI`; o servidor responde com `GM`, `GDF`, `fC`, `GDK`.

O servidor falso (`fake_server`) faz exatamente isso no mundo sintético (três mapas, saídas leste e oeste), com a
regra de conferência de `retro_game::pathfinding::check`.

## Conferido

- Ida e volta de cada mensagem com amostras sintéticas (`retro-protocol/tests/map.rs`), campos a mais preservados.
- Captura real: `DOFUS_RETRO_CAPTURA=<arquivo>` (uma mensagem por linha, como a sonda imprime) — **a rodar no Mac**.
- C6: `headless-client --walk <célula>` anda 1001 → 1002 → 1001 no servidor falso (`tests/walk.rs`); no Mac,
  contra o the reference: `--pack <pacote> --walk <célula de saída de 6825>`.
