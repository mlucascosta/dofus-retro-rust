//! Fight against a monster group (S8; spec 41 §4j and §4k). The character walks next to a group and the fight starts:
//! the group leaves the map, the character is told the fight (`GJK`), the placement cells (`GP`) and the fighters'
//! cells (`GIC`). Each `Gp<cell>` moves the character inside its team's cells; `GR1` marks it ready, and when it is
//! ready the fight starts: `GIC`, `GS`, the turn order (`GTL`), the fighters' states (`GTM`) and the first turn (`GTS`).
//! Then, turn by turn: the character walks (`GA001`, `GA;129` for the MP spent), casts (`GA300`), passes (`Gt`); a
//! monster walks next to the character and hits it (`GA;100`), then its turn ends (`GTF`). A team with no fighter alive
//! ends the fight (`GE`); the character goes back to its map.
//!
//! Values that are ours, not the reference server's (the pack has no fight places and the monster table has no life,
//! AP or MP): the placement cells are the nearest candidates to the character (team 0) and to the group (team 1), the
//! character has 50 life, 6 AP and 3 MP, a monster has 20 life plus 10 per level of its grade, 6 AP and 3 MP, and the
//! turn lasts 30 seconds, the placement 45 seconds. Our fight rules (spec 41 §4k): adjacency is the diagonal neighbour
//! (the reference fight grid has only the diagonal steps); a spell without a spell folder costs 3 AP, hits for 10 life at a distance of 1 to 6
//! cells; with `--spells` it takes the cost, range and damage of its level (spec 41 §4l); a monster hits for 5 life, costs no AP and moves with its MP; a fighter at 0 life
//! is dead (`GTM ;1`, the reference action 103 was not found, so it is not sent).

use crate::spells::{self, Effect, SpellTable, Starting};
use retro_game::grid::Grid;
use retro_game::pathfinding::{compress, expand, find_path, PathOptions};
use retro_protocol::fight::{FightAction, FightJoin, FightPlaces, FighterTurnState};
use retro_protocol::ids::CellId;
use retro_protocol::path::{encode_cell, MovePath};
use retro_protocol::ServerMessage;
use std::collections::{BTreeMap, HashSet};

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
/// AP cost of a spell (our value).
pub const SPELL_AP: i64 = 3;
/// Life taken by a spell (our value, fixed).
pub const SPELL_DAMAGE: i64 = 10;
/// Farthest cell distance a spell reaches (our value).
pub const SPELL_RANGE: i32 = 6;
/// Life taken by a monster hit (our value, fixed).
pub const MONSTER_DAMAGE: i64 = 5;
/// Spell level sent in the action (our value; spell tables are not used yet).
const SPELL_LEVEL: u8 = 1;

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

/// A fight on the server: the fighters (the character first), the placement cells of both teams, the ready state, and
/// the turns (`order` and `current`, the index of the fighter who plays).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// The character fighting.
    pub me: i64,
    pub fighters: Vec<Fighter>,
    pub places: [Vec<i32>; 2],
    pub started: bool,
    /// Turn order: fighter ids.
    pub order: Vec<i64>,
    /// Index in `order` of the fighter who plays.
    pub current: usize,
    /// Number of the next action sequence (`GA<n>`).
    actions: u32,
}

/// Placement cells of a map: active, walkable outside fights, not on the edge, and not `blocked` (exits, NPCs, the group).
pub fn placement_cells(grid: &Grid, blocked: impl Fn(i32) -> bool) -> Vec<i32> {
    (0..grid.count() as i32)
        .filter(|&c| grid.cell(c).is_some_and(|g| g.active && g.movement >= 1) && !grid.on_edge(c) && !blocked(c))
        .collect()
}

/// The cells of `candidates` nearest to `from` (ties by cell number), at most `n`.
fn nearest(grid: &Grid, from: i32, candidates: &[i32], n: usize) -> Vec<i32> {
    let mut cells: Vec<i32> = candidates.to_vec();
    cells.sort_by_key(|&c| (grid.distance(from, c), c));
    cells.truncate(n);
    cells
}

