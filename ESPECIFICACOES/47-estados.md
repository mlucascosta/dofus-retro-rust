# 47 — Fighter states

A state is a mark the game puts on a fighter. The fighter's table maps each state number to its turns. While a
state is present, the game applies its rules; for example, the fighter cannot be moved, or cannot cast certain
spells. This specification covers four things: keeping the states on the fighter, effect 950 (puts a state),
effect 951 (removes a state), and the casting checks that look at the states a spell requires or forbids.

The state numbers are the game's. The names in parentheses are community names, used for reading only; the code
keeps only the number.

**Status.** The rules below were derived from the reference code and from the behaviour the server already has.
They have not been checked against a Dofus Retro client. The points that need a real client are listed in each
section, and in §7 for the basic states.

## 1. State numbers

A community guide (in French) describes the states by their effect: "enraciné" prevents the character from being
moved or pulled by "taclar"; "pesanteur" prevents teleporting and swapping places with the target; "silencieux"
prevents acting, except using MP; "lourd" prevents being carried. These descriptions belong to a later version of
the game, whose names and numbers do not match Retro's states 1 to 11. They do not describe this server's numbers.
The community has no description of state 4 ("peureux") or state 5 ("désorienté") in Retro combat.

The server uses these numbers:

| Number | Name (community) | Use on this server now |
|---|---|---|
| 1 | saoul (drunk) | only stored; no combat rule attached |
| 2 | soul capture | stored; the end of a fight with capture is not ported |
| 3 | porteur (carries) | stored; no rule attached |
| 4 | peureux (fearful) | stored; no rule attached |
| 5 | désorienté | stored; no rule attached |
| 6 | enraciné | stored; the movement rule is in §10 |
| 7 | pesanteur | stored; no rule attached |
| 8 | porté (carried) | stored; no rule attached |
| 9 | motivation 9 | stored; no rule attached |
| 10 | apprivoisement | stored; no rule attached |
| 11 | chevauchant | stored; no rule attached |

The other numbers the game uses in checks (29, 30, 31 to 38, 300) are listed in §7.

## 2. Keeping the state on the fighter

Each fighter has a table `state number → turns`. Rules:

1. A state is present when the table has the number with turns other than 0. Negative turns mean the whole
   fight (like buffs of infinite duration).
2. Putting a state with 0 turns removes the state: the previous entry leaves, and the new one does not enter.
3. A present state leaves only when effect 951 removes it (§6), or when the buff that brought it expires (§5).

## 3. Tests of the state table

The fight tests check that:

- putting a state with turns > 0 stores it with a buff, and the packet goes out with `,1`;
- putting a state with negative turns stores it without a buff, and the state lasts to the end of the fight;
- putting a state with 0 turns stores nothing, and the packet still goes out;
- the buff that ends removes the state and sends the exit packet;
- effect 951 on a target without the state sends no packet; with the state, it removes it and sends the packet;
- effect 951 removes the target's 950 buffs.

## 4. Effect 950 (put state)

The third value of the effect line (`terceiro` of the spell, see spec 46) is the state number. If it is -1, nothing
happens.

For each target of the effect:

1. The state is put with the line's turns (§2). With 0 turns, the table stores nothing.
2. The game sends the state packet to the fight: `GA950;<lançador>;<alvo>,<estado>,1`, in all cases, even with
   0 turns.
3. Only when the line's turns are greater than 0 does the effect also become a 950 buff on the target, with the same
   turns. This buff removes the state when it ends (§5). With negative turns, the state has no buff and lasts the
   whole fight.
4. Spell 139 (altruism) skips targets of a team other than the caster's. The other spells have no filter.

The buff turns follow the same count as the other buffs (spec 43, group 4): the `local_buff_turns` buff code already
excludes effect 950 from the caster's own turn increase.

The branch of 950 for states 31 to 34, and spell 686 (which removes the hidden state), are not ported; see §7.

## 5. End of the 950 buff (expiry)

When a fighter's 950 buff ends (the counter reaches 0 at the end of the fighter's turn), or when the buff's caster
has already died, the game removes the fighter's state and sends `GA950;<lançador>;<lançador>,<estado>,0`.

