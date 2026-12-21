# 19 — Quests (C20, third part)

The character's quest book. Written from the behaviour of the real server and from the `quests` language file.
Messages in `retro-protocol` (`inventory`: `QuestEntry`, `QuestStatus`), state in `retro_game::state` (`quests`,
`quest_status`), panel in `retro_game::character`.

## 1. Messages

| Message | Direction | What it says |
|---|---|---|
| `QL` | client | asks for the list of quests |
| `QL+<missão>;<concluída>;<ordem>;<conta>;<repetível>\|...` | server | the character's quests |
| `QS<missão>` | client | asks for the status of a quest |
| `QS<missão>;<conta>;<repetível>\|<etapa>\|<objetivo>,<feito>;...\|<anterior>\|<próxima>[\|<fala>]` | server | the step the character is on, its objectives and which ones have already been done |

- `concluída` and `feito` are 0 or 1. `ordem` is used to sort the list and may come empty. `conta` says the quest belongs to the
  account and not the character; `repetível`, that it can be redone.
- `anterior` and `próxima` are the neighbouring steps (empty when there is none); `fala` is the dialog question linked to the step.
- The server only answers `QS` for a quest the character has.

## 2. Texts (language `quests`, `Q`)

- `q`: name of each quest.
- `s`: steps, with name (`n`), description (`d`) and rewards (`r`: experience, kamas, items, emotes, trades,
  spells; not read yet).
- `o`: objectives, with the type (`t`) and the values (`p`).
- `t`: the text of each objective type, with `#1`, `#2`... in place of the values (type 1: "Falar com #1").

The values of an objective are numbers of an NPC, item, monster or map, depending on the type. Here, type 1 replaces the first
value with the NPC's name; the other types show the values as they came. **To do**: each type with its names.

The language does not say which objectives belong to which step: the server says so, in the `QS`.

## 3. On screen

The quest window opens from the bar button and asks for the list on each opening. For now it is the reserve panel: one
line per quest (the completed ones marked); clicking a quest asks for its status and, when it arrives, the step's name, the description broken into lines and the objectives appear below
the list, each one marked as done or to do.


## Quest book through the package's template

With the real package the book is drawn by the template `UI_Quests` (the reserve panel stays for a package without the template):

- On the right, the list of quests, one line each through the line template `UI_QuestsQuestItem`: the "in progress" mark
  or the check of "concluída", and the name. Below, how many quests there are ("6 missões").
- A click on a line chooses the quest (the line gets a frame) and asks the server where the character is in it
  (`QS<missão>`).
- On the left, when a quest is chosen and the server has already answered: its name in the title, the step, the description and the
  objectives, with "[x]" on the completed ones. Without a chosen quest the left panel does not appear.
- The package's fixed texts carry language markers (`{~ps}` for plural, `{~fa}` for feminine, `{~1...}` that
  depend on a number). In fixed labels they are resolved to just one thing (singular, masculine) and the first
  letter is capitalised: "missão{~ps}" becomes "Missão".
- There is a quest with an empty name in the language itself (the 6th); the line comes out without a name, as in the data.

## 4. To check and to do

- (done) The window through the `UI_Quests` template (quest list, step list, objectives, rewards, locate button).
- Step rewards and names of items, monsters and maps in the objectives.
- Notices of a new quest, completed step and completed quest (information messages `Im`).
- Proven against the fake server (two quests, one step with two objectives); against the real server, not.
