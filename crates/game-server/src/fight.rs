//! Fight against a monster group, first part (S8; spec 41 §4j): the start, the placement and the ready state. A
//! character that walks next to a group starts the fight with it: the group leaves the map, the character is told the
//! fight (`GJK`), the placement cells of both teams (`GP`) and the cells of the fighters (`GIC`). Each `Gp<cell>` moves the
//! character inside its team's cells; `GR1` marks it ready, and when it is ready the fight starts: `GIC`, `GS`, the turn
//! order (`GTL`), the fighters' states (`GTM`) and the first turn (`GTS`). Turns, spells and the end are not here yet.
//!
//! Values that are ours, not the reference server's (the pack has no fight places and the monster table has no life,
//! AP or MP): the placement cells are the nearest candidates to the character (team 0) and to the group (team 1), the
//! character has 50 life, 6 AP and 3 MP, a monster has 20 life plus 10 per level of its grade, 6 AP and 3 MP, and the
//! turn lasts 30 seconds, the placement 45 seconds.

use retro_protocol::fight::{FightJoin, FightPlaces, FighterTurnState};
use retro_protocol::ids::CellId;
use retro_protocol::ServerMessage;
use std::collections::BTreeMap;

/// Cells a team may be placed on, besides the one it starts from (our rule).
const PLACES_PER_TEAM: usize = 7;
/// Placement time shown to the client, in milliseconds (our value).
pub const PLACEMENT_MS: i64 = 45_000;
/// Turn time shown to the client, in milliseconds (our value).
pub const TURN_MS: i64 = 30_000;
/// Fight kind of a fight against monsters on the reference server.
pub const KIND_MONSTERS: i32 = 4;
/// Id of the first monster of a fight; the next ones count down (negative, so they never clash with a character).
pub const FIRST_MONSTER_ID: i64 = -2000;
const CHARACTER_LIFE: i64 = 50;
const CHARACTER_AP: i64 = 6;
const CHARACTER_MP: i64 = 3;
const MONSTER_AP: i64 = 6;
const MONSTER_MP: i64 = 3;

/// One fighter of the fight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fighter {
    pub id: i64,
    pub team: u8,
    pub life: i64,
    pub ap: i64,
    pub mp: i64,
    pub cell: i32,
}

/// A fight on the server: the fighters (the character first), the placement cells of both teams, and the ready state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// The character fighting.
    pub me: i64,
    pub fighters: Vec<Fighter>,
    pub places: [Vec<i32>; 2],
    pub started: bool,
}

/// Placement cells of a map: active, walkable outside fights, not on the edge, and not `blocked` (exits, NPCs, the group).
pub fn placement_cells(grid: &retro_game::grid::Grid, blocked: impl Fn(i32) -> bool) -> Vec<i32> {
    (0..grid.count() as i32)
        .filter(|&c| grid.cell(c).is_some_and(|g| g.active && g.movement >= 1) && !grid.on_edge(c) && !blocked(c))
        .collect()
}

/// The cells of `candidates` nearest to `from` (ties by cell number), at most `n`.
fn nearest(grid: &retro_game::grid::Grid, from: i32, candidates: &[i32], n: usize) -> Vec<i32> {
    let mut cells: Vec<i32> = candidates.to_vec();
    cells.sort_by_key(|&c| (grid.distance(from, c), c));
    cells.truncate(n);
    cells
}