The packet goes out at the end of the turn, outside an action sequence (the `GA` has no sequence number). The packet
puts the caster's id in both fields (actor and target), and not the id of the fighter who lost the state. The server
keeps this format because it is what the game sends. It is not yet checked against a real client (§7).

## 6. Effect 951 (remove state)

The state number is the third value of the line. For each target:

1. If the target does not have the state, nothing happens (no packet).
2. If it has the state, the state leaves, and the game sends `GA950;<lançador>;<alvo>,<estado>,0`.
3. After the state leaves, the game removes from the target's buffs all the 950 buffs, not only those of the removed
   state. The game does this with a 1-second delay; the server does it at once, because the turn model has no clock.
   The 950 buffs of other states also leave, and those states are left without a buff (they last until a 951). This
   is kept because it is what the game does.

## 7. Not ported and not checked (basic states)

1. Combat rules of the states 3, 6 and 8 beyond the points in §10, §11, §16, §17 and §24 to §27. The game blocks
   movement of the rooted (6), blocks teleport and swap for those who carry or are carried, and handles push and
   pull. The rooted's push and pull are in §10; the rest are not ported.
2. States 4 (fearful), 5 (disoriented), 7 (pesanteur) and 1 (saoul): the server has not confirmed any rule for them
   in the game. They are only stored.
3. The 950 branch for states 31 to 34 (all fighters of a team). It is described below.
4. Spell 686 and hiding: outside this area; see §20.
5. States 29, 30, 35 to 38 and 300: read by specific spell rules (elements, for example). Not ported.
6. State package on a character's entry into a fight in progress: see §12.
7. The format of the expiry packet (§5) and the quirk of §6, step 3, are to be confirmed with a real client.
8. The community description of states 1 to 11 in the Retro version was not found. The server uses only the game's
   numbers.

### Branch 950 for states 31 to 34

The reference code has a branch for states 31, 32, 33 and 34 (the branch of the creature spells, such as Kraken).
It puts the state on all fighters of team 1, whatever the caster's team, and ignores the spell's targets. It also
puts a 950 buff on each fighter with the line's turns, even when the turns are 0. In the common branch, the buff
exists only with turns above 0.

The server does not port this branch, because two points are unclear:

1. Whether team 1 is always the monsters' team, or whether its meaning depends on who casts. The reference reads only
   team 1, so the literal rule would apply to all monsters, even when a character casts. It is not known whether the
   game does this or whether it is a shortcut in the code.
2. A buff with 0 turns: the common 950 branch does not create one. It is not known whether a 0-turn buff in the
   server's buff engine lasts the same as in the game.

## 8. Casting checks by state

Each spell level can have two sets (spec 46, `feiticos-alvos.txt`):

- required states: the caster must have all of them;
- forbidden states: the caster must have none of them.

If the spell has neither set (this is the case for the whole table today), the check refuses nothing.

Order: the state check comes before the AP cost and the other checks. The refusal carries no `Im` message; only the
common action refusal (`GA;0`) goes out, as in the other refusals without a message, and nothing is spent. The check
applies to the character's cast (`cast`) and to the monster's choice (`may_cast_at` and `monster_may_launch`, which
call the same check).

Checked by tests:

- the required and forbidden check refuses the casting, of the character and of the monster, without a message;
- the character's casting that lacks the required state, or that has the forbidden one, is refused without spending AP;
- the monster's choice does not cast a spell with the forbidden state, and casts it with the required one when it has it;
- reading `feiticos-alvos.txt` with twelve fields accepts both sets; with four or ten fields, the sets stay empty.

## 10. Rooted (6) on push and pull

Game rule (effect 5, push, and effect 6, pull): a target that has state 6 with turns other than 0 does not move.
When the target is rooted, the game does not calculate the destination cell and sends no packet. The casting keeps
spending what it already spends (AP and the action), and the other targets of the same area are handled normally.

The server ports this point of state 6. Both effects already existed; the check runs before the direction and cell
calculation, so the rooted fighter neither leaves its place nor sends `GA;5`.

