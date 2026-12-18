//! The fights between characters (spec 41 §29): a duel (kind 0) and an attack between sides (kind 1). Two characters are the
//! two teams; nothing is a monster, so nothing is dropped and no experience is given. The end shows honor and dishonor in
//! the attack (`PvpEnding`) and the plain bars in the duel.

use super::*;
use crate::monsters::Sheet;
use crate::pvp::PvpKind;

/// What the entry of a character in the end of an alignment fight shows (spec 41 §29): the honor bar after the fight, the
/// honor and the dishonor it moved, its grade and its dishonor. None of it in a duel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HonorEnd {
    /// Where the grade of the character starts, and where the next one does (0 and 0 for a neutral character).
    pub min: u32,
    pub max: u32,
    pub honor: u32,
    pub won: i32,
    pub grade: u8,
    pub dishonor: u32,
    pub dishonor_won: i32,
}

/// The entry of one character of a fight between characters: who it is after the fight, whether its side won, and the
/// honor of an attack (None in a duel).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PvpEnding {
    pub hero: i64,
    pub who: Who,
    pub won: bool,
    pub honor: Option<HonorEnd>,
}

impl Fight {
    /// The fight of `first` against `second`, characters given as (id, cell, sheet): `first` is team 0 and plays first (no
    /// initiative in the sheets yet), `second` is team 1. `candidates` are the placement cells of the map when it has no
    /// cells of its own. None when no placement cell is left.
    pub fn between_players(
        kind: PvpKind,
        grid: &Grid,
        first: (i64, i32, Hero),
        second: (i64, i32, Hero),
        candidates: &[i32],
        map_places: Option<&[Vec<i32>; 2]>,
    ) -> Option<Fight> {
        let (a, a_cell, a_hero) = first;
        let (b, b_cell, b_hero) = second;
        // the second team is built as a group of one stand-in monster, which the second character takes the place of
        let stand_in = Sheet { life: 1, ..crate::fight::collector::collector_sheet(1, Vec::new()) };
        let mut fight = Fight::new_on(grid, a, a_cell, b_cell, a_hero, &[(0, 0, stand_in)], candidates, map_places)?;
        let cell = nearest(grid, b_cell, &fight.places[1], 1).first().copied()?;
        let me = &mut fight.fighters[1];
        me.id = b;
        me.life = b_hero.life;
        me.max_life = b_hero.max_life;
        me.ap = b_hero.ap;
        me.max_ap = b_hero.ap;
        me.mp = b_hero.mp;
        me.max_mp = b_hero.mp;
        me.cell = cell;
        me.spells = Vec::new();
        me.stats = b_hero.stats.clone();
        me.template = None;
        me.ia = 0;
        fight.foes.clear();
        fight.drops.clear();
        fight.monster_looks.clear();
        fight.heroes = vec![a, b];
        fight.order = vec![a, b];
        fight.hero_lines.insert(b, b_hero.line.clone());
        fight.class_mods.insert(b, b_hero.class_mods.clone());
        if let Some(weapon) = &b_hero.weapon {
            fight.weapons.insert(b, weapon.clone());
        }
        fight.prospects.push((b, b_hero.prospecting));
        fight.pvp = Some(kind);
        Some(fight)
    }

    /// The team of the character `hero` (0 for one that is not in the fight).
    pub fn team_of_hero(&self, hero: i64) -> u8 {
        self.team_of(hero)
    }

    /// `GP`: the placement cells of both teams, and the team of `hero`.
    pub fn places_of(&self, hero: i64) -> ServerMessage {
        let cells = |v: &[i32]| v.iter().map(|&c| CellId(c as u16)).collect();
        let teams = [cells(&self.places[0]), cells(&self.places[1])];
        ServerMessage::FightPlaces(FightPlaces { teams, my_team: self.team_of(hero) })
    }

    /// True when the side of `hero` lost the fight (nothing while both sides have a fighter alive).
    pub fn hero_lost(&self, hero: i64) -> bool {
        self.outcome().is_some_and(|winner| winner != self.team_of(hero))
    }

