# 01 — Protocolo de rede (login e jogo)

Especificação em palavras próprias, montada por observação do tráfego (cliente falso em Python do autor,
sonda de movimento) e por leitura dirigida do servidor emulador. Nenhum trecho de código foi copiado.
Implementação: `crates/retro-protocolo`.

## 1. Transporte

- TCP, texto. Login na porta 450, jogo na 5555 (as do canteiro).
- **Servidor → cliente:** cada pacote é um texto UTF-8 terminado pelo byte zero.
- **Cliente → servidor:** cada pacote termina com o byte zero e contém uma ou mais linhas, cada uma terminada
  por `\n`. Cada linha é uma mensagem. O cliente original manda conta e senha juntas, em duas linhas do mesmo pacote.
- O leitor precisa aceitar pacote partido em qualquer byte (inclusive no meio de um caractere de vários bytes) e
  vários pacotes num só `read`. Texto que não é UTF-8 válido não derruba a conexão.
- O identificador da mensagem não tem tamanho fixo (`HC`, `AlK`, `GDM`). O mesmo par de letras tem sentido diferente
  em cada direção (`AL` do cliente pede a lista; `ALK` do servidor é a lista).

## 2. Alfabeto

64 símbolos, nesta ordem: `a`–`z` (0–25), `A`–`Z` (26–51), `0`–`9` (52–61), `-` (62), `_` (63).
Usado na cifra da senha, nos códigos de célula e direção e no texto das células dos mapas.

## 3. Cifra da senha

O login manda `HC` + chave (32 símbolos no emulador). Para o caractere da senha na posição *i*, com código *c*, e o
caractere da chave na mesma posição, com código *k*, saem dois símbolos: o de índice `(c div 16 + k) mod 64` e o de
índice `(c mod 16 + k) mod 64`. O resultado leva o prefixo `#1`. A chave precisa ter pelo menos o tamanho da senha.

## 4. Sequência de entrada

Setas: `→` cliente manda, `←` servidor manda. Entre colchetes, mensagens que podem vir no meio e devem ser toleradas.

| # | Onde | Mensagem | Significado |
|---|---|---|---|
| 1 | login | ← `HC<chave>` | chave da senha |
| 2 | login | → `1.39.8` | versão (linha sem prefixo) |
| 3 | login | → `<conta>` e `#1<senha cifrada>` | duas linhas sem prefixo, num pacote |
| 4 | login | → `Af` | pede a fila |
| 5 | login | ← [`Af<pos>|...`, `Ad<apelido>`, `Ac<comunidade>`, `AH<servidores>`] `AlK<0|1>` [`AQ<pergunta>`] | conta aceita; 1 = moderador |
| 5' | login | ← `AlE<motivo>[detalhe]` | recusa: `f` dados errados, `v` versão, `b` banida, `d` já conectada, `k` banimento com prazo, `r` falta apelido |
| 6 | login | → `Ax` ; ← `AxK<assinatura>|<servidor>,<personagens>|...` | servidores onde a conta tem personagem |
| 7 | login | → `AX<servidor>` ; ← `AYK<host>:<porta>;<bilhete>` | onde fica o jogo e o bilhete |
| 7' | login | ← `AXE<motivo>` | `d` indisponível (logo depois de ligar o jogo leva segundos para se anunciar: tentar de novo), `f` cheio, `r` sem permissão |
| 8 | jogo | ← `HG` | cumprimento ao conectar |
| 9 | jogo | → `AT<bilhete>` ; ← `ATK<x>` ou `ATE` | entrada pelo bilhete |
| 10 | jogo | → `AV` ; ← `AV<n>` | versão regional |
| 11 | jogo | → `AL` ; ← `ALK<assinatura>|<n>|<personagem>|...` | lista |
| 12 | jogo | → `AA<nome>|<classe>|<sexo>|<cor1>|<cor2>|<cor3>` ; ← `AAK` e de novo `ALK...`, ou `AAE<motivo>` | criação; motivo `a` nome existe, `f` conta cheia, `F` falha |
| 13 | jogo | → `AS<id>` ; ← `ASK|...` ou `ASE` | escolha |
| 14 | jogo | → `GC1` ; ← `GCK|1|<nome>` ... `GDM|<mapa>|<data>|<chave>` | cria o jogo e manda entrar no mapa |
| 15 | jogo | → `GI` ; ← [`GM|...`, `GDF|...`, ...] `GDK` | conteúdo do mapa; `GDK` fecha |

Entre o passo 7 e o 8 o cliente original espera um pouco: o login avisa o jogo da conta por outro canal.

## 5. Formatos

- **Lista de personagens (`ALK`)**: `ALK<assinatura em ms>|<quantidade>` e, para cada personagem,
  `|id;nome;nível;figura;cor1;cor2;cor3;equipamento;vendedor;servidor;morto[;mortes]`. Cores em **hexadecimal**
  minúsculo, `-1` = nenhuma. Equipamento é uma lista separada por vírgulas (aparência).
- **Criação (`AA`)**: cores em **decimal**, `-1` = nenhuma. Sexo 0 ou 1. O servidor do Dofus aceita classe 1 a 12
  (o canteiro do autor estendeu até 20).
- **Escolhido (`ASK`)**: `ASK|id|nome|nível|classe|sexo|figura|cor1|cor2|cor3|inventário` (cores em hexadecimal;
  classe -1 quando transformado; inventário é uma lista separada por `;`).
- **Estados dos servidores (`AH`)**: itens `id;estado;completude;pode_entrar` separados por `|`.
- **Mapa (`GDM`)**: número do mapa, carimbo de data (parte do nome do arquivo do mapa no cliente) e chave de
  decifração do arquivo (ver `03-mapa.md`).

## 6. Movimento

- Célula em dois símbolos: `alfabeto[célula div 64]` + `alfabeto[célula mod 64]`.
- Direção num símbolo, `a` a `h` (0 a 7).
- Caminho: passos de três símbolos (direção + célula).
- → `GA001<caminho>`: pede para andar (ação 1, movimento). O caminho pode ter um só passo (direção e destino).
- ← `GA<n>;1;<ator>;<caminho>`: o servidor confirma a todos do mapa; `<n>` é o número da ação (0 na primeira);
  o primeiro passo do caminho é a célula de partida (`a` + célula atual).
- ← `GA;0`: pedido recusado (célula inválida, personagem ocupado...).
- → `GKK<n>`: o cliente avisa que a animação terminou; só então o servidor move de fato o personagem e,
  se a célula tiver ação (troca de mapa), manda `GDM|...` do mapa novo; o cliente responde `GI` de novo.
- → `GKE<n>|<célula>`: o movimento foi interrompido na célula.
- Outros `GA` (luta: `GAS`, `GAF`, tipos 2, 300, 900...) ficam como texto cru até serem especificados.

## 7. Mensagens desconhecidas

Toda mensagem que não está aqui é guardada inteira, como texto, e não interrompe a conversa. Mensagem com prefixo
conhecido e conteúdo fora do formato é erro de leitura, que quem lê pode transformar em texto cru.

## 8. O que falta especificar (ordem sugerida)

Conteúdo de `GM` (atores no mapa), `GDF` (estados de objetos), `As` (atributos), `Ow`, `SL` (feitiços), `BN`/`Im`
(informações), chat (`cM`/`BM`), luta inteira (`GJ`, `GP`, `Gt`, `GTS`/`GTF`, `GA` de feitiço), trocas (`E...`),
diálogo (`D...`). Ver `PORTE.md`.