/// Two cells next to each other in the fight grid (the diagonal steps).
fn adjacent(grid: &Grid, a: i32, b: i32) -> bool {
    (0..8u8).any(|d| grid.neighbor(a, d, true) == b)
}

/// `GA<n>;<kind>;...` for a fight action.
fn game(action: Option<u32>, fight_action: FightAction) -> ServerMessage {
    let (kind, fields) = fight_action.write();
    ServerMessage::GameAction { action, kind, fields }
}

fn refused() -> Vec<ServerMessage> {
    vec![ServerMessage::ActionRefused]
}

impl Fight {
    /// The fight of the character `me` on `cell` against the group on `group_cell`, whose members are (monster, grade,
    /// level). `candidates` are the placement cells of the map. None when the group has no member or no cell is left.
    pub fn new(
        grid: &Grid,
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
        let order = fighters.iter().map(|f| f.id).collect();
        Some(Fight { me, fighters, places: [team0, team1], started: false, order, current: 0, actions: 1 })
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

    /// `GTM`: life, AP, MP and cell of every fighter; a fighter at 0 life is dead.
    pub fn states(&self) -> ServerMessage {
        ServerMessage::FighterStates(
            self.fighters
                .iter()
                .map(|f| {
                    if f.life <= 0 {
                        FighterTurnState::Dead(f.id)
                    } else {
                        FighterTurnState::Alive {
                            id: f.id,
                            life: f.life,
                            ap: f.ap,
                            mp: f.mp,
                            cell: Some(CellId(f.cell as u16)),
                            max_life: f.life.max(CHARACTER_LIFE),
                        }
                    }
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
        messages.push(self.positions());
        messages.push(ServerMessage::FightStarted);
        messages.push(ServerMessage::TurnOrder(self.order.clone()));
        messages.push(self.states());
        if let Some(first) = self.order.first() {
            messages.push(ServerMessage::TurnStarted { id: *first, time_ms: TURN_MS });
        }
        messages
    }

    /// Cell of every fighter by id.
    pub fn cells(&self) -> BTreeMap<i64, i32> {
        self.fighters.iter().map(|f| (f.id, f.cell)).collect()
    }

    /// Cell of the fighter `id` (-1 when there is none).
    pub fn cell_of(&self, id: i64) -> i32 {
        self.fighters.iter().find(|f| f.id == id).map_or(-1, |f| f.cell)
    }

    /// True while the fighter `id` has life.
    fn alive(&self, id: i64) -> bool {
        self.fighters.iter().any(|f| f.id == id && f.life > 0)
    }

    /// The team that won (0 the character's, 1 the monsters'), None while both teams have a fighter alive.
    pub fn outcome(&self) -> Option<u8> {
        let alive = |team: u8| self.fighters.iter().any(|f| f.team == team && f.life > 0);
        if !alive(0) {
            Some(1)
        } else if !alive(1) {
            Some(0)
        } else {
            None
        }
    }

    /// The end of the fight (`GE<time>|<character>|0|`, the reference header; the team lists are not sent). Time is
    /// our value: 1 s per action sequence.
    pub fn end(&self) -> ServerMessage {
        let duration = i64::from(self.actions) * 1000;
        ServerMessage::FightEnded { duration_ms: Some(duration), raw: format!("{duration}|{}|0|", self.me) }
    }

    /// True when it is the character's turn in a fight that goes on.
    fn is_my_turn(&self) -> bool {
        self.started && self.outcome().is_none() && self.order.get(self.current) == Some(&self.me)
    }

    fn next_action(&mut self) -> u32 {
        let n = self.actions;
        self.actions += 1;
        n
    }

    fn fighter_mut(&mut self, id: i64) -> Option<&mut Fighter> {
        self.fighters.iter_mut().find(|f| f.id == id)
    }

    /// Cells taken by the living fighters, except `skip` (the one walking) and `keep` (the target).
    fn occupied(&self, skip: i64, keep: i64) -> HashSet<i32> {
        self.fighters.iter().filter(|f| f.life > 0 && f.id != skip && f.id != keep).map(|f| f.cell).collect()
    }

    /// `GA001<path>` of the character in its turn: the path must be walked in the fight directions, reach no cell with
    /// another fighter, and cost no more MP than the character has. Answered with the walk (`GA<n>;1`) and the MP spent
    /// (`GA;129`); the end of the walk is confirmed by the client (`GKK`). Refused with `GA;0` otherwise.
    pub fn walk(&mut self, grid: &Grid, path: &MovePath) -> Vec<ServerMessage> {
        if !self.is_my_turn() {
            return refused();
        }
        let from = self.cell_of(self.me);
        let Some(cells) = expand(grid, from, path, true) else { return refused() };
        let Some(&last) = cells.last() else { return refused() };
        let mp = self.fighters.iter().find(|f| f.id == self.me).map_or(0, |f| f.mp);
        let spent = cells.len() as i64;
        let occupied = self.occupied(self.me, self.me);
        if spent > mp || last == from || cells.iter().any(|c| occupied.contains(c) || !grid.walkable(*c, true)) {
            return refused();
        }
        let me = self.me;
        if let Some(f) = self.fighter_mut(me) {
            f.cell = last;
            f.mp -= spent;
        }
        let action = self.next_action();
        let notice = MovePath::read(&format!("a{}{path}", encode_cell(CellId(from as u16)))).unwrap_or_default();
        vec![
            ServerMessage::Movement { action, actor: me, path: notice },
            game(None, FightAction::Mp { target: me, delta: -spent }),
        ]
    }

    /// `Gt`: the character passes its turn. The others play in their order and the next turn of the character starts.
    pub fn pass(&mut self, grid: &Grid) -> Vec<ServerMessage> {
        if !self.is_my_turn() {
            return Vec::new();
        }
        let mut out = vec![ServerMessage::TurnFinished(self.me)];
        self.next_turn(grid, &mut out);
        out
    }

    /// `GA300<spell>;<cell>` of the character in its turn: the cell must hold a living monster, the spell must be one the
    /// character knows (`known`, its starting spells) with a level in `table`, the distance must be in its range and
    /// the character must have its AP. Costs the AP; its first direct damage effect takes life, drawn between the
    /// minimum and the maximum (see `spells::draw`). With an empty `table` (no spell folder), our values apply:
    /// [`SPELL_AP`], a range of 1 to [`SPELL_RANGE`], [`SPELL_DAMAGE`] life, and the spell is not checked.
    pub fn cast(
        &mut self,
        grid: &Grid,
        spell: u32,
        cell: i32,
        table: &SpellTable,
        known: &[Starting],
    ) -> Vec<ServerMessage> {
        if !self.is_my_turn() {
            return refused();
        }
        let me = self.me;
        let my_cell = self.cell_of(me);
        let my_ap = self.fighters.iter().find(|f| f.id == me).map_or(0, |f| f.ap);
        let target = self.fighters.iter().find(|f| f.team == 1 && f.life > 0 && f.cell == cell).map(|f| f.id);
        let distance = grid.distance(my_cell, cell);
        let Some(target) = target else { return refused() };
        let (level, cost, range, damage) = if table.is_empty() {
            let fixed = Effect { id: spells::DAMAGE_EFFECTS[4], min: SPELL_DAMAGE, max: SPELL_DAMAGE };
            (SPELL_LEVEL, SPELL_AP, 1..=SPELL_RANGE, Some(fixed))
        } else {
            let Some(start) = known.iter().find(|k| k.spell == spell) else { return refused() };
            let Some(l) = table.level(spell, start.level) else { return refused() };
            (start.level, l.ap, l.min_range..=l.max_range, l.damage())
        };
        if my_ap < cost || !range.contains(&distance) {
            return refused();
        }
        if let Some(f) = self.fighter_mut(me) {
            f.ap -= cost;
        }
        let n = self.next_action();
        let dealt = damage.map(|e| spells::draw(e, (u64::from(spell) << 32) ^ (cell as u64) << 16 ^ u64::from(n)));
        if let (Some(v), Some(f)) = (dealt, self.fighter_mut(target)) {
            f.life -= v;
        }
        let cast = FightAction::SpellCast {
            caster: me,
            spell,
            cell: CellId(cell as u16),
            animation: 0,
            level,
            critical: false,
        };
        let mut out = vec![ServerMessage::ActionStarted(me), game(Some(n), cast)];
        if let Some(v) = dealt {
            out.push(game(Some(n), FightAction::Life { source: me, target, delta: -v }));
        }
        out.push(game(Some(n), FightAction::Ap { target: me, delta: -cost }));
        out.push(self.states());
        out.push(ServerMessage::ActionFinishedBy { n: i64::from(n), id: me });
        out
    }

    /// Plays the turns after the one that just ended: the next living fighter gets its AP and MP back and its turn starts;
    /// a monster plays its turn at once (`monster_turn`) and its turn ends. Stops at the character's turn or at the end.
    fn next_turn(&mut self, grid: &Grid, out: &mut Vec<ServerMessage>) {
        loop {
            if self.outcome().is_some() {
                return;
            }
            let n = self.order.len();
            let next = (1..=n).map(|k| (self.current + k) % n).find(|&i| self.alive(self.order[i]));
            let Some(i) = next else { return };
            self.current = i;
            let id = self.order[i];
            let (ap, mp) = match self.fighters.iter().find(|f| f.id == id).map(|f| f.team) {
                Some(0) => (CHARACTER_AP, CHARACTER_MP),
                _ => (MONSTER_AP, MONSTER_MP),
            };
            if let Some(f) = self.fighter_mut(id) {
                f.ap = ap;
                f.mp = mp;
            }
            out.push(self.states());
            out.push(ServerMessage::TurnStarted { id, time_ms: TURN_MS });
            if id == self.me {
                return;
            }
            self.monster_turn(grid, id, out);
            if self.outcome().is_some() {
                return;
            }
            out.push(ServerMessage::TurnFinished(id));
        }
    }

    /// The turn of monster `id`: walks next to the character with its MP (`GA<n>;1` and `GA;129`), and when it is next
    /// to the character it hits it (`GA<n>;100`). Then the states and the end of the action sequence.
    fn monster_turn(&mut self, grid: &Grid, id: i64, out: &mut Vec<ServerMessage>) {
        let n = self.next_action();
        let me = self.me;
        out.push(ServerMessage::ActionStarted(id));
        let from = self.cell_of(id);
        if !adjacent(grid, from, self.cell_of(me)) {
            let steps = self.approach(grid, id);
            if let (false, Some(path)) = (steps.is_empty(), compress(grid, from, &steps, true)) {
                let spent = steps.len() as i64;
                let last = steps[steps.len() - 1];
                if let Some(f) = self.fighter_mut(id) {
                    f.cell = last;
                    f.mp -= spent;
                }
                let notice =
                    MovePath::read(&format!("a{}{path}", encode_cell(CellId(from as u16)))).unwrap_or_default();
                out.push(ServerMessage::Movement { action: n, actor: id, path: notice });
                out.push(game(None, FightAction::Mp { target: id, delta: -spent }));
            }
        }
        if adjacent(grid, self.cell_of(id), self.cell_of(me)) {
            if let Some(f) = self.fighter_mut(me) {
                f.life -= MONSTER_DAMAGE;
            }
            out.push(game(Some(n), FightAction::Life { source: id, target: me, delta: -MONSTER_DAMAGE }));
        }
        out.push(self.states());
        out.push(ServerMessage::ActionFinishedBy { n: i64::from(n), id });
    }

    /// The cells the monster `id` walks on its MP to get next to the character: the shortest path that avoids the
    /// other living fighters, cut at the MP or where the monster becomes adjacent. Empty when there is no way.
    fn approach(&self, grid: &Grid, id: i64) -> Vec<i32> {
        let from = self.cell_of(id);
        let target = self.cell_of(self.me);
        let mp = self.fighters.iter().find(|f| f.id == id).map_or(0, |f| f.mp).max(0) as usize;
        let options = PathOptions { in_fight: true, occupied: self.occupied(id, self.me), max_steps: None };
        let Some(path) = find_path(grid, from, target, &options) else { return Vec::new() };
        let mut walk = Vec::new();
        for c in path {
            if walk.len() >= mp {
                break;
            }
            walk.push(c);
            if adjacent(grid, c, target) {
                break;
            }
        }
        walk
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

    /// A started fight of the character (id 1, cell 200) against two monsters, its turn first.
    fn started() -> (Grid, Fight) {
        let g = grid();
        let mut fight = Fight::new(&g, 1, 200, 150, &MEMBERS, &cells()).unwrap();
        fight.set_ready(true);
        (g, fight)
    }

    /// A cell next to `from` in the fight grid.
    fn next_to(g: &Grid, from: i32) -> i32 {
        g.neighbor(from, 1, true)
    }

    fn set_cell(fight: &mut Fight, id: i64, cell: i32) {
        fight.fighters.iter_mut().find(|f| f.id == id).unwrap().cell = cell;
    }

    fn set_life(fight: &mut Fight, id: i64, life: i64) {
        fight.fighters.iter_mut().find(|f| f.id == id).unwrap().life = life;
    }

    fn life_of(fight: &Fight, id: i64) -> i64 {
        fight.fighters.iter().find(|f| f.id == id).unwrap().life
    }

    const MONSTER: i64 = FIRST_MONSTER_ID;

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

    #[test]
    fn the_character_walks_and_pays_mp_for_the_steps() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        let path = compress(&g, 200, &[c1], true).unwrap();
        let out = fight.walk(&g, &path);
        assert!(matches!(out[0], ServerMessage::Movement { action: 1, actor: 1, .. }));
        assert_eq!(out[1], game(None, FightAction::Mp { target: 1, delta: -1 }));
        assert_eq!(fight.cell_of(1), c1);
        assert_eq!(fight.fighters[0].mp, 2);
    }

    #[test]
    fn a_walk_is_refused_when_it_costs_more_mp_than_there_is() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, 1, 200);
        fight.fighters[0].mp = 0;
        let path = compress(&g, 200, &[c1], true).unwrap();
        assert_eq!(fight.walk(&g, &path), vec![ServerMessage::ActionRefused]);
        assert_eq!(fight.cell_of(1), 200);
    }

    #[test]
    fn a_monster_next_to_the_character_hits_it_and_the_turn_comes_back_restored() {
        let (g, mut fight) = started();
        let c3 = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, c3);
        fight.fighters[0].mp = 0;
        fight.fighters[0].ap = 1;
        let out = fight.pass(&g);
        assert_eq!(out[0], ServerMessage::TurnFinished(1));
        assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: -5 })));
        assert_eq!(life_of(&fight, 1), 45);
        assert_eq!(fight.fighters[0].ap, CHARACTER_AP, "AP is back at the start of the turn");
        assert_eq!(fight.fighters[0].mp, CHARACTER_MP, "MP is back at the start of the turn");
        assert_eq!(out.last(), Some(&ServerMessage::TurnStarted { id: 1, time_ms: TURN_MS }));
    }

    #[test]
    fn a_far_monster_walks_towards_the_character_with_its_mp() {
        let (g, mut fight) = started();
        let before = fight.cell_of(MONSTER);
        let gap = g.distance(before, 200);
        let out = fight.pass(&g);
        let after = fight.cell_of(MONSTER);
        assert!(after != before, "the monster stayed still");
        assert!(g.distance(after, 200) < gap);
        assert!(out.iter().any(|m| matches!(m, ServerMessage::Movement { actor: MONSTER, .. })));
    }

    #[test]
    fn a_spell_costs_ap_hits_a_monster_and_a_fight_without_monsters_is_won() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 10);
        set_life(&mut fight, MONSTER - 1, 0);
        let out = fight.cast(&g, 7, c1, &SpellTable::default(), &[]);
        assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -10 })));
        assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -3 })));
        assert_eq!(fight.fighters[0].ap, CHARACTER_AP - SPELL_AP);
        assert_eq!(fight.outcome(), Some(0));
        assert!(matches!(fight.end(), ServerMessage::FightEnded { .. }));
    }

    #[test]
    fn a_spell_is_refused_without_a_monster_on_the_cell_or_without_ap() {
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        assert_eq!(
            fight.cast(&g, 7, c1, &SpellTable::default(), &[]),
            vec![ServerMessage::ActionRefused],
            "no monster there"
        );
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 2;
        assert_eq!(
            fight.cast(&g, 7, c1, &SpellTable::default(), &[]),
            vec![ServerMessage::ActionRefused],
            "not enough AP"
        );
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    #[test]
    fn a_known_spell_costs_its_level_ap_and_hits_within_its_range_and_its_draw() {
        let table = SpellTable::parse("7:2:2:1:2:0:100,4,4\n7:1:3:1:1:0:-\n").unwrap();
        let known = [Starting { spell: 7, level: 2, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        set_life(&mut fight, MONSTER, 10);
        let out = fight.cast(&g, 7, c1, &table, &known);
        assert!(out.contains(&game(Some(1), FightAction::Life { source: 1, target: MONSTER, delta: -4 })));
        assert!(out.contains(&game(Some(1), FightAction::Ap { target: 1, delta: -2 })));
        assert!(out.contains(&game(
            Some(1),
            FightAction::SpellCast {
                caster: 1,
                spell: 7,
                cell: CellId(c1 as u16),
                animation: 0,
                level: 2,
                critical: false,
            }
        )));
        assert_eq!(life_of(&fight, MONSTER), 6);
        assert_eq!(fight.fighters[0].ap, CHARACTER_AP - 2);
    }

    #[test]
    fn a_spell_the_character_does_not_know_or_that_is_out_of_range_or_costs_more_is_refused() {
        let table = SpellTable::parse("7:1:3:1:1:0:100,4,4\n9:1:1:1:1:0:-\n").unwrap();
        let known = [Starting { spell: 7, level: 1, place: 1 }];
        let (g, mut fight) = started();
        let c1 = next_to(&g, 200);
        set_cell(&mut fight, MONSTER, c1);
        assert_eq!(fight.cast(&g, 9, c1, &table, &known), vec![ServerMessage::ActionRefused], "not known");
        let far = g.neighbor(g.neighbor(200, 3, true), 3, true);
        assert!(g.distance(200, far) > 1, "the cell must be out of range");
        set_cell(&mut fight, MONSTER, far);
        assert_eq!(fight.cast(&g, 7, far, &table, &known), vec![ServerMessage::ActionRefused], "out of range");
        set_cell(&mut fight, MONSTER, c1);
        fight.fighters[0].ap = 2;
        assert_eq!(fight.cast(&g, 7, c1, &table, &known), vec![ServerMessage::ActionRefused], "not enough AP");
        assert_eq!(life_of(&fight, MONSTER), 50);
    }

    #[test]
    fn the_character_dies_under_the_hits_and_the_monsters_win() {
        let (g, mut fight) = started();
        let c3 = g.neighbor(200, 3, true);
        set_cell(&mut fight, MONSTER, c3);
        set_life(&mut fight, 1, 5);
        let out = fight.pass(&g);
        assert!(out.contains(&game(Some(1), FightAction::Life { source: MONSTER, target: 1, delta: -5 })));
        assert_eq!(fight.outcome(), Some(1));
        assert!(matches!(fight.states(), ServerMessage::FighterStates(v) if v.contains(&FighterTurnState::Dead(1))));
        assert!(
            !out.iter().any(|m| matches!(m, ServerMessage::TurnStarted { id: 1, .. })),
            "no turn of the character after the end"
        );
    }
}
