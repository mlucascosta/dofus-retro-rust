//! The fight against a prism (spec 41 §35c): the prism as the lone fighter of team 1, the characters of its side joining it
//! as defenders during the placement.

use super::*;
use crate::monsters::{Look, Reward, Sheet};

/// Fight kind of a fight against a prism (the game's conquest fight).
pub const KIND_PRISM: i32 = 2;

/// The prism a fight is against: what its fighter line and the end of the fight need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrismFoe {
    /// Its number in the conquest (negative).
    pub id: i32,
    /// The side it holds the subarea for.
    pub side: u8,
    pub level: u32,
    /// The grade its honor gives it (the honor counts of the end read it).
    pub grade: u8,
    /// The subarea it holds.
    pub subarea: u32,
    /// The map and the cell it stands on.
    pub map: u32,
    pub cell: u32,
}

impl PrismFoe {
    /// Its name as the client reads it: one number for each side.
    pub fn name(&self) -> &'static str {
        if self.side == 1 {
            "1111"
        } else {
            "1112"
        }
    }

    /// Its sprite: one for each side.
    pub fn sprite(&self) -> u32 {
        if self.side == 1 {
            8101
        } else {
            8100
        }
    }

    /// Its resistance to each kind of damage and to the dodges: nine for each level.
    pub fn resistance(&self) -> i64 {
        i64::from(self.level) * 9
    }

    /// Its life: ten thousand for each level.
    pub fn life(&self) -> i64 {
        i64::from(self.level) * 10_000
    }

    /// Its fighter line (without `GM|`): the game's parts for a prism fighter (kind -2, sprite, level, three -1, the four
    /// zeros of the colors), then life, AP, MP, the five resistances, the two dodges and the team.
    pub fn line(&self, f: &Fighter) -> String {
        let mut parts = vec![
            format!("+{}", f.cell),
            "1".to_owned(),
            "0".to_owned(),
            f.id.to_string(),
            self.name().to_owned(),
            "-2".to_owned(),
            format!("{}^100", self.sprite()),
            self.level.to_string(),
            "-1;-1;-1".to_owned(),
            "0,0,0,0".to_owned(),
            f.max_life.to_string(),
            f.max_ap.to_string(),
            f.max_mp.to_string(),
        ];
        parts.extend(std::iter::repeat_n(self.resistance().to_string(), 7));
        parts.push(f.team.to_string());
        parts.join(";")
    }
}

/// The sheet the prism fights with: ten thousand life points for each level, six AP, no MP, no spells, nine percent of
/// resistance for each level, and nothing to give.
pub fn prism_sheet(level: u32) -> Sheet {
    let resistance = i64::from(level) * 9;
    Sheet {
        look: Look { monster: 0, grade: 0, figure: 8100, size: 100, colors: Default::default() },
        level,
        life: i64::from(level) * 10_000,
        ap: 6,
        mp: 0,
        initiative: 0,
        resistances: [resistance; 7],
        characteristics: None,
        numbers: None,
        spells: Vec::new(),
        reward: Reward::default(),
        drops: Vec::new(),
        ia: 0,
    }
}

impl Fight {
    /// The fight of the character `me` on `cell` against a prism standing on `foe.cell` (spec 41 §35c). The prism is the
    /// only fighter of team 1; it is not a monster (no template, no reward). None when no placement cell is left.
    pub fn against_prism(
        grid: &Grid,
        me: i64,
        cell: i32,
        hero: Hero,
        foe: PrismFoe,
        candidates: &[i32],
    ) -> Option<Fight> {
        let sheet = prism_sheet(foe.level);
        let mut fight = Fight::new(grid, me, cell, foe.cell as i32, hero, &[(0, 0, sheet)], candidates)?;
        for f in fight.fighters.iter_mut().filter(|f| f.team == 1) {
            f.template = None;
        }
        fight.monster_looks.clear();
        fight.prism = Some(foe);
        Some(fight)
    }

    /// Whether the side of a character may join the team `team` of a fight against a prism: the prism's side takes the
    /// prism's team, anybody else the other one (a neutral too).
    pub fn prism_joinable_by(&self, team: u8, side: u8) -> bool {
        self.prism.as_ref().is_none_or(|p| (team == 1) == (side == p.side))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::test_support::*;

    fn foe(level: u32) -> PrismFoe {
        PrismFoe { id: -105, side: 2, level, grade: 1, subarea: 600, map: 1, cell: 150 }
    }

    #[test]
    fn the_prism_is_the_lone_fighter_of_team_1_with_ten_thousand_life_for_each_level() {
        let g = grid();
        let fight = Fight::against_prism(&g, 1, 200, hero(), foe(3), &cells()).unwrap();
        assert_eq!(fight.kind(), KIND_PRISM);
        let team1: Vec<&Fighter> = fight.fighters.iter().filter(|f| f.team == 1).collect();
        assert_eq!(team1.len(), 1);
        assert_eq!((team1[0].max_life, team1[0].max_ap, team1[0].max_mp, team1[0].template), (30_000, 6, 0, None));
        assert_eq!(foe(3).resistance(), 27, "nine for each level");
        assert!(fight.collector.is_none() && fight.pvp.is_none());
    }

    #[test]
    fn the_prism_line_has_the_game_parts_and_the_name_and_sprite_of_its_side() {
        let g = grid();
        let fight = Fight::against_prism(&g, 1, 200, hero(), foe(1), &cells()).unwrap();
        let prism = fight.fighters.iter().find(|f| f.team == 1).unwrap();
        let line = fight.prism.as_ref().unwrap().line(prism);
        assert!(line.contains(";1112;-2;8100^100;1;-1;-1;-1;0,0,0,0;10000;6;0;9;9;9;9;9;9;9;1"), "{line}");
        let other = PrismFoe { side: 1, ..foe(1) };
        assert_eq!((other.name(), other.sprite()), ("1111", 8101));
    }

    #[test]
    fn the_prism_side_takes_the_prism_team_and_anybody_else_the_attackers() {
        let g = grid();
        let fight = Fight::against_prism(&g, 1, 200, hero(), foe(1), &cells()).unwrap();
        assert!(fight.prism_joinable_by(1, 2) && !fight.prism_joinable_by(1, 1) && !fight.prism_joinable_by(1, 0));
        assert!(fight.prism_joinable_by(0, 1) && fight.prism_joinable_by(0, 0) && !fight.prism_joinable_by(0, 2));
    }
}
