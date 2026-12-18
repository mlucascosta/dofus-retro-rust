//! What the chief of a team may set before and during a fight (spec 41 §30): block the joiners, let in only its party,
//! ask for help, block the spectators; and what the map may ask about the fights on it (the list and the details). Also
//! the leaving of a fight in its placement (`GQ`). Pure rules on the fight: the session sends the packets.

use super::*;
use retro_protocol::fight::{FightDetails, FightListing, TeamListing};

/// The options one team's chief set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TeamOptions {
    /// `fN`: nobody else may join the team.
    pub block_joiners: bool,
    /// `fP`: only the members of the chief's party may join the team.
    pub party_only: bool,
    /// `fH`: the team asks the map for help.
    pub ask_help: bool,
}

/// The options of a fight: one set per team, and the spectator block (`fS`) that belongs to the fight.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FightOptions {
    pub teams: [TeamOptions; 2],
    pub block_spectators: bool,
}

/// One of the four options, as the packets name it (`fN`, `fP`, `fH`, `fS`; `A`, `P`, `H`, `S` in `Go`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FightOption {
    BlockJoiners,
    PartyOnly,
    AskHelp,
    BlockSpectators,
}

impl FightOption {
    /// The letter `Go` carries.
    pub fn letter(self) -> char {
        match self {
            FightOption::BlockJoiners => 'A',
            FightOption::PartyOnly => 'P',
            FightOption::AskHelp => 'H',
            FightOption::BlockSpectators => 'S',
        }
    }

    /// The `Im` notice the team hears when the option goes on, then when it goes off. Spectators are told to the whole
    /// fight (with the name of the chief), not by this table.
    pub fn notices(self) -> (&'static str, &'static str) {
        match self {
            FightOption::BlockJoiners => ("095", "096"),
            FightOption::PartyOnly => ("093", "094"),
            FightOption::AskHelp => ("0103", "0104"),
            FightOption::BlockSpectators => ("040", "039"),
        }
    }
}

/// Where a character stands when it leaves a fight in placement (`GQ`), and what follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Departure {
    /// The chief left: the fight is cancelled for everyone.
    Cancelled,
    /// A character of the team left, or the chief expelled it.
    Left(i64),
}

/// The begin time of a fight in the list of its map: the clock reading plus the raw offset of the host zone, in
/// milliseconds (the game adds it to the start time, with no daylight saving).
pub fn listed_begin(clock_ms: u64, offset_hours: i32) -> i64 {
    clock_ms as i64 + i64::from(offset_hours) * 3_600_000
}

impl Fight {
    /// The chief of `team`: the first character of it (the one that opened the fight, or that was attacked). None for a
    /// team of monsters.
    pub fn chief(&self, team: u8) -> Option<i64> {
        self.heroes.iter().copied().find(|&h| self.team_of(h) == team)
    }

    /// The characters of `team`, in the order they joined.
    pub fn team_heroes(&self, team: u8) -> Vec<i64> {
        self.heroes.iter().copied().filter(|&h| self.team_of(h) == team).collect()
    }

    /// The character `hero` turns `option` on or off. Only the chief of a team sets its team's options and only a chief
    /// sets the spectators; None for anyone else. Returns the new value.
    pub fn toggle_option(&mut self, hero: i64, option: FightOption) -> Option<bool> {
        if self.chief(0) != Some(hero) && self.chief(1) != Some(hero) {
            return None;
        }
        let team = usize::from(self.team_of(hero));
        let flag = match option {
            FightOption::BlockJoiners => &mut self.options.teams[team].block_joiners,
            FightOption::PartyOnly => &mut self.options.teams[team].party_only,
            FightOption::AskHelp => &mut self.options.teams[team].ask_help,
            FightOption::BlockSpectators => &mut self.options.block_spectators,
        };
        *flag = !*flag;
        Some(*flag)
    }

