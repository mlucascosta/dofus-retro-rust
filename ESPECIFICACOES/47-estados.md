# 47 — Fighter states

States are marks the game puts on a fighter: a table from state number to turns. Whoever has the
state is affected by the game's rules (for example, it cannot be moved, or cannot cast certain spells). This section
covers four things: keeping the states on the fighter, effect 950 (puts a state), effect 951 (removes a state),
and the casting checks that look at the states the spell requires or forbids.

The state numbers are the game's. The names in parentheses are the names the community uses and serve for
reading; the code only keeps the number.

**State: rules not proven against the real server running.** What is here was checked only against query descriptions
and the behavior the server already has; it has not yet been seen in a Dofus Retro client.

## 1. What the community describes

A community source (a guide to Dofus states and symbols, in French) describes the states by effect: "enraciné"
prevents the character from being moved or pulled by "taclar"; "pesanteur" prevents teleporting and swapping places with the
target; "silencieux" prevents acting, except using MP; "lourd" prevents being carried. These descriptions are of states from
newer versions (the names and numbers do not match the game's 1 to 11 of retro), so they do not serve for the numbers
of this server. For Retro, the precise description of each number has not yet been checked: it stays as a pending item (§7).

Nor did we find, in the community, the description of the state "peureux" (4) nor of "désorienté" (5) in retro combat.

## 2. State numbers used on the server

| Number | Name (community) | Use on this server now |
|---|---|---|
| 1 | saoul (drunk) | only stored; no combat rule attached |
| 2 | soul capture | stored; the end of a fight with capture is not ported |
| 3 | porteur (carries) | stored; no rule attached |
| 4 | peureux (fearful) | stored; no rule attached |
| 5 | désorienté | stored; no rule attached |
| 6 | enraciné | stored; the movement rule is a pending item (§7) |
| 7 | pesanteur | stored; no rule attached |
| 8 | porté (carried) | stored; no rule attached |
| 9 | motivation 9 | stored; no rule attached |
| 10 | apprivoisement | stored; no rule attached |
| 11 | chevauchant | stored; no rule attached |

The other numbers the game uses in checks (29, 30, 31 to 38, 300) only appear in the pending items (§7).

## 3. Keeping the state on the fighter

Each fighter has a table `state number → turns`. Rules:

1. A state is present when the table has the number with turns other than 0. Negative turns mean the whole
   fight (like buffs of infinite duration).
2. Putting a state with 0 turns removes the state (the previous entry leaves, the new one does not enter).
3. A state that is present only leaves when someone removes it (951), or when the buff that brought it expires (§5).

## 4. Effect 950 (put state)

The third value of the effect line (`terceiro` of the spell, spec 46) is the state number. If it is -1, nothing happens.

For each target of the effect:

1. The state is put with the line's turns (rule 3, §3). With 0 turns, the table stores nothing.
2. The game sends the state packet to the fight: `GA950;<lançador>;<alvo>,<estado>,1`, in all cases, even with
   0 turns.
3. Only when the line's turns are greater than 0 does the effect also become a 950 buff on the target, with the same turns.
   This buff is what removes the state when it ends (§5). With negative turns, the state has no buff and lasts the whole fight.
4. Spell 139 (altruism) skips targets of a team other than the caster's. The other spells have no filter.

The buff turns follow the same count as the other buffs (spec 43, group 4): the `local_buff_turns` buff code
already excludes effect 950 from the caster's own turn increase.

**Not ported in this loop (pending item §7):** the branch of 950 with states 31 to 34, which puts the state on all
fighters of one of the teams (it is the branch for the Kraken creature spells). Spell 686 (which removes the hidden
one) also waits for later, because hiding does not exist here.

## 5. End of the 950 buff (expiry)

When a fighter's 950 buff ends (the counter reaches 0 at the end of the fighter's turn), or when the buff's caster
has already died, the game removes the fighter's state and sends `GA950;<lançador>;<lançador>,<estado>,0`.

The packet goes out at the end of the turn, outside an action sequence (no sequence number in the `GA`). Point of attention: in the game, the packet puts the caster's id in both fields (actor and target), and not that of the fighter who lost
the state. We keep this format, because it is what the game sends. If a real client shows the wrong state, the format
changes. It stays as a pending item (§7).

## 6. Effect 951 (remove state)

The state number is the third value of the line. For each target:

1. If the target does not have the state, nothing happens (no packet).
2. If it has it: the state leaves, and the game sends `GA950;<lançador>;<alvo>,<estado>,0`.
3. After leaving, the game removes from the target's buffs all the 950 buffs, not only those of the removed state. The game does this
   with a 1-second delay; we do it right away (there is no clock in the turn model). This is a quirk of the game, and the
   code keeps it: 950 buffs of other states also leave, and those states are left without a buff (they last until a 951).

## 7. Pending items

1. Rules of each state in combat (Retro): the game blocks movement for the rooted (6),
   blocks teleport and swap for those who carry or are carried, and handles push and pull. None of these rules is ported.
   They are the next round, after the states and the checks.
2. States 4 (fearful), 5 (disoriented), 7 (pesanteur), 1 (saoul): no rule in the game that the server has confirmed.
   They are only stored.
3. The 950 branch with states 31 to 34 (all fighters of a team): not ported. Its team's
   meaning still needs to be confirmed.
4. Spell 686 and hiding: outside this area.
5. States 29, 30, 35 to 38 and 300: they are read by specific spell rules (elements, for example). Not ported.
6. State package on a character's entry into a fight in progress: the game resends a `GA950` with `,1` for each
   state. Not ported in this round.
7. Format of the expiry packet (§5): the game puts the caster in both fields. Confirm with a real client.
8. Community description for 1 to 11 in the retro version: not found. We use only the game's numbers.
9. Quirk of §6, step 3 (remove all 950 buffs): kept because it is what the game does; confirm with a real client.

## 8. Casting checks by state

Each spell level can have two sets (spec 46, `feiticos-alvos.txt`):

- required states: the caster must have all of them;
- forbidden states: the caster must not have any.

If the spell has neither set (this is the case for the whole table today), the check refuses nothing.

Order: the state check comes before the AP cost and the others. The refusal carries no `Im` message; only the common action
refusal (`GA;0`) goes out, as in the other refusals without a message, and nothing is spent. It applies to the character's cast (`cast`) and to the monster's choice (`may_cast_at` and
`monster_may_launch`, which call the same check).

## 9. Tests

The tests are in `crates/game-server/src/fight/` (fights) and `crates/game-server/src/spells.rs` (reading the table):

- putting the state with turns > 0 puts it with a buff, and the packet goes out with `,1`;
- putting with negative turns puts it without a buff, and the state lasts to the end of the fight;
- putting with 0 turns stores nothing, and the packet goes out;
- the buff that ends removes the state and sends the exit packet;
- 951 on a target without the state sends no packet; with the state, it removes it and sends the packet;
- 951 removes the target's 950 buffs;
- the required and forbidden check refuses the casting, of the character and of the monster, without a message;
- reading `feiticos-alvos.txt` with twelve fields accepts both sets; with four or ten, the sets stay empty.
- the check refuses the character's casting that lacks the required state, or that has the forbidden one, without spending AP;
- the monster's choice does not cast the spell with the forbidden state and casts it with the required one, when it has it.

## 10. Rooted (6) on push and pull

Game rule (effects 5, push, and 6, pull): a target that has state 6 with turns other than 0 does not move.
When the target is rooted, the game does not calculate the destination cell and sends no packet; the casting keeps spending
what it already spends (AP and the action), and the other targets of the same area are handled normally.

This is the only point of state 6 that we ported in this round. Both effects already existed, and the check goes in before the
direction and cell calculation, so the rooted fighter does not leave its place nor generate `GA;5`.

The game's pull also leaves out a fixed-model monster (model 556), besides the rooted. That model is not
ported: it stays in pending item §14.

### What the game does with the rooted that the community does not describe the same way

The community describes the rooted as a state that prevents the character from moving and from being tackled. Checked in the reference code,
the game does something different when walking:

- the game does not block the walk of a rooted fighter. The tackle check (which stops whoever leaves beside an
  enemy) is only skipped when the walking fighter itself is rooted; whoever is rooted or carried does not tackle the
  other. Tackling is not ported on the server (there is no tackle check in `walk`), so today the rooted walks
  freely, like any fighter;
