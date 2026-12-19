//! Walking NPCs (spec 31 §24, escorts): an NPC actor that has a route and steps on its map, and the escort that follows
//! the character it was given to.
//!
//! The actor keeps the cell and the direction the `GM` item of a map shows ([`WalkingNpc::actor`]); each step it takes
//! is a `GA` movement notice ([`ServerMessage::Movement`], the path starting on the cell it leaves, as for characters)
//! that the caller sends to the map. An escort stops next to the character, never on the cell of it.

use retro_game::grid::Grid;
use retro_game::pathfinding::{compress, find_path, PathOptions};
use retro_protocol::ids::{CellId, CharacterId, SpriteId};
use retro_protocol::map::Actor;
use retro_protocol::path::{encode_cell, MovePath};
use retro_protocol::ServerMessage;
use std::collections::{BTreeMap, HashSet};
use std::sync::Mutex;

/// An NPC that walks on its map.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkingNpc {
    /// Negative id of the actor on the map.
    pub actor: i64,
    pub model: u32,
    pub sprite: SpriteId,
    pub map: u32,
    pub cell: i32,
    pub direction: u8,
    /// Cells the NPC patrols, in order, back to the first after the last. Empty for an NPC that only follows.
    route: Vec<i32>,
    /// Index of the cell of `route` the next patrol step goes to.
    next: usize,
    /// The next `GA` action number.
    action: u32,
}

impl WalkingNpc {
    pub fn new(actor: i64, model: u32, sprite: SpriteId, map: u32, cell: i32, direction: u8, route: Vec<i32>) -> Self {
        WalkingNpc { actor, model, sprite, map, cell, direction, route, next: 0, action: 1 }
    }

    /// The actor as the `GM` item of the map shows it now.
    pub fn actor(&self) -> Actor {
        Actor::npc(self.actor, self.model, CellId(self.cell as u16), self.direction, self.sprite)
    }

    /// Walks to `to` (the cells in the way are the grid's own; `occupied` cannot be crossed). The movement notice, or
    /// None when the NPC is already there or no path leads there.
    pub fn walk_to(&mut self, grid: &Grid, to: i32, occupied: &HashSet<i32>) -> Option<ServerMessage> {
        let options = PathOptions { occupied: occupied.clone(), ..PathOptions::default() };
        let cells = find_path(grid, self.cell, to, &options).filter(|c| !c.is_empty())?;
        let path = compress(grid, self.cell, &cells, false)?;
        let direction = path.0.last()?.direction.number();
        let notice = MovePath::read(&format!("a{}{path}", encode_cell(CellId(self.cell as u16)))).ok()?;
        let action = self.action;
        self.action += 1;
        self.cell = to;
        self.direction = direction;
        Some(ServerMessage::Movement { action, actor: self.actor, path: notice })
    }

    /// One step of the patrol: walks to the next cell of the route. None for an NPC with no route or a blocked way
    /// (the NPC then tries the following cell next time).
    pub fn patrol(&mut self, grid: &Grid, occupied: &HashSet<i32>) -> Option<ServerMessage> {
        if self.route.is_empty() {
            return None;
        }
        let target = self.route[self.next % self.route.len()];
        self.next = (self.next + 1) % self.route.len();
        self.walk_to(grid, target, occupied)
    }

    /// Follows a character that stands on `target`: walks to the free cell next to it that the shortest path reaches
    /// first. None when it is already next to the character or nothing is reachable.
    pub fn follow(&mut self, grid: &Grid, target: i32, occupied: &HashSet<i32>) -> Option<ServerMessage> {
        let mut blocked = occupied.clone();
        blocked.insert(target);
        let near = (0..8u8)
            .map(|d| grid.neighbor(target, d, false))
            .filter(|c| *c >= 0 && grid.walkable(*c, false) && !blocked.contains(c));
        if grid_adjacent(grid, self.cell, target) {
            return None;
        }
        let options = PathOptions { occupied: blocked.clone(), ..PathOptions::default() };
        let best = near.filter_map(|c| find_path(grid, self.cell, c, &options).map(|p| (p.len(), c))).min()?;
        self.walk_to(grid, best.1, &blocked)
    }
}

