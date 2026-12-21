//! Movement in a fight: walk, tackle, push and pull, swap, teleport and carry.

use super::*;

/// The draw of the damage of a blocked push (one per push, see `push_blocked`).
const PUSH_DRAW: u64 = 0x0105_0000;
/// The draw of the damage of a blocked push above 200 (189 to 211).
const PUSH_SPREAD: u64 = 0x0105_1000;

/// (spec 44 §76): the two cells are neighbours on one of the four diagonal directions `b`, `d`,
/// `f` and `h`, the only ones a fight walks on.
pub(super) fn is_next_to(grid: &Grid, a: i32, b: i32) -> bool {
    [1u8, 3, 5, 7].into_iter().any(|d| grid.neighbor(a, d, false) == b)
}

/// (spec 44 §77): the steps from `a` to `b` along one of the four diagonals `b`,
/// `d`, `f` and `h`; 0 when `b` is on none of them (the game's walk finds no direction and counts nothing).
pub(super) fn diagonal_steps(grid: &Grid, a: i32, b: i32) -> i32 {
    for d in [1u8, 3, 5, 7] {
        let mut c = a;
        for k in 1..=64 {
            c = grid.neighbor(c, d, false);
            if c < 0 {
                break;
            }
            if c == b {
                return k;
            }
        }
    }
    0
}