- the movement rule the community describes does not appear in the reference code. We follow the code (the author's rule)
  and the difference stays as a pending item (§14).

## 11. Swapping places, teleport and carry states (what the game checks)

This section only records what the reference code checks. None of this is ported: there is no swap of places
(effect 8) on the server, and the teleport (effect 4) has no carry link. When the swap is ported, these are the
points to check, in order:

1. Swap (effect 8): the game does not swap if the target has state 3 (carries) or state 8 (is carried). This is a
   state check on the target; the caster's state is not read.
2. Swap: the game also does not swap if the caster or the target are linked by a carry (whoever carries, whoever is carried). This
   link is something other than the state: it is what effect 50 (carry) sets. Not ported.
3. Swap of spells 438 (swap with an ally, same team only), 445 (swap with an enemy, other team only) and 449 (deviation):
   the game does not swap if the target is rooted (6). In the other effect-8 spells the rooted does not prevent the swap.
4. Teleport (effect 4): the reference code reads no state at all for the teleport. It only refuses when the caster is
   linked by a carry (carrying or carried), and when the effect's turn is greater than 1. As the carry link is not
   ported, the server's teleport does not refuse for carry, and that is a pending item (§14).
5. Pesanteur (7): the reference code defines the constant, but there is no check that reads it. Per the author's rule
   no rule is created: state 7 stays only stored (§2).

## 12. States on entry into a fight in progress

In the reference code, a character who returns to a fight in progress (reconnection) receives, only them, the list of states
of each fighter in the fight. The order is the teams': first team 1 (monsters), then team 0 (characters), and within
each team the list's order. For each state the fighter has, the packet goes out with action number 7, the caster equal to
the fighter itself, the target equal to the fighter and the state with `,1`: `GA7;950;<lutador>;<lutador>,<estado>,1`.

On the server, the same packet goes out through the helper `Fight::resent_states`, which returns the messages only to whoever enters. It
is not called yet: today the server refuses any entry into an already started fight (`JoinRefusal::Started`), and there is no
reconnection. That refusal is our rule, not the game's (the reference code accepts reconnection in an active fight). Hooking the
helper to a reconnection, or removing the refusal, stays as a pending item (§14).

## 13. Branch 950 for states 31 to 34 (pending)

The reference code has a branch for states 31, 32, 33 and 34: it puts the state on all fighters of team 1,
whoever the caster's team is, and ignores the spell's targets. It also puts a 950 buff on each one, with the
line's turns, even when the turns are 0 (in the common branch the buff only exists with turns above 0).

We did not port this branch, because two things are not clear and, per the author's rule, the doubt stays out:

1. Whether team 1 is always the monsters', or whether the team's meaning depends on who casts. The reference only reads team 1,
   so the literal rule would apply to all monsters, even when a character casts. We do not know whether the game does
   this or whether it is a shortcut in the code.
2. A buff with 0 turns: the common 950 branch does not create a buff with 0 turns. We do not know whether a 0-turn buff, in the server's
   buff engine, lasts the same as in the game.

The 31 to 34 branch stays as a pending item (§14), with these two doubts.

## 14. Pending items of this loop

1. Rooted (6) and walking: the reference code does not block the rooted's walk; the community says it does not
   walk. We follow the code: the server does not block. Confirm with a real client.
2. Rooted (6) and tackling: the tackle check is not ported. When it is, the rooted fighter is not tackled, and
   whoever is rooted or carried does not tackle anyone (rule of the reference code).
3. Pull and model 556: the reference code also does not pull a monster of model 556. Not ported.
4. Swap (effect 8) as a whole: not ported. Rules in §11, plus the order of the targets and the traps the swap triggers.
   We did not port the swap in this loop because it is a new movement, not just a state check.
5. Carry link (effect 50, carry): not ported. Without it, teleport and swap cannot refuse for carry.
6. Pesanteur (7): the community says it prevents teleport and swap; the reference code does not read state 7. We follow the
   code (no rule). Confirm with a real client.
7. Branch 950 for 31 to 34: pending (§13).
8. Entry into a fight in progress: the helper `Fight::resent_states` exists, but is not hooked up; reconnection is missing, and the
   refusal to enter an already started fight is our rule (§12).

## 15. Tests of this loop

In `crates/game-server/src/fight/`:

- the push does not move the rooted target, and sends no packet;
- the pull does not move the rooted target, and sends no packet;
- the push and the pull still move a target that is not rooted (already covered by the push and pull tests);
- the entry helper sends, for each fighter, a `GA7;950` with `,1` per state, in team 1's order and then team 0's;
  with no state, it sends nothing.

## 16. Tackling when leaving a cell (loop TK1)

Game rule: when the fighter whose turn it is asks for a path, the game looks at the living enemies on the four
diagonal cells of the cell it is on now (`b`, `d`, `f`, `h`, in that order). For each of these enemies, in order, the
game draws a number from 0 to 99 and compares it with the tackle chance (`formulas::tackle_chance`, spec 42, with the
total agility of both). If the draw is greater than the chance, the tackle happens and the movement goes there. If not,
the enemy did not tackle and the game moves on to the next neighbor. When an enemy tackled, the other neighbors are not
drawn.

A tackle that happens sends, in this order, three packets and does not send `GA;0`:

1. `GA;104;<lutador>;` (the tackle message);
2. `GA;129;<lutador>;<lutador>,-<PM>`, with the fighter's PM (zero if it was negative) and then the fighter's PM goes to zero;
3. `GA;102;<lutador>;<lutador>,-<perda>`, with the AP loss, which is the current AP times the chance, divided by 100 with the
   integer division that truncates toward zero, and taken unsigned. The fighter's AP drops by that loss, without a floor at zero.

Nothing moves and no path is validated. The check runs before path validation: a path that does not fit in the PM
still gets the draw. An empty path does not even enter the check.

Who is not drawn:

- the walking fighter, if it is rooted (state 6): no check, no draw, no packet;
- a neighbor that is rooted (6) or carried (8): is not drawn and does not tackle anyone.

A neighbor with state 3 (carrying) is still drawn: the game does not spare it.

Chance outside 0 to 99: a chance of 99 or more never leads to a tackle, because the draw does not go above 99; a negative chance
always leads to a tackle, because the draw never falls below 0. The AP loss comes out unsigned, by absolute value.

Draw: the game uses a draw without a seed. We take the number from a seed of the fight, from the action number and from a
constant used only for tackling; the chances and the order of the neighbors are the game's.

What the community describes differently: the community describes a tackle without a draw, in which whoever flees loses a
fixed fraction of AP and MP, calculated from the flee of whoever flees and the tackle of whoever tackles. The reference code draws.
We follow the code (the author's rule). The difference stays as a pending item (§18).

Difference from §10 and §11: §10 said tackling was not ported. From this loop on it is, in the fighter's own walk
(`Fight::walk`). The rule of §11 ("whoever is rooted or carried does not tackle the other") only applies to the drawn
neighbor: the walking fighter who is carried (8) still tackles, because the code only looks at the state of the walking
fighter for the rooted.

## 17. Swapping places (effect 8) (loop TK2)

Game rule: effect 8 swaps the caster's cell with a target's. Only the first target in the effect's target list is
considered; the other targets of the same area are not handled. The swap is refused, with no packet, in this order:

1. the target has state 3 (carrying) or state 8 (carried);
2. the spell is 438 and the target is rooted (6), or the target is not on the caster's team;
3. the spell is 445 and the target is rooted (6), or the target is on the caster's team;
4. the spell is 449 and the target is rooted (6).

Other effect-8 spells do not go through any of checks 2 to 4: team and rooted do not count for them. The
caster's state is not read in any case.

When there is no refusal, the cells swap: the target goes to the caster's cell and the caster to the target's cell. Two
packets go out, in this order, both in the teleport form (`GA;4`), with no action number:

1. `GA;4;<lançador>;<alvo>,<casa antiga do lançador>`;
2. `GA;4;<lançador>;<lançador>,<casa antiga do alvo>`.

If the target is the caster itself, both cells are the same: the two packets go out and nothing changes place.

Not ported in this loop:

- the traps the swap triggers: the server has no trap (what the game does with them stays as a pending item);
- the carry link between the caster and the target (the game also refuses the swap when one of them is linked by a carry; it is what
  effect 50 sets, §11 item 2 and §14 item 5).

## 18. Pending items of these loops (TK1 and TK2)

1. Tackle draw: the game draws (reference code), the community describes a fixed loss without a draw. We follow
   the code. Confirm with a real client.
2. Stop midway along the path next to an enemy: the game stops the path on the cell where an enemy stands next to it, without
   a draw. Not ported. Doubts from the reading: (a) the cut in the middle of a segment returns a negative number of steps, and
   per the code the fighter's MP goes up with it; we do not know whether that is what the game actually does; (b) the neighbor check
   refuses the stop when all four neighbors are enemies (the game returns "sem inimigo" in that case). When it is ported,
   the stop is the cut of the path, not the refusal.
3. Tackling of monsters: the reference code uses the same check when a monster walks. Not ported here: the
   monsters' movement is another path on the server (spec 44).
4. Fighter that walks carried (8): the code does not spare it from tackling, but §11 says the opposite. We follow the code.
   Confirm with a real client.
5. Challenges: the game calls the fighter's challenges after a tackle that happens. Not ported; the server does not have
   that part of the challenges.
6. Traps and carry link in the swap (§17): not ported.
7. Negative AP: with negative agility the loss can exceed the AP. We port it without a floor at zero, as the game does; confirm whether the
   client shows negative AP.

## 19. Tests of these loops

In `crates/game-server/src/fight/`, on the walk:

- the fighter standing between enemies with a chance that always fails: it tackles on the first draw, loses AP and MP in the
  `104`, `129` and `102` packets, and does not walk;
- with a chance that never fails, the path walks and no tackle packet goes out;
- with a seeded draw, the tackle happens exactly when the draw passes the chance;
- the rooted fighter walks without any draw, even with a chance that always fails;
- a rooted or carried enemy is not drawn and does not tackle.

On the swap (effect 8):

- swap 438 only with an ally; 445 only with an enemy; 449 and the first two refused on the rooted target;
- target with state 3 or 8 refused for any spell;
- the two packets go out in §17's order, and the cells swap.

## 20. Invisibility is not a state (inv loop, loop 1)

Invisibility (effect 150) does not go into the state table. It is a buff with turns, like the others: effect 951 does not remove it,
and effect 950 does not put it. Whoever is hidden is whoever has buff 150 (spec 43 R11). State 6 and the carry states (3 and 8) do not
change because of it.

**Tests of this loop (in `crates/game-server/src/fight/`):**

- effect 150 with turns puts the buff on the target, and the packet goes out with `turnos-1`; the fighter becomes hidden;
- effect 150 on an already hidden target sends no packet and does not put a second buff;
- effect 150 on a held target sends no packet and does not put the buff; whoever carries still receives the spell on themselves;
- effect 150 with 0 turns puts nothing;
- spells 525, 546, 547 and 548 put the buff on the caster for 3 turns, with no target, with a `,2` packet;
- the hidden one who casts a common spell receives `Gf` with its cell and stays hidden;
- the melee blow (spell 0) of the hidden one reveals it: `GA;150` packet with the fighter itself and `GIC`;
- the instant damage (91 to 100) of the hidden one reveals it before the damage; spell 66 does not reveal;
- damage with turns above 0 does not reveal;
- the undo (132) on a hidden target reveals it;
- the end of the buff removes the hidden one, with `GA;150` from the buff's caster and `GIC`;
- the state list (`GTM`) sends cell `-1` for the hidden one;
- the hidden monster that walks sends no path (the MP goes out).

**Pending items of this section:** those of spec 43 R11 (effect 202, spell 686, spectator, path for other players,
real client).

## 21. Tackling of the walking monster (loop TK2)

Game rule: the monster's movement goes through the same tackle check of §16 as the character's movement. There is no
special path for the monster: when its path leaves a cell with living enemies on the diagonals, the game draws in the
same order (`b`, `d`, `f`, `h`), with the same chance from `formulas::tackle_chance` and with the same four rules for
who is not drawn (the rooted fighter, the rooted or carried neighbor).

What goes out when there is a tackle is the same as §16: `GA;104`, `GA;129` (the monster's MP goes to zero) and `GA;102` (the AP loss
from the chance). No `GA;0` and no movement packet. The monster does not walk.

For the AI, the cut movement counts as a refused movement: the routine that asked for the path receives "não andou". With that:

- the monster's MP stays at zero, and its movement routines check the MP before building the path (as the game does);
  so, in the same turn, a new attempt to walk does not draw again and sends no packet;
- the AI moves on to the next option of its turn (the step counts, the phase does not change because of the cut), as it already did with the
  refused movement;
- movement that is not cut proceeds as before: an empty path does not enter the check.

The order is that of §16: tackling comes before path validation, and the MP is only checked after it. The approach and
walk-around-the-target routines check the MP before building the path, and that stays before the draw, as in the
reference code.

Draw: the seed is the fight's, the action number and the constant used only for tackling, as in §16. Each check now also uses
a fight check counter, so that two checks on the same action number (a monster that walks twice in the same turn) do not repeat
the same draw. The first check of the fight uses the same calculation as §16, so nothing changes for it. The counter is
only for tackling; it does not take an action number.

What the community describes differently: a devblog from March 2011, about a version of the game later than the reference,
says that tackling became deterministic (the loss is a fraction calculated in advance) and that monsters are also
affected by the new rule. There is no draw in that text. We follow the reference code, which draws (the author's rule). The
difference stays as a pending item (§23).

Not ported in this loop:

- the invisible one: the community's text says the invisible one does not tackle; the reference code does not have that exception in
  the movement check. It stays as a pending item; effect 150 belongs to another loop.

## 22. Swap test through the cast path (loop TK2)

§17 says that only the first target in the target list is swapped. Until now this point was covered only by the direct swap
(`swap`), without going through the cast. This loop proves the real path: `Fight::cast`, with a spell table
with effect 8 and an area that catches two enemies. The case: two enemies in the area, the first in the fight's order is swapped
with the caster and the second does not move. No packet for the second target goes out.

Note: this loop's request cited "item 8 of §18". §18 has seven items; the test here is what §17 describes and what
§19 did not cover through the cast.

## 23. Pending items of the TK2 loops (monster tackling and swap test)

1. Tackle draw (also for the monster): the game draws (reference code); the community describes a deterministic tackle
   (devblog of 2011, later version). We follow the code. Confirm with a real client.
2. Action number in the monster's tackle packets: in the reference code the packet carries the movement's action number, which is zero for
   the AI and a counter for the character. Our protocol does not have the form `GA;0;104`; all the tackle packets go out without a number,
   as in §16. Confirm with a real client.
3. Invisible and tackling: the community says the invisible one does not tackle; the code draws for any fighter that walks.
   Not ported (effect 150 belongs to another loop).
4. Stop on the monster's path next to an enemy and cuts from traps: not ported (same pending item as §18.2).
5. Challenges: the game calls the challenges after a tackle that happens. Not ported (same pending item as §18.5).
6. Fighter that walks carried (8) and tackling: the monster that walks carried is drawn like the character, per §16
   (pending item 4 of §18 also applies to it).

## 24. Carry states and the carrying link (loop CA1)

Carrying (effect 50) puts two states, and the game also keeps a link between the two fighters. The carrier's state
is 3 and the carried one's is 8. The numbers are those of the table in §2; the link is not a state, it is what connects one to the other (it is
what effect 51 and the hooks for walking, death and teleport use).

**Rules of this loop.**

1. Both states are put with 1 turn (the table stores only the presence). They are not buffs: they do not go into the 950 buff list
   and do not expire on their own. They only leave through effect 51, through the hooks of §25, or through effect 951.
2. The link connects a carrier to a carried one. A carried fighter has no carrier link, and a carrier has no carried link
   while it is not carrying.
3. The carried one stays on the carrier's cell, but does not enter the list of fighters per cell: it is not a spell target
   by cell, does not count in a spell's zone and does not count in the free-cell check. When it leaves the carry,
   it counts again.
4. Effect 951 removes the state (3 or 8) and does not touch the link, as in the reference code. So the state and the
   link can end up different after a 951. In this loop the server follows the same rule.
5. Effects 50 and 51 follow spec 43 R12: who puts it, each one's packet and the target's checks.

**What the carried one does in the state list.** States 3 and 8 go in the state list (`GTM`) like the other states
(the table check of §3 applies). There is no extra buff.

**How it looks on the server.** `Fighter` gains `carrying` (the one carried by whoever carries) and `carried_by` (the carrier of
whoever is carried), and `template` (the monster's model, for the static summon check). `Fight::carry` puts the
states and the link; `Fight::throw` removes them and puts the carried one on the cell. Both are called by `apply_spell`.

**Tests of this loop (fight, in `crates/game-server/src/fight/`):**

- effect 50 puts state 3 on the caster and 8 on the target, takes the target to the caster's cell and sends the three packets
  in R12's order;
- effect 50 with no target on the cell sends nothing;
- effect 50 on a target with state 6 sends nothing and links nobody;
- effect 50 on a target that is a static summon (model 282) sends nothing and links nobody;
- the carried one does not appear in the search for a target by cell nor in a spell's zone (the free-cell check also
  ignores it);
- effect 51 on a free, walkable cell releases the carried one, removes the states and sends the two removal packets and the `GA;51`
  with the cell as a number;
- effect 51 on a cell occupied by a living fighter, or with no walkable cell, sends nothing and does not release;
- effect 51 with no carried one sends nothing;
- effect 951 on a carrier removes state 3 and the link stays (rule 4).

**Pending items of this section:**

1. "Heavy" state (the community says it prevents being carried): the code checks state 6 and not the "heavy" state;
   the note stays. The server follows the code.
2. The points of R12 (traps, caster already linked, caster on its own cell, carried one dead) stay as pending items
   of that section.
3. Displacement effects (push and pull) on a carrier: the reference code releases the carried one. Not ported
   in this loop (it stays for loop CA2 or later).

## 25. Hooks of the carry link: walking, death and teleport (loop CA2)

The link of §24 changes at four moments of the game. All four are in the reference code; the community does not describe
these details, so the rule comes only from the code.

1. **Carrier walks.** The carried one follows the carrier to the new cell, but only if the carrier has state 3 and the
   carried one has state 8 (the game checks both, not only the link). No packet goes out for the carried one; the MP
   spend is normal. This applies to the fighter that walks on its turn and to the monster that walks by the AI.
2. **Carried one walks.** The link is cut when the step is accepted. It is not cut when the path is refused (MP that does not
   reach, invalid cell) nor when the tackle cuts the step. Packets, in this order: the path (`GA<n>;1`), then
   `GA;950;<carregador>;<carregador>,3,0`, then `GA;950;<carregado>;<carregado>,8,0`, and last the MP (`GA;129`). The
   carried one walks as usual, from the carrier's cell.
3. **Carrier dies from damage.** When the damage brings the carrier's life to 0, the carried one loses state 8 and the link,
   and stays on the cell where the carrier fell. Packets: `GA<n>;950;<carregado>;<carregado>,8,0` and then
   `GA<n>;950;<carregador>;<carregador>,3,0`. The game only releases if the carrier still has state 3: a carrier that
   lost the state (951, §24 rule 4) does not release anyone, and the link stays.
4. **Carried one dies.** The game does nothing: no packet and no undoing of the link. Not ported as a rule of its own
   (see §26).
5. **Teleport (effect 4) of the caster.** Refuses without sending anything when the caster carries someone or is carried
   (the link, not the state). Only this comes in this loop: the teleport's turn check does not enter here.

**How it looks on the server.** `Fight::walk` (the fighter) and `Fight::walk_steps` (the monster that walks by the AI) call
`leave_carrier` (the carried one that walks cuts the link and returns the two packets) and `drag_carried` (the carrier takes
the carried one, with the check of the two states). `Fight::free_dead_carriers` runs after each damage of the effect application
(the damage effects 91 to 100, instant or with turns, pass through there), and releases the carried ones of dead
carriers. `Fight::teleport` refuses with the link.

**Tests of this loop (fight, in `crates/game-server/src/fight/`):**

- the carrier that walks takes the carried one to the new cell, with no packet for the carried one;
- the carrier whose carried one lacks state 8 does not take the carried one (the check of the two states);
- the carried one that walks cuts the link: path, then the two 950 with 0 (the carrier first), then the MP; both
  states leave;
- the carried one with a refused path (no MP) keeps the link and nothing goes out;
- the carrier killed by damage releases the carried one on its cell, with the packets of 8 and then of 3, in that order;
- the carrier that lost state 3 releases nobody when it dies (rule 3);
- the carried one that dies releases nothing and the link stays (rule 4, pending item);
- the teleport of the caster that carries or is carried does not leave its place and sends nothing.

**Pending items of this section:**

1. Death of the carried one (rule 4): the reference code does not undo the link. The literal port leaves the carrier linked to a
   dead fighter; a casting of 51 after that puts the dead one back on a cell (the game does the same, per the code).
   It stays as a pending item to check on the real client.
2. Displacement (push and pull) of the carrier: the reference code releases the carried one in these effects, with
   `GA;950` with 0 for both and a `GA;51` of the carrier with the old cell. Not ported in this loop: the carried one
   stays linked and follows the carrier only on the steps. Pending, together with the displacement effects.
3. Swap (effect 8): the server refuses by states 3 and 8 (spec 47 §17); the reference code refuses by the link.
   The two rules only differ after a 951 (the state leaves and the link stays). Pending, outside this area.
4. Searches by cell of the AI in other areas (choice of enemy and of spell target of the monster) can still find the carried one,
   which is on the carrier's cell. Pending item of the AI area.

## 26. Note on the "heavy" state and summary of the carry pending items (loop CA2)

**Note ("heavy" state of the community).** The community says a "heavy" state prevents being carried. In the reference
code, what prevents carrying (effect 50) is state 6 (rooted). No other state is checked for carrying, and the state
table of this server (§2) has no "heavy" state with its own number. We follow the code: state 6 blocks carrying, and the
name "heavy" stays as a note, without a rule.
Effect 51 does not check state 6 of the carried one (the check is turned off in the code).

**Summary of the carry pending items (§24 to §26):**

1. Traps when the carried one falls from effect 51 (spec 43 R12, pending item 1): the server does not yet have traps on movement.
2. Caster that already carries, when casting 50: the game does not check; the literal port swaps the link (spec 43 R12, pend. 2).
3. Caster as the first fighter of its own cell: the server does not link the caster to itself (spec 43 R12, pend. 3).
4. Carried one dead (§25 rule 4 and pending item 1).
5. Displacement of the carrier (§25 pending item 2).
6. Swap of effect 8 by the link (§25 pending item 3).
7. Searches by cell of the AI (§25 pending item 4).
8. Teleport: the turn check of effect 4 stays outside this loop.

**Tests of this loop:** those of §25.

## 27. Push, pull, swap and AI searches with the carried one (loop CA3)

This loop closes three points of the carry link that were pending in §25 and §24.

**Rules.**

1. **Push or pull of a carrier releases the carried one.** When the target that moves has a carried one and the movement
   happens (the target is not rooted and there is a cell in the direction), the carried one falls on the cell the carrier left.
   The carried one loses state 8, the carrier loses state 3, and the link is cut. Packets, in this order: the
   movement (`GA;5`, with the caster as the sender in the pull and the target in the push, as it already is), then `GA;950` of the
   carrier with 0 in state 3, then `GA;950` of the carried one with 0 in state 8, and last `GA;51` of the carrier with the old
   cell (as a number). It is the same sequence as effect 51, with the old cell in place of the fall cell.
2. **Push or pull without movement releases nobody.** When the target stays in place (rooted, cell with no direction, or
   occupied cell), nothing goes out and the link stays.
3. **AI searches by cell ignore the carried one.** In the reference code the carried one leaves the list of fighters of the
   cell; only the carrier stays in it. So every AI search that finds a fighter by cell skips the carried one: the
   search for an enemy around a cell, the occupied-cell check in the choice of cell, and the choice of a free cell
   on the path. As the carried one is always on the carrier's cell, the occupancy check gave the same result
   before; what changes is the fighter found, which is now always the carrier.
4. **Swap (effect 8) by the link.** The game checks two things: the target does not have state 3 nor 8 (as the server
   already checked), and neither of the two, caster and target, is linked to another fighter (carrying or carried). The difference
   from the state-only rule appears after a 951 (§24, rule 4): the carrier's state leaves, the link stays, and the game
   refuses the swap by the link. The same holds for the caster that carries or is carried, which the server
   did not check before.

**What changes on the server.** `Fight::displace_target` (push and pull) releases the carried one after the movement, by the
same path as effect 51 (`Fight::set_down`, which effect 51 now also uses), and then checks the traps of the
fall cell on the carried one (spec 43 R12). `Fight::swap` refuses by the link of the
two fighters, besides the states. The enemy search by cell (`Fight::enemy_fighter_around`) and the other AI cell
searches skip the fighter that is carried.

**Tests of this loop (fight, in `crates/game-server/src/fight/`):**

- the push of a carrier takes the carrier to the new cell and releases the carried one on the old cell, with the movement packets,
  950 of the carrier, 950 of the carried one and 51, in that order; both states and the link leave;
- the pull of a carrier does the same, with the caster as the sender of the movement;
- the rooted carrier is neither pushed nor pulled and does not release the carried one (the link stays);
- the enemy search by cell does not find the carried one (the fighter found is the carrier, or none);
- the swap is refused when the caster carries, when the caster is carried, and when the target was carrying and lost
  the state in a 951 (the link still exists);
- the old tests of the swap with state 3 or 8 and no link keep holding;
- the push of a carrier releases the carried one on a cell with a trap, and the trap fires on it after the `GA;51`
  (the carrier, which has already left the cell, does not take the blow).

**Pending items of this section:**

1. Choice of enemy and of target by distance (`nearest_foe`, the monster's target list): the server chooses by the list
   of fighters, not by the cell, and does not change. It is not clear, from the code, whether the carried one enters this list of
   the game when the target is chosen by distance. It stays pending, to check on the real client.
2. Caster that already carries, when casting 50 (spec 43 R12, pending item 2): the code does not check and the old
   link stays loose. The rule is not clear enough to port; it stays pending.
3. Caster as the first fighter of its own cell (spec 43 R12, pending item 3): the code links the caster to itself.
   It stays pending.
4. Carried one dead (§25, rule 4 and pending item 1): the code does not undo the link; the carrier stays linked to a dead one, and the
   dead one is released on the cell when the carrier dies. It is not clear enough to port; it stays pending.
5. Traps on the fall cell: done (spec 43 R12). The note on the "heavy" state (§26) stays as it is.
6. Carried one as a target of push or pull: this does not happen on the server, because the zone target and the cell target skip the
   carried one. There is no rule to port.