    /// The entry of this fight in the list of its map (`fL`): `side_of` gives the alignment side of a character. The
    /// begin time is the one the fight really started, moved by the raw zone offset of the host as the game does (the
    /// placement's while the clock has not seen the start).
    pub fn listing(&self, id: i64, side_of: impl Fn(i64) -> i32) -> FightListing {
        let aggression = self.pvp == Some(crate::pvp::PvpKind::Aggression);
        let team = |t: u8| {
            let heroes = self.team_heroes(t);
            if heroes.is_empty() {
                let size = self.fighters.iter().filter(|f| f.team == t && f.summoner.is_none()).count();
                return TeamListing { kind: 1, alignment: 0, size: size as u32 };
            }
            let alignment = match (aggression, self.chief(t)) {
                (true, Some(chief)) => side_of(chief),
                _ => 0,
            };
            TeamListing { kind: 0, alignment, size: heroes.len() as u32 }
        };
        let started = self.started.then(|| {
            listed_begin(self.started_at.or(self.placement_since).unwrap_or(0), crate::gather::SERVER_UTC_OFFSET_HOURS)
        });
        FightListing { id, started, teams: [team(0), team(1)] }
    }

    /// Who is in each team (`fD`): `name_of` gives a character's name and level. A monster is named by its number.
    pub fn details(&self, id: i64, name_of: impl Fn(i64) -> Option<(String, i32)>) -> FightDetails {
        let mut monster_levels = self.foes.iter().map(|(level, _)| *level);
        let mut team = |t: u8| -> Vec<(String, i32)> {
            self.fighters
                .iter()
                .filter(|f| f.team == t && f.summoner.is_none())
                .filter_map(|f| {
                    if self.heroes.contains(&f.id) {
                        name_of(f.id)
                    } else {
                        let template = f.template?;
                        Some((template.to_string(), monster_levels.next().map_or(0, |l| l as i32)))
                    }
                })
                .collect()
        };
        let first = team(0);
        FightDetails { id, teams: [first, team(1)] }
    }

    /// The character `hero` takes itself out of the placement (it left, or its chief expelled it). False when the fight
    /// has started or it is not in it. Its cell is free again and it is no longer a turn of the order.
    pub fn remove_hero(&mut self, hero: i64) -> bool {
        if self.started || !self.heroes.contains(&hero) {
            return false;
        }
        self.heroes.retain(|&h| h != hero);
        self.fighters.retain(|f| f.id != hero);
        self.order.retain(|&h| h != hero);
        self.prospects.retain(|&(h, _)| h != hero);
        self.ready.retain(|&h| h != hero);
        self.hero_lines.remove(&hero);
        self.class_mods.remove(&hero);
        self.weapons.remove(&hero);
        true
    }

    /// What `GQ` does for `hero` in the placement, with `target` the character the chief expels. None when it does
    /// nothing: the fight started, the character is not in it, or an expulsion by someone who is not the chief of the
    /// team of the target (a chief cannot be expelled, nor can the one who expels itself).
    pub fn leave_placement(&mut self, hero: i64, target: Option<i64>) -> Option<Departure> {
        if self.started || !self.heroes.contains(&hero) {
            return None;
        }
        let chief = self.chief(self.team_of(hero)) == Some(hero);
        match target {
            Some(t) => {
                let allowed = chief
                    && t != hero
                    && self.heroes.contains(&t)
                    && self.team_of(t) == self.team_of(hero)
                    && self.chief(self.team_of(t)) != Some(t);
                (allowed && self.remove_hero(t)).then_some(Departure::Left(t))
            }
            None if chief => Some(Departure::Cancelled),
            None => self.remove_hero(hero).then_some(Departure::Left(hero)),
        }
    }
}

impl Fight {
    /// Everyone who hears what happens in the fight: the characters fighting, then those watching.
    pub fn audience(&self) -> Vec<i64> {
        self.heroes.iter().chain(self.spectators.iter()).copied().collect()
    }

