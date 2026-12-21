//! Summons and clones of a fight.

use super::*;

impl Fight {
    /// Kills the summons of `owner`: a summon dies with its summoner, without a turn of its own; the summoner does not die
    /// with its summons (rule of the game, confirmed by the author on 25/11).
    pub(super) fn kill_summons(&mut self, owner: i64) {
        let ids: Vec<i64> = self.fighters.iter().filter(|f| f.summoner == Some(owner)).map(|f| f.id).collect();
        for id in ids {
            if let Some(f) = self.fighter_mut(id) {
                f.life = 0;
            }
            self.note_death(id);
        }
    }

    /// Gives the fight the sheets its summons may take (the monsters' sheets of the table).
    pub fn with_summon_sheets(mut self, sheets: BTreeMap<(u32, u8), Sheet>) -> Fight {
        self.summon_sheets = sheets;
        self
    }

    /// How many summons `owner` may have alive: its total effect 182 with its buffs of 182, as the game reads the total
    /// stats of the caster. A character has 1 as base (`Stats` base values) plus the 182 its worn objects give (their
    /// effects are in its fight stats); a monster has the 182 of its grade (the fourth number of the grade), which
    /// comes in its fight numbers when the table has it; without it, 0: the monster does not summon (spec 44, pending
    /// the generator).
    pub(super) fn summon_limit(&self, owner: i64) -> i64 {
        let Some(f) = self.fighters.iter().find(|f| f.id == owner) else { return 0 };
        let base = if self.heroes.contains(&owner) { 1 } else { 0 };
        base + f.stats.get(182) + f.buffs.iter().filter(|b| b.effect == 182).map(|b| b.value).sum::<i64>()
    }

    /// Effect 181, a summon (spec 43, group 4h): on a cell with no living fighter, while the caster has fewer summons
    /// alive than its limit, a monster drawn from the first argument (a `:` list or one value) at a grade drawn from the
    /// second; a grade the monster has no sheet for is replaced by one of its grades, drawn. No monster: nothing.
    pub(super) fn summon_effect(&mut self, caster: i64, e: &Effect, cell: i32, seed: u64) -> Vec<ServerMessage> {
        let occupied = self.fighters.iter().any(|f| f.life > 0 && f.cell == cell);
        let alive = self
            .fighters
            .iter()
            .filter(|f| {
                f.summoner == Some(caster)
                    && f.life > 0
                    && !f.clone
                    && f.states.get(&super::ROOTED_STATE) != Some(&9999)
            })
            .count() as i64;
        if occupied || alive >= self.summon_limit(caster) {
            return Vec::new();
        }
        let monsters = if e.min_list.is_empty() { vec![e.min] } else { e.min_list.clone() };
        let grades = if e.max_list.is_empty() { vec![e.max] } else { e.max_list.clone() };
        let Some(monster) = spells::pick(&monsters, seed).and_then(|m| u32::try_from(m).ok()) else {
            return Vec::new();
        };
        let drawn = spells::pick(&grades, seed.rotate_left(17)).and_then(|g| u8::try_from(g).ok());
        let grade = match drawn.filter(|g| self.summon_sheets.contains_key(&(monster, *g))) {
            Some(grade) => grade,
            None => {
                let own: Vec<i64> =
                    self.summon_sheets.keys().filter(|k| k.0 == monster).map(|k| i64::from(k.1)).collect();
                match spells::pick(&own, seed).and_then(|g| u8::try_from(g).ok()) {
                    Some(grade) => grade,
                    None => return Vec::new(),
                }
            }
        };
        let Some(sheet) = self.summon_sheets.get(&(monster, grade)).cloned() else {
            return Vec::new();
        };
        match self.summon(caster, &sheet, cell) {
            Some(id) => {
                if let Some(f) = self.fighter_mut(id) {
                    f.template = Some(monster);
                }
                self.summon_messages(caster, id, &sheet)
            }
            None => Vec::new(),
        }
    }

