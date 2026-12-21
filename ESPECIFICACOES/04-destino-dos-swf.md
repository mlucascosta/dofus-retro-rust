# 04 — Destination of the SWF files: no SWF in the Rust game

Author's rule (19/11/2026): "every swf must also become rust". Adopted reading: the Rust game opens no `.swf` file.
Each SWF family has (1) its own target format, (2) a converter and (3) a Rust reader.
What is Ankama data or art, once converted, stays in the **data pack** (`06-pacote-de-dados.md`), outside this
repository; the code that was inside the SWF files becomes engine behavior, written from specification.

## Target formats

| Format | For | Specification | Rust reader |
|---|---|---|---|
| `idioma-1` (JSON) | language files | `02-idioma.md` | `retro_data::destination::lang_from_json` |
| plain map (text) | maps | `03-mapa.md` | `retro_data::destination::PlainMap::read` |
| `folha-2` (folder: `folha.json` + PNG pages + masks) | **all the art**: figures, items, illustrations, spells, map graphics, interface, program art | `05-figura.md` | `retro_data::sheet::FrameSheet` (PNG: `retro_data::png`) |
| `sons-1` (MP3 as it came + `sons/sons.json`) | music and sound effects | `07-sons.md` | `retro_data::sound::SoundIndex` |
| map pieces (computed) + sheets from `graficos-de-mapa/` | draw a map | `08-graficos-de-mapa.md` | `retro_data::map_graphics` |
| `efeito-1` (`efeito.json` next to the sheet) | spells, auras, cutscenes | `09-efeitos.md` | `retro_data::effect::Effect` |
| `leiaute-1` (one JSON per screen) | screen templates of the program | `10-interface-e-leiautes.md` | `retro_data::layout::Layout` |
| `documento-1` (JSON) | documents and tutorials | `10-interface-e-leiautes.md` | `retro_data::destination::document_from_json` |
| `pacote-1` index | the whole pack | `06-pacote-de-dados.md` | `retro_data::pack::DataPack` |

## Plain map

UTF-8 text (only ASCII in practice), one line `campo = valor` per field: `id`, `width`, `height` and, when present,
`backgroundNum`, `ambianceId`, `musicId`, `bOutdoor`, `capabilities`; the last line is `mapData = ` followed by the
cells in plain form (10 symbols each, see `03-mapa.md`). It is exactly what the decryption tool writes, so the two
paths mix without conversion.

## Language in JSON

`{"formato": "idioma-1", "variaveis": {...}}`. Each variable of the language file becomes a JSON value: object,
list, text, number, boolean or null (undefined becomes null). Numeric keys remain text.

## Embedded code that becomes engine behavior

Summary per family, without copying code:

| Family | What the code does | Behavior to specify |
|---|---|---|
| figures (`clips/sprites`) | paints parts by the player's color cell; plays sound on certain frames; signals end of animation; attaches accessories | painting by mask; per-frame events and attachment points in the sheet (`05`) |
| items (`clips/items`) | paints parts by the body, head or lower-body color (equipment worn) | same mask painting, with the wearer's cells |
| illustrations (`artworks/big`, `faces`, `breeds`) | paint hair, skin and clothing by the character's colors | same |
| spells (`clips/spells`) | procedural animation: origin and destination position in the cell, angle, random numbers, clips created and removed on every frame | behavior type in `efeito.json` (`09`) + engine executor for `orientado` and `particulas` |
| auras | timers and random choice | same, simplified |
| map graphics (`gfx`) | animated objects with a random frame; some painted | object animation with a random start |
| documents and tutorials (`data/docs`, `data/tutorials`) | only store fields (title, pages, actions) | `documento-1` (`10`) + own screen |
| program (`loader`, `preloader`, `modules/core`, `soma`) | is the whole game | the port itself (`PORTE.md`) |