    /// What a character that comes to watch a fight that started gets (`GA903<fight>`): the join as a spectator, the
    /// start, the fighters, the turn order and the turn that is open. A fight that has not started or whose chiefs
    /// blocked the spectators refuses (`Im157`).
    pub fn spectate_messages(&self) -> Option<Vec<ServerMessage>> {
        if !self.started || self.options.block_spectators || self.outcome().is_some() {
            return None;
        }
        let join = ServerMessage::FightJoined(retro_protocol::fight::FightJoin {
            state: 3,
            cancel_button: false,
            duel: false,
            spectator: true,
            time_ms: 0,
            kind: self.kind(),
        });
        let mut out =
            vec![join, ServerMessage::FightStarted, self.gm_packet(), ServerMessage::TurnOrder(self.order.clone())];
        if let Some(&id) = self.order.get(self.current) {
            out.push(ServerMessage::TurnStarted { id, time_ms: TURN_MS });
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::test_support::*;

    fn against_monsters() -> Fight {
        Fight::new(&grid(), 1, 200, 150, hero(), &members(), &cells()).unwrap()
    }

    #[test]
    fn a_started_fight_can_be_watched_until_the_spectators_are_blocked() {
        let mut fight = against_monsters();
        assert!(fight.spectate_messages().is_none(), "a fight in its placement cannot be watched");
        fight.set_ready(1, true);
        let seen = fight.spectate_messages().expect("started");
        let ServerMessage::FightJoined(join) = &seen[0] else { panic!("the join comes first") };
        assert!(join.spectator && join.state == 3 && !join.cancel_button);
        assert!(seen.iter().any(|m| matches!(m, ServerMessage::TurnStarted { .. })));
        fight.toggle_option(1, FightOption::BlockSpectators);
        assert!(fight.spectate_messages().is_none());
        fight.spectators.push(9);
        assert_eq!(fight.audience(), vec![1, 9]);
    }

    #[test]
    fn only_the_chief_of_a_team_sets_its_options_and_each_option_flips() {
        let mut fight = against_monsters();
        assert_eq!(fight.chief(0), Some(1));
        assert_eq!(fight.chief(1), None, "a team of monsters has no chief");
        assert_eq!(fight.toggle_option(9, FightOption::BlockJoiners), None);
        assert_eq!(fight.toggle_option(1, FightOption::BlockJoiners), Some(true));
        assert_eq!(fight.toggle_option(1, FightOption::PartyOnly), Some(true));
        assert_eq!(fight.toggle_option(1, FightOption::AskHelp), Some(true));
        assert_eq!(fight.toggle_option(1, FightOption::BlockSpectators), Some(true));
        assert!(
            fight.options.teams[0].block_joiners
                && fight.options.teams[0].party_only
                && fight.options.teams[0].ask_help
        );
        assert!(!fight.options.teams[1].block_joiners);
        assert_eq!(fight.toggle_option(1, FightOption::BlockJoiners), Some(false));
        assert_eq!(FightOption::BlockSpectators.letter(), 'S');
    }

    #[test]
    fn the_listed_begin_adds_the_raw_offset_of_the_host_zone() {
        assert_eq!(listed_begin(1_000_000, 0), 1_000_000);
        assert_eq!(listed_begin(10_000_000, -3), 10_000_000 - 10_800_000);
        assert_eq!(listed_begin(0, 2), 7_200_000);
    }

    #[test]
    fn a_fight_against_monsters_lists_a_team_of_monsters_and_names_them_by_number() {
        let fight = against_monsters();
        let listing = fight.listing(4, |_| 0);
        assert_eq!(listing.id, 4);
        assert_eq!(listing.started, None);
        assert_eq!(listing.teams[0], TeamListing { kind: 0, alignment: 0, size: 1 });
        assert_eq!((listing.teams[1].kind, listing.teams[1].size), (1, members().len() as u32));
        let details = fight.details(4, |id| (id == 1).then(|| ("Bow".to_owned(), 7)));
        assert_eq!(details.teams[0], vec![("Bow".to_owned(), 7)]);
        assert_eq!(details.teams[1].len(), members().len());
        assert!(details.teams[1].iter().all(|(name, _)| name.parse::<u32>().is_ok()), "{details:?}");
    }

    #[test]
    fn leaving_the_placement_follows_the_chief_and_the_team() {
        let mut fight = against_monsters();
        assert!(fight.join_hero(2, hero()).is_some());
        // a member leaves by itself; the chief cannot be expelled; nobody expels from the other team
        assert_eq!(fight.leave_placement(1, Some(1)), None);
        assert_eq!(fight.leave_placement(2, Some(1)), None);
        assert_eq!(fight.leave_placement(1, Some(9)), None);
        assert_eq!(fight.leave_placement(2, None), Some(Departure::Left(2)));
        assert_eq!(
            (fight.heroes.clone(), fight.order.contains(&2), fight.fighters.iter().any(|f| f.id == 2)),
            (vec![1], false, false)
        );
        assert!(fight.join_hero(3, hero()).is_some());
        assert_eq!(fight.leave_placement(1, Some(3)), Some(Departure::Left(3)));
        assert_eq!(fight.leave_placement(1, None), Some(Departure::Cancelled));
        assert_eq!(fight.leave_placement(7, None), None);
        // once started nothing leaves
        fight.set_ready(1, true);
        assert!(fight.started);
        assert_eq!(fight.leave_placement(1, None), None);
        assert!(!fight.remove_hero(1));
    }
}