The game's pull also leaves out a fixed-model monster (model 556), besides the rooted fighter. That model is not
ported.

### What the game does with the rooted, which the community describes differently

The community describes the rooted as a state that prevents the character from moving and from being tackled. In the
reference code, the game does something different when walking:

- the game does not block the walk of a rooted fighter. The tackle check (which stops whoever leaves beside an enemy)
  is skipped only when the walking fighter itself is rooted. Whoever is rooted or carried does not tackle the other.
  Tackling is ported (§16), so a rooted fighter walks without a draw, and a rooted neighbor is not drawn;
- the movement rule the community describes does not appear in the reference code. The server follows the code.
  This is to be confirmed with a real client.

Checked by tests (fight, push and pull):

- the push does not move a rooted target and sends no packet;
- the pull does not move a rooted target and sends no packet;
- the push and the pull still move a target that is not rooted.

## 11. Swapping places, teleport and carry states (what the reference code checks)

This section records what the reference code checks. None of these checks is ported yet: the server has no swap of
places (effect 8), and its teleport (effect 4) has no carry link. When the swap is ported, these are the points to
check, in order:

1. Swap (effect 8): the game does not swap if the target has state 3 (carries) or state 8 (is carried). This is a
   state check on the target; the caster's state is not read.
2. Swap: the game also does not swap if the caster or the target is linked by a carry (whoever carries, whoever is
   carried). This link is not a state: effect 50 (carry) sets it. Not ported.
3. Swap by spells 438 (swap with an ally, same team only), 445 (swap with an enemy, other team only) and 449
   (deviation): the game does not swap if the target is rooted (6). In the other effect-8 spells, the rooted state does
   not prevent the swap.
4. Teleport (effect 4): the reference code reads no state for the teleport. It refuses only when the caster is linked
   by a carry (carrying or carried), and when the effect's turn is greater than 1. Because the carry link is not
   ported, the server's teleport does not refuse for carry; see §24 and §25.
5. Pesanteur (7): the reference code defines the constant, but no check reads it. State 7 stays only stored (§1).

## 12. States on entry into a fight in progress

In the reference code, a character who returns to a fight in progress (reconnection) receives, and only that
character, the list of states of each fighter in the fight. The order is by team: first team 1 (monsters), then team 0
(characters), and within each team the order of the list. For each state a fighter has, the packet goes out with
action number 7, the caster equal to the fighter itself, the target equal to the fighter, and the state with `,1`:
`GA7;950;<lutador>;<lutador>,<estado>,1`.

The server has the same packet in the helper `Fight::resent_states`, which returns the messages only to the character
who enters. The helper is not called yet: the server refuses any entry into an already started fight
(`JoinRefusal::Started`), and there is no reconnection. That refusal is the server's rule, not the game's; the
reference code accepts reconnection in an active fight. Hooking the helper to a reconnection, or removing the refusal,
is not ported.

Checked by tests: the helper sends, for each fighter, a `GA7;950` with `,1` per state, in team 1's order and then
team 0's. With no state, it sends nothing.

## 16. Tackling when leaving a cell

Game rule: when the fighter whose turn it is asks for a path, the game looks at the living enemies on the four diagonal
cells of the cell the fighter is on (`b`, `d`, `f`, `h`, in that order). For each of these enemies, in order, the game
draws a number from 0 to 99 and compares it with the tackle chance (`formulas::tackle_chance`, spec 42, with the total
agility of both). If the draw is greater than the chance, the tackle happens and the fighter does not move (below). If
not, the enemy does not tackle, and the game moves on to the next neighbor. When an enemy tackles, the other neighbors
are not drawn.

A tackle sends, in this order, three packets, and does not send `GA;0`:

1. `GA;104;<lutador>;` (the tackle message);
2. `GA;129;<lutador>;<lutador>,-<PM>`, with the fighter's PM (zero if it was negative); then the fighter's PM goes to
   zero;
3. `GA;102;<lutador>;<lutador>,-<perda>`, with the AP loss. The loss is the current AP times the chance, divided by 100
   with the integer division that truncates toward zero, and taken unsigned. The fighter's AP drops by that loss, with no
   floor at zero.