fn grid_adjacent(grid: &Grid, a: i32, b: i32) -> bool {
    (0..8u8).any(|d| grid.neighbor(a, d, false) == b)
}

/// The escorts of the characters: who walks behind whom.
#[derive(Debug, Default)]
pub struct Escorts {
    by_character: Mutex<BTreeMap<CharacterId, WalkingNpc>>,
}

impl Escorts {
    /// Gives `npc` to `character` as an escort (a second one replaces the first).
    pub fn begin(&self, character: CharacterId, npc: WalkingNpc) {
        self.lock().insert(character, npc);
    }

    /// The character leaves the escort (arrived, or gave the quest up). The NPC, if there was one.
    pub fn end(&self, character: CharacterId) -> Option<WalkingNpc> {
        self.lock().remove(&character)
    }

    pub fn of(&self, character: CharacterId) -> Option<WalkingNpc> {
        self.lock().get(&character).cloned()
    }

    /// The character stands on `cell` of `map`: the escort follows. The map the escort leaves is changed along with
    /// the character's (the NPC arrives next to it, on `cell`'s neighbour that is free). Returns the movement notice
    /// of a walk on the same map; None when the escort did not need to walk.
    pub fn follow(
        &self,
        character: CharacterId,
        map: u32,
        cell: i32,
        grid: &Grid,
        occupied: &HashSet<i32>,
    ) -> Option<ServerMessage> {
        let mut all = self.lock();
        let npc = all.get_mut(&character)?;
        if npc.map != map {
            // the map change takes the escort along: it appears next to the character
            npc.map = map;
            let free = (0..8u8)
                .map(|d| grid.neighbor(cell, d, false))
                .find(|c| *c >= 0 && grid.walkable(*c, false) && !occupied.contains(c))?;
            npc.cell = free;
            return None;
        }
        npc.follow(grid, cell, occupied)
    }

    /// The escorts on `map`, with the character each follows.
    pub fn on_map(&self, map: u32) -> Vec<(CharacterId, WalkingNpc)> {
        self.lock().iter().filter(|(_, npc)| npc.map == map).map(|(c, npc)| (*c, npc.clone())).collect()
    }