impl Fight {
    /// The fight of the character `me` on `cell` against the group on `group_cell`, whose members are (monster, grade,
    /// level). `candidates` are the placement cells of the map. None when the group has no member or no cell is left.
    pub fn new(
        grid: &retro_game::grid::Grid,
        me: i64,
        cell: i32,
        group_cell: i32,
        members: &[(u32, u8, u32)],
        candidates: &[i32],
    ) -> Option<Fight> {
        if members.is_empty() {
            return None;
        }
        let mut team0 = vec![cell];
        let others: Vec<i32> = candidates.iter().copied().filter(|&c| c != cell).collect();
        team0.extend(nearest(grid, cell, &others, PLACES_PER_TEAM - 1));
        let left: Vec<i32> = candidates.iter().copied().filter(|c| !team0.contains(c)).collect();
        let team1 = nearest(grid, group_cell, &left, PLACES_PER_TEAM);
        if team1.is_empty() {
            return None;
        }
        let mut fighters =
            vec![Fighter { id: me, team: 0, life: CHARACTER_LIFE, ap: CHARACTER_AP, mp: CHARACTER_MP, cell }];
        for (i, (_, _, level)) in members.iter().take(team1.len()).enumerate() {
            fighters.push(Fighter {
                id: FIRST_MONSTER_ID - i as i64,
                team: 1,
                life: 20 + 10 * i64::from(*level),
                ap: MONSTER_AP,
                mp: MONSTER_MP,
                cell: team1[i],
            });
        }
        Some(Fight { me, fighters, places: [team0, team1], started: false })
    }

    /// `GJK`: the character joined the fight, in the placement phase.
    pub fn join(&self) -> ServerMessage {
        ServerMessage::FightJoined(FightJoin {
            state: 2,
            cancel_button: true,
            duel: false,
            spectator: false,
            time_ms: PLACEMENT_MS,
            kind: KIND_MONSTERS,
        })
    }

    /// `GP`: the placement cells of both teams, and the team of the character.
    pub fn places(&self) -> ServerMessage {
        let cells = |v: &[i32]| v.iter().map(|&c| CellId(c as u16)).collect();
        ServerMessage::FightPlaces(FightPlaces { teams: [cells(&self.places[0]), cells(&self.places[1])], my_team: 0 })
    }

    /// `GIC`: the cell of every fighter.
    pub fn positions(&self) -> ServerMessage {
        ServerMessage::FightCells(self.fighters.iter().map(|f| (f.id, CellId(f.cell as u16))).collect())
    }

    /// `GTM`: life, AP, MP and cell of every fighter.
    pub fn states(&self) -> ServerMessage {
        ServerMessage::FighterStates(
            self.fighters
                .iter()
                .map(|f| FighterTurnState::Alive {
                    id: f.id,
                    life: f.life,
                    ap: f.ap,
                    mp: f.mp,
                    cell: Some(CellId(f.cell as u16)),
                    max_life: f.life,
                })
                .collect(),
        )
    }

    /// `Gp<cell>`: the character moves to a free cell of its team during the placement. Anything else is ignored (None).
    pub fn place(&mut self, cell: i32) -> Option<ServerMessage> {
        if self.started || !self.places[0].contains(&cell) {
            return None;
        }
        if self.fighters.iter().any(|f| f.id != self.me && f.cell == cell) {
            return None;
        }
        let me = self.fighters.iter_mut().find(|f| f.id == self.me)?;
        me.cell = cell;
        Some(ServerMessage::FightCells(vec![(self.me, CellId(cell as u16))]))
    }

    /// `GR1` / `GR0`: the character is (not) ready. Ready starts the fight: the answers are the ready state, the
    /// positions, `GS`, the turn order, the states and the first turn (`GTS`). Not ready answers the ready state only;
    /// after the start nothing is answered.
    pub fn set_ready(&mut self, ready: bool) -> Vec<ServerMessage> {
        if self.started {
            return Vec::new();
        }
        let mut messages = vec![ServerMessage::FighterReady { ready, id: self.me }];
        if !ready {
            return messages;
        }
        self.started = true;
        let order: Vec<i64> = self.fighters.iter().map(|f| f.id).collect();
        messages.push(self.positions());
        messages.push(ServerMessage::FightStarted);
        messages.push(ServerMessage::TurnOrder(order.clone()));
        messages.push(self.states());
        if let Some(first) = order.first() {
            messages.push(ServerMessage::TurnStarted { id: *first, time_ms: TURN_MS });
        }
        messages
    }

