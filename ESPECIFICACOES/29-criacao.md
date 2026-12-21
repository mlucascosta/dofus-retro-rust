# 29 — Crafting at the workbench (trades, third part)

Making an item at a workbench with a crafting skill: open, put in ingredients, ask, receive. Written from
the behaviour of the real server and from the language data. Messages in `retro-protocol`
(`inventory::CraftResult`, `EXCHANGE_CRAFT`), state in `retro_game::state` (`craft`), panel in
`retro_game::character` (`craft_rows`, `recipe_for`), recipes in `retro_data::typed_lang` (`recipes`,
`Skill::craftable`).

## 1. Language data

- `skills`: a crafting skill carries the list of item models it makes.
- `crafts`: for each item model, the ingredients (model and quantity).
- `interactiveobjects`: the workbench is an interactive object like the others (`28-colheita.md`); the crafting skill
  is in the skill list of the object type.

## 2. Opening

- The request is the same as for gathering: `GA500<casa>;<habilidade>`, next to the object.
- The server answers by opening an exchange of type 3: `ECK3|<espaços>;<habilidade>`. The spaces are how many
  different ingredients fit: 2 below level 10 of the trade, then 4 + level ÷ 20, and 9 at level 100.
- The workbench itself is animated for everyone on the map by `GDF` (in use, and after a while going back).

## 3. Ingredients

- `EMO+<item>|<quantidade>` puts in, `EMO-<item>|<quantidade>` takes out (the same messages as the exchange between players).
- The server confirms with `EMKO+<item>|<total posto>` or `EMKO-<item>`.
- Nothing leaves the bag until the crafting is requested.

## 4. Crafting

- `EK` requests the crafting with what is put in.
- The server looks for a recipe of the skill with exactly these ingredients and quantities.
  - None: `EcEI`; nothing is lost.
  - There is one: it draws the success by the chance of the trade's level and the number of ingredients (level 100 always succeeds).
    - Success: the ingredients leave (`OQ`/`OR`), the item enters (`OAKO` or `OQ`), `EmKO+<item>|1|<modelo>|<efeitos>`
      shows what was made, `EcK;<modelo>` closes the attempt.
    - Failure: the ingredients leave, `EcEF`.
  - In both cases the trade's experience (`JX`) and a bubble over the character for the map come
    (`IO<ator>|+<modelo>`, `-<modelo>` or `-`).
- After an attempt that ran, the workbench is empty.
- `EV` closes the workbench.

## 5. In the Rust client

- The answer `ECK3|…` opens the "Bancada" panel (reserve panel): the skill and the ingredient count, what is put in (with "Tirar"), the
  recipe the language recognises for these ingredients, the "Criar" line, the result of the
  last attempt, and the bag (with "Pôr"). Each click puts in or takes out one unit.
- The result also becomes a notice in the chat.
- Fake server: the workbench of the synthetic map (graphic 13) accepts skill 7, has 2 spaces and knows one
  recipe (2 of item 100 make 1 of item 101, 5 experience); it never fails.

## 5b. The workbench through the package's template

With the real package the workbench is drawn by the template `UI_Craft` (the reserve panel stays for a package without the template):

- At the top right, the dark band with the skill and how many ingredients are put in; below it, the bag (only
  what has not yet been put in) with the kamas. On the left, the display of the chosen item.
- Below, the long grid of ingredients: one row of square slots, as many as fit (twelve in the template).
- In the bottom left corner, the result slot: with ingredients put in, the item the language's recipe
  recognises; without ingredients, the last item made. The slot's watermark disappears when it has an item. Beside it, a
  word about the last attempt ("Criado", "Falhou", "Nada a criar").
- The first click chooses the item, the second on the same item and in the same grid puts in one unit (from the bag) or takes one out
  (from the workbench). A choice made in one grid does not count in the other.
- "Criar" only appears, and only responds, with an ingredient put in; it sends `EK`. Closing leaves the workbench (`EV`).

General rule for item grids that came out of here: a grid has four columns, unless it is too short for
four slots or too narrow (less than 30 points per slot); then the slots are square, the height of the grid.

## 6. To check and to do

- In the template: recipe book (the large panel on the left, hidden), repeat buttons, filters by type.

- Window through the package template (`UI_Craft`): ingredient grid, bag grid, made item with icon.
- List of the skill's recipes to choose from (the original has the trade's recipe book).
- Repeating the crafting (several at once), signing the item, safe crafting between two players, forjamagia (spell forging).
- `IO` bubble over the character and `Im` messages of the result.
- The chance of success shown to the player.
- None of this has been proven against the real server.
