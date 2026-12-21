# 22 — Professions (C20, sixth part)

The character's professions: which ones it has, at what level, and what each one knows how to do. Written from the
behavior of the real server and of the `jobs`, `skills` and `crafts` languages. Messages in `retro-protocol`
(`inventory`: `JobSkills`, `JobSkill`, `JobProgress`), state in `retro_game::state` (`jobs`), panel in `retro_game::character`.

## 1. Messages

The server sends the professions together with the sheet, on entering the game, and again when something changes.

| Message | What it says |
|---|---|
| `JS\|<profession>;<skill>~a~b~c~d,...\|...` | the skills of each profession |
| `JX\|<profession>;<level>;<floor>;<experience>;<ceiling>;\|...` | level and experience of each profession |
| `JN<profession>\|<level>` | the profession went up to this level |
| `JO<position>\|<options>\|...` | options of the public workshop (not read yet) |
| `JR<profession>` | the profession was forgotten (not read yet) |

The four numbers of a skill:

- **Gathering**: `a` and `b` are the minimum and maximum it yields; `d`, the time it takes, in milliseconds.
- **Crafting**: `a` is the number of ingredient slots; `b` is 0; `d`, the success chance as a percentage.

`floor` and `ceiling` are the experience at which the level starts and at which the next one starts.

## 2. Texts

- `jobs` (`J`): name of each profession (`n`) and the graphic of its icon (`g`).
- `skills` (`SK`): each skill with its description (`d`), the profession (`j`) and the map object it is used on (`io`).
- `crafts` (`CR`): the recipes, per crafted item: list of ingredients and quantities. **Not read yet.**

## 3. On screen

The professions panel opens from the title "Meus ofícios" of the attributes window. Reserve panel: each profession with
level and experience within the level, and below it the skills, each with what it yields and how long it takes, or how many
slots it has and the chance.

## 4. To check and to do

- Use the skill on a map object (gathering), with the wait and the result.
- The crafting screen with the ingredient slots and the recipe (`crafts`), and the workshop swaps.
- The professions in the attributes window's slots, with the icons, and the profession panel from the template.
- Forget profession (`JR`), workshop options (`JO`), artisans' book.
- Proven against the fake server (a profession with two skills); against the real server, not.
