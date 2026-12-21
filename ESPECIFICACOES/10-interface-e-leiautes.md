# 10 — Interface, screen layouts, documents and tutorials

## Interface art

Everything in `clips/` that is not a figure, item, spell, illustration or map graphic — loose files (`ground`,
`objects`, `cells`, `circle`, `flag`, `highlight`, `ready`, state and effect icons...), `emblems`,
`challenges`, `jobs`, `alignments`, `smileys`, `emotes`, `gifts`, `extra`, `auras`, `cinematics` —, the images of
documents (`data/docs/swf/*.swf`) and the program's exported art (`loader.swf` and the other three) become sheets
(`05-figura.md`) in `interface/<source path without .swf>` (the program in `interface/programa/<nome>`). Zoom 1, and 2
for `emotes` and `smileys`. Each sheet has the `raiz` animation (the main timeline, when it draws something) and one
animation per exported symbol. Auras and cinematics get an `efeito.json` (`09-efeitos.md`); a cinematic with continuous
sound gets `fluxo.mp3` (the MP3 blocks of the timeline, joined).

## Screen layout (`leiaute-1`)

Each screen of the original program's interface has a **template**: an exported clip named `UI_<tela>` in `loader.swf`
(there are `_TripleFramerate` variants). The template is data, not code: the components it places in the first frame.
Destination: `interface/programa/loader/moldes/UI_<tela>.json`. Reader: `retro_data::layout::Layout`.

| Field | Content |
|---|---|
| `tela` | name without the `UI_` prefix |
| `quadros` | frames of the template (almost always 1) |
| `componentes` | list: `nome` (instance name, as the program calls it; null if none), `profundidade`, `tipo` (exported name of the symbol — for example the button, list or window component — or `clipe`, `forma`, `texto`, `texto_editavel`), `simbolo`, `x`, `y` (origin, in pixels), `escala` `[x, y]`, `caixa` `[x0, y0, x1, y1]` (occupied area) or null, `largura`, `altura` |

Fields added on 19/11/2026 (complete templates; older readers ignore them):

| Field | Content |
|---|---|
| `parametros` | values that the component's creation code writes into it (read from the file structure by a minimal emulator of the initialization code): skin names (`backgroundUp`, `backgroundDown`, `background`), icon (`icon`), style (`styleName`), label (`label`, `text`), row height (`rowHeight`), cell renderer (`cellRenderer`)... |
| `tamanho` | `[largura, altura]` of a component from the interface library: the base box of the component (the measurement frame of its first frame: 100 × 18 the button, 100 × 20 the label, 100 × 25 the text field...) times the scale; null on the others |
| `escala`, `giro` | terms of the placement matrix (`a`, `d` and `b`, `c`) |
| `cor` | color transform of the placement: `[mult r, g, b, a, soma r, g, b, a]` (mult 1 and sum 0 = same; many background rectangles are a white shape with mult 0 and the color in the sum) |
| `arte` | name of the animation in the program's sheet that draws the piece (`simbolo-<n>`), on still pieces (shapes, clips without an exported name, fixed texts); null on components |
| `mascara_ate` | when the piece is a mask: the last depth it clips; null on the others |

Besides the `UI_*`, the `moldes/` folder now has the template of each **composite component** (exported clip used as a
component, without a measurement box: `Rectangle`, `Heart`, `Chat`, `MouseShortcuts`, `ChooseCharacterSprite`...),
recursively: 341 templates, 3,619 components, 2,007 with parameters, 956 with color transform (measured in the
`loader.swf` 1.39.8, 0.8 s). The program's sheet (`interface/programa/loader`) now also has the still pieces
(`simbolo-<n>`) and the skins and icons cited in the parameters, including the `UI_*Icon` (509 more targets).

Generation: the templates, the art list and the style table come out of the conversion tools, outside this repository (profiles `interface_completa` and `moldes_completos` on top of the conversion engine, without changing the existing profiles).

## Styles (`estilos-1`)

`interface/programa/loader/estilos.json`: `{formato: "estilos-1", estilos: {<nome>: {<campo>: valor}}}`. The style table
is data inside the program's code (objects with readable names): font (`labelfont`), size (`labelsize`),
color (`labelcolor`, `color`), alignment (`labelalign`, `align`), background (`bgcolor`, `backgroundcolor`,
`backgroundalpha`), border (`bordercolor`, `borderwidth`), title (`titlecolor`, `titleheight`, `titlestyle`), button label
styles (`labelupstyle`, `labeldownstyle`), list colors (`cellselectedcolor`...). Colors as RGB numbers;
−1 = none. Measured: 234 styles with a readable name (of the 187 names cited in the templates, `default`, `none` and some others
are not in the table: the engine uses the default). Reader: `retro_data::layout::Styles`.

The behavior of each screen (what each button does, how the lists fill) is the program's code and becomes engine code
(`PORTE.md`, C17 to C20); the layout says where each thing is, what type it is and with which skin and style. How the engine
draws a screen from this: `16-interface-do-pacote.md`.

Measured on the `loader.swf` of 1.39.8: 295 templates, 3,264 components (2,067 with a name; 2,247 with a type given by an
exported name, 449 clips, 550 shapes, 18 texts), in 0.3 s.

## Documents and tutorials (`documento-1`)

`data/docs/<língua>_<n>_<data>.swf` (776 books, letters and posters) and `data/tutorials/<n>_<data>.swf` (91 tutorial
scripts) only have code that writes fields in the file itself (`this.title = ...`). They become JSON with the same design
as the language (`02-idioma.md`), with `formato: documento-1`, in `documentos/<nome>.json` and `tutoriais/<nome>.json`:

- document: `type`, `title`, `subtitle`, `author`, `style`, `pages` (list of pages in text with simple markup;
  images point to `data/docs/swf/<n>.swf`, which becomes a sheet in `interface/data/docs/swf/<n>`), `chapters`;
- tutorial: `mapID`, `rootBlocID`, `rootExitBlocID`, `canCancel` (partly), `actions` (action blocks of the script).

Converter: `retro-converter docs <cliente> <pacote>` (the same language executor, now with `this`). Reader:
`retro_data::destination::document_from_json` (generic fields; types with named fields are left for the document and tutorial
screens). Measured: 867 of 867 in 0.2 s.

`data/docs/jpg/*.jpg` (2 world maps) are copied as they are (`interface/data/docs/jpg/`), without conversion.
