//! Traps and glyphs (spec 43 R14): placing them, the trigger on the fighter that comes near, the glyph's duration and the
//! removal when the caster dies.

use super::*;

/// The glyph of the spell that acts at the end of the turn of the fighter in it, not at the start (spec 43 R14).
const END_OF_TURN_GLYPH: u32 = 476;
/// The trap spell the game springs after all the others (spec 43 R14).
const LAST_TRAP: u32 = 73;
/// The even and odd glyph spells (spec 43 R17): their glyphs kill, or hit the monster of number `ODD_EVEN_MONSTER`.
const EVEN_GLYPH: u32 = 1072;
const ODD_GLYPH: u32 = 1073;
const ODD_EVEN_MONSTER: u32 = 1045;
/// The cells the even glyph (effect 1000) never covers (spec 43 R17).
const EVEN_GLYPH_SKIPPED: [i32; 16] = [28, 57, 86, 115, 144, 173, 202, 231, 260, 289, 318, 347, 376, 405, 434, 463];

/// A trap on a cell (effect 400): visible to the team of its caster only, springs on a fighter within `size` of its cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trap {
    pub caster: i64,
    pub cell: i32,
    pub size: u32,
    /// The spell that put the trap (its colour and the number in the packets).
    pub spell: u32,
    /// The spell inside the line and its level: what the trap casts when it springs.
    pub inner: (u32, SpellLevel),
    pub color: i32,
    /// The team that revealed the trap (effect 202), who sees it go away too.
    pub revealed_to: Option<u8>,
}

/// A glyph on a cell (effects 401 and 402): everybody sees it, it lasts `duration` turns of its caster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glyph {
    pub caster: i64,
    pub cell: i32,
    pub size: u32,
    pub spell: u32,
    pub inner: (u32, SpellLevel),
    pub duration: i32,
    pub color: i32,
    /// The target numbers of the spell that put the glyph (a 2 spares the caster).
    pub placer_targets: Vec<u32>,
}

impl Trap {
    /// Whether the players of `team` see a trap put by a caster of `caster_team` and shown by the team `revealed` (spec 43
    /// R16): its own team always, the other one once its perception has revealed it. The packets to appear and to go away
    /// follow the same rule.
    pub fn visible_to(team: u8, caster_team: u8, revealed: Option<u8>) -> bool {
        caster_team == team || revealed == Some(team)
    }
}

/// The colour of a trap, by the spell that puts it (the game's table).
pub(super) fn trap_color(spell: u32) -> i32 {
    match spell {
        65 => 7,
        69 => 10,
        71 | 2068 => 9,
        73 => 12,
        77 | 2071 => 11,
        79 | 2072 => 8,
        80 => 13,
        _ => 7,
    }
}

/// The colour of a glyph, by the spell that puts it (the game's table).
pub(super) fn glyph_color(spell: u32) -> i32 {
    match spell {
        10 | 2033 => 4,
        12 | 2034 => 3,
        13 | 2035 => 6,
        15 | 2036 => 5,
        17 | 2037 => 2,
        1072 | 1073 | 949 | 476 => 0,
        _ => 4,
    }
}

fn zone_packet(caster: i64, text: String) -> ServerMessage {
    ServerMessage::GameAction { action: None, kind: 999, fields: vec![caster.to_string(), text] }
}

/// `GA;307;<target>;<text>`: the trap or the glyph acts on the target.
fn spring_packet(target: i64, text: String) -> ServerMessage {
    ServerMessage::GameAction { action: None, kind: 307, fields: vec![target.to_string(), text] }
}

impl Fight {
    /// The level number of the spell inside a trap or a glyph (the number the game keeps), 0 when unknown (spec 43 R18).
    fn inner_level(&self, inner: &(u32, SpellLevel)) -> u8 {
        self.zone_levels.iter().find(|(k, l)| k.0 == inner.0 && **l == inner.1).map_or(0, |(k, _)| k.1)
    }

    /// Keeps the levels of the spells that the effects 400 to 402 of `level` put in the fight (they come from the
    /// spell table, which the fight does not hold). Called by the cast before its effects apply.
    pub(super) fn remember_zone_levels(&mut self, table: &SpellTable, level: &SpellLevel) {
        for e in level.effects.iter().filter(|e| (400..=402).contains(&e.id) || e.id == 1000 || e.id == 1001) {
            let key = (e.min as u32, e.max as u8);
            if let Some(l) = table.level(key.0, key.1) {
                self.zone_levels.insert(key, l.clone());
            }
        }
    }

