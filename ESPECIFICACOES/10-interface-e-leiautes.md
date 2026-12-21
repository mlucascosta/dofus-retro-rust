# 10 — Interface, screen layouts, documents and tutorials

The data pack carries four kinds of interface data: the interface art (sheets, §1), the screen layouts (`leiaute-1`, §3),
the style table (`estilos-1`, §4) and the documents and tutorials (`documento-1`, §5). §2 says how they fit together.

## 1. Interface art

Everything in `clips/` that is not a figure, item, spell, illustration or map graphic becomes sheets (`05-figura.md`) in
`interface/<source path without .swf>`. That includes the loose files (`ground`, `objects`, `cells`, `circle`, `flag`,
`highlight`, `ready`, state and effect icons...), `emblems`, `challenges`, `jobs`, `alignments`, `smileys`, `emotes`,
`gifts`, `extra`, `auras` and `cinematics`. Also included are the images of the documents (`data/docs/swf/*.swf`) and the
program's exported art (`loader.swf` and the other three), which go in `interface/programa/<nome>`.

Zoom is 1, and 2 for `emotes` and `smileys`. Each sheet has the `raiz` animation (the main timeline, when it draws
something) and one animation per exported symbol. Auras and cinematics get an `efeito.json` (`09-efeitos.md`). A cinematic
with continuous sound gets `fluxo.mp3`, the MP3 blocks of its timeline joined.

## 2. Scope of the layouts and the styles

The original program draws each screen from a template and a style table, both stored as data inside the program. The
template says where each thing is, what type it is, and with which skin and style. The behavior of each screen (what each
button does, how the lists fill) is the program's code, and becomes engine code (`PORTE.md`, C17 to C20). How the engine
draws a screen from this data is in `16-interface-do-pacote.md`.

## 3. Screen layout (`leiaute-1`)

Each screen of the original program's interface has a **template**: an exported clip named `UI_<tela>` in `loader.swf`
(there are `_TripleFramerate` variants). The template is data, not code: the components it places in the first frame.
Destination: `interface/programa/loader/moldes/UI_<tela>.json`. Reader: `retro_data::layout::Layout`.

Base fields:

| Field | Content |
|---|---|
| `tela` | name without the `UI_` prefix |
| `quadros` | frames of the template (almost always 1) |
| `componentes` | list: `nome` (instance name, as the program calls it; null if none), `profundidade`, `tipo` (exported name of the symbol, for example the button, list or window component, or `clipe`, `forma`, `texto`, `texto_editavel`), `simbolo`, `x`, `y` (origin, in pixels), `escala` `[x, y]`, `caixa` `[x0, y0, x1, y1]` (occupied area) or null, `largura`, `altura` |

Extended fields (complete templates; older readers ignore them):

| Field | Content |
|---|---|
| `parametros` | values that the component's creation code writes into it (read from the file structure by a minimal emulator of the initialization code): skin names (`backgroundUp`, `backgroundDown`, `background`), icon (`icon`), style (`styleName`), label (`label`, `text`), row height (`rowHeight`), cell renderer (`cellRenderer`)... |
| `tamanho` | `[largura, altura]` of a component from the interface library: the base box of the component (the measurement frame of its first frame: 100 × 18 for the button, 100 × 20 for the label, 100 × 25 for the text field...) times the scale; null on the others |
| `escala`, `giro` | terms of the placement matrix (`a`, `d` and `b`, `c`) |
| `cor` | color transform of the placement: `[mult r, g, b, a, soma r, g, b, a]` (mult 1 and sum 0 is no change; many background rectangles are a white shape with mult 0 and the color in the sum) |
| `arte` | name of the animation in the program's sheet that draws the piece (`simbolo-<n>`), on still pieces (shapes, clips without an exported name, fixed texts); null on components |
| `mascara_ate` | when the piece is a mask: the last depth it clips; null on the others |

Besides the `UI_*` templates, the `moldes/` folder holds the template of each **composite component** (an exported clip used
as a component, without a measurement box, such as `Rectangle`, `Heart`, `Chat` or `MouseShortcuts`), recursively. In the
`loader.swf` of 1.39.8 there are 341 such templates, with 3,619 components, 2,007 of them with parameters and 956 with a
color transform. The program's sheet (`interface/programa/loader`) also has the still pieces (`simbolo-<n>`), and the skins
and icons cited in the parameters, including the `UI_*Icon` targets.

The `UI_*` templates of the same file are 295, with 3,264 components: 2,067 with a name, 2,247 with a type given by an
exported name, 449 clips, 550 shapes and 18 texts.

## 4. Styles (`estilos-1`)

`interface/programa/loader/estilos.json`: `{formato: "estilos-1", estilos: {<nome>: {<campo>: valor}}}`. Fields:

- font (`labelfont`), size (`labelsize`), color (`labelcolor`, `color`), alignment (`labelalign`, `align`);
- background (`bgcolor`, `backgroundcolor`, `backgroundalpha`), border (`bordercolor`, `borderwidth`);
- title (`titlecolor`, `titleheight`, `titlestyle`);
- button label styles (`labelupstyle`, `labeldownstyle`) and list colors (`cellselectedcolor`...).

Colors are RGB numbers. −1 means none. The table has 234 styles with a readable name. Of the 187 names cited in the
templates, `default`, `none` and some others are not in the table: the engine uses the default. Reader:
`retro_data::layout::Styles`.

## 5. Documents and tutorials (`documento-1`)

`data/docs/<língua>_<n>_<data>.swf` (776 books, letters and posters) and `data/tutorials/<n>_<data>.swf` (91 tutorial
scripts) only have code that writes fields in the file itself (`this.title = ...`). They become JSON with the same design
as the language (`02-idioma.md`), with `formato: documento-1`, in `documentos/<nome>.json` and `tutoriais/<nome>.json`:

- document: `type`, `title`, `subtitle`, `author`, `style`, `pages` (list of pages in text with simple markup; images point
  to `data/docs/swf/<n>.swf`, which becomes a sheet in `interface/data/docs/swf/<n>`), `chapters`;
- tutorial: `mapID`, `rootBlocID`, `rootExitBlocID`, `canCancel` (partly), `actions` (action blocks of the script).

Converter: `retro-converter docs <cliente> <pacote>`, which runs the same language executor, now with `this`. Reader:
`retro_data::destination::document_from_json` (generic fields; types with named fields are left for the document and
tutorial screens). All 867 documents and tutorials convert.

`data/docs/jpg/*.jpg` (2 world maps) are copied as they are (`interface/data/docs/jpg/`), without conversion.

Generation of the templates, the art list and the style table is done by the conversion tools outside this repository
(profiles `interface_completa` and `moldes_completos` on top of the conversion engine).