    /// Cell of every fighter by id.
    pub fn cells(&self) -> BTreeMap<i64, i32> {
        self.fighters.iter().map(|f| (f.id, f.cell)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_game::grid::{Grid, GridCell};

    fn grid() -> Grid {
        Grid { width: 15, height: 17, cells: vec![GridCell { active: true, movement: 2, ..Default::default() }; 510] }
    }

    /// Placement cells of the open grid: every cell but the edge.
    fn cells() -> Vec<i32> {
        placement_cells(&grid(), |_| false)
    }

    const MEMBERS: [(u32, u8, u32); 2] = [(9001, 1, 3), (9002, 1, 4)];

    #[test]
    fn the_character_starts_on_its_cell_and_the_team_has_its_cells_first() {
        let fight = Fight::new(&grid(), 1, 200, 150, &MEMBERS, &cells()).unwrap();
        assert_eq!(fight.places[0][0], 200);
        assert!(fight.places[0].len() <= PLACES_PER_TEAM);
        assert!(fight.places[1].iter().all(|c| !fight.places[0].contains(c)), "teams share a cell");
        assert_eq!(fight.fighters[0], Fighter { id: 1, team: 0, life: 50, ap: 6, mp: 3, cell: 200 });
    }

    #[test]
    fn monsters_take_a_cell_of_the_second_team_with_life_from_their_level() {
        let fight = Fight::new(&grid(), 1, 200, 150, &MEMBERS, &cells()).unwrap();
        let monsters: Vec<_> = fight.fighters[1..].iter().map(|f| (f.id, f.team, f.life, f.cell)).collect();
        assert_eq!(monsters.len(), 2);
        assert_eq!(monsters[0], (FIRST_MONSTER_ID, 1, 50, fight.places[1][0]));
        assert_eq!(monsters[1], (FIRST_MONSTER_ID - 1, 1, 60, fight.places[1][1]));
    }

    #[test]
    fn no_members_or_no_cell_for_the_second_team_is_no_fight() {
        assert!(Fight::new(&grid(), 1, 200, 150, &[], &cells()).is_none());
        assert!(Fight::new(&grid(), 1, 200, 150, &MEMBERS, &[200]).is_none());
    }

    #[test]
    fn placing_moves_the_character_inside_its_team_only() {
        let mut fight = Fight::new(&grid(), 1, 200, 150, &MEMBERS, &cells()).unwrap();
        let mine = fight.places[0][1];
        assert_eq!(fight.place(mine), Some(ServerMessage::FightCells(vec![(1, CellId(mine as u16))])));
        assert_eq!(fight.cells()[&1], mine);
        assert_eq!(fight.place(fight.places[1][0]), None, "other team's cell");
        let monster_cell = fight.places[1][0];
        assert_eq!(fight.place(monster_cell), None, "cell of a monster");
    }

    #[test]
    fn ready_starts_the_fight_once_and_nothing_moves_after() {
        let mut fight = Fight::new(&grid(), 1, 200, 150, &MEMBERS, &cells()).unwrap();
        assert_eq!(fight.set_ready(false), vec![ServerMessage::FighterReady { ready: false, id: 1 }]);
        let started = fight.set_ready(true);
        assert_eq!(started[0], ServerMessage::FighterReady { ready: true, id: 1 });
        assert!(matches!(started[1], ServerMessage::FightCells(_)));
        assert_eq!(started[2], ServerMessage::FightStarted);
        assert_eq!(started[3], ServerMessage::TurnOrder(vec![1, FIRST_MONSTER_ID, FIRST_MONSTER_ID - 1]));
        assert!(matches!(started[4], ServerMessage::FighterStates(ref v) if v.len() == 3));
        assert_eq!(started[5], ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS });
        assert!(fight.set_ready(true).is_empty());
        assert_eq!(fight.place(fight.places[0][1]), None);
    }
}