impl Fight {
    /// `GA001<path>` of the character in its turn: the path must be walked in the fight directions, reach no cell with
    /// another fighter, and cost no more MP than the character has. Answered with the walk (`GA<n>;1`) and the MP spent
    /// (`GA;129`); the end of the walk is confirmed by the client (`GKK`). Refused with `GA;0` otherwise. A walk that
    /// leaves the cell next to foes first meets their tackle (spec 47 §16), which can cut it without `GA;0`.
    pub fn walk(&mut self, hero: i64, grid: &Grid, path: &MovePath) -> Vec<ServerMessage> {
        if !self.is_my_turn(hero) || path.0.is_empty() {
            return refused();
        }
        let from = self.cell_of(hero);
        if let Some(cut) = self.tackle_on_leaving(hero, grid, from) {
            return cut;
        }
        // a walk ends at a stretch start inside a trap zone, or on the first middle cell of a stretch that is (spec 43 R14, R16)
        let path = self.trap_limited(grid, from, path);
        let Some(cells) = expand(grid, from, &path, true) else { return refused() };
        let Some(&last) = cells.last() else { return refused() };
        let mp = self.fighters.iter().find(|f| f.id == hero).map_or(0, |f| f.mp);
        let spent = cells.len() as i64;
        let occupied = self.occupied(hero, hero);
        if spent > mp || last == from || cells.iter().any(|c| occupied.contains(c) || !grid.walkable(*c, true)) {
            return refused();
        }
        let me = hero;
        let breaks = self.leave_carrier(me);
        if let Some(f) = self.fighter_mut(me) {
            f.cell = last;
            f.mp -= spent;
        }
        self.drag_carried(me, last);
        let action = self.next_action();
        let notice = MovePath::read(&format!("a{}{path}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        let mut out = vec![ServerMessage::Movement { action, actor: me, path: notice }];
        out.extend(breaks);
        out.push(game(None, FightAction::Mp { target: me, delta: -spent }));
        out.extend(self.after_move(grid, me));
        out
    }

    /// Whether `cell` is within the size of a trap of either team (spec 43 R14, R16).
    fn in_trap_zone(&self, grid: &Grid, cell: i32) -> bool {
        self.traps.iter().any(|t| grid.distance(t.cell, cell) <= t.size as i32)
    }

    /// The path a walk keeps (spec 43 R14, R16). It ends at the start of a stretch (not the first) that is already in a
    /// trap zone, and on the first cell in the middle of a straight stretch that is in a trap zone. The announced path
    /// ends on that cell. MP spent is the cells walked. The game's negative movement cost is not used. The stop beside
    /// an enemy is not part of this cut.
    pub(super) fn trap_limited(&self, grid: &Grid, from: i32, path: &MovePath) -> MovePath {
        let mut kept = Vec::new();
        let mut at = from;
        for (i, step) in path.0.iter().enumerate() {
            if i > 0 && self.in_trap_zone(grid, at) {
                break;
            }
            let target = i32::from(step.cell.0);
            let mut current = at;
            let mut stop = None;
            for _ in 0..64 {
                if current == target {
                    break;
                }
                let next = grid.neighbor(current, step.direction.number(), true);
                if next < 0 {
                    break;
                }
                // the end of the stretch is still walked onto; a later stretch start is cut above
                if next != target && self.in_trap_zone(grid, next) {
                    stop = Some(next);
                    break;
                }
                current = next;
            }
            if let Some(cell) = stop {
                let mut shortened = *step;
                shortened.cell = CellId(cell as u16);
                kept.push(shortened);
                break;
            }
            kept.push(*step);
            at = target;
        }
        MovePath(kept)
    }

    /// The tackle of a walk that leaves `from` (spec 47 §16). The walker is drawn against each living foe on the diagonal
    /// cells of `from`, in the order `b`, `d`, `f`, `h`; a rooted walker is not checked, and a rooted or carried foe is
    /// skipped (no draw). A draw from 0 to 99 above the chance ([`formulas::tackle_chance`]) cuts the walk, and that is
    /// the answer: the messages of [`Fight::tackled`]. None when no foe tackles.
    pub(super) fn tackle_on_leaving(&mut self, hero: i64, grid: &Grid, from: i32) -> Option<Vec<ServerMessage>> {
        if self.fighter_has_state(hero, ROOTED_STATE) {
            return None;
        }
        let team = self.fighters.iter().find(|f| f.id == hero)?.team;
        let foes = self.enemy_fighter_around(grid, from, team, false).unwrap_or_default();
        let agility = self.total_stats(hero).effect(crate::items::effect::AGILITY);
        for foe in foes {
            if self.fighter_has_state(foe, ROOTED_STATE) || self.fighter_has_state(foe, CARRIED_STATE) {
                continue;
            }
            let foe_agility = self.total_stats(foe).effect(crate::items::effect::AGILITY);
            let chance = formulas::tackle_chance(agility, foe_agility);
            let draw = (roll(self.next_tackle_seed(), 0) % 100) as i64;
            if draw > chance {
                return Some(self.tackled(hero, chance));
            }
        }
        None
    }

    /// The seed of the next tackle draw: the fight's seed, the action number and the tackle draw count (spec 47 §21). The
    /// count goes up on every call, so a second draw on the same action number is another draw.
    pub(super) fn next_tackle_seed(&mut self) -> u64 {
        let seed = self.seed ^ TACKLE_SALT ^ u64::from(self.actions) ^ (u64::from(self.tackle_draws) << 32);
        self.tackle_draws += 1;
        seed
    }

    /// The cut of a walk by a tackle that works (spec 47 §16), as the game sends it: `GA;104` (the tackle), then the MP of
    /// the walker goes to 0 with `GA;129` (the MP it had, none below 0), then its AP loses the chance's share of the AP it
    /// has, `AP × chance / 100` with the division that cuts towards zero, taken without sign, with `GA;102`. The AP is not
    /// floored at 0, as the game does.
    pub(super) fn tackled(&mut self, hero: i64, chance: i64) -> Vec<ServerMessage> {
        let Some(f) = self.fighter_mut(hero) else { return Vec::new() };
        let mp_lost = f.mp.max(0);
        let ap_lost = (f.ap * chance / 100).abs();
        f.mp = 0;
        f.ap -= ap_lost;
        let packet = |kind: i32, text: String| ServerMessage::GameAction {
            action: None,
            kind,
            fields: vec![hero.to_string(), text],
        };
        vec![
            ServerMessage::GameAction { action: None, kind: 104, fields: vec![hero.to_string(), String::new()] },
            packet(129, format!("{hero},-{mp_lost}")),
            packet(102, format!("{hero},-{ap_lost}")),
        ]
    }

    /// The swap of cells of effect 8 (spec 47 §17): `caster` and `target` trade cells. Refused, with nothing sent, for a
    /// target that has the carrier (3) or carried (8) state, and for a caster or a target that is linked to another
    /// fighter by a carry (spec 47 §27); for the rooted target (6) with 438, 445 and 449; for the other team
    /// with 438, and for the same team with 445. Otherwise two `GA;4` packets go out: the target first, to the caster's
    /// old cell, then the caster, to the target's old cell.
    pub(super) fn swap(&mut self, caster: i64, target: i64, spell: u32) -> Vec<ServerMessage> {
        let (Some(c), Some(t)) =
            (self.fighters.iter().find(|f| f.id == caster), self.fighters.iter().find(|f| f.id == target))
        else {
            return Vec::new();
        };
        let rooted = t.states.contains_key(&ROOTED_STATE);
        // the game refuses by the link of either fighter (spec 47 §27, rule 4), and by the two states of the target
        let linked = |f: &Fighter| f.carrying.is_some() || f.carried_by.is_some();
        let refused = t.states.contains_key(&CARRIER_STATE)
            || t.states.contains_key(&CARRIED_STATE)
            || linked(c)
            || linked(t)
            || match spell {
                SWAP_WITH_ALLY => rooted || t.team != c.team,
                SWAP_WITH_FOE => rooted || t.team == c.team,
                SWAP_DETOUR => rooted,
                _ => false,
            };
        if refused {
            return Vec::new();
        }
        let (old_caster, old_target) = (c.cell, t.cell);
        for f in self.fighters.iter_mut() {
            if f.id == caster {
                f.cell = old_target;
            } else if f.id == target {
                f.cell = old_caster;
            }
        }
        vec![
            game(None, FightAction::Displace { kind: 4, actor: caster, target, cell: CellId(old_caster as u16) }),
            game(
                None,
                FightAction::Displace { kind: 4, actor: caster, target: caster, cell: CellId(old_target as u16) },
            ),
        ]
    }

    /// The carried fighter of `carrier` follows it to `cell` (spec 47 §25, rule 1). It moves only when the carrier has the
    /// carrier state and the carried one the carried state, as the game checks both. Nothing is sent for it.
    pub(super) fn drag_carried(&mut self, carrier: i64, cell: i32) {
        let Some(carried) = self.fighters.iter().find(|f| f.id == carrier).and_then(|f| f.carrying) else { return };
        if self.fighter_has_state(carrier, CARRIER_STATE) && self.fighter_has_state(carried, CARRIED_STATE) {
            if let Some(f) = self.fighter_mut(carried) {
                f.cell = cell;
            }
        }
    }

    /// The link of a carried fighter that walks is cut (spec 47 §25, rule 2), when its walk is accepted: both states go
    /// off, the carrier's packet first. Empty for a fighter that is not carried. No cell changes here.
    pub(super) fn leave_carrier(&mut self, walker: i64) -> Vec<ServerMessage> {
        let Some(carrier) = self.fighters.iter().find(|f| f.id == walker).and_then(|f| f.carried_by) else {
            return Vec::new();
        };
        self.unlink(carrier, walker);
        vec![
            game(None, FightAction::State { caster: carrier, target: carrier, state: CARRIER_STATE, on: false }),
            game(None, FightAction::State { caster: walker, target: walker, state: CARRIED_STATE, on: false }),
        ]
    }

    /// The carried fighters of the carriers that died by damage are freed (spec 47 §25, rule 3): each loses the carried
    /// state and the link, and stays on the cell where its carrier fell. A carrier without the carrier state frees nobody
    /// (the game checks the state). A carried fighter that dies frees nothing (rule 4).
    pub(super) fn free_dead_carriers(&mut self, n: u32) -> Vec<ServerMessage> {
        let dead: Vec<(i64, i64)> = self
            .fighters
            .iter()
            .filter(|f| f.life <= 0)
            .filter_map(|f| f.carrying.map(|carried| (f.id, carried)))
            .collect();
        let mut out = Vec::new();
        for (carrier, carried) in dead {
            if !self.fighter_has_state(carrier, CARRIER_STATE) {
                continue;
            }
            self.unlink(carrier, carried);
            out.push(game(
                Some(n),
                FightAction::State { caster: carried, target: carried, state: CARRIED_STATE, on: false },
            ));
            out.push(game(
                Some(n),
                FightAction::State { caster: carrier, target: carrier, state: CARRIER_STATE, on: false },
            ));
        }
        // a fighter that died takes its traps and glyphs off (spec 43 R14)
        out.extend(self.drop_zones_of_dead());
        out
    }

    /// Carrying (effect 50, spec 43 R12): `target` goes to the cell of `caster`, `caster` gets the carrier state (3) and
    /// `target` the carried state (8), and the two are linked (spec 47 §24). Nothing is sent, and nothing moves, for a
    /// target with the rooted state (6) or a static summon, or for a target that is the caster itself.
    pub(super) fn carry(&mut self, caster: i64, target: i64, n: u32) -> Vec<ServerMessage> {
        if target == caster {
            return Vec::new();
        }
        let Some(t) = self.fighters.iter().find(|f| f.id == target) else { return Vec::new() };
        if t.states.contains_key(&ROOTED_STATE) || t.template.is_some_and(|m| STATIC_SUMMONS.contains(&m)) {
            return Vec::new();
        }
        let Some(cell) = self.fighters.iter().find(|f| f.id == caster).map(|f| f.cell) else { return Vec::new() };
        if let Some(t) = self.fighter_mut(target) {
            t.cell = cell;
            t.carried_by = Some(caster);
            t.states.insert(CARRIED_STATE, 1);
        }
        if let Some(c) = self.fighter_mut(caster) {
            c.carrying = Some(target);
            c.states.insert(CARRIER_STATE, 1);
        }
        vec![
            game(Some(n), FightAction::State { caster, target: caster, state: CARRIER_STATE, on: true }),
            game(Some(n), FightAction::State { caster: target, target, state: CARRIED_STATE, on: true }),
            ServerMessage::GameAction {
                action: Some(n),
                kind: 50,
                fields: vec![caster.to_string(), target.to_string()],
            },
        ]
    }

    /// Throwing (effect 51, spec 43 R12): the fighter `caster` carries goes to `cell`, when `cell` is walkable in the
    /// fight and no living fighter that is not carried stands on it. Both states go off and the link is cut (spec 47
    /// §24). Nothing is sent when the cell is taken or when nobody is carried.
    pub(super) fn throw(&mut self, grid: &Grid, caster: i64, cell: i32, n: u32) -> Vec<ServerMessage> {
        let free = grid.walkable(cell, true)
            && !self.fighters.iter().any(|f| f.life > 0 && f.cell == cell && f.carried_by.is_none());
        if !free {
            return Vec::new();
        }
        self.set_down(caster, cell, n)
    }

    /// Puts the fighter `carrier` carries down on `cell` and cuts the link (spec 47 §24, §27): both states go off, the
    /// carrier's packet first, then the throw (`GA;51`) with the carrier as sender. Empty when nobody is carried.
    pub(super) fn set_down(&mut self, carrier: i64, cell: i32, n: u32) -> Vec<ServerMessage> {
        let Some(carried) = self.fighters.iter().find(|f| f.id == carrier).and_then(|f| f.carrying) else {
            return Vec::new();
        };
        if let Some(f) = self.fighter_mut(carried) {
            f.cell = cell;
        }
        self.unlink(carrier, carried);
        vec![
            game(Some(n), FightAction::State { caster: carrier, target: carrier, state: CARRIER_STATE, on: false }),
            game(Some(n), FightAction::State { caster: carried, target: carried, state: CARRIED_STATE, on: false }),
            ServerMessage::GameAction {
                action: Some(n),
                kind: 51,
                fields: vec![carrier.to_string(), cell.to_string()],
            },
        ]
    }

    /// Cuts the link of `carrier` and `carried` and takes their two states off (spec 47 §24). Nothing is sent here; the
    /// caller writes the packets, in the order of its case, and no cell changes.
    pub(super) fn unlink(&mut self, carrier: i64, carried: i64) {
        if let Some(f) = self.fighter_mut(carried) {
            f.states.remove(&CARRIED_STATE);
            f.carried_by = None;
        }
        if let Some(f) = self.fighter_mut(carrier) {
            f.states.remove(&CARRIER_STATE);
            f.carrying = None;
        }
    }

    /// Teleport (4) of the caster to `cell`, when the cell is walkable in the fight and no living fighter holds it (the
    /// game does nothing else when it is not: the AP is still spent). Sends `GA;4`.
    pub(super) fn teleport(&mut self, grid: &Grid, caster: i64, cell: i32, n: u32) -> Vec<ServerMessage> {
        // a carrier or a carried fighter does not teleport (spec 47 §25, rule 5)
        if self.fighters.iter().any(|f| f.id == caster && (f.carrying.is_some() || f.carried_by.is_some())) {
            return Vec::new();
        }
        let free = grid.walkable(cell, true) && !self.fighters.iter().any(|f| f.life > 0 && f.cell == cell);
        if !free {
            return Vec::new();
        }
        if let Some(f) = self.fighter_mut(caster) {
            f.cell = cell;
        }
        vec![game(Some(n), FightAction::Displace { kind: 4, actor: caster, target: caster, cell: CellId(cell as u16) })]
    }

    /// Moves fighter `id` onto `cell` with no walkable or occupancy check (effects 780 and 784).
    pub(super) fn put_on(&mut self, id: i64, cell: i32) {
        if let Some(f) = self.fighter_mut(id) {
            f.cell = cell;
        }
    }

    /// The cell a fighter reaches from `start` by sliding up to `steps` cells along `dir` (the cell, and the cells the
    /// slide could not walk, see below): it stops before a cell that is not walkable in the fight or that a living fighter
    /// holds (as the game does, and a cell in the zone of a trap ends it, spec 43 R16). The second value is the cells the
    /// obstacle stopped (`steps` minus the cells walked: the blocked cells of a push, `PathFinding.newCaseAfterPush`); a
    /// trap zone that ends the slide blocks nothing.
    pub(super) fn slide_blocked(&self, grid: &Grid, start: i32, dir: u8, steps: i64) -> (i32, i64) {
        let mut at = start;
        for walked in 0..steps.max(0) {
            let next = grid.neighbor(at, dir, true);
            if next < 0 || !grid.walkable(next, true) || self.fighters.iter().any(|f| f.life > 0 && f.cell == next) {
                return (at, steps - walked);
            }
            at = next;
            // a cell in the zone of a trap ends the slide (spec 43 R16)
            let zone: Vec<&Trap> = self.traps.iter().filter(|t| grid.distance(t.cell, next) <= t.size as i32).collect();
            if !zone.is_empty() {
                if zone.iter().any(|t| !Self::on_a_fight_line(grid, t.cell, next)) {
                    let extra = grid.neighbor(next, dir, true);
                    if extra >= 0
                        && grid.walkable(extra, true)
                        && !self.fighters.iter().any(|f| f.life > 0 && f.cell == extra)
                    {
                        at = extra;
                    }
                }
                return (at, 0);
            }
        }
        (at, 0)
    }

    /// Whether `b` is `a` itself or lies up to 15 cells from it on one of the four fight directions.
    fn on_a_fight_line(grid: &Grid, a: i32, b: i32) -> bool {
        a == b
            || [1u8, 3, 5, 7].into_iter().any(|d| {
                let mut c = a;
                (0..15).any(|_| {
                    c = if c < 0 { -1 } else { grid.neighbor(c, d, true) };
                    c == b
                })
            })
    }

    /// Push (5) or pull (6) of `target`, `steps` cells: away from the caster, or towards it when `pull`. The target moves
    /// to the cell it reaches (no message when it cannot move). The message is `GA;5` from the target (push) or from the
    /// caster (pull), as the game sends it. The origin is the caster's cell (the target stands on the spell's cell).
    /// A push (`push`: its spell and the seed of its draws) blocked before all its cells hurts the target and the
    /// fighter behind it first (`push_blocked`); a pull is never blocked into damage.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn displace_target(
        &mut self,
        grid: &Grid,
        caster: i64,
        target: i64,
        steps: i64,
        pull: bool,
        n: u32,
        push: Option<(u32, u64)>,
    ) -> Vec<ServerMessage> {
        // a rooted target does not move, by push or by pull (spec 47 §10): no cell is worked out, no packet goes out
        if self.fighters.iter().any(|f| f.id == target && f.states.contains_key(&ROOTED_STATE)) {
            return Vec::new();
        }
        let origin = self.cell_of(caster);
        let from = self.cell_of(target);
        // the game's direction rule (spec 44 §66): no straight line from the origin, no direction, no move
        let Some(mut dir) = sight::straight_direction(grid, origin, from) else { return Vec::new() };
        if pull {
            dir = grid::opposite(dir);
        }
        let (to, blocked) = self.slide_blocked(grid, from, dir, steps);
        let mut out = Vec::new();
        if let Some((spell, seed)) = push.filter(|_| !pull) {
            if blocked > 0 {
                let beyond = grid.neighbor(from, dir, true);
                out = self.push_blocked(caster, target, beyond, blocked, spell, seed, n);
                // a target that dies does not move, and the fighter behind it takes nothing
                if self.fighters.iter().any(|f| f.id == target && f.life <= 0) {
                    return out;
                }
            }
        }
        if to == from {
            return out;
        }
        if let Some(f) = self.fighter_mut(target) {
            f.cell = to;
        }
        let actor = if pull { caster } else { target };
        out.push(game(Some(n), FightAction::Displace { kind: 5, actor, target, cell: CellId(to as u16) }));
        // a carrier that moves sets the one it carries down on the cell it left (spec 47 §27)
        let carried = self.fighters.iter().find(|f| f.id == target).and_then(|f| f.carrying);
        out.extend(self.set_down(target, from, n));
        // the fall checks the traps of that cell, as a throw does (spec 43 R12)
        if let Some(c) = carried.filter(|c| self.fighters.iter().any(|f| f.id == *c && f.carried_by.is_none())) {
            out.extend(self.after_move(grid, c));
        }
        out
    }

    /// The damage of a push that `blocked` cells stopped (the game's push of spell `spell`, draws from `seed`): per
    /// blocked cell, 8 plus 1d8 times the caster's level over 50 (the summoner's level for a summon, at least 0.1), at
    /// least 1 and at most the target's life. Buff 184 cuts it, and buff 105 too unless the spell is one of the poison
    /// spells 66, 71, 196, 213, 181 or 200. Above 200 it is a draw from 189 to 211. Then the fighter on `beyond`, the
    /// cell after the target, takes half of it, at least 1. The target is not moved here.
    #[allow(clippy::too_many_arguments)]
    fn push_blocked(
        &mut self,
        caster: i64,
        target: i64,
        beyond: i32,
        blocked: i64,
        spell: u32,
        seed: u64,
        n: u32,
    ) -> Vec<ServerMessage> {
        let level = match self.fighters.iter().find(|f| f.id == caster) {
            Some(f) => f.summoner.and_then(|s| self.fighters.iter().find(|g| g.id == s)).unwrap_or(f).level,
            None => 0,
        };
        let per_level = (f64::from(level) / 50.0).max(0.1);
        let draw = 1 + (roll(seed, PUSH_DRAW) % 8) as i64;
        let mut dmg = ((8.0 + draw as f64 * per_level) * blocked as f64) as i64;
        let life = self.fighters.iter().find(|f| f.id == target).map_or(0, |f| f.life);
        dmg = dmg.max(1).min(life);
        let mut out = Vec::new();
        if let Some(cut) = self.active_value(target, 184) {
            out.push(game(Some(n), FightAction::Armour { caster, target, amount: cut }));
            dmg -= cut;
        }
        if !matches!(spell, 66 | 71 | 196 | 213 | 181 | 200) {
            if let Some(cut) = self.active_value(target, REDUCTION_BUFF) {
                out.push(game(Some(n), FightAction::Armour { caster, target, amount: cut }));
                dmg -= cut;
            }
        }
        if dmg > 200 {
            dmg = 189 + (roll(seed, PUSH_SPREAD) % 23) as i64;
        }
        if dmg > 0 {
            let taken = self.take_life(target, dmg);
            out.push(game(Some(n), FightAction::Life { source: caster, target, delta: -taken }));
            if self.fighters.iter().any(|f| f.id == target && f.life <= 0) {
                // a death by damage frees what it carried and drops its zones, as a hit does
                out.extend(self.free_dead_carriers(n));
                return out;
            }
        }
        if beyond >= 0 {
            if let Some(wall) = self.fighters.iter().find(|f| f.life > 0 && f.cell == beyond).map(|f| f.id) {
                let taken = self.take_life(wall, (dmg / 2).max(1));
                out.push(game(Some(n), FightAction::Life { source: caster, target: wall, delta: -taken }));
                out.extend(self.free_dead_carriers(n));
            }
        }
        out
    }

    /// The fighters' indexes in the order the game walks its fight list (spec 44 R10, 5b): the monsters' team (team 1)
    /// first, then the characters' (team 0), each team in the order of the hash map of its ids.
    pub(super) fn game_walk(&self) -> Vec<usize> {
        let mut walk = Vec::with_capacity(self.fighters.len());
        for team in [1u8, 0u8] {
            let idx: Vec<usize> = (0..self.fighters.len()).filter(|&i| self.fighters[i].team == team).collect();
            let ids: Vec<i64> = idx.iter().map(|&i| self.fighters[i].id).collect();
            walk.extend(hash_bucket_order(&ids).into_iter().map(|k| idx[k]));
        }
        walk.extend((0..self.fighters.len()).filter(|&i| self.fighters[i].team > 1));
        walk
    }

    /// Walks the monster `id` along `steps` (cells next to each other, from where it stands): `GA<n>;1` and the MP spent.
    /// Nothing when there are no steps. The walk leaves its cell through the tackle of the foes next to it, as the
    /// character's walk does (spec 47 §21): a cut walk sends the tackle packets, does not move and returns false.
    pub(super) fn walk_steps(
        &mut self,
        grid: &Grid,
        id: i64,
        n: u32,
        out: &mut Vec<ServerMessage>,
        steps: Vec<i32>,
    ) -> bool {
        let from = self.cell_of(id);
        if steps.is_empty() {
            return false;
        }
        if let Some(cut) = self.tackle_on_leaving(id, grid, from) {
            out.extend(cut);
            return false;
        }
        let Some(path) = compress(grid, from, &steps, true) else {
            return false;
        };
        // the path ends at a stretch start inside a trap zone, or on the first middle cell of one, as for the character (spec 43 R16)
        let limited = self.trap_limited(grid, from, &path);
        let steps = if limited == path {
            steps
        } else {
            let Some(cells) = expand(grid, from, &limited, true) else { return false };
            cells
        };
        let path = limited;
        let spent = steps.len() as i64;
        let last = steps[steps.len() - 1];
        let hidden = self.fighters.iter().any(|f| f.id == id && is_hidden(f));
        let breaks = self.leave_carrier(id);
        if let Some(f) = self.fighter_mut(id) {
            f.cell = last;
            f.mp -= spent;
        }
        self.drag_carried(id, last);
        let notice = MovePath::read(&format!("a{}{path}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        // a hidden monster's path goes to nobody (spec 43 R11); its MP change still goes out
        if !hidden {
            out.push(ServerMessage::Movement { action: n, actor: id, path: notice });
        }
        out.extend(breaks);
        out.push(game(None, FightAction::Mp { target: id, delta: -spent }));
        out.extend(self.after_move(grid, id));
        true
    }
}

#[cfg(test)]
mod tests;
