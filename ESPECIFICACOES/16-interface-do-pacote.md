# 16 — Interface drawn by the package (templates, program art, styles, effects)

Own specification, written from the **structure** of the interface package (names of the templates and symbols, placements,
values the creation code writes into each component) and from the observed behavior. No code from the reference program is reproduced. Implementation: `retro_game::template` (drawing and boxes), `retro_game::ui_roles` (role table),
`retro_game::ui` (screens), `retro_game::windows` (game windows), `retro_game::effects` (spell effects).
Data format: `10-interface-e-leiautes.md`.

Criterion: with the real package, the screen must come out equal to the reference client's. The **reserve** (flat panels, embedded font) exists only for tests and to run without a package.

## 1. How a screen is drawn

Each screen has a template (`UI_<tela>`). Each component of the template, in depth order, is of one of three types:

| Type | How it is recognized | How it is drawn |
|---|---|---|
| still piece | has `arte` (shape, clip without exported name, fixed text) | the `arte` animation of the program's sheet, frame 0, at the component's origin, with the accumulated scale and color transform |
| composite component | the `tipo` has its own template (`Rectangle`, `Heart`, `Chat`, `MouseShortcuts`, `ChooseCharacterSprite`...) | recursion: the type's template, inside the parent's transform (position, scale, color); the box is the union of the parts |
| library component | `tipo` is one of the library components (`Button`, `Label`, `TextInput`, `TextArea`, `List`, `DataGrid`, `ChatArea`, `Window`, `BackgroundHidder`, `Container`, `ProgressBar`, `StylizedRectangle`, `CircleChrono`, `GAPILoader`...) | the engine draws it by the `parametros` and the style, at the size `tamanho` |

Library components:

| Component | Drawing |
|---|---|
| button | skin `backgroundUp` (or `backgroundDown` when pressed or selected) stretched to the component's size (the skin's origin stays at the component's origin); without a skin in the package, a rectangle in the style's `bgcolor`. Icon `icon` with the center of the art's box at the center of the button. Label (`label` or whatever the game sets) centered, in the style's color `labelupstyle` |
| label, text field, text area | game text (or `text`), color `labelcolor` (or `color`) and alignment `labelalign` (or `align`) of the style `styleName`; the field with focus gets a cursor |
| list, grid, chat area | game lines, height `rowHeight` (20 without it); the chosen line with `cellselectedcolor` |
| darkener (`BackgroundHidder`) | rectangle `backgroundcolor` with `backgroundalpha` % of the style (black at 50 % without a style) |
| window, stylized rectangle | background `backgroundcolor`/`bgcolor`, border `bordercolor` of `borderwidth`, title strip `titleheight` in `titlecolor` |
| progress bar | background and the fraction the game gives |
| circular clock | the skin `background` at the component's size |
| container, loader | nothing; the game puts centered pieces (spell icon, figure) |

**Known differences.** The text uses the embedded 8 × 8 font, because the program's fonts are not in the package. Rounded corners and window gradients are not drawn. The rotation (`giro`) of the placements is not applied; only scale and mirror are. Components that the code shows or hides when the screen opens appear as in the template's first frame, unless the role table hides them.

## 2. Roles (data, `retro_game::ui_roles`)

Each screen links roles to paths in the template. A path is the instance names separated by `/`; a component without a readable name
is `@<depth>`. Selectors of the table: name (`_btnOK`), or the n-th component of a type, in depth order (`TextInput#0`),
also nested (`_hHeart/texto_editavel#0`).