Nothing moves, and no path is validated. The check runs before path validation: a path that does not fit in the PM
still gets the draw. An empty path does not enter the check.

Who is not drawn:

- the walking fighter, if it is rooted (state 6): no check, no draw, no packet;
- a neighbor that is rooted (6) or carried (8): it is not drawn and does not tackle anyone.

A neighbor with state 3 (carrying) is still drawn.

Chances outside 0 to 99: a chance of 99 or more never leads to a tackle, because the draw does not go above 99. A
negative chance always leads to a tackle, because the draw never falls below 0. The AP loss is unsigned, by absolute
value.

Draw: the game draws without a seed. The server takes the number from a seed of the fight, from the action number,
and from a constant used only for tackling. The chances and the order of the neighbors are the game's.

What the community describes differently: the community describes a tackle without a draw, in which whoever flees loses
a fixed fraction of AP and MP, calculated from the flee of whoever flees and the tackle of whoever tackles. The
reference code draws. The server follows the code; the difference is to be confirmed with a real client.

Tackling in the fighter's own walk (`Fight::walk`) is ported. The rule that whoever is rooted or carried does not tackle
applies only to the drawn neighbor. A walking fighter who is carried (8) still tackles, because only the walking
fighter's rooted state is read.

Not ported:

1. Stop midway along the path next to an enemy. The game stops the path on the cell where an enemy stands next to it,
   without a draw. Doubts from the reading: (a) a cut in the middle of a segment returns a negative number of steps, and
   per the code the fighter's MP goes up with it; it is not known whether the game does this; (b) the neighbor check
   refuses the stop when all four neighbors are enemies (the game returns "sem inimigo" in that case). When this is
   ported, the stop is the cut of the path, not the refusal.
2. Tackling of monsters: the monster's walk uses the same check; see §21.
3. The challenges: the game calls the fighter's challenges after a tackle that happens. The server does not have that part
   of the challenges.
4. Traps and the carry link in the swap (§17).
5. Negative AP: with negative agility, the loss can exceed the AP. The server ports it without a floor at zero, as the
   game does; to be confirmed with a real client.
6. The tackle draw and the tackle of a carried walker (above) are to be confirmed with a real client.

Checked by tests (fight, on the walk):

- a fighter standing between enemies, with a chance that always fails, tackles on the first draw, loses AP and MP in the
  `104`, `129` and `102` packets, and does not walk;
- with a chance that never fails, the path walks, and no tackle packet goes out;
- with a seeded draw, the tackle happens exactly when the draw passes the chance;
- the rooted fighter walks without any draw, even with a chance that always fails;
- a rooted or carried enemy is not drawn and does not tackle.

## 17. Swapping places (effect 8)

Game rule: effect 8 swaps the caster's cell with a target's cell. Only the first target in the effect's target list is
considered; the other targets of the same area are not handled. The swap is refused, with no packet, in this order:

1. the target has state 3 (carrying) or state 8 (carried);
2. the spell is 438 and the target is rooted (6), or the target is not on the caster's team;
3. the spell is 445 and the target is rooted (6), or the target is on the caster's team;
4. the spell is 449 and the target is rooted (6).

The other effect-8 spells do not go through checks 2 to 4: team and rooted do not count for them. The caster's state is
not read in any case.

When there is no refusal, the cells swap: the target goes to the caster's cell, and the caster goes to the target's cell.
Two packets go out, in this order, both in the teleport form (`GA;4`), with no action number:

1. `GA;4;<lançador>;<alvo>,<casa antiga do lançador>`;
2. `GA;4;<lançador>;<lançador>,<casa antiga do alvo>`.

If the target is the caster itself, both cells are the same: the two packets go out, and nothing changes place.

Not ported:

- the traps the swap triggers: the server has no traps (what the game does with them is to be defined);
- the carry link between the caster and the target. The game also refuses the swap when one of them is linked by a carry;
  effect 50 sets the link (§11 item 2, §24). The server applies that refusal in §27.

Checked by tests (fight):

