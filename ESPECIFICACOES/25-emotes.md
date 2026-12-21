# 25 — Emotes and direction (world and social, third part)

The character's gestures and where it looks. Written from the behaviour of the real server, from the `emotes`
language file and from the figures' animations. Messages in `retro-protocol`, state in `retro_game::state` and
`retro_game::actors`, panel in `retro_game::character`.

## 1. Messages

| Message | Direction | What it says |
|---|---|---|
| `eL<mask>\|<rest>` | server | the emotes the character knows: emote *n* is bit *n − 1* of the mask |
| `eU<emote>` | client | performs the emote |
| `eUK<actor>\|<emote>` | server | this actor performs the emote (everyone on the map receives it); 0 = undoes the pose it was holding |
| `eD<direction>` | client | turns the character (0 to 7) |
| `eD<actor>\|<direction>` | server | this actor turned |

- Outside a fight only; the server ignores the request in a fight and an emote the character does not know.
- Sitting and lying down are held poses: asking again gets up (the server sends `eUK` with 0).
- The server does not answer a refused request.

## 2. Animations

On the figure's sheet, emote *n* is the animation `emote<n>` (plays once). Some also have `emoteStatic<n>`, the held pose
(sitting, lying down): when `emote<n>` ends, the actor stays on `emoteStatic<n>` if the figure has it; otherwise it goes back
to standing still. Walking ends any emote. A figure without an emote's animation is drawn standing still.

## 3. On screen

Outside a fight, clicking the character itself opens the emotes panel (reserve panel): the first line turns the
character one step to the left or to the right; then comes one line per known emote, with the name from the language
and "fazer". Before the server says which ones the character knows, the panel lists all of the language's.

## 4. To check and to do

- The original opens a wheel of emotes and directions around the character, and has keyboard shortcuts; here it is the panel.
- The time of each emote, the emotes on a mount, the sound of the emotes.
- Proven against the fake server (which echoes the request); against the real server, not.
