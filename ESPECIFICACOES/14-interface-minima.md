# 14 — Interface mínima (C17 e o começo de C18)

Especificação própria do comportamento das telas de entrada e do painel de jogo do porte. Não reproduz a arte das
telas originais: posições vêm do leiaute do pacote (`leiaute-1`, ver `10`) quando ele existe.

## 1. Telas e fluxo

Tela de 742 × 556; no jogo, o mapa ocupa 742 × 432 em cima e o painel o resto.

| Tela | Componentes (papéis) | Ação | Mensagem | Resposta esperada |
|---|---|---|---|---|
| Entrada | conta, senha, entrar | Confirmar ou clicar em entrar | conecta ao login, versão, conta + senha cifrada com a chave recebida | lista de servidores, ou aviso ("Conta ou senha erradas.", conta banida, versão) |
| Servidores | lista, entrar | escolher linha + entrar (ou escolha sozinha se só há um e foi pedido) | pedido de endereço do servidor | endereço + bilhete → conecta ao jogo, envia bilhete, pede lista |
| Personagens | lista, entrar, criar | escolher + entrar / criar | escolha do personagem | entra no jogo (mapa) |
| Criação | classes, nome, criar | escolher classe, digitar nome, criar | criação (classe, sexo, cores neutras) | lista atualizada (volta para Personagens) ou aviso |
| Jogo | mapa, chat, atributos, barra de feitiços | clicar no mapa (andar), clicar no chat e digitar | caminho, fala | movimento, troca de mapa, linhas de chat |

Teclas: texto vai para o campo em foco; Tab passa ao próximo campo; Apagar tira o último caractere; Confirmar age
como o botão da tela. A senha aparece como asteriscos.

## 2. Leiaute

Para cada tela, procura o molde no pacote (`UI_<molde>.json`). Nomes dos moldes usados — **a conferir** com os 295
moldes reais: entrada `Login`, servidores `ServerList`, personagens `ChooseCharacter`, criação `CreateCharacter`.
Ligação componente → papel: primeiro pelo nome do componente igual ao papel; senão pela ordem dos tipos (campos de
texto editável para conta/senha/nome, botões para entrar/criar, listas para lista/classes). Papel que não se achou
usa o leiaute próprio. Sem molde, tudo usa o leiaute próprio (caixas fixas centradas).

## 3. Painel do jogo (mínimo de C18)

- Chat: as últimas 6 linhas (`nome: texto`); campo de digitação que ganha foco ao clicar; Confirmar envia no canal
  geral.
- Atributos: vida atual/máxima, PA e PM, kamas e carga (usada/máxima), a partir das mensagens de atributos e carga.
- Barra de feitiços: os feitiços aprendidos com posição na barra, pelo nome do idioma tipado.
- Rótulo do mapa: "Área (Subárea)" e coordenadas, pelo idioma `maps`.

## 4. O que a casca faz

A interface devolve pedidos: conectar ao login, trocar para o servidor de jogo, enviar mensagem, e os pedidos do
estado do jogo (carregar mapa, tocar som). A casca executa; a interface não abre conexões.

## 5. Textos

Todo texto que aparece para quem joga (rótulos, botões, avisos, erros de entrada, ajuda e mensagens do terminal dos
binários `client` e `headless-client`) está em português do Brasil num lugar só: `retro_game::texts`. A lógica nunca
escreve texto de jogador no meio do código; usa as constantes e funções de lá. Os textos do conversor (ferramenta do
autor) ficam em `converter::texts`. Os dados do jogo (nomes de mapas, classes, itens, feitiços) vêm do idioma `pt` do
pacote, não dessa tabela.