    /// One tick of the patrol of every NPC that has a route: each one walks one step toward the next cell of its route.
    /// Returns the movement notices grouped by the map of the NPC, so the caller can send them to the players of each map.
    /// `get_grid` gives the grid of a map; an NPC whose map has no grid does not step this tick.
    pub fn patrol_tick(
        &self,
        get_grid: impl Fn(u32) -> Option<retro_game::grid::Grid>,
    ) -> Vec<(u32, Vec<ServerMessage>)> {
        let mut all = self.lock();
        let mut by_map: BTreeMap<u32, Vec<ServerMessage>> = BTreeMap::new();
        for npc in all.iter_mut().map(|(_, npc)| npc) {
            if npc.route.is_empty() {
                continue;
            }
            let Some(grid) = get_grid(npc.map) else { continue };
            let notice = npc.patrol(&grid, &HashSet::new());
            if let Some(n) = notice {
                by_map.entry(npc.map).or_default().push(n);
            }
        }
        by_map.into_iter().collect()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<CharacterId, WalkingNpc>> {
        self.by_character.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use retro_game::synthetic;

    fn grid() -> Grid {
        let synth = synthetic::maps().remove(0);
        Grid::from_cells(synth.plain.width, synth.plain.height, &synth.plain.cells)
    }

    fn walkable(grid: &Grid, count: usize) -> Vec<i32> {
        (0..grid.count() as i32).filter(|c| grid.walkable(*c, false)).take(count).collect()
    }

    fn npc(cell: i32, route: Vec<i32>) -> WalkingNpc {
        WalkingNpc::new(-3, 7, SpriteId(9001), 100, cell, 1, route)
    }

    #[test]
    fn a_walking_npc_steps_along_its_route_and_goes_round() {
        let grid = grid();
        let cells = walkable(&grid, 3);
        let mut walker = npc(cells[0], vec![cells[1], cells[2]]);
        let first = walker.patrol(&grid, &HashSet::new()).expect("first step");
        let ServerMessage::Movement { actor, path, .. } = first else { panic!("a movement") };
        assert_eq!(actor, -3);
        assert_eq!(path.destination(), Some(CellId(cells[1] as u16)));
        assert_eq!(walker.cell, cells[1]);
        walker.patrol(&grid, &HashSet::new()).expect("second step");
        assert_eq!(walker.cell, cells[2]);
        walker.patrol(&grid, &HashSet::new()).expect("back to the first cell of the route");
        assert_eq!(walker.cell, cells[1]);
        assert_eq!(walker.actor().cell(), Some(CellId(cells[1] as u16)));
    }

    #[test]
    fn an_npc_with_no_route_stays_and_a_blocked_way_is_skipped() {
        let grid = grid();
        let cells = walkable(&grid, 3);
        assert!(npc(cells[0], Vec::new()).patrol(&grid, &HashSet::new()).is_none());
        let mut walker = npc(cells[0], vec![cells[1], cells[2]]);
        assert!(walker.patrol(&grid, &HashSet::from([cells[1]])).is_none(), "the target cell is taken");
        assert_eq!(walker.cell, cells[0]);
        assert!(walker.patrol(&grid, &HashSet::new()).is_some(), "the next try goes to the next cell");
        assert_eq!(walker.cell, cells[2]);
    }

    #[test]
    fn the_patrol_tick_steps_the_npcs_with_a_route_and_groups_the_notices_by_map() {
        let grid = grid();
        let cells = walkable(&grid, 3);
        let escorts = Escorts::default();
        escorts.begin(CharacterId(5), npc(cells[0], vec![cells[1], cells[2]]));
        escorts.begin(CharacterId(6), npc(cells[0], Vec::new()));
        let walked = escorts.patrol_tick(|map| (map == 100).then(|| grid.clone()));
        assert_eq!(walked.len(), 1, "one map");
        assert_eq!(walked[0].0, 100);
        assert_eq!(walked[0].1.len(), 1, "only the NPC with a route stepped");
        assert_eq!(escorts.of(CharacterId(5)).expect("walker").cell, cells[1]);
        assert_eq!(escorts.of(CharacterId(6)).expect("still").cell, cells[0]);
        assert!(escorts.patrol_tick(|_| None).is_empty(), "no grid, no step");
        assert_eq!(escorts.of(CharacterId(5)).expect("walker").cell, cells[1]);
    }

    #[test]
    fn an_escort_follows_the_character_and_stops_next_to_it() {
        let grid = grid();
        let cells = walkable(&grid, 40);
        let (me, behind) = (cells[30], cells[0]);
        let escorts = Escorts::default();
        let who = CharacterId(5);
        escorts.begin(who, npc(behind, Vec::new()));
        let moved = escorts.follow(who, 100, me, &grid, &HashSet::new());
        assert!(matches!(moved, Some(ServerMessage::Movement { .. })));
        let now = escorts.of(who).expect("escort").cell;
        assert_ne!(now, me, "never on the cell of the character");
        assert!(grid_adjacent(&grid, now, me), "next to the character");
        assert!(escorts.follow(who, 100, me, &grid, &HashSet::new()).is_none(), "already next to it");
    }

    #[test]
    fn the_escorts_of_a_map_are_listed_with_their_characters() {
        let escorts = Escorts::default();
        escorts.begin(CharacterId(5), npc(3, Vec::new()));
        assert_eq!(escorts.on_map(100).len(), 1);
        assert_eq!(escorts.on_map(100)[0].0, CharacterId(5));
        assert!(escorts.on_map(200).is_empty());
    }

    #[test]
    fn the_escort_changes_map_with_the_character_and_ends_with_the_quest() {
        let grid = grid();
        let cells = walkable(&grid, 40);
        let escorts = Escorts::default();
        let who = CharacterId(5);
        escorts.begin(who, npc(cells[0], Vec::new()));
        assert!(escorts.follow(who, 200, cells[20], &grid, &HashSet::new()).is_none());
        let at = escorts.of(who).expect("escort");
        assert_eq!(at.map, 200);
        assert!(grid_adjacent(&grid, at.cell, cells[20]));
        assert!(escorts.end(who).is_some());
        assert!(escorts.of(who).is_none());
        assert!(escorts.follow(who, 200, cells[20], &grid, &HashSet::new()).is_none());
    }
}