    /// Adds a summon of `owner` built from `sheet` on `cell` (spec 43 group 4g): same team as its
    /// summoner, its id below the monsters' ids, right after its summoner in the turn order, played like a monster
    /// (`monster_turn`) against the other team. Returns its id, or None when the cell is taken or the owner is unknown.
    pub fn summon(&mut self, owner: i64, sheet: &Sheet, cell: i32) -> Option<i64> {
        let team = self.fighters.iter().find(|f| f.id == owner)?.team;
        if self.fighters.iter().any(|f| f.life > 0 && f.cell == cell) {
            return None;
        }
        let id = self.fighters.iter().map(|f| f.id).min().unwrap_or(FIRST_MONSTER_ID).min(FIRST_MONSTER_ID) - 1;
        self.fighters.push(Fighter {
            id,
            team,
            life: sheet.life,
            max_life: sheet.life,
            ap: sheet.ap,
            max_ap: sheet.ap,
            mp: sheet.mp,
            max_mp: sheet.mp,
            cell,
            spells: sheet.spells.clone(),
            stats: FightStats::of_monster_grade(&sheet.resistances, sheet.characteristics, sheet.numbers),
            buffs: Vec::new(),
            summoner: Some(owner),
            clone: false,
            ia: sheet.ia,
            ia_state: IaState::default(),
            launched: Vec::new(),
            punishments: Vec::new(),
            states: BTreeMap::new(),
            template: None,
            carrying: None,
            carried_by: None,
            kamas: 0,
            ap_opened: sheet.ap,
            level: sheet.level,
            ap_used: 0,
        });
        let at = self.order.iter().position(|&o| o == owner)?;
        self.order.insert(at + 1, id);
        if at < self.current {
            self.current += 1;
        }
        Some(id)
    }

    /// Effect 185: one monster grade (the line's two fields) on the cast cell, even when that cell is taken, in the
    /// caster's team, with the summoner set so it dies with them. State 6 at 9999 keeps it out of the turn order and
    /// out of the summon limit. The packet is `GA;185` with the fighter line only. A missing sheet or a bad grade
    /// does nothing. No trap step.
    pub(super) fn rooted_summon(&mut self, caster: i64, e: &Effect, cell: i32) -> Vec<ServerMessage> {
        let (Ok(monster), Ok(grade)) = (u32::try_from(e.min), u8::try_from(e.max)) else {
            return Vec::new();
        };
        let Some(sheet) = self.summon_sheets.get(&(monster, grade)).cloned() else {
            return Vec::new();
        };
        let Some(team) = self.fighters.iter().find(|f| f.id == caster).map(|f| f.team) else {
            return Vec::new();
        };
        let id = self.fighters.iter().map(|f| f.id).min().unwrap_or(FIRST_MONSTER_ID).min(FIRST_MONSTER_ID) - 1;
        let look = sheet.look.clone();
        self.fighters.push(Fighter {
            id,
            team,
            life: sheet.life,
            max_life: sheet.life,
            ap: sheet.ap,
            max_ap: sheet.ap,
            mp: sheet.mp,
            max_mp: sheet.mp,
            cell,
            spells: sheet.spells.clone(),
            stats: FightStats::of_monster_grade(&sheet.resistances, sheet.characteristics, sheet.numbers),
            buffs: Vec::new(),
            summoner: Some(caster),
            clone: false,
            ia: sheet.ia,
            ia_state: IaState::default(),
            launched: Vec::new(),
            punishments: Vec::new(),
            states: BTreeMap::from([(super::ROOTED_STATE, 9999)]),
            template: Some(monster),
            carrying: None,
            carried_by: None,
            kamas: 0,
            ap_opened: sheet.ap,
            level: sheet.level,
            ap_used: 0,
        });
        let body = monster_line(self.fighters.last().expect("the copy was just added"), &look);
        vec![ServerMessage::GameAction { action: None, kind: 185, fields: vec![caster.to_string(), body] }]
    }

