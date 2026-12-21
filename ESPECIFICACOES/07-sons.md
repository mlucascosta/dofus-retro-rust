# 07 — Sounds: files, index and music-per-map rule

Reader: `retro_data::sound` (`SoundIndex`, `mp3_frame`, `mp3_duration`, `map_track`).
Converter: `sons` profile of the converters (no external designer).

## Origin

- `audio/musics.swf`: 42 sounds; `audio/effects.swf`: 905 sounds. All MP3 (music stereo 44.1 kHz; effects almost all
  mono, 11 to 44 kHz), each with an exported name (music: the file name itself, such as `x.mp3`; effects: file names
  or monster and action names, without extension).
- Each sound has, in the file, the sample count and the rate: the duration comes from there, without decoding.
- The sound block carries 2 bytes of initial delay before the MP3; the converter strips them and writes the MP3 as it
  came, without re-encoding. PCM format (if it appears) becomes WAV; no sound in 1.39.8 is PCM.

## Destination

```
sons/musicas/<nome exportado>.mp3
sons/efeitos/<nome exportado>[.mp3]
sons/sons.json
```

`sons.json` (`formato: sons-1`):

| Field | Content |
|---|---|
| `sons` | list: `id`, `tipo` (`musica` or `efeito_sonoro`), `numero` (in the `audio` language, or null), `nome`, `arquivo` (path in the pack, or null if the language cites a sound that does not exist), `laco`, `volume` (0–100), `deslocamento`, `indicador_s` (`s` field of the language, meaning not verified), `duracao_ms`, `taxa`, `canais` |
| `nomes` | lowercase name → id: the readable constants of the language (`AUMC`, `AUEC`), the language's file name (with and without extension) and the exported name |
| `ambientes` | `numero`, `fundo` (ids of the looping sounds), `esporadicos` (ids drawn at random), `intervalo_min_s`, `intervalo_max_s` |
| `nomes_de_ambiente` | readable ambience constants (`AUAC`) → number |

Ids: `musica/<n>` and `efeito_sonoro/<n>` by the language number; the sounds that have only a name (requested by the
code of figures and spells) are `efeito_sonoro/nome/<nome>`. The language name and the exported one match without
case difference (3 effects match only this way).

## Link with the `audio` language

`AUM` (music) and `AUE` (effects) are lists indexed by number, with `f` (file), `l` (loop), `v` (volume),
`o` (offset), `s`. Checked in 1.39.8: the 42 musics and the 766 numbered effects match an exported sound; 139
exported effects have no number (they are requested by name).

## Sounds requested by the code

The figures, spells, items and cutscenes request sounds by name from the program's sound object (`som` event of the
sheet, `05-figura.md`). Of the 876 distinct names requested by the code: 429 match an `AUEC` constant, 176 match an
exported name, and the rest match nothing (the program plays nothing; deduction). The sheet converter writes the id
when it finds one and null when it does not.

## Which music and which ambience play (rule)

Game rule:

1. When a map finishes loading: if the map's `ambianceId` > 0, the ambience with that number (`AUA`) starts; if
   `musicId` > 0, the music with that number starts, looping. A map with 0 does not change what is already playing.
   (`retro_data::sound::map_track`.)
2. At the end of a fight, the map's music (`musicId`) returns.
3. Fight music: the program reads numbers from `AUMC` by name (`FIGHT_<região>`); **which name each fight uses: rule
   not yet confirmed** (needs the program). Hypothesis: by the map's super-area/area.

Measured on the 9,460 maps: 8,162 have `musicId` > 0 (8,158 of those exist in `AUM`); 7,691 have `ambianceId` > 0
(all exist in `AUA`). The subarea's music list (`MA.sa[...].m`, `maps` language) always has one music; it coincides
with the map's `musicId` in only 2,054 of the 8,162 maps with music. **What the subarea list is for: rule not yet
confirmed** (map loading uses only `musicId`; needs the program).

Ambience: plays the `fundo` sounds in a loop and, at each interval drawn between `intervalo_min_s` and
`intervalo_max_s`, one of the `esporadicos` (deduction from the field names; to be confirmed with the program).

## Check on the real files

947 sounds extracted in 0.8 s (98.9 MB). Sample of 60 opened by an external decoder: 60 decode; in 54 the duration
matches (±80 ms) the file's; in the remaining 6 (all effects with only a name) the decoder estimates 0.2 s more
(estimate by average rate; the file's duration is the reference).