    /// The end of a fight between characters (`GE`): the header names the fight kind, then the entry of each character, the
    /// winners' first. An attack carries the honor columns of the game (19 fields, spec 41 §29); in a duel the winner has
    /// the plain entry and the loser the one of the game with no figure and no gains.
    pub fn pvp_end_for(&self, me: i64, endings: &[PvpEnding]) -> ServerMessage {
        let duration = i64::from(self.actions) * 1000;
        let kind = self.pvp.map_or_else(|| self.kind(), PvpKind::number);
        let line = |e: &PvpEnding| -> String {
            let dead = u8::from(!self.alive(e.hero));
            let who = &e.who;
            let situation = if e.won { 2 } else { 0 };
            match (&e.honor, e.won) {
                (Some(h), _) => format!(
                    "{situation};{id};{name};{level};{figure};{dead};{min};{honor};{max};{won};{grade};{dishonor};{dishonor_won};;0;0;0;0;0|",
                    id = e.hero,
                    name = who.name,
                    level = who.level,
                    figure = who.figure,
                    min = h.min,
                    honor = h.honor,
                    max = h.max,
                    won = h.won,
                    grade = h.grade,
                    dishonor = h.dishonor,
                    dishonor_won = h.dishonor_won,
                ),
                (None, true) => format!(
                    "2;{id};{name};{level};{figure};{dead};{min};{xp};{max};0;;;;0|",
                    id = e.hero,
                    name = who.name,
                    level = who.level,
                    figure = who.figure,
                    min = who.xp_min,
                    xp = who.xp,
                    max = who.xp_max,
                ),
                (None, false) => format!(
                    "0;{id};{name};{level};;{dead};{min};{xp};{max};;;;|",
                    id = e.hero,
                    name = who.name,
                    level = who.level,
                    min = who.xp_min,
                    xp = who.xp,
                    max = who.xp_max,
                ),
            }
        };
        let mut sorted: Vec<&PvpEnding> = endings.iter().collect();
        sorted.sort_by_key(|e| !e.won);
        let entries: String = sorted.into_iter().map(line).collect();
        ServerMessage::FightEnded { duration_ms: Some(duration), raw: format!("{duration}|{me}|{kind}|{entries}") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::test_support::*;

    fn two(kind: PvpKind) -> (Grid, Fight) {
        let g = grid();
        let mut other = hero();
        other.line = HeroLine { name: "Rival".into(), level: 5, ..HeroLine::default() };
        let fight = Fight::between_players(kind, &g, (1, 200, hero()), (2, 202, other), &cells(), None).unwrap();
        (g, fight)
    }

    #[test]
    fn two_characters_are_the_two_teams_and_nothing_is_a_monster() {
        let (_, fight) = two(PvpKind::Aggression);
        assert_eq!(fight.heroes, vec![1, 2]);
        assert_eq!(fight.order, vec![1, 2], "the one who began plays first");
        assert_eq!((fight.team_of_hero(1), fight.team_of_hero(2)), (0, 1));
        assert!(fight.fighters.iter().all(|f| f.template.is_none() && f.ia == 0));
        assert_eq!(fight.fighters.len(), 2);
        assert_eq!(fight.fighters[1].cell, 202, "the second starts on the cell nearest to its own");
        assert!(fight.monster_looks.is_empty() && fight.foes.is_empty());
        assert_eq!(fight.gains(&[(1, 5), (2, 5)]), vec![Gain::default(); 2], "no experience from a character");
    }

    #[test]
    fn the_kind_and_the_join_follow_the_fight() {
        let (_, duel) = two(PvpKind::Challenge);
        let (_, attack) = two(PvpKind::Aggression);
        assert_eq!((duel.kind(), attack.kind()), (0, 1));
        let ServerMessage::FightJoined(join) = duel.join() else { panic!() };
        assert_eq!((join.cancel_button, join.duel, join.time_ms, join.kind), (true, true, 0, 0));
        let ServerMessage::FightJoined(join) = attack.join() else { panic!() };
        assert_eq!((join.cancel_button, join.duel, join.time_ms, join.kind), (false, true, PLACEMENT_MS, 1));
    }

    #[test]
    fn each_character_gets_the_places_with_its_own_team() {
        let (_, fight) = two(PvpKind::Challenge);
        let team = |hero| match fight.places_of(hero) {
            ServerMessage::FightPlaces(p) => p.my_team,
            other => panic!("{other:?}"),
        };
        assert_eq!((team(1), team(2)), (0, 1));
    }

    #[test]
    fn a_character_places_itself_only_inside_its_own_team() {
        let (_, mut fight) = two(PvpKind::Aggression);
        let mine = fight.places[0][1];
        let theirs = fight.places[1].iter().copied().find(|&c| c != fight.cell_of(2)).unwrap();
        assert!(fight.place(1, mine).is_some());
        assert_eq!(fight.place(1, theirs), None, "the other team's cell");
        assert!(fight.place(2, theirs).is_some());
        assert_eq!(fight.cell_of(2), theirs);
        assert_eq!(fight.place(2, mine), None);
    }

    #[test]
    fn the_fight_starts_when_both_are_ready_and_not_before() {
        let (_, mut fight) = two(PvpKind::Challenge);
        assert!(!fight.set_ready(1, true).iter().any(|m| matches!(m, ServerMessage::FightStarted)));
        let out = fight.set_ready(2, true);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::FightStarted)), "{out:?}");
        assert!(out.contains(&ServerMessage::TurnOrder(vec![1, 2])));
    }

    #[test]
    fn a_duel_never_starts_by_time_and_an_attack_does() {
        let (_, mut duel) = two(PvpKind::Challenge);
        let (_, mut attack) = two(PvpKind::Aggression);
        duel.start_placement(1_000);
        attack.start_placement(1_000);
        let late = 1_000 + PLACEMENT_MS as u64 + 1;
        assert!(!duel.placement_over(late), "a duel has no placement time");
        assert!(attack.placement_over(late));
    }

    #[test]
    fn a_side_with_no_fighter_alive_lost_and_the_other_won() {
        let (_, mut fight) = two(PvpKind::Aggression);
        assert!(!fight.hero_lost(1) && !fight.hero_lost(2), "nobody lost while both stand");
        set_life(&mut fight, 2, 0);
        assert_eq!(fight.outcome(), Some(0));
        assert!(!fight.hero_lost(1) && fight.hero_lost(2));
        let (_, mut fight) = two(PvpKind::Aggression);
        set_life(&mut fight, 1, 0);
        assert!(fight.hero_lost(1) && !fight.hero_lost(2), "the second team can win");
    }

    #[test]
    fn the_end_of_an_attack_has_the_honor_columns_and_reads_back() {
        let (_, mut fight) = two(PvpKind::Aggression);
        set_life(&mut fight, 2, 0);
        let columns =
            |won, grade| HonorEnd { min: 500, max: 1500, honor: 900, won, grade, dishonor: 3, dishonor_won: 0 };
        let endings = [
            PvpEnding { hero: 2, who: who(), won: false, honor: Some(columns(-95, 1)) },
            PvpEnding { hero: 1, who: who(), won: true, honor: Some(columns(120, 2)) },
        ];
        let ServerMessage::FightEnded { raw, .. } = fight.pvp_end_for(1, &endings) else { panic!() };
        let end = retro_protocol::fight::read_fight_end(&raw).expect("reads back");
        assert_eq!((end.kind, end.me), (1, 1));
        assert_eq!(
            end.entries.iter().map(|e| (e.situation, e.id)).collect::<Vec<_>>(),
            vec![(2, 1), (0, 2)],
            "winners first"
        );
        assert_eq!((end.entries[0].xp_won, end.entries[1].xp_won, end.entries[1].dead), (120, -95, true));
        assert_eq!(end.entries[0].pvp.as_ref().map(|p| (p.grade, p.dishonor)), Some((2, 3)));
    }

    #[test]
    fn the_end_of_a_duel_has_the_plain_winner_and_the_loser_without_gains() {
        let (_, mut fight) = two(PvpKind::Challenge);
        set_life(&mut fight, 1, 0);
        let endings = [
            PvpEnding { hero: 1, who: who(), won: false, honor: None },
            PvpEnding { hero: 2, who: who(), won: true, honor: None },
        ];
        let ServerMessage::FightEnded { raw, .. } = fight.pvp_end_for(2, &endings) else { panic!() };
        let end = retro_protocol::fight::read_fight_end(&raw).expect("reads back");
        assert_eq!((end.kind, end.entries.len()), (0, 2));
        assert_eq!((end.entries[0].situation, end.entries[0].id, end.entries[0].dead), (2, 2, false));
        assert_eq!((end.entries[1].situation, end.entries[1].id, end.entries[1].dead), (0, 1, true));
        assert!(end.entries.iter().all(|e| e.xp_won == 0 && e.kamas_won == 0 && e.pvp.is_none()), "{raw}");
    }

    #[test]
    fn a_map_with_placement_cells_places_each_character_inside_its_list() {
        let g = grid();
        let own = [vec![302, 300, 301], vec![150, 151, 152]];
        let fight =
            Fight::between_players(PvpKind::Aggression, &g, (1, 302, hero()), (2, 151, hero()), &cells(), Some(&own))
                .unwrap();
        assert_eq!((fight.cell_of(1), fight.cell_of(2)), (302, 151));
        assert_eq!(fight.places, own);
    }
}