| Screen | Template | Roles |
|---|---|---|
| login | `UI_Login` | account `TextInput#0`, password `TextInput#1`, enter `_btnOK` |
| servers | `UI_ChooseServer` | card `_css0`..`_css4` (name `Label#0`, state `_lblState`), empty `_mcServerEmpty0`..`4`, choose `_btnSelect` |
| characters | `UI_ChooseCharacter` | card `_cciSprite0`..`4` (name `Label#0`, level `Label#1`, figure `GAPILoader#1`, delete `Button#0`), play `_btnPlay`, create `_btnCreate`, back `_btnBack` |
| creation | `UI_CreateCharacter` | name `_itCharacterName`, create `_btnValidate`, back `_btnBack`; the classes stay in the reserve (the reference's class selector is drawn by code) |
| nickname | `UI_ChooseNickName` | nickname `TextInput#0`, confirm `_btnOk`, cancel `_btnCancel` |
| queue | `UI_WaitingQueue` | text `Label#12`, leave `_btnLeaveQueue` |
| game | `UI_Banner` | speech `_txtConsole`, chat `_cChat/ChatArea#0`, life `_hHeart/texto_editavel#0`, AP `_pvAP/texto_editavel#0`, MP `_pvMP/texto_editavel#0`, clock `CircleChrono#0`, pass/ready `_btnNextTurn`, give up `_btnGiveUp`, windows `_btnStatsJob`, `_btnSpells`, `_btnInventory`, `_btnQuests`, `_btnMap`, `_btnFriends`, spell bar `_msShortcuts/_ctr1`..`_ctr14` |
| fight | `UI_Timeline` + `TimelineItem` entries and `TimelinePointer` arrow | the entries are placed by code in the reference; here, from right to left, 32 px each, at y = 392 |

Every role of the 341 real templates finds a component. Open: whether each role is the right component (for example, whether `Label#12` is the queue position line, and whether `GAPILoader#1` is the card's large figure).

A role the template does not have stays in the reserve, in the same place as before. With cards (servers, characters), the list
of the reserve disappears.

## 3. What the game puts in each role

- Login: account and password (asterisks), focus with cursor.
- Servers: card for each server with name and state; a card without a server is hidden (and the "vazio" clip appears);
  the chosen one gets a light frame.
- Characters: name, "Nível n", still figure (`static` turned toward the screen) with the colors; frame on the chosen one. Delete:
  first click on the X warns ("Clique de novo..."), the second sends `AD<id>|` (empty secret answer; the server requires
  the answer from level 20 and answers `ADE` when it refuses).
- Nickname: the login sends `AlEr` when the account has no nickname; the nickname screen sends the nickname as a whole line;
  `AlEr` again means the same as the account name, and `AlEs` means invalid or used.
- Queue: `Af<posição>|<total>|...` with a position greater than zero shows the queue; leaving closes the connection.
- Game: the last 5 speeches in the chat; life, AP and MP (in a fight, the fighter's); fight buttons only in the fight (label "Pronto"
  in the placement, "Passar" in the turn); clock with the fraction of the turn; icon of each spell on the bar
  (`feiticos/icons/<feitiço>`, 24 px; without an icon, the first three letters of the name); frame on the chosen spell.
  Clicking the bar's space chooses the spell; clicking pass or ready acts as Enter in the fight; clicking a window button opens or closes the window
  (`17-personagem.md`). The map name is in the top corner.

## 4. Spell effects in the scene

`GA;300;<lançador>;<feitiço>,<célula>,<animação>,<nível>,...`: the animation number opens `feiticos/<animação>` (sheet and
`efeito.json`). The effect plays once, by the clock, with the sheet's events (sound; `fim`/`remover` end it), at most
5 s. Placement: `linha_do_tempo` and `particulas` on the target cell; `orientado` on the target cell, or on the caster's when
it only receives the origin, turned toward the target in the nearest quarter-turn when it receives an angle. The particles
(clips created by code) are not executed: only the root animation is.

**Particles.** For an effect
`particulas` with `clipes_criados`, each name becomes the sheet's animation of the same name (one copy per clip, three copies
each), emitted on the target cell, with direction drawn from a fixed seed of the effect (the animation number). Each particle
moves in a straight line, each frame, and vanishes at the end of its life. The effect leaves the scene only when the root has ended and no
particle remains. The clock is the game's: frames = (time − start) × 12 / 1000, with no real clock, so the state of a frame
depends only on the emission and the time. The values in use are:
- 3 copies per clip; at most 64 alive at the same time;
- life of 12 to 24 frames; speed of 1 to 3 scene pixels per frame; direction drawn, no gravity;
- opacity falls linearly from 1 to 0 with age.

These values are not taken from the reference, which keeps them in its own code, not in the package. **Open:** the 76 effects that only draw numbers (frame or initial position); what the reference does with the origin and the destination of the particles; emission over time (here it is only at the start); and the visual check of the smoke against the reference.

Check frame: `client --shot <pasta> --map 6825 --fight --efeito 2012 --time 1000 --only feitico` (effect 2012: smoke created by
code; `--time` is mandatory, because the effect's start is `tempo − 250 ms`, and with 0 the effect would stay on frame 0).
On the frame, the difference from the default shows in the target cell's area.

**Root of a single frame.** More than half of the effect files (151 of 273) have the main timeline with a
single frame. What animates are the clips placed on it, which in Flash have their own timeline and keep
playing. The converter draws this root by the time of the inner pieces (the largest number of frames among the placed
clips, also looking at the clips inside them, with a cap of 240), and the `efeito.json` carries this duration. In the game nothing
changes: the sheet has the frames, and the effect plays once and ends on the last one. The 24 that stay with a single frame
have no animated clip inside, or animate only by code (particles).

## 4b. Fight turn timeline

The turn queue is in the lower-right corner, over the map. The `UI_Timeline` template only brings the component (in the corner, at
727, 390), the scroll arrows and the turn numbers. The portraits are created by code, as in the reference:

- One portrait per living fighter, in turn order (`GTL`), side by side: each takes 34 points, and the last ends at the
  component, so the queue grows to the left. A dead fighter leaves the queue and the others move along.
- The portrait is the `TimelineItem` art (30 × 35): inside, the fighter's figure in the still side animation, mirrored and
  at 80%, with the feet at (15, 32), cropped to the portrait's light area. On the right strip, the life, as a vertical bar
  that grows from bottom to top in the proportion life ÷ maximum life, in the team's color (red for the first,
  blue for the second).
- The pointer (`TimelinePointer`, with the arrow on top) stays behind the portrait of whoever is playing, framing it.
- **Open:** summons (the reference puts them smaller, at 80%, two points lower, linked to the owner by their own
  background); the pointer sliding from one portrait to another; clicking a portrait opening the fighter's sheet; hovering the mouse
  highlighting the fighter on the map; scrolling when the queue does not fit.

## 4c. Fight challenges

The challenges (`Gd<desafio>;…`, and `GdOK`/`GdKO` when they are decided) appear at the top left. The
template `UI_FightChallenge` only brings the open and close button (at 9.5, 49). Below it is a column with one icon per challenge:
the first 15 points below the button, and the next ones at each icon height plus 6. The icon comes from the challenges language
(`fightChallenge`: name, what it asks and the icon number) and from the art `clips/challenges/<número>` (40 × 41), converted
for this purpose. Over it, when the challenge is decided, the mark `ChallengeOK` (fulfilled) or `ChallengeKO` (lost). Without a
challenge, nothing appears.

**The challenge sheet.** With the pointer over an icon of the column, a sheet drawn by code opens beside it, with the
challenge's name (from the language), what it asks (broken into short lines) and, once decided, the line "Desafio cumprido" or
"Desafio perdido". It takes precedence over the fighter's sheet and uses the same drawing (`windows::draw_card`).

The template's button toggles the column: clicking it closes or opens it (state `challenges_closed` on the screen). Closed, only the button
remains, with no icons or sheet, and clicking again opens it. **Open:** the challenge sheet on click (`FightChallengeViewer`; today the
sheet opens on hover) and the highlight of the newly decided challenge.

## 4d. Fighter sheet

With the pointer over a fighter, on its cell on the map or on its portrait in the timeline, a sheet opens beside the pointer,
drawn by code (the reference also draws it by code, outside the templates): the name (of a monster, from the monsters language
by the model number), the life, the AP and the MP, and one lasting effect per line (`GIE`), with the text from the effects language
(`#1`, `#2`, `#3` replaced by the values; the part `{~1~2 x}` only when there is a second value) and the turns left. The sheet stays
inside the screen. The pointer arrives as its own event of the window (moving the mouse without pressing).

**Open:** the exact drawing of the reference's sheet (colors, font, position) and the status icons.

## 5. Frames for the author (`client --shot`)

`tela-entrada.png` (entry through the package, account typed), `tela-personagens.png` (a character with the figure of the
frame), `mapa-<n>.png` (map with the package's game bar) and, with `--fight`, `luta-<n>-posicionamento.png` and
`luta-<n>-turno.png` (spell range and a spell effect playing on the monster: the first animation of
`feiticos/` of the package).

## 6. Rules of the real art

Found with the real data package. Each rule has its place in the code.

- **Mask** (`mascara_ate` in the template): a piece that is a mask is not drawn; the pieces of the following depths, up to
  the one it indicates, only appear inside its box (the illustrated strip of the entry). The clipping is by the box, not by the
  outline of the shape.
- **Key color**: the program's art brings in pure magenta the points that the component's style paints. On a button's
  skin, those points take the style's background color (`bgcolor`, or `bgdowncolor` when pressed); without a color in the style, white.
  The style's border and highlight are not yet painted separately.
- **Initial state of the screen** (`hidden` in `ui_roles`): each screen hides, on opening, the pieces of its other states
  (details panel, alerts, test server, automatic connection, auxiliary masks). The list is data, by
  selector. The entry screen, the characters screen and the game bar are filled; the others are not.
- **Fixed texts** (`labels` in `ui_roles`): labels and buttons receive the text of the package's language by the key (loose
  texts, `lang`), and our own text when the key is missing.
- **Default button label**: the `Label` text of the template is the component's factory value; it only appears on a button whose
  style has a label style.
- **Fonts** (`fonte-1`, `interface/programa/loader/fontes/<Fonte>-<tamanho>.json` + `.png`): a glyph atlas per
  embedded font and size (white glyphs; transparency is the coverage; per glyph: position and size on the page,
  offset from the pen and advance). The style gives font and size (`labelfont`/`labelsize` or `font`/`size`). The
  system fonts (`_sans`, `verdana`) use the simple font. Without the atlas, the embedded 8 × 8 font applies.
- **Template text field** (`texto_editavel`): brings its own format in the parameters (`alinhamento`, `cor_texto`,
  `tamanho_texto`, `fonte`) and applies when the component has no style (life, action and movement points).
- **Composite component background**: the `background` parameter of a composite (point gauges) is drawn behind its
  parts.
- **Character pedestal**: the figure stands with its feet on the origin of the pedestal template's first loader,
  enlarged 1.8 times. The "?" only appears in the empty place. The pedestal's highlight marks the chosen one. The restart button and the
  death counter belong to special servers.
- **List lines**: a list or grid with a line drawer (`cellRenderer`) draws, for each entry, the
  line template in its place (height `rowHeight`), cropped to the list's box. The list is a box stretched by the
  placement; the lines keep their own size. The drawers cited in the parameters are also templates of the package.
- **Key color with light and shadow**: the points lighter and darker than pure magenta (skin edges) take the style's
  color lightened or darkened by the same amount.
- **Style by name**: a label style missing from the table is read from its own name (color, alignment, size,
  bold).
- **Skin in three parts**: the skin drawn in two ends and a middle, separated by empty columns in the art (common button,
  choice box, tab), keeps the ends in proportion and stretches only the middle. The others stretch whole.
- **Text area** (`TextArea`): breaks the text into lines that fit the width, from the top, respecting the
  breaks of the text itself.
- **One role, several components**: the same role can point to more than one component, and all receive the same
  content (the queue repeats the text in four dark copies around the light one: that is the outline).
- **Server card**: the highlight of the chosen one is a colored box that appears only as a border around the
  server's illustration (`ilustracoes/servers/<id>`). The highlight stays hidden, and the chosen one gets a frame. A server without an illustration in the package stays without a figure on the card. The population mark
  and its text start hidden.
- **Creation**: the class's long name and its figure (ten times the class number, plus one for the female) in the
  display. The passive event parts stay hidden.

The initial state and the filled texts are checked by the frames for: entry, servers, characters, creation, nickname, queue and
game bar. `client --shot` also records `tela-servidores.png`, `tela-criacao.png`, `tela-apelido.png` and
`tela-fila.png`.

**Open:** the creation's class selector (carousel with the illustrations) and the color selector are not from the
package yet; the reserve list applies. The server illustrations are in the package (601, 612, 613 and 614; 616 has no art in the client). The PvP and mount buttons on the bar appear by character level (today they stay hidden). The strip
of the entry's eggs depends on the news. A spell effect whose root animation has a single frame needs the executor
of the inner parts (not done).

### Colors of the parts of a button (tabs)

A button's background is made of three parts (left, middle and right). Inside each one the reference has pieces with
names (`bg`, `border` and others), and each piece is painted whole with the style color of the button of the same name: `bgcolor` and
`bordercolor` with the button released, `bgdowncolor` and `borderdowncolor` with it pressed. A piece without a color in the style stays as
it was drawn. In most backgrounds these pieces are drawn in magenta, and the key-color rule plays the same
role. On the tabs (`ButtonTabUp`, `ButtonTabDown`) it does not: the background comes in an orange-dark gradient (red three times the
green, no blue, the full tone is `#993300`) and the border in gray `#cccccc`, because the conversion flattened the pieces with the
names. Rule applied to the tab art: the background tone receives the style's background color, with the same shading; the gray
of the border receives the border color; the rest (the red edge line) stays as it is. The right long-term fix is for the
converter to keep the named pieces as a mask.

## 7. How it is tested

Synthetic package with its own art and templates in the converter's format (`retro_game::synthetic_ui`): what goes where
(stretched skin, centered icon, rectangle color by the transform, text in the style color), roles, clicks, nickname,
queue, delete, game bar and effects (`retro-game/tests/pack_ui.rs`, `shot.rs`; `client/tests/headless_fight.rs` uses the
package's bar to choose the spell, get ready, and checks the drawn effect). Against the real templates, only the
structure (`real_templates.rs`). The real art was opened on the development machine (§6). The point-by-point equality
with the reference is the check that remains open.

## 8. Chat, menu, options, shortcuts and door code (`retro_game::menus`)

Seven screens that are not the character's windows, each with a **table** (template, controls by selector, what it hides on
opening), a **layout** measured from the template (`MenuLayout`: box of each control, control under a point, paddings) and a
**state** that responds to a control with an `Action` (no window, no drawing). The screens are `Chat` (with `ChatFilters` and `Smileys`),
`UI_Options`, `UI_MainMenu`, `UI_Shortcuts`, `UI_KeyCode` and `MouseShortcuts`. The 34 templates in use are in
`menus::MOLDS` (the screens, the line of the shortcut list, the house frames of the bar, the code cells, the five icons
of the menu, the chat line notice, the icon of filter 0, and the line of the effects panel that replaces the chat in the fight).

- **Chat**: nine filter buttons (numbers 0, 2 to 8 and 10; 1, errors, has no button). The defaults are those of the language
  (`C.CHAT_FILTERS`: everything on, except trade). Each channel falls into a filter (`*` common, `$ # F T` private, `%` guild, `!`
  alignment, `?` recruitment, `:` trade, `^` newbies). The smileys panel opens and closes; with the option
  `AUTOHIDESMILEYS` it closes by itself after a choice. Sitting is emote 1. The special buttons (1 and 2), the help of the
  commands and the mask of the fight panel stay hidden on opening.
- **Main menu**: options, quit (character selection, disconnect or exit), manual, bug and subscribe. Bug and subscribe
  share the same place, and only one appears: subscribe, for the accounts that are not subscribers (the port has no subscriber accounts).
  The tips come from `MAIN_MENU_*`.
- **Options**: three tabs (general, audio, display; texts of `OPTIONS_*`) and 33 check options (`OPTION_DEFS`), with scrolling.
  The options of number or choice (`DISPLAYSTYLE`, `POINTS_STYLE`, `CREATURESMODE`, `MOVABLEBARSIZE`, quality, cache) are
  left for later. **Open:** the tab of each option and its initial value (the template gives the places and the language gives the names).
- **Shortcuts**: the `shortcuts` language (typed in `retro_data::typed_lang::Shortcuts`: 77 actions, 8 groups, 9 keyboard types, 617 keys) groups the list by the group's position. Clicking a key asks for another
  (Esc gives up; a key of another action is refused with `SHORTCUT_ALREADY_IN_USE`; otherwise it becomes the shortcut, with `Ctrl+` and `Shift+` in the name). The defaults button and the
  choice of keyboard ask first (`SHORTCUTS_RESET_TO_DEFAULT`) and change only after yes.
  Default: keyboard 3 (`SHORTCUTS_DEFAULT_SET`).
  The `o` and `s` fields of the language are unused (their meaning is not confirmed).
- **Door code**: eight digits (spec 54 §1), one button per symbol from 0 to 9, a cursor that moves (arrows) and erases the house
  (space, Del). It validates only with the eight houses. "No code" sends `None`.
- **Mobile shortcut bar** (`MouseShortcuts`): two rows of seven houses. The two tabs measure zero in the template (the size
  is set by code), so the state accepts `Control::SlotTab`, but the table does not have them.

**Open:** the drawing of these screens in the `Ui` is connected only in part (the tables, the layout and the fillings are ready and checked against
the real templates; the `Ui` still uses the chat and the bar of the `UI_Banner`); the saving of options and shortcuts; and the chat packages
(S5b). Tests: `retro-game/tests/menus.rs` (states always; real templates with `DOFUS_RETRO_DADOS`).

### 8.1 Drawn in the `Ui`

`retro_game::menu_ui::MenuUi` (field `Ui::menus`) joins the state of each screen of `menus` (`ChatBox`, `Options`, `MainMenu`,
`ShortcutsWindow`, `KeyCode`, `SlotBar`) with the layout measured from the template, and draws everything with `template::draw`, with no
pixel logic: `Ui::scene` only pushes the items onto the drawing list. The **chat** is drawn by itself in the place of the `_cChat` of the
`UI_Banner` (the banner's copy stays hidden), with the lines the filters let through (`line_filter`: the line's channel; a game
notice is information), the `FilterIcon0` icon over filter 0, and the `Smileys` panel when it is open. The other screens are
**stacked windows** (`Ui::toggle_menu(Kind)`): they are centered, the main menu in the top-right corner,
and the shortcut bar above the banner. The main menu puts its 5 icons over the buttons, and the door code, its 10 symbols.
A click inside a screen goes to its state (`MenuUi::click`), and what comes out becomes a request: filter 4 to 8 turns the channel on or off (`C::Channel`); emote goes via `C::UseEmote`;
quit becomes `Request::Disconnect`; close closes the window; "opções" swaps the menu for the options.
Test: `retro-game/tests/menu_ui.rs` (real package; checks the texts of the drawing list and the state after the click, with no window and no image).
**Open:** the part templates (shortcut line, bar frames, code cells, line notice, `ChatFilters`, effects line), the cell choice in the smiley and emote grids, and the saving of options and shortcuts.

### 8.2 Inventory, item sheet and equipment sets in the `Ui`

`retro_game::items_ui::ItemsUi` (field `Ui::items`, `Ui::toggle_items`) draws by `template::draw`. It connects to the client's state
(bag, worn items, item effects, lang) the screens below, and a click goes back to the state model and becomes a request
(`MoveItem`, `UseItem`). Which controls are which was read from the package's names; that reading is open against the reference.

- **Sheet** (`UI_ItemViewer`, and the templates `ItemViewerLite` and `ItemViewerBigLite` as window variants): name, type, level,
  description, icon, action button (equip, unequip, use, through the `InventoryPanel`), and three tabs. Effects: the panel
  `ItemViewerEffects` with one line per effect (`effect_lines`: id and values in hexadecimal, text from the effects language).
  Characteristics and conditions: one line of `ItemViewerItem` per item (the client does not keep the item's conditions). Price, ethereal bar
  and two-handed mark stay hidden (only the shop fills them). Inside the inventory window, the `ItemViewer` template
  is drawn over the empty viewer, with the chosen item and the outline of the slot where the item goes (`UI_InventoryContainerHighlight`;
  the `TripleFramerate` variant when another item is already there, which would be swapped).
- **Bag viewer** (`GridInventoryViewer` in grid and `ListInventoryViewer` in list): filter buttons by type (the table
  `group_of` takes the type number from the lang to equipment, others, resources, soul stone, runes, cards or quest; the seventh
  button without a name was read as quest). A cell has a background (`UI_InventoryGridBackground`, or `UI_ExchangeGridBackground` with an
  exchange open) and a highlight on the chosen one. Lines use the `ListInventoryViewerItemNoPrice` template, and `KamaSymbol` and `PlayerWeight` show the
  load. The first click on a cell chooses it; the second wears or uses it.
- **Search** (`UI_InventorySearch`): text field with the keyboard, list of the items (worn ones too) whose name has the text. A
  view button opens the sheet.
- **Equipment sets** (`UI_CustomSet`, `UI_CustomSetEdit` and the 3 `UI_CustomSetContainer*`): ten places. Saving keeps what
  is worn (position and model); loading asks for `MoveItem` for each piece that is not in place; editing changes the name and icon
  (one of the pieces); deleting empties the place. **Open:** saving, because today the sets are only in the client's memory.
- **Item found notice** (`UI_ItemFound`): appears 4 s after `OAKO`.

The `Ui` also draws the shortcut line with the `UI_ShortcutsItem` template (description and the two keys on the buttons), the
frames of the shortcut bar (`UI_ShortcutsPanelContainer*`, highlight on the last used), and the door code cells
(`UI_KeyCode*`, cursor and last symbol). Tests: `retro-game/tests/items_ui.rs` (real package; drawing list, with no window and no
image). **Open:** `UI_Gifts` and `UI_GiftsSprite`, `UI_ChooseItemSkin`, `LivingItemsViewer`, `BuffViewer`, the selectors and the
`UI_MakeMimibiote`.

### 8.3 Profession, workbench, guild, house and mount in the `Ui`

`retro_game::window_ui::WindowUi` (field `Ui::panels`, `Ui::toggle_panel`) draws by `template::draw` and connects to the client's state
the screens below. A click goes back to the state model and becomes a request. Which controls are which was read from the package's names, and that reading is open against the reference. The screens the server opens (house, stable, mount description, enclosure sale, end of exchange)
open and close by `WindowUi::message`; the others, by `toggle_panel`.

- **Crafters** (`UI_CrafterList`, line `CraferListItem`, `UI_CrafterCard`): the lines of the book (`EJ`, kept in `GameState::book`)
  in the grid, one per crafter (name, level, profession, map, at the workshop, options, slots). The combo moves through the professions of the book. The first
  click on a line chooses it, and the second opens the card, with the three conditions of the service (bits 1, 2 and 4 of the options) on the buttons.
- **Recipe** (`CraftViewerCraftItem`): the recipe of the open workbench (`CraftPanel`), the icon of the item made, and a frame per ingredient.
- **Workbench with a player** (`UI_SecureCraft`, cell art `UI_SecureCraftGrid*`) and **forge-mage** (`UI_ForgemagusCraft`, frame art
  `UI_ForgemagusContainer*`): what is on the workbench (`craft` or the exchange), the bag in a grid, and what the other put in. A click on the
  bag puts 1 (`EMO+`); a click on what is on the workbench takes it out (`EMO-`); ready is `EK`; closing is `EV`. The forge-mage has item, rune and
  signature in frames, and the clear button removes everything.
- **Guild:** `UI_CreateGuild` (typed name, list of 16 crests per background and symbol tab, color by the selector, `Emblem` over the
  crest; creating sends `gC` only with a name of 3 letters or more and background and symbol chosen). `UI_GuildMemberInfos` (rank, share of
  experience from 10 to 10 up to 90, and the 12 rights of spec 53 §1.2; the leader already comes with all of them; changing sends `gP`).
  `UI_GuildHouseRights` (the 8 bits of spec 54 §1.9 in 4 groups; validating sends `hG<número>`) and `UI_TaxCollectorStorage` (the collectors
  of the guild, read from `gITM` in `GameState::guild_panels`, in the list on the left and the bag on the right; collecting sends `gF`).
- **House:** `UI_HouseSale` (opened by `hCK`/`hSK`, closed by `hV`; price digits; validate, cancel and close by the answers of
  `window_panels::on_house_sale`) over `UI_HouseIndoor`, which has no component at all in the package.
- **Mount:** `UI_Mount` (the mount worn, from `Re+`: name, level, energy bars, experience, maturity and love; mounting
  `Rr`, renaming `Rn`, share of experience `Rx`), `UI_MountStorage` (stable and enclosure, each mount by the line
  `MountStorageMountItem`; for the enclosure `Efp`, for the stable `Efg`), `UI_MountParkSale` (price; `Rs` or `Rv`),
  `UI_MountViewer` (the description from `Rd`), and `UI_MountAncestorsViewer` (drawn, without the ancestors: the client does not keep them).
- **New state in the client:** `window_panels::HouseInfo` (`h`), `GuildPanels` (`gITM`, `gIB`), and `mount_panels::MountState::equipped`
  with `mount_panels::sheet` (reads the mount's package).

Tests: `retro-game/tests/window_ui.rs` (real package; drawing list and state after the click, with no window and no image). **Open:**
the 3 `UI_StatsJobContainer*`, the bonus tabs, collectors, enclosures and houses of `UI_Guild`, the mount card in the stable, the
content of the collector's chest, the real crest color selector (today the click chooses by position), and the key to open each screen.

## 9. Conquest window (`retro_game::conquest`)

The template `UI_Conquest` (742 × 432, the brown window at 492,28) has the controls `_btnTabStats`, `_btnTabZones`,
`_btnTabJoin`, `_btnClose`, `_lblTitle` and `_ctrAlignment`. The labels inside have meaningless byte names, so only the
ones with a readable name go in. What each control does was read from the names, and that reading is open against the reference. The model
(`ConquestWindow`) has three tabs: statistics (side, rank, honor, dishonor and wings, from the `As` sheet); zones (share of the world and
of the area, and bonuses: `Cb`, `CB`; the map `CW` is kept); and join (prism state, `CIJ`). Opening a tab asks the server
what it shows (`ConquestWindow::questions`). The client's state keeps the side (`ZS`, `ZC`), the cost of the wings (`GIP`) and the
conquest answers. Texts in `texts.rs` (pt-BR). **Open:** the drawing is not yet connected in the `Ui`. Test: `retro-game/tests/conquest.rs`
(model always; the controls against the real template with `DOFUS_RETRO_DADOS`).

## 10. Inventory, profession, guild, house, travel and shops (`retro_game::window_panels`)

The second group of screens comes into use in the `Ui` through `window_panels`. The templates of this group are in these families: inventory and item sheets
(`Inventory*`, `ItemViewer*`, item lists, exchange grids, `ChooseItemSkin`), saved sets (`CustomSet*`), profession
(`Crafter*`, `SecureCraft*`, `Forgemagus*`, pieces of `StatsJob`), guild (`GuildHouseRights`, `GuildMemberInfos`,
`CreateGuild`, crest, collector's chest), house (`HouseSale`, `HouseIndoor`), mount (pieces), travel (`Waypoints*`,
`Subway*`, `PayZone*`) and shops (`BigStore*`, `PlayerShop*`). Each template opens and is measured in the layout test. Thirteen main screens
have their named controls checked against the package (`SCREENS`).

**Saved state.** The zaap list (`WC`, the first field is the save point) and the zaapi list (`Wc`), with closing (`WV`,
`Wv`) and refusal (`WUE`). Clicking a line sends `WU<mapa>` or `Wu<mapa>`. The guild house list (`gIH`) keeps house,
owner, coordinate (may come empty) and rights; clicking sends `gh<casa>`. The house sale reads the typed price (digits only; empty
is zero, which takes it off sale): validating sends `hS<preço>`; canceling and closing send `hV`. Texts in `texts.rs` (pt-BR).
**Open:** the drawing is still to be connected in the `Ui`, along with the inventory filters by type and the panels the server does not yet send (guild house
rights, saved sets). Test: `retro-game/tests/window_panels.rs`.

## 11. The rest of the templates (`retro_game::extra_panels`)

The third group of screens is the rest of the package's templates: 182 templates, which together with the groups of §8 to §10 and §12 to §14 cover the 295 templates of the package. The package folder has 351 files, and every one of them has an owner; the test `every_template_of_the_pack_is_in_use` checks it. Families: `Ask*` (26), `Popup*` (7), banner (20), cards (8), `Quests*`
(8), knowledge and help (7), `Temporis`, tutorial, cinematic, documents and rewards (11), end of fight `GameResult*` (12),
spells, effects and sheets (26), login, servers and waiting (22), and loose pieces (35). Three templates have no component of their own
(`UI_Indicator`, `UI_IndicatorLight`, `DefaultCellRenderer`): the art comes in at run time.

Models tied to the client's state: the guild invitation (`gJ`) and the group (`PI`) become the yes/no question (`ask_from`: yes sends
`gJK`/`PA`; no sends `gJE`/`PR`). The quantity (`Quantity`) keeps only digits and holds the value between minimum and maximum. The search of the
knowledge base requires all the words. The tabs of the `Temporis` follow the same model. The open document (`dCK`, `dV`, `GameState::document`) has
page and closing (`DocumentClose`). The table of the banner's icons, and of the window each one opens, is data. 23 main windows have their
named controls checked against the package (`SCREENS`). Texts in `texts.rs` (pt-BR). **Open:** the drawing is still to be connected in the `Ui`, and the packages
the server does not send (cards, Temporis). Test: `retro-game/tests/extra_panels.rs`.

## 12. Travel, shops and world (`retro_game::travel_ui`)

The `Ui` draws 25 templates by `template::draw`, in the field `Ui::travel`, in the order the screens open (the newest on top). The texts come from the client's state and from `texts.rs` (pt-BR). A click goes back to the state model and becomes a request. The screens that the game state opens and closes by itself: zaap and zaapi list (`GameState::waypoints`), subway (`Subway`, coming from `Wp`), buy and sell market (`GameState::market`), another merchant's stall and one's own stall (`GameState::stand`, `seller`), and the group strip (`GameState::party`). The others open by a click: search by name and of souls, notice and image of the paid zone, and the world explorer.

- **Zaap and zaapi** (`UI_Waypoints`, line `UI_WaypointsItem`, 25 px per line): sub-area name, coordinates and price from the lang, an arrow on the line of the current map, a locate icon, and the save point in the footer or the refusal. Clicking a line sends the `Wu`/`Wc` pair (`ZaapUse`/`ZaapiUse`); closing sends `ZaapLeave`/`ZaapiLeave`.
- **Subway** (`UI_Subway`, `UI_SubwayItem`): prisms from `Wp<mapa>|<mapa>;<custo>|...`. A `*` in place of the cost is a prism in a fight, and it does not respond to the click. **Open:** the server does not yet execute the prism trip; the click sends `ZaapiUse` as a stopgap.
- **Paid zone** (`UI_PayZone`, `UI_PayZoneIcon`, `UI_PayZoneDialog2`, `UI_PayZoneDialog`): the icon opens the notice, the more-information button opens the image, and a click on it closes. The server sends nothing about the paid zone: the client keeps only the signal `TravelUi::pay_zone`.
- **Market** (`UI_BigStoreBuy` with `Categories` and `PriceItem`, `UI_BigStoreSell`, `Search`, `SearchFullSoul`): the type cycles through the categories of the `ECK`. The list of models asks for lines and the average price. Each line shows the lowest price per lot (1, 10, 100), and the clicked column buys the lot (`EHB`). The sale puts an item from the bag into the lot at the typed price, shows the fee (`info.fee`), and takes one listing off the account. The search lists the models whose name contains the text, in the type the market accepts.
- **Stalls** (`UI_PlayerShop`, `UI_PlayerShopModifier`): buying one unit of the chosen line (`ShopBuy`). On one's own stall: putting an item from the bag (`StoreAdd`), changing the price of the chosen line (the server treats `StoreAdd` of an object already put as a price change), taking it out (`TradeItem`), and going offline (`MerchantTax`).
- **Group** (`UI_Party`, `UI_PartyItem`, `UI_PartyItemInfo`): one item per member, leader first, with the face by the sprite and the colors, and a life bar. The open and close button folds the strip; the leave button sends `PartyLeave`. The invitation still goes through the reserve panel.
- **World explorer** (`UI_MapExplorer`, `Flag`, `Rectangle`, `SelectRectangle`): rectangles of 40 by 23 px around the character's map (`WorldMap::around`), a flag on the current map. A click chooses the map and shows sub-area, area and coordinates; centering returns to the current map. No zoom or dragging. `Emotes` opens the `Smileys` template (the package has no `UI_Emotes`).

The two variants `UI_BigStoreBuy_TripleFramerate` and `UI_PayZoneIcon_TripleFramerate` have no drawing of their own. Which controls are which was read from the package's names, and that reading is open against the reference. Test: `retro-game/tests/travel_ui.rs`.

## 13. Questions, popups, banner, cards, help and documents (`retro_game::help_ui`)

The `Ui` draws 78 templates by `template::draw`, in the field `Ui::help`, over the travel and the shops. The texts come from the client's state and from `texts.rs` (pt-BR). A click goes back to the state model (the models of `extra_panels`: the question, the quantity, the search, the document, the tabs) and becomes a request. The game state opens and closes the invitation question (`GameState::guild_invite`, `party_invite`) and the document (`GameState::document`) by itself. The rest opens by call (`HelpUi::ask`, `ask_quantity`, `play_cinematic`, `open`, `Ui::toggle_help`).

- **Questions** (`Ask*`): the window of the template (`UI_AskYesNo` etc., 300 by 150, in the middle of the screen) and the content (`...Content`) hanging on it, 20 px below the top and centered. The question takes all the clicks. Yes and no send what the question carries (`Prompt::on_yes`, `on_no`); the line of `AskYesNoIgnore` sends the ignore and then the no. An answered invitation does not come back while the state keeps it. A private message sends `Whisper` (empty does not go) or `FriendAdd`; nickname sends `ChooseNickname`; the server's alert keeps the box "do not show again". The main menu, the secret question and the custom shortcut only close (no protocol request for them). `UI_AskGameBegin`, `UI_AskLinkWarning`, `UI_AskReportMessage` and `UI_AskPayZoneInfosContent` have their own window in the template.
- **Quantity and hexadecimal** (`Popup*`): the number stays between the limits (`extra_panels::Quantity`); typing and `Mín.`/`Máx.` change it; the `OK` sends `DropItem`, `DestroyItem`, `ShopBuy` or `ShopSell` (`QuantityFor`), and `UI_PopupQuantityOk` goes over the button. The version with description shows the text above. The hexadecimal keeps only hexadecimal digits.
- **Banner** (`UI_Banner`): the 10 icons over the buttons; the chat command over the help button; five spell frames (background and border, highlight under the pointer) on the marks `_ctrCC` and `_ctr1` to `_ctr4`; and the middle circle: the compass pointing to the dominant side of the destination of `IC` (quarter turns; the template points up), or the clock (hands in quarter turns, `HelpUi::clock`; without a time, the compass with no arrow).
- **Knowledge base** (`UI_KnownledgeBase`, lines `Category` and `Item`): lang `kb` read into `retro_data::typed_lang::KnowledgeBase` (`KBC`, `KBA`, `KBT`). Categories (50 px per line), articles (25 px), article text, and search by all the words of the title and of the keywords. The title at the top goes back one step. **Tips** (`UI_Tips`, `UI_FloatingTips`) cycle through the `KBT` tips; the learn-more opens the base. `Help` and `HelpWithBack` go on the lines of these two windows.
- **Documents**: `documentos/pt_<número>_*.json`, read once. The type chooses `UI_DocumentBook`, `Parchment`, `RoadSignLeft` or `RoadSignRight`. The book shows two pages at a time, with title and numbers, and the buttons turn the page. Closing sends `DocumentClose`.
- **Temporis, tutorial, cinematic, cards and mission**: tabs of the `Temporis` (`TemporisTab`), with the time counters at zero. Stopping the tutorial and skipping the cinematic close it. The card collection (`UI_CardsCollection`, background and highlight of the houses), and the recycling and the upgrade open and close, with the counts at zero until the server sends the collection. The mission panel (`Screen::Tracker`) draws the first mission in progress, with the account marks, repeatable and balloon (read from `QuestEntry::rest` and `QuestStatus::rest`), and the step and objective lines.

Which controls are which was read from the package's names and is open against the reference, as are the size of the question frame (the reference fits it to the content) and the position of the banner's frame marks. Test: `retro-game/tests/help_ui.rs`.

## 14. Fight result, options, fights, conquest and the rest of the templates (`retro_game::result_ui` and `rest_ui`)

`result_ui` (field `Ui::results`) draws, by the package's templates and the client's state, the end-of-fight screen (`UI_GameResult*`: winners and losers with level, bar and XP gain, kamas, items, guild and mount; in the alignment fight, honor and grade; challenges fulfilled and duration), the light version, the defeat screen (`UI_GameOver`, one click closes it), the fight options bar (five buttons from the leader at placement and two from the client afterwards; each face is the "up" or "down" template of the state in `FightsState`; `_TripleFramerate` variants with `set_triple_framerate`), the list and details of the map's fights (`FightList`, `FightDetails`, `JoinFight`), and the conquest window (tabs, wings, honor). The two sets of bar buttons share the same place, and the click is read by the fight's phase.

`rest_ui` (field `Ui::rest`) draws the 46 remaining screens: the parts of the entry (servers, migration, waiting, gifts), the item tools (skin, selector, summoner, utility, mimibiote, feed, reward), the spell and boost cards, the buffs and the effects of a fighter, and the loose HUD pieces. The fixed texts live in `texts::rest_label`; the rest comes from the state. Screens that follow the game (map information, challenge menu, buffs, dialogue frame) open and close by `sync`. The controls were read by the names in the package and are open against the reference. Data tests in `tests/result_ui.rs` and `tests/rest_ui.rs`; the latter fails if any template of the families is not called by a module.

## 15. Keys that open the screens (`retro_game::shortcut_keys`)

Each screen drawn opens by a key, through the same state models the click uses (`Ui::toggle`,
`toggle_menu`, `toggle_items`, `toggle_help`, `toggle_results`, `toggle_rest`, `toggle_travel`, `toggle_panel`), gathered in
`Ui::toggle_target` and `Ui::shortcut`. Without a window, the key is data (`KeyPress`: code, Ctrl, Shift, Alt), and the test checks
key → screen opened.

- **Package table.** `KeyMap::from_lang` reads the package's shortcut file (`lang.shortcuts`, keyboard 3): the key code
  (the platform's key code) and the modifiers that the key's name brings (`Ctrl+G`).
  Without the file, the reserve table with the same values applies. The actions that open a screen: `CHARAC` (c), `SPELLS` (s), `INVENTORY` (i), `QUESTS`
  (q), `MAP` (m), `FRIENDS` (f), `GUILD` (g), `GUILD_TAX_COLLECTOR` (Ctrl+G, the collector), `MOUNT` (d), `MOUNT_INVENTORY`
  (Ctrl+D, the mount's storage) and `CONQUEST_AND_HUNT` (p, the conquest). The same key closes the open screen; another key
  swaps the window.
- **Screens with no shortcut in the package.** Questions, popups, cards, market, travel, professions and the rest of the templates open only by
  a server event in the reference. To be able to see each one without the server, **F12** (Shift+F12 goes back) walks the whole
  list, family by family (`Target::all`: windows, menus, items, help, result, rest, travel, panels). It closes the
  previous one and opens the next that the package has a template for (a template-less one is skipped).
- **Esc** closes the open window and takes the focus off the chat.
- **Chat.** With the chat focused, a key without Ctrl or Alt is a typed character, so the shortcut does not steal the conversation. Outside the game
  (entry, servers, characters), no key is a shortcut.
- **Window.** `client/src/window.rs` reads the winit key without modifiers, the modifiers apart, and hands them to
  `App::key`. If it is not a shortcut, it goes on as a character (`Event::Text`).
- **Tests.** `retro_game/tests/shortcut_keys.rs` (7: keys, switch and close, chat, outside the game, browser with and without
  the package) and `client/tests/shortcut_keys.rs` (4, through `App::key`), plus 5 unit tests in the module.

## 16. Client leftovers

- **Main menu (`AskMainMenu`).** The three buttons leave an exit request in `HelpUi::exits` (`Exit::Disconnect`,
  `Exit::ChangeCharacter`, `Exit::Quit`). The `Ui` translates it into `Request::Disconnect`, `Request::Send(SwitchCharacter)`
  (`HS`) and `Request::Quit` (closes the connection and the program: `App::quit`, read by the window shell). Cancel only closes.
- **Secret question (`AskSecret`).** `Prompt::secret(personagem)`: the empty answer keeps the question open. With
  text, it sends `AD<personagem>|<resposta>` (the answer the server requires to delete a high-level character).
- **Custom shortcut (`AskShortcut`).** `Prompt::shortcut(espaço, tecla)`: the typed key becomes the label (uppercase;
  a character with no key code is ignored). "Nenhuma" and "Padrão" clear. OK records it in `HelpUi::keys` and refuses the key
  that another slot already has.
- **Client store (`retro_game::client_store`).** The server does not know the equipment sets nor the custom keys.
  The client keeps them, by character number, in JSON (`Ui::load_store`, `Ui::sync_store`). The `App`
  reads and writes the file (`App::use_store`; `main` uses the client's local store file). Switching character brings
  only the character's own.
- **Guild, tabs.** Tab 1 (bonuses): remaining points and the four lines `k`, `o`, `p`, `x`; the action on the chosen line
  spends a point (`gB<letra>`) and only counts with points. Tab 2 (collectors): withdraws (`gF<id>`). Tab 3 (enclosures, `gIE`):
  goes to the enclosure (`gf<mapa>`). Tab 4 (houses, `gIH`): goes to the house (`gh<casa>`). Opening the tab asks for the list (`gI` + `B`,
  `T`, `E`, `H`); an empty list says so on one line. The message `gIE+<mapa>;<montarias>;<capacidade>|...` is new in the
  protocol (`ServerMessage::GuildPaddocks`). **Open:** the server does not yet answer `gIE`.
- **Cost per point (`retro_game::boost_cost`).** Table `servidor/custos-capital.txt` of the package, read by the client
  (`GameState::boost_costs`, class from `ASK` in `GameState::breed`): the attribute's "+" disappears when the capital does not pay, and the
  click only goes when it pays. Without a line in the table, the cost is 1.
- **Effects on fighters.** The spell bonus (`GA` with an effect of `STAT_BUFFS`) enters `FightState::effects_on`
  as the `GIE`, with the turns in the field `EFFECT_TURNS`. At the end of the target's turn it loses a turn and leaves on reaching zero
  (negative turns do not end). Undoing a spell and death remove the target's effects. The creature of actor type -1 is
  marked in `Fighter::summoned`.
- **Gathering.** An object with more than one possible skill opens a menu beside it (`GameState::gather_menu`,
  `dialog::draw_gather_menu`). The choice moves and asks for the skill (`use_skill_on`). While the skill runs, the time bar
  stays over the character (`dialog::draw_gather_bar`, fraction of `Waiting`).
- **Tests.** `retro_game/tests/client_leftovers.rs` (10), and 3 in `tests/help_ui.rs` and `tests/fight.rs`, plus the unit tests of
  `client_store` and `boost_cost`. No window and no image.