- swap by 438 only with an ally, and by 445 only with an enemy;
- spells 438, 445 and 449 refuse a rooted target;
- a target with state 3 or 8 is refused for any spell;
- the two packets go out in the order of this section, and the cells swap;
- through the cast path (`Fight::cast`, with a spell table entry with effect 8 and an area that catches two enemies):
  the first enemy in the fight's order swaps with the caster, the second does not move, and no packet for the second
  target goes out.

## 18. Open items of tackling and swapping

1. Tackle draw: the game code draws the loss; community descriptions give a fixed loss without a draw. The port follows
   the code. Not checked against a real client.
2. Stop midway along the path next to an enemy: the game stops the path on the cell where an enemy stands next to it,
   without a draw. Not ported. Open points of the reading: (a) a cut in the middle of a segment gives a negative number of
   steps, and by the code the fighter's MP go up with it; whether the game really does this is unknown; (b) the neighbour
   check refuses the stop when all four neighbours are enemies (the game answers "no enemy" in that case). When it is
   ported, the stop is the cut of the path, not the refusal.
3. Tackling of monsters: the reference code uses the same check when a monster walks. Not ported here: monster movement
   follows another path on the server (spec 44).
4. A carried fighter (state 8) that walks: the code does not spare it from tackling, although §11 says the opposite. The
   port follows the code. Not checked against a real client.
5. Challenges: the game calls the fighter's challenges after a tackle. Not ported; the server does not have that part of
   the challenges.
6. Traps and the carry link in the swap (§17): not ported.
7. Negative AP: with negative agility the loss can exceed the AP. Ported without a floor at zero, as the game does;
   whether the client shows negative AP is not checked.

## 20. Invisibility is not a state

Invisibility (effect 150) does not go into the state table. It is a buff with turns, like the others: effect 951 does
not remove it, and effect 950 does not put it. Whoever is hidden is whoever has buff 150 (spec 43 R11). State 6 and the
carry states (3 and 8) do not change because of it.

**Tests of this section (in `crates/game-server/src/fight/`):**

- effect 150 with turns puts the buff on the target, and the packet goes out with `turnos-1`; the fighter becomes hidden;
- effect 150 on an already hidden target sends no packet and does not put a second buff;
- effect 150 on a held target sends no packet and does not put the buff; whoever carries still receives the spell on
  themselves;
- effect 150 with 0 turns puts nothing;
- spells 525, 546, 547 and 548 put the buff on the caster for 3 turns, with no target, with a `,2` packet;
- the hidden one who casts a common spell receives `Gf` with its cell and stays hidden;
- the melee blow (spell 0) of the hidden one reveals it: `GA;150` packet with the fighter itself, and `GIC`;
- the instant damage (91 to 100) of the hidden one reveals it before the damage; spell 66 does not reveal;
- damage with turns above 0 does not reveal;
- the undo (132) on a hidden target reveals it;
- the end of the buff removes the hidden one, with `GA;150` from the buff's caster, and `GIC`;
- the state list (`GTM`) sends cell `-1` for the hidden one;
- the hidden monster that walks sends no path (the MP goes out).

**Not ported in this section:** effect 202, spell 686, the spectator, the path for other players, and the real client.
These are the pending items of spec 43 R11.

## 21. Tackling of the walking monster

Game rule: the monster's movement goes through the same tackle check as the character's movement (§16). There is no
special path for the monster. When its path leaves a cell with living enemies on the diagonals, the game draws in the
same order (`b`, `d`, `f`, `h`), with the same chance from `formulas::tackle_chance`, and with the same rules for who is
not drawn (the rooted fighter, the rooted or carried neighbor).

