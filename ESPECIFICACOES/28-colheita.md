# 28 — Gathering from an interactive object (crafts, second part)

Using a craft skill on a map object (tree, cereal, ore, fish): ask, wait, receive. Written from
the behavior of the real server and from the language data. Messages in `retro-protocol` (`map::SkillUse`,
`map::object_state`), state in `retro_game::state` (`object_skills`, `pending_skill`, `gathering`), type of the language in
`retro_data::typed_lang::InteractiveObjects`.

## 1. What an interactive object is

- The `interactiveobjects` language has two tables: the **object types** (name, list of skills it accepts,
  type) and the **graphic → type** link. The graphic is the one from the map cell's second object layer.
- A cell has an interactive object when its second-layer graphic is in the table. The name and the skills come from the
  type.
- The state of each object arrives through `GDF|casa;quadro;interativo`. The states: 1 ready, 2 locked (someone started
  using it), 3 in use (the gathering animation), 4 spent, 5 returning. Without a `GDF` for the cell, the object is ready.

## 2. Request

- `GA500<casa>;<habilidade>`: the client asks to use the skill on the cell's object.
- The client only asks when: the object is ready (state 1 and not marked as non-interactive) and one of the object's
  skills is among the character's craft skills (the ones that arrived in `JS`).
- The character must be adjacent. If not, the client walks to the nearest walkable neighboring cell by the shortest path and
  only sends the request when the walk is over (after the `GKK` of the walk).
- A request the server does not accept (no craft, low level, wrong tool, object already used) **gets no reply**:
  nothing happens.

## 3. Use

- The server locks the object (`GDF` state 2) and announces the start with a game action of type 501:
  `GA<ação>;501;<ator>;<casa>,<tempo em ms>[,<animação do ator>]`. On the real server the action comes with number 0.
- The base time is 12 s and drops 0.1 s per craft level above the skill's minimum.
- While the time runs, the character does not move: clicks on the map do nothing.
- When the time is up, the client sends `GKK<ação>`. It is this notice that makes the server hand out the result.

## 4. Result

- Items: `OAKO` (new stack) or `OQ` (more of the stack), and the pods.
- `IQ<ator>|<quantidade>`: how much came, to show above the actor's head.
- `JX`: the craft experience; `JN` when it levels up (already handled in `22-oficios.md`).
- The object goes through "in use" (state 3) and stays "spent" (state 4); after a random time it returns (state 5 and
  then ready), for everyone on the map.
- Quantity on the real server: from 1 to 2 + (levels above the minimum ÷ 5), drawn at random.

## 5. In the Rust client

- Click on an object cell with a usable skill: walks (if needed) and asks. Without a usable skill, the cell is
  just an obstacle.
- The start of the use and the quantity received become game notices; game notices now go into the chat box, as lines
  without an author (before, they stayed only in the state).
- Fake server: the tree of the synthetic map (graphic 10) accepts skill 6, takes 4 s, gives 2 of item 100 and 10
  experience, and stays spent until the end of the session.

## 6. To check and to do

- The object's skill menu (the original opens a menu with all of them, the unavailable ones erased); today the first
  usable one is used directly.
- Drawing the object per state (locked, in use, spent, returning) and the animation of the character gathering.
- Number above the head (`IQ`) drawn on the map; today it is a line in the chat.
- Skills everyone has (zaap, door, well, save position) and the crafting ones (workbench): outside this part.
- Equipped tool and minimum level: the client does not check, it lets the server decide.
- Interrupting the gathering (`GKE`) and what another player sees.
- None of this has been proven against the real server.
