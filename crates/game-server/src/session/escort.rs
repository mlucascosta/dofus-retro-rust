//! The walking NPC of an escort quest in the session (spec 31 §24, spec 41 §39): it appears next to the character while
//! a quest has an escort objective open, shows in the `GM` of whoever enters the map, follows each walk with a `GA`
//! movement notice, changes map with the character and goes away when the objective is met.
//!
//! The pack names no escorted NPC, so the actor is a stand-in with a fixed look.

use super::*;
use crate::escort::WalkingNpc;
use std::collections::HashSet;

/// The actor number of the escort of character `id` (negative, apart from the NPCs, groups and collectors).
const ESCORT_ACTOR_BASE: i64 = -3_000_000;
/// The model and the look of the stand-in escort.
const ESCORT_MODEL: u32 = 1;
const ESCORT_SPRITE: SpriteId = SpriteId(9001);

impl Session {
    /// The character stands on `cell` of `map` and the others there already know it (it just entered): the escort the
    /// open objectives ask for appears next to it, or follows it to this map, or ends when no objective asks for it. The
    /// others on the map hear the escort arrive (`GM|+`); the character gets it with the actors of its entry.
    pub(super) fn escort_sync(&mut self, id: CharacterId, map: u32, cell: i32, world: &mut World) {
        let want = world.quest_books.escorting(id);
        let have = world.presence.escorts.of(id);
        let Some(grid) = self.grid.as_ref() else {
            return;
        };
        let occupied: HashSet<i32> = world.presence.player_cells(map).into_iter().collect();
        let free = (0..8u8)
            .map(|d| grid.neighbor(cell, d, false))
            .find(|c| *c >= 0 && grid.walkable(*c, false) && !occupied.contains(c));
        let arrived = match (want, have) {
            (true, None) => {
                let Some(free) = free else {
                    return;
                };
                let npc =
                    WalkingNpc::new(ESCORT_ACTOR_BASE - id.0, ESCORT_MODEL, ESCORT_SPRITE, map, free, 1, Vec::new());
                world.presence.escorts.begin(id, npc);
                true
            }
            (true, Some(npc)) if npc.map != map => {
                world.presence.escorts.follow(id, map, cell, grid, &occupied);
                true
            }
            (false, Some(_)) => {
                world.presence.escorts.end(id);
                false
            }
            _ => false,
        };
        if arrived {
            if let (Some(conn), Some(npc)) = (self.link, world.presence.escorts.of(id)) {
                world.presence.send_to_others(conn, ServerMessage::MapActors(vec![ActorChange::Enter(npc.actor())]));
            }
        }
    }

    /// The walk of the character ended on `end` of `map`: the escort walks next to it. The `GA` notice goes to the map; the
    /// ones the character gets are returned.
    pub(super) fn escort_walk(&mut self, id: CharacterId, map: u32, end: i32, world: &mut World) -> Vec<ServerMessage> {
        let Some(grid) = self.grid.as_ref() else {
            return Vec::new();
        };
        let occupied: HashSet<i32> = world.presence.player_cells(map).into_iter().collect();
        let Some(step) = world.presence.escorts.follow(id, map, end, grid, &occupied) else {
            return Vec::new();
        };
        if let Some(conn) = self.link {
            world.presence.send_to_others(conn, step.clone());
        }
        vec![step]
    }
}
