//! The fight against a collector (spec 53 §5): the collector as the lone fighter of team 1.

use super::*;
use crate::monsters::{Look, Reward, Sheet};

/// The AI number of the collector's fighter (model 7): the game gives it by fighter type, not by monster template.
pub(super) const COLLECTOR_IA: u8 = 7;

/// The collector a fight is against: what its fighter line and the end of the fight need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectorFoe {
    /// Its number in the list of collectors (the actor number is `FIRST_ACTOR` minus it).
    pub number: u32,
    /// Its name as the client reads it (two numbers in base 36).
    pub name: String,
    pub level: u32,
    /// The spells of its guild as (spell, level), the ones at level 0 left out.
    pub spells: Vec<(u32, u8)>,
}

impl CollectorFoe {
    /// Its resistance to each of the seven kinds of damage: half the level of its guild, at most 50.
    pub fn resistance(&self) -> i64 {
        i64::from((self.level / 2).min(50))
    }

    /// Its fighter line (without `GM|`): the game's parts for a collector, then life, AP, MP and team (the end follows the
    /// layout of the monsters' line, not checked against the client).
    pub fn line(&self, f: &Fighter) -> String {
        let mut parts = vec![
            format!("+{}", f.cell),
            "1".to_owned(),
            "0".to_owned(),
            f.id.to_string(),
            self.name.clone(),
            "-6".to_owned(),
            "6000^100".to_owned(),
            self.level.to_string(),
            "1".to_owned(),
            "2".to_owned(),
            "4".to_owned(),
        ];
        parts.extend(std::iter::repeat_n(self.resistance().to_string(), 7));
        parts.extend([f.max_life.to_string(), f.max_ap.to_string(), f.max_mp.to_string(), f.team.to_string()]);
        parts.join(";")
    }
}

/// The sheet the collector fights with (spec 53 §5.2): the level of its guild, a hundred life points per level, no AP,
/// no MP, no initiative, the same resistance to the seven kinds, the spells of its guild and nothing to give.
pub fn collector_sheet(level: u32, spells: Vec<(u32, u8)>) -> Sheet {
    let resistance = i64::from((level / 2).min(50));
    Sheet {
        look: Look { monster: 0, grade: 0, figure: 6000, size: 100, colors: Default::default() },
        level,
        life: i64::from(level) * 100,
        ap: 0,
        mp: 0,
        initiative: 0,
        resistances: [resistance; 7],
        characteristics: None,
        numbers: None,
        spells,
        reward: Reward::default(),
        drops: Vec::new(),
        ia: COLLECTOR_IA,
    }
}

impl Fight {
    /// The fight kind: 0 a duel and 1 an attack between characters, 4 against monsters, 5 against a collector.
    pub fn kind(&self) -> i32 {
        if let Some(pvp) = self.pvp {
            pvp.number()
        } else if self.prism.is_some() {
            KIND_PRISM
        } else if self.collector.is_some() {
            KIND_COLLECTOR
        } else {
            KIND_MONSTERS
        }
    }

    /// The fight of the character `me` on `cell` against a collector on `collector_cell` (spec 53 §5.1). The collector
    /// is the only fighter of team 1; it is not a monster (no template, no reward). None when no placement cell is left.
    pub fn against_collector(
        grid: &Grid,
        me: i64,
        cell: i32,
        collector_cell: i32,
        hero: Hero,
        foe: CollectorFoe,
        candidates: &[i32],
    ) -> Option<Fight> {
        let sheet = collector_sheet(foe.level, foe.spells.clone());
        let mut fight = Fight::new(grid, me, cell, collector_cell, hero, &[(0, 0, sheet)], candidates)?;
        for f in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            f.template = None;
        }
        fight.monster_looks.clear();
        fight.collector = Some(foe);
        Some(fight)
    }

    /// True when the defenders of the collector are still to be called and `hero` being ready leaves every attacker ready:
    /// the fight is about to start (spec 53 §5.5).
    pub fn defenders_due_on_ready(&self, hero: i64) -> bool {
        self.defenders_pending() && self.team_heroes(0).iter().all(|&h| h == hero || self.ready.contains(&h))
    }

    /// True for a collector fight that has not started and has not called its defenders yet.
    pub fn defenders_pending(&self) -> bool {
        self.collector.is_some() && !self.started && !self.defenders_called
    }

    /// Puts the defender `hero` in team 1 on a free cell of it, ready to fight; None when the fight started or no cell of the
    /// team is free. Marks the defenders as called.
    pub fn join_defender(&mut self, hero: i64, stats: Hero) -> Option<i32> {
        self.defenders_called = true;
        let cell = self.join_hero_in(1, hero, stats)?;
        self.ready.push(hero);
        Some(cell)
    }
}