When there is a tackle, what goes out is the same as in §16: `GA;104`, `GA;129` (the monster's MP goes to zero), and
`GA;102` (the AP loss from the chance). No `GA;0` and no movement packet go out. The monster does not walk.

For the AI, the cut movement counts as a refused movement: the routine that asked for the path receives "não andou".
Therefore:

- the monster's MP stays at zero, and its movement routines check the MP before building the path (as the game does).
  So, in the same turn, a new attempt to walk does not draw again and sends no packet;
- the AI moves on to the next option of its turn (the step counts; the phase does not change because of the cut), as it
  already did with a refused movement;
- a movement that is not cut proceeds as before. An empty path does not enter the check.

The order is that of §16: tackling comes before path validation, and the MP is checked only after it. The approach and
walk-around-the-target routines check the MP before building the path. That check stays before the draw, as in the
reference code.

Draw: the seed is the fight's, the action number, and the constant used only for tackling, as in §16. Each check also
uses a fight check counter, so that two checks on the same action number (a monster that walks twice in the same turn)
do not repeat the same draw. The first check of the fight uses the same calculation as §16. The counter is only for
tackling; it does not take an action number.

What the community describes differently: a later community devblog says that tackling became deterministic (the loss is
a fraction calculated in advance), and that monsters are affected by the new rule as well. That text has no draw. The
server follows the reference code, which draws. The difference is to be confirmed with a real client.

Not ported, and to be confirmed:

- the invisible fighter: the community says the invisible one does not tackle; the reference code has no such exception
  in the movement check. Effect 150 is in §20.
- the draw for monsters is the same as for characters: the reference code draws; the community's deterministic rule is
  not used; to be confirmed with a real client;
- the monster's tackle packets go out without an action number, as in §16. The reference packet carries the movement's
  action number, which is zero for the AI and a counter for the character. To be confirmed with a real client;
- the stop on the monster's path next to an enemy, and the traps that cut it: not ported (as §16, item 1);
- the challenges after a tackle that happens: not ported (as §16, item 3);
- a monster that walks carried (8) is drawn like a character (§16).

## 24. Carry states and the carrying link

Carrying (effect 50) puts two states, and the game also keeps a link between the two fighters. The carrier's state is 3,
and the carried one's state is 8. The numbers are those of the table in §1. The link is not a state: it connects one
fighter to the other. Effect 51 and the hooks for walking, death and teleport use it (§25).

**Rules.**

1. Both states are put with 1 turn (the table stores only the presence). They are not buffs: they do not go into the
   950 buff list, and they do not expire on their own. They leave through effect 51, through the hooks of §25, through a
   push or pull of the carrier (§27), or through effect 951.
2. The link connects a carrier to a carried one. A carried fighter has no carrier link, and a carrier has no carried link
   while it is not carrying.
3. The carried one stays on the carrier's cell, but it does not enter the list of fighters per cell. It is not a spell
   target by cell, it does not count in a spell's zone, and it does not count in the free-cell check. When it leaves the
   carry, it counts again.
4. Effect 951 removes the state (3 or 8) and does not touch the link, as in the reference code. So the state and the
   link can end up different after a 951. The server follows the same rule.
5. Effects 50 and 51 follow spec 43 R12: who puts it, each one's packet, and the target's checks.

**What the carried one does in the state list.** States 3 and 8 go in the state list (`GTM`) like the other states; the
table check of §2 applies. There is no extra buff.

**How it looks on the server.** `Fighter` has `carrying` (the one carried by whoever carries) and `carried_by` (the
carrier of whoever is carried), and `template` (the monster's model, for the static summon check). `Fight::carry` puts
the states and the link. `Fight::throw` removes them and puts the carried one on the cell. Both are called by
`apply_spell`.

**Tests (fight, in `crates/game-server/src/fight/`):**

- effect 50 puts state 3 on the caster and state 8 on the target, takes the target to the caster's cell, and sends the
  three packets in the order of R12;
- effect 50 with no target on the cell sends nothing;
- effect 50 on a target with state 6 sends nothing and links nobody;
- effect 50 on a target that is a static summon (model 282) sends nothing and links nobody;
- the carried one does not appear in the search for a target by cell, nor in a spell's zone; the free-cell check also
  ignores it;
- effect 51 on a free, walkable cell releases the carried one, removes the states, and sends the two removal packets and
  the `GA;51` with the cell as a number;
- effect 51 on a cell occupied by a living fighter, or with no walkable cell, sends nothing and does not release;
- effect 51 with no carried one sends nothing;
- effect 951 on a carrier removes state 3, and the link stays (rule 4).

**Not ported in this section:**

1. The "heavy" state (the community says it prevents being carried). The code checks state 6 and not a "heavy" state. The
   server follows the code; see §26.
2. The points of R12 (traps, a caster already linked, a caster on its own cell, a carried one that is dead) are listed in
   §26 and §27.
3. Displacement effects (push and pull) on a carrier are in §27.

## 25. Hooks of the carry link: walking, death and teleport

The link of §24 changes at four moments of the game. All four are in the reference code. The community does not describe
these details, so the rule comes only from the code.

1. **Carrier walks.** The carried one follows the carrier to the new cell, but only if the carrier has state 3 and the
   carried one has state 8 (the game checks both, not only the link). No packet goes out for the carried one; the MP
   spend is normal. This applies both to the fighter that walks on its turn and to the monster that walks by the AI.
2. **Carried one walks.** The link is cut when the step is accepted. It is not cut when the path is refused (MP that does
   not reach, invalid cell), nor when the tackle cuts the step. Packets, in this order: the path (`GA<n>;1`), then
   `GA;950;<carregador>;<carregador>,3,0`, then `GA;950;<carregado>;<carregado>,8,0`, and last the MP (`GA;129`). The
   carried one walks as usual, from the carrier's cell.
3. **Carrier dies from damage.** When the damage brings the carrier's life to 0, the carried one loses state 8 and the
   link, and stays on the cell where the carrier fell. Packets: `GA<n>;950;<carregado>;<carregado>,8,0`, and then
   `GA<n>;950;<carregador>;<carregador>,3,0`. The game releases only if the carrier still has state 3. A carrier that has
   lost the state (951, §24 rule 4) releases nobody, and the link stays.
4. **Carried one dies.** The game does nothing: no packet and no undoing of the link. Not ported as a rule of its own
   (see §26).
5. **Teleport (effect 4) of the caster.** Refuses without sending anything when the caster carries someone or is carried
   (the link, not the state). Only this check is in this section; the teleport's turn check is outside it.

**How it looks on the server.** `Fight::walk` (the fighter) and `Fight::walk_steps` (the monster that walks by the AI)
call `leave_carrier` (the carried one that walks cuts the link and returns the two packets) and `drag_carried` (the
carrier takes the carried one, with the check of the two states). `Fight::free_dead_carriers` runs after each damage of
the effect application (the damage effects 91 to 100, instant or with turns, pass through there), and releases the
carried ones of dead carriers. `Fight::teleport` refuses with the link.

**Tests (fight, in `crates/game-server/src/fight/`):**

- the carrier that walks takes the carried one to the new cell, with no packet for the carried one;
- the carrier whose carried one lacks state 8 does not take the carried one (the check of the two states);
- the carried one that walks cuts the link: the path, then the two 950 packets with 0 (the carrier first), then the MP;
  both states leave;
- the carried one with a refused path (no MP) keeps the link, and nothing goes out;
- the carrier killed by damage releases the carried one on its cell, with the packets of 8 and then of 3, in that order;
- the carrier that lost state 3 releases nobody when it dies (rule 3);
- the carried one that dies releases nothing, and the link stays (rule 4, not ported);
- the teleport of a caster that carries or is carried does not leave its place and sends nothing.

**Not ported:** the death of the carried one (rule 4). The reference code does not undo the link. A literal port would
leave the carrier linked to a dead fighter, and a casting of 51 after that would put the dead one back on a cell (the
game does the same, per the code). This is to be checked on the real client; see also §27, item 4.

## 26. Note on the "heavy" state and the carry points not ported

**Note ("heavy" state of the community).** The community says a "heavy" state prevents being carried. In the reference
code, what prevents carrying (effect 50) is state 6 (rooted). No other state is checked for carrying, and the state
table of this server (§1) has no "heavy" state with its own number. The server follows the code: state 6 blocks carrying,
and the name "heavy" stays as a note, without a rule. Effect 51 does not check state 6 of the carried one (the check is
turned off in the code).

**Carry points not ported (§24 to §27):**

1. A caster that already carries, when casting 50: the game does not check. The old link stays loose. The rule is not
   clear enough to port.
2. A caster as the first fighter of its own cell: the reference code links the caster to itself (spec 43 R12). The
   server does not link the caster to itself.
3. A carried one that is dead: §25, rule 4, and §27, item 4.
4. Teleport: the turn check of effect 4 is outside this part.
5. The traps of the swap (effect 8): §17.

**Tests:** those of §25.

## 27. Push, pull, swap and AI searches with the carried one

This section defines four rules of the carry link: a push or pull of a carrier releases the carried one; a push or pull
without movement releases nobody; AI searches by cell ignore the carried one; and the swap is refused by the link.

**Rules.**

1. **Push or pull of a carrier releases the carried one.** When the target that moves has a carried one, and the
   movement happens (the target is not rooted and there is a cell in the direction), the carried one falls on the cell
   the carrier left. The carried one loses state 8, the carrier loses state 3, and the link is cut. Packets, in this
   order: the movement (`GA;5`, with the caster as the sender in the pull and the target as the sender in the push);
   then `GA;950` of the carrier with 0 in state 3; then `GA;950` of the carried one with 0 in state 8; and last `GA;51` of
   the carrier with the old cell (as a number). It is the same sequence as effect 51, with the old cell in place of the
   fall cell.
2. **Push or pull without movement releases nobody.** When the target stays in place (rooted, a cell with no direction,
   or an occupied cell), nothing goes out, and the link stays.
3. **AI searches by cell ignore the carried one.** In the reference code the carried one leaves the list of fighters of
   the cell; only the carrier stays in it. So every AI search that finds a fighter by cell skips the carried one: the
   search for an enemy around a cell, the occupied-cell check in the choice of cell, and the choice of a free cell on the
   path. The carried one is always on the carrier's cell, so the occupancy check gives the same result as before. What
   changes is the fighter found, which is now always the carrier.
4. **Swap (effect 8) by the link.** The game checks two things: the target does not have state 3 or 8 (the server already
   checks this), and neither the caster nor the target is linked to another fighter (carrying or carried). The difference
   from the state-only rule appears after a 951 (§24, rule 4): the carrier's state leaves, the link stays, and the game
   refuses the swap by the link. The same holds for a caster that carries or is carried.

**How it looks on the server.** `Fight::displace_target` (push and pull) releases the carried one after the movement,
by the same path as effect 51 (`Fight::set_down`, which effect 51 also uses), and then checks the traps of the fall
cell on the carried one (spec 43 R12). `Fight::swap` refuses by the link of the two fighters, besides the states. The
enemy search by cell (`Fight::enemy_fighter_around`) and the other AI cell searches skip the fighter that is carried.

**Tests (fight, in `crates/game-server/src/fight/`):**

- the push of a carrier takes the carrier to the new cell and releases the carried one on the old cell, with the
  movement packets, the 950 of the carrier, the 950 of the carried one, and the 51, in that order; both states and the
  link leave;
- the pull of a carrier does the same, with the caster as the sender of the movement;
- the rooted carrier is neither pushed nor pulled, and does not release the carried one (the link stays);
- the enemy search by cell does not find the carried one (the fighter found is the carrier, or none);
- the swap is refused when the caster carries, when the caster is carried, and when the target was carrying and lost the
  state in a 951 (the link still exists);
- the swap with state 3 or 8 and no link is refused, as before;
- the push of a carrier releases the carried one on a cell with a trap, and the trap fires on it after the `GA;51` (the
  carrier, which has already left the cell, does not take the blow).

**Not ported:**

1. Choice of enemy and of target by distance (`nearest_foe`, the monster's target list). The server chooses by the list of
   fighters, not by the cell, and this does not change. It is not clear from the code whether the carried one enters
   this list of the game when the target is chosen by distance. To be checked on the real client.
2. A caster that already carries, when casting 50 (§26, item 1).
3. A caster as the first fighter of its own cell (§26, item 2).
4. A carried one that is dead (§25, rule 4): the code does not undo the link. The carrier stays linked to a dead one, and
   the dead one is released on the cell when the carrier dies. It is not clear enough to port.
5. A carried one as the target of a push or pull does not happen on the server, because the zone target and the cell
   target skip the carried one. There is no rule to port.
