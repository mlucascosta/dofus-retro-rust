# 06 — Pacote de dados

Tudo o que é visual e sonoro do Dofus Retro (figuras, animações, ilustrações, itens, feitiços, chão e objetos de
mapa, interface, músicas e efeitos) e todos os dados (idioma, mapas, documentos) chegam ao jogo em Rust por uma pasta:
o **pacote de dados**. Ele é gerado no computador do autor, a partir dos arquivos do jogo que ele tem
(`ferramentas/gerar_pacote_de_dados.sh` da ferramentas externas), e **nunca entra em repositório**. O jogo acha o pacote pela
variável de ambiente `DOFUS_RETRO_DADOS`.

## Pastas

```
<pacote>/
  pacote.json                         índice (abaixo)
  idioma/<tipo>_<língua>.json         idioma-1                       (02)
  mapas/<id>_<data>.txt               mapa claro                     (03)
  figuras/<caminho>/                  folha-2                        (05)  clips/sprites (+ accessories, chevauchor)
  itens/<tipo>/<n>/                   folha-2                        (05)  clips/items
  ilustracoes/<sub>/<n>/              folha-2                        (05)  clips/artworks
  feiticos/<n>/, feiticos/icons/<n>/  folha-2 + efeito.json          (05, 09)
  graficos-de-mapa/<g1..o12|cell>/    folha-2, uma animação por número (08)
  graficos-de-mapa/fundos/<nome>/     folha-2                        (08)  clips/maps
  interface/clips/<...>/              folha-2 (+ efeito.json, fluxo.mp3) (10)
  interface/data/docs/swf/<n>/        folha-2 (imagens dos documentos)
  interface/programa/<nome>/          folha-2 da arte do programa + moldes/UI_<tela>.json e moldes/<composto>.json
                                      + estilos.json (estilos-1) no loader (10, 16)
  documentos/<nome>.json, tutoriais/<nome>.json   documento-1      (10)
  sons/musicas/*.mp3, sons/efeitos/*.mp3, sons/sons.json          (07)
  _conversao/<perfil>.jsonl, <perfil>.log   registro dos conversores (retomada, falhas, medidas)
```

## Índice `pacote.json`

```json
{"formato": "pacote-1", "versao_do_jogo": "1.39.8", "gerado_em": "",
 "recursos": [
   {"id": "figura/80", "tipo": "figura", "caminho": "figuras/80", "origem": "clips/sprites/80.swf",
    "familia": "figuras", "estado": "convertido"},
   {"id": "item/9/1", "tipo": "item", "caminho": "itens/9/1", "origem": "clips/items/9/1.swf",
    "familia": "itens", "estado": "falhou", "motivo": "..."},
   {"id": "musica/32", "tipo": "musica", "caminho": "sons/musicas/fig_amakna.mp3", "origem": "audio/musics.swf",
    "familia": "musicas", "estado": "convertido", "laco": true, "volume": 100}
 ]}
```

- `id` único e estável; `caminho` relativo, sem `..`; `familia` é uma das 17 linhas da tabela "Destino de cada SWF"
  do `PORTE.md` (`retro_data::pack::FAMILIES`).
- `estado`: `convertido` (o destino existe: arquivo, ou pasta não vazia), `falhou` (o registro do conversor diz que
  a última tentativa falhou; `motivo` traz o porquê) ou `pendente`.
- Tipos: `idioma`, `mapa`, `figura`, `ilustracao`, `item`, `feitico`, `grafico_de_mapa`, `interface`, `musica`,
  `efeito_sonoro`, `ambiente`, `documento`, `tutorial`.
- **Todo recurso do jogo original tem entrada**, convertido ou não: cada `.swf` do cliente (exceto idioma e os dois de
  áudio) e cada som (do `sons/sons.json`, quando os sons já foram extraídos; antes disso, das listas do idioma
  `audio`). Assim o pacote diz sozinho o que falta. Gerado por `retro-converter index <cliente> <pacote>`.
- `retro-converter completeness <pacote>` imprime a tabela por família (total, convertidos, falhas, pendentes, %);
  `DataPack::completeness()` dá os mesmos números.
- Versão: o campo `formato` muda quando o formato muda de jeito incompatível; o leitor recusa formato desconhecido.
  `familia` e `falhou` foram acrescentados sem trocar a versão (índices antigos leem com família vazia).