    /// Whether the characters (team 0, the only team with players here) receive the packets of the trap of a caster of
    /// `caster_team` that `revealed` team has shown (spec 43 R16).
    fn zone_seen_by_heroes(&self, caster_team: u8, revealed: Option<u8>) -> bool {
        Trap::visible_to(0, caster_team, revealed)
    }

    /// The traps whose packets the characters have received (spec 43 R16).
    #[cfg(test)]
    pub(super) fn traps_visible_to_heroes(&self) -> Vec<&Trap> {
        self.traps.iter().filter(|t| self.zone_seen_by_heroes(self.team_of(t.caster), t.revealed_to)).collect()
    }

    pub(super) fn team_of(&self, id: i64) -> u8 {
        self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.team)
    }

    /// Effects 400, 401 and 402 (spec 43 R14): puts the trap or the glyph on `cell`. `size` is the first zone of the spell
    /// that puts it.
    pub(super) fn place_zone(
        &mut self,
        grid: &Grid,
        caster: i64,
        cell: i32,
        e: &Effect,
        spell: u32,
        placer: &SpellLevel,
    ) -> Vec<ServerMessage> {
        let size = placer.zone(0).1;
        let walkable = grid.walkable(cell, true);
        let key = (e.min as u32, e.max as u8);
        let Some(inner) = self.zone_levels.get(&key).cloned() else { return Vec::new() };
        let occupant = self.fighters.iter().find(|f| f.life > 0 && f.cell == cell);
        match e.id {
            400 => {
                let seen = occupant.is_some_and(|f| !is_hidden(f));
                if (!walkable && seen) || self.traps.iter().any(|t| t.cell == cell) {
                    return Vec::new();
                }
                let color = trap_color(spell);
                self.traps.push(Trap { caster, cell, size, spell, inner: (key.0, inner), color, revealed_to: None });
                if !self.zone_seen_by_heroes(self.team_of(caster), None) {
                    return Vec::new();
                }
                vec![
                    zone_packet(caster, format!("GDZ+{cell};{size};{color}")),
                    zone_packet(caster, format!("GDC{cell};Haaaaaaaaz3005;")),
                ]
            }
            _ => {
                if !walkable && (e.id == 402 || occupant.is_some()) {
                    return Vec::new();
                }
                let color = glyph_color(spell);
                self.glyphs.push(Glyph {
                    caster,
                    cell,
                    size,
                    spell,
                    inner: (key.0, inner),
                    duration: e.turns,
                    color,
                    placer_targets: placer.targets.clone(),
                });
                vec![
                    zone_packet(caster, format!("GDZ+{cell};{size};{color}")),
                    zone_packet(caster, format!("GDC{cell};Haaaaaaaaa3005;")),
                ]
            }
        }
    }

    /// Effect 1002 (spec 43 R17): teleports the caster to `cell` and then looks at the traps, and puts a glyph of size 0
    /// that lasts 100 turns. A cell that is not walkable in the fight does nothing. A cell a living fighter holds does
    /// not move the caster and does not look at traps; the glyph is still put. A caster the traps kill leaves no glyph.
    pub(super) fn place_kaskargo(
        &mut self,
        grid: &Grid,
        caster: i64,
        cell: i32,
        spell: u32,
        n: u32,
    ) -> Vec<ServerMessage> {
        if !grid.walkable(cell, true) {
            return Vec::new();
        }
        let before = self.cell_of(caster);
        let mut out = self.teleport(grid, caster, cell, n);
        if self.cell_of(caster) != before {
            out.extend(self.after_move(grid, caster));
        }
        if !self.alive(caster) {
            return out;
        }
        let color = glyph_color(spell);
        self.glyphs.push(Glyph {
            caster,
            cell,
            size: 0,
            spell,
            inner: (0, empty_level()),
            duration: 100,
            color,
            placer_targets: Vec::new(),
        });
        out.push(zone_packet(caster, format!("GDZ+{cell};0;{color}")));
        out.push(zone_packet(caster, format!("GDC{cell};Haaaaaaaaa3005;")));
        out
    }

    /// Effects 1000 and 1001 (spec 43 R17): a glyph of size 0 and 1 turn on each walkable cell of the group of cells that
    /// the even (1000) or the odd (1001) effect covers. `size` and the duration are the game's fixed ones.
    pub(super) fn place_odd_even(
        &mut self,
        grid: &Grid,
        caster: i64,
        e: &Effect,
        spell: u32,
        placer: &SpellLevel,
    ) -> Vec<ServerMessage> {
        let key = (e.min as u32, e.max as u8);
        // the spell inside is never cast by these glyphs; the placing level stands in when the table lacks it
        let inner = (key.0, self.zone_levels.get(&key).cloned().unwrap_or_else(|| placer.clone()));
        let color = glyph_color(spell);
        let (mut count, mut short) = (0, false);
        let mut out = Vec::new();
        for cell in 0..grid.count() as i32 {
            count += 1;
            if count == 14 && short {
                short = false;
                count = 0;
            }
            if count == 15 {
                short = true;
                count = 0;
            }
            if short != (e.id == 1001) {
                continue;
            }
            if e.id == 1000 && EVEN_GLYPH_SKIPPED.contains(&cell) {
                continue;
            }
            if !grid.walkable(cell, true) {
                continue;
            }
            self.glyphs.push(Glyph {
                caster,
                cell,
                size: 0,
                spell,
                inner: inner.clone(),
                duration: 1,
                color,
                placer_targets: placer.targets.clone(),
            });
            out.push(zone_packet(caster, format!("GDZ+{cell};0;{color}")));
            out.push(zone_packet(caster, format!("GDC{cell};Haaaaaaaaa3005;")));
        }
        out
    }

    /// The spring of the even and odd glyphs (spec 43 R17): the monster 1045 loses 400 of two resistances for two turns,
    /// anybody else dies at once.
    fn spring_odd_even(&mut self, glyph: &Glyph, target: i64) -> Vec<ServerMessage> {
        let n = self.next_action();
        let mut out = Vec::new();
        let boss = self.fighters.iter().any(|f| f.id == target && f.template == Some(ODD_EVEN_MONSTER));
        if boss {
            let (effects, shown): ([u32; 2], [u32; 2]) =
                if glyph.spell == EVEN_GLYPH { ([217, 218], [217, 218]) } else { ([215, 216], [216, 215]) };
            for effect in effects {
                let b = self.add_buff(target, target, effect, 400, 2, 1077);
                out.push(ServerMessage::FightBuff(gie_packet(&b, target, target, 1077, None)));
            }
            out.push(ServerMessage::GameAction {
                action: None,
                kind: 1077,
                fields: vec![glyph.caster.to_string(), format!("{target},,1")],
            });
            for effect in shown {
                out.push(ServerMessage::GameAction {
                    action: None,
                    kind: effect as i32,
                    fields: vec!["-100".to_owned(), format!("{target},400,1")],
                });
            }
        } else {
            let life = self.fighters.iter().find(|f| f.id == target).map_or(0, |f| f.life);
            self.take_life(target, life);
            out.extend(self.free_dead_carriers(n));
        }
        out
    }

    /// Whether a cast of `level` is refused for a trap already on its cell (spec 43 R14, `Im1229`).
    pub(super) fn trap_on_cell_refuses(&self, level: &SpellLevel, cell: i32) -> bool {
        level.effects.iter().any(|e| e.id == 400) && self.traps.iter().any(|t| t.cell == cell)
    }

    /// The cells of a trap's zone: its cell, then `size` times the neighbours (on the four fight directions) of the cells
    /// already in, in the order they enter.
    fn trap_cells(grid: &Grid, cell: i32, size: u32) -> Vec<i32> {
        let mut cells = vec![cell];
        for _ in 0..size {
            for a in cells.clone() {
                for d in [1u8, 3, 5, 7] {
                    let c = grid.neighbor(a, d, true);
                    if grid.cell(c).is_some() && !cells.contains(&c) {
                        cells.push(c);
                    }
                }
            }
        }
        cells
    }

    /// Springs the traps that `fighter` stands in the zone of (spec 43 R14), those of the spell 73 last. A dead fighter
    /// springs none. Stops when the fight is over.
    pub(super) fn check_traps(&mut self, grid: &Grid, fighter: i64) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        if self.traps.is_empty() {
            return out;
        }
        let mut order: Vec<usize> = (0..self.traps.len()).filter(|&i| self.traps[i].spell != LAST_TRAP).collect();
        order.extend((0..self.traps.len()).filter(|&i| self.traps[i].spell == LAST_TRAP));
        let snapshot: Vec<Trap> = order.into_iter().map(|i| self.traps[i].clone()).collect();
        for trap in snapshot {
            if !self.alive(fighter) || self.outcome().is_some() {
                break;
            }
            if !self.traps.contains(&trap) || grid.distance(trap.cell, self.cell_of(fighter)) > trap.size as i32 {
                continue;
            }
            out.extend(self.spring_trap(grid, &trap, fighter));
        }
        out
    }

    fn spring_trap(&mut self, grid: &Grid, trap: &Trap, target: i64) -> Vec<ServerMessage> {
        self.traps.retain(|t| t != trap);
        let mut out = Vec::new();
        if self.zone_seen_by_heroes(self.team_of(trap.caster), trap.revealed_to) {
            out.push(zone_packet(trap.caster, format!("GDZ-{};{};{}", trap.cell, trap.size, trap.color)));
            out.push(zone_packet(trap.caster, format!("GDC{}", trap.cell)));
        }
        out.push(spring_packet(target, format!("{},{},0,1,1,{}", trap.spell, trap.cell, trap.caster)));
        let (inner_spell, level) = (&trap.inner.0, &trap.inner.1);
        let zone = Self::trap_cells(grid, trap.cell, trap.size);
        let victims: Vec<i64> = zone.iter().filter_map(|&c| self.fighter_on_cell(c)).collect();
        let target_cell = self.cell_of(target);
        let n = self.next_action();
        let seed = (u64::from(trap.spell) << 32) ^ (trap.cell as u64) << 16 ^ u64::from(n);
        // the clone of the caster stands on the cell of the trap while the effects apply
        let home = self.cell_of(trap.caster);
        if let Some(f) = self.fighter_mut(trap.caster) {
            f.cell = trap.cell;
        }
        let jet = (roll(seed, 0) % 100) as i64;
        let applies = spells::chance_bands(&level.effects, jet);
        let inner_level = self.inner_level(&trap.inner);
        let outer_level = std::mem::replace(&mut self.cast_level, inner_level);
        for (e, applies) in level.effects.iter().zip(applies) {
            if !applies {
                continue;
            }
            for (k, &victim) in victims.iter().enumerate() {
                if self.alive(victim) {
                    out.extend(self.apply_effect(
                        grid,
                        trap.caster,
                        victim,
                        target_cell,
                        e,
                        *inner_spell,
                        seed.wrapping_add(k as u64),
                        n,
                    ));
                }
            }
        }
        self.cast_level = outer_level;
        if let Some(f) = self.fighter_mut(trap.caster) {
            if f.cell == trap.cell {
                f.cell = home;
            }
        }
        out.extend(self.free_dead_carriers(n));
        out
    }

    /// The glyphs at the start of the turn of `current`, after the turn is announced (spec 43 R14): the duration of the
    /// glyphs of `current` goes down and a glyph that reaches 0 goes; the others in whose zone `current` stands spring
    /// (the glyphs of the spell 476 wait for the end of the turn).
    pub(super) fn glyphs_at_turn_start(&mut self, grid: &Grid, current: i64) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        let snapshot = self.glyphs.clone();
        for glyph in snapshot {
            if glyph.caster == current {
                let Some(pos) = self.glyphs.iter().position(|g| *g == glyph) else { continue };
                self.glyphs[pos].duration -= 1;
                if self.glyphs[pos].duration == 0 {
                    self.glyphs.remove(pos);
                    out.extend(glyph_gone(&glyph));
                    continue;
                }
            }
            if glyph.spell != END_OF_TURN_GLYPH && grid.distance(self.cell_of(current), glyph.cell) <= glyph.size as i32
            {
                out.extend(self.spring_glyph(grid, &glyph, current));
            }
        }
        out
    }

    /// The glyphs of the spell 476 at the end of the turn of `current` (spec 43 R14).
    pub(super) fn glyphs_at_turn_end(&mut self, grid: &Grid, current: i64) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for glyph in self.glyphs.clone() {
            if self.outcome().is_some() {
                break;
            }
            if glyph.spell == END_OF_TURN_GLYPH && grid.distance(self.cell_of(current), glyph.cell) <= glyph.size as i32
            {
                out.extend(self.spring_glyph(grid, &glyph, current));
            }
        }
        out
    }

    fn spring_glyph(&mut self, grid: &Grid, glyph: &Glyph, target: i64) -> Vec<ServerMessage> {
        if !self.alive(glyph.caster) {
            return Vec::new();
        }
        if glyph.spell == EVEN_GLYPH || glyph.spell == ODD_GLYPH {
            return self.spring_odd_even(glyph, target);
        }
        let (inner_spell, level) = glyph.inner.clone();
        if target == glyph.caster && glyph.placer_targets.contains(&2) {
            return Vec::new();
        }
        let mut out = vec![spring_packet(target, format!("{},{}, 0, 1, 1,{}", glyph.spell, glyph.cell, glyph.caster))];
        let n = self.next_action();
        let cell = self.cell_of(target);
        let seed = (u64::from(glyph.spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n);
        let inner_level = self.inner_level(&glyph.inner);
        let outer_level = std::mem::replace(&mut self.cast_level, inner_level);
        out.extend(self.apply_spell(grid, glyph.caster, cell, inner_spell, &level, seed, n));
        self.cast_level = outer_level;
        out.extend(self.free_dead_carriers(n));
        out
    }

    /// Takes off the traps and the glyphs of the fighters that are dead (spec 43 R14).
    pub(super) fn drop_zones_of_dead(&mut self) -> Vec<ServerMessage> {
        let dead = |s: &Self, id: i64| !s.alive(id);
        let mut out = Vec::new();
        for glyph in self.glyphs.clone() {
            if dead(self, glyph.caster) {
                self.glyphs.retain(|g| *g != glyph);
                out.extend(glyph_gone(&glyph));
            }
        }
        for trap in self.traps.clone() {
            if dead(self, trap.caster) {
                self.traps.retain(|t| *t != trap);
                if self.zone_seen_by_heroes(self.team_of(trap.caster), trap.revealed_to) {
                    out.push(zone_packet(trap.caster, format!("GDZ-{};{};{}", trap.cell, trap.size, trap.color)));
                    out.push(zone_packet(trap.caster, format!("GDC{}", trap.cell)));
                }
            }
        }
        out
    }

    /// Shows the traps to `team` (effect 202, spec 43 R13): the team is kept as the one that revealed them, and, for
    /// the traps of the other team, the packets to appear go out when that team is the heroes' one.
    pub(super) fn reveal_traps(&mut self, team: u8) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for t in &mut self.traps {
            t.revealed_to = Some(team);
        }
        if team == 0 {
            for t in &self.traps {
                out.push(zone_packet(t.caster, format!("GDZ+{};{};{}", t.cell, t.size, t.color)));
                out.push(zone_packet(t.caster, format!("GDC{};Haaaaaaaaz3005;", t.cell)));
            }
        }
        out
    }

    /// The trigger after a swap (spec 43 R14): each trap springs on the target when it is in its zone, else on the caster
    /// when that one is.
    pub(super) fn after_swap(&mut self, grid: &Grid, caster: i64, target: i64) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        for trap in self.traps.clone() {
            if !self.traps.contains(&trap) || self.outcome().is_some() {
                continue;
            }
            let near = |s: &Self, id: i64| s.alive(id) && grid.distance(trap.cell, s.cell_of(id)) <= trap.size as i32;
            if near(self, target) {
                out.extend(self.spring_trap(grid, &trap, target));
            } else if near(self, caster) {
                out.extend(self.spring_trap(grid, &trap, caster));
            }
        }
        out.extend(self.drop_zones_of_dead());
        out
    }

    /// The trigger after a move of `fighter` that is the whole of its action (spec 43 R14).
    pub(super) fn after_move(&mut self, grid: &Grid, fighter: i64) -> Vec<ServerMessage> {
        let mut out = self.check_traps(grid, fighter);
        out.extend(self.drop_zones_of_dead());
        out
    }
}

/// A spell level with no effects: the glyph of effect 1002 has no spell inside it (spec 43 R17).
fn empty_level() -> SpellLevel {
    SpellLevel {
        ap: 0,
        min_range: 0,
        max_range: 0,
        line_of_sight: false,
        effects: Vec::new(),
        area: String::new(),
        targets: Vec::new(),
        line_only: false,
        needs_empty: false,
        per_turn: 0,
        per_target: 0,
        cooldown: 0,
        modifiable_range: false,
        outcome: spells::Outcome::default(),
        needed_states: Vec::new(),
        forbidden_states: Vec::new(),
    }
}

fn glyph_gone(glyph: &Glyph) -> Vec<ServerMessage> {
    vec![
        zone_packet(glyph.caster, format!("GDZ-{};{};{}", glyph.cell, glyph.size, glyph.color)),
        zone_packet(glyph.caster, format!("GDC{}", glyph.cell)),
    ]
}

#[cfg(test)]
mod tests;