    /// Effect 180, the clone of a character (spec 43 R7-J2): on a cell with no living
    /// fighter, a copy of the character `caster` with its full life, its PA and PM, its characteristics and no spell,
    /// in its team, right after it in the turn order. It does not count in the limit of effect 181 and dies with its
    /// summoner. Returns its id, or None when the caster is not a character, the cell is taken or the caster is unknown.
    /// Its message (`GA;180`) waits for the character's fighter line (R7-J1).
    pub fn clone_hero(&mut self, caster: i64, cell: i32) -> Option<i64> {
        if !self.heroes.contains(&caster) || self.fighters.iter().any(|f| f.life > 0 && f.cell == cell) {
            return None;
        }
        let me = self.fighters.iter().find(|f| f.id == caster)?;
        let (team, level, max_life, max_ap, max_mp, stats) =
            (me.team, me.level, me.max_life, me.max_ap, me.max_mp, me.stats.clone());
        let id = self.fighters.iter().map(|f| f.id).min().unwrap_or(FIRST_MONSTER_ID).min(FIRST_MONSTER_ID) - 1;
        self.fighters.push(Fighter {
            id,
            team,
            life: max_life,
            max_life,
            ap: max_ap,
            max_ap,
            mp: max_mp,
            max_mp,
            cell,
            spells: Vec::new(),
            stats,
            buffs: Vec::new(),
            summoner: Some(caster),
            clone: true,
            ia: 0,
            ia_state: IaState::default(),
            launched: Vec::new(),
            punishments: Vec::new(),
            states: BTreeMap::new(),
            template: None,
            carrying: None,
            carried_by: None,
            kamas: 0,
            ap_opened: max_ap,
            level,
            ap_used: 0,
        });
        let at = self.order.iter().position(|&o| o == caster)?;
        self.order.insert(at + 1, id);
        if at < self.current {
            self.current += 1;
        }
        if let Some(line) = self.hero_lines.get(&caster).cloned() {
            self.hero_lines.insert(id, line);
        }
        Some(id)
    }

    /// The two messages of a character's clone (effect 180, spec 43 R8-O3): `GA;180` with the caster, then the clone's
    /// `+` line (the character's line, without `GM|`), then `GA;999` with the new turn order.
    /// Empty when `id` is not a clone of this fight or has no line.
    pub fn clone_messages(&self, caster: i64, id: i64) -> Vec<ServerMessage> {
        let Some(f) = self.fighters.iter().find(|f| f.id == id && f.clone) else {
            return Vec::new();
        };
        let Some(hero) = self.hero_lines.get(&id) else {
            return Vec::new();
        };
        let line = HeroLine { cell: f.cell, id, team: f.team, life: f.max_life, ..hero.clone() };
        let turn_order = ServerMessage::TurnOrder(self.order.clone()).write();
        vec![
            ServerMessage::GameAction {
                action: None,
                kind: 180,
                fields: vec![caster.to_string(), write_hero_line(&line, '+', false)],
            },
            ServerMessage::GameAction { action: None, kind: 999, fields: vec![caster.to_string(), turn_order] },
        ]
    }

    /// The two messages of a summon (spec 43, group 4h), as `ServerMessage`s: `GA;181` with the summon's actor body (the
    /// fight's `+` line of a monster summon, without `GM|`: cell, 1, 0, id, monster, -2,
    /// figure^size, grade, colors, `0,0,0,0`, life, PA, PM, team), then `GA;999` with the new turn order. Both carry the
    /// summoner. Empty when `id` is not a fighter of this fight. The layout is ours, not checked against the client.
    pub fn summon_messages(&self, owner: i64, id: i64, sheet: &Sheet) -> Vec<ServerMessage> {
        let Some(f) = self.fighters.iter().find(|f| f.id == id) else {
            return Vec::new();
        };
        let body = monster_line(f, &sheet.look);
        let turn_order = ServerMessage::TurnOrder(self.order.clone()).write();
        vec![
            ServerMessage::GameAction { action: None, kind: 181, fields: vec![owner.to_string(), body] },
            ServerMessage::GameAction { action: None, kind: 999, fields: vec![owner.to_string(), turn_order] },
        ]
    }
}

#[cfg(test)]
mod tests;
