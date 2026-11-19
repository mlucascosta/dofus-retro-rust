# 06 — Pacote de dados

Tudo o que é visual e sonoro do Dofus Retro (figuras, animações, ilustrações, itens, feitiços, chão e objetos de
mapa, interface, músicas e efeitos) e todos os dados (idioma, mapas) chegam ao jogo em Rust por uma pasta: o
**pacote de dados**. Ele é gerado no computador do autor, a partir dos arquivos do jogo que ele tem, e **nunca entra
em repositório**. O jogo acha o pacote pela variável de ambiente `DOFUS_RETRO_DADOS`.

## Pastas

```
<pacote>/
  pacote.json                  índice (abaixo)
  idioma/<tipo>_<língua>.json  formato idioma-1
  mapas/<id>_<data>.txt        mapa claro
  figuras/<caminho>/           folha.json + base.png + mascara.png     (clips/sprites)
  itens/<tipo>/<n>.png         (+ pasta de figura quando o item é pintado pela cor do portador)
  ilustracoes/<sub>/<n>.png    (artworks: big, mini, faces, breeds, illu, symbols, servers)
  feiticos/<n>/                figura + efeito.json
  graficos-de-mapa/<g1|g2|o1..o12|cell>/   atlas + ancoras.json
  interface/<caminho>/         demais clips, documentos, tutoriais, emblemas, emotes...
  sons/musicas/<arquivo>.mp3
  sons/efeitos/<arquivo>.mp3
```

## Índice `pacote.json`

```json
{"formato": "pacote-1", "versao_do_jogo": "1.39.8", "gerado_em": "...",
 "recursos": [
   {"id": "figura/80", "tipo": "figura", "caminho": "figuras/80", "origem": "clips/sprites/80.swf", "estado": "pendente"},
   {"id": "musica/32", "tipo": "musica", "caminho": "sons/musicas/fig_amakna.mp3", "origem": "audio/musics.swf",
    "estado": "convertido", "laco": true, "volume": 100}
 ]}
```

- `id` único e estável (`<tipo>/<número ou caminho>`); `caminho` relativo, sem `..`; `estado` é `convertido` ou
  `pendente`.
- Tipos: `idioma`, `mapa`, `figura`, `ilustracao`, `item`, `feitico`, `grafico_de_mapa`, `interface`, `musica`,
  `efeito_sonoro`, `ambiente`.
- **Todo recurso do jogo original tem entrada**, convertido ou não: cada `.swf` do cliente (exceto idioma e os dois
  de áudio, que entram pelos JSON de idioma e pelos sons) e cada som listado no idioma `audio`. Assim o pacote diz
  sozinho o que falta. Gerado por `retro-conversor indice <cliente> <pacote>`.
- Versão: o campo `formato` muda quando o formato muda de jeito incompatível; o leitor recusa formato desconhecido.

## Sons e música

- `audio/musics.swf` traz 42 sons (MP3 estéreo, 44,1 kHz) e `audio/effects.swf` 905 sons (MP3, 11 a 44 kHz,
  quase todos mono), todos exportados por nome. Convertem-se extraindo cada som como o MP3 que já é (sem
  recodificar).
- O idioma `audio` dá o índice: `AUM` (42 músicas) e `AUE` (766 efeitos) com, por entrada, `f` (nome do arquivo),
  `l` (laço), `v` (volume), `o` (deslocamento) e `s` (indicador ainda sem significado conferido); `AUA` (20 ambientes)
  com `bg` (sons de fundo em laço), `n` (sons esporádicos) e `mind`/`maxd` (intervalo entre eles, em segundos,
  dedução); `AUMC`, `AUEC`, `AUAC` dão nomes legíveis a esses números (ex.: músicas de luta por região).
- Que música toca: o idioma `maps` traz, por subárea (`MA.sa`), `m` (lista de músicas), `v` (subáreas vizinhas, dedução),
  `a` (área) e `n` (nome); cada área (`MA.a`) aponta para a superárea (`sua`). O arquivo de cada mapa traz
  `musicId` e `ambianceId`. Regra a confirmar no cliente: o mapa usa a música da sua subárea (uma da lista), com o
  `musicId` do mapa quando ele tem um; o ambiente vem de `ambianceId`; em luta, a música de luta da região.
- 905 sons em `effects.swf` contra 766 no índice: os demais devem ser os disparados por nome (dedução), pelo código das figuras e dos
  feitiços (ver `04-destino-dos-swf.md`); entram no pacote com id pelo nome exportado quando o conversor existir.
