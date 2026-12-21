//! The actions of the cells (spec 41 §35): a scripted cell runs when a walk ends on it, a lever when its skill is used on
//! the object of the cell. The rules are in `presence.cell_actions` (see `cell_actions.rs`).

use super::*;
use crate::cell_actions::{Effect, Trigger};
use crate::session::dialog::im_message;

impl Session {
    /// Runs the effects in order: an info message, kamas, a key the bag must hold or give up (a missing one ends the run,
    /// as the dungeon doors of the game do nothing without their keys), or a teleport (which ends the run: the character is
    /// on another map).
    pub(super) fn run_cell_effects(&mut self, id: CharacterId, effects: Vec<Effect>, world: &mut World) -> Reply {
        let mut messages = Vec::new();
        for effect in effects {
            match effect {
                Effect::Info(code) => messages.push(im_message(&code, None)),
                Effect::Kamas(amount) => messages.extend(self.dialog_kamas(amount, world)),
                Effect::Needs(model) => {
                    let owner = world.characters.get(id).map(|c| c.name.clone()).unwrap_or_default();
                    if !world.inventories.of(&owner).iter().any(|i| i.model == model) {
                        break;
                    }
                }
                Effect::Take { model, count } => {
                    let owner = world.characters.get(id).map(|c| c.name.clone()).unwrap_or_default();
                    match self.take_model(&owner, model, count, world) {
                        Some(taken) => messages.extend(taken),
                        None => break,
                    }
                }
                Effect::Teleport { map, cell } => {
                    messages.extend(self.change_map(id, Exit { map, cell, side: None }, world).messages);
                    break;
                }
            }
        }
        Reply { messages, close: false }
    }

    /// The walk ended on `cell`: the rules of the cell for a step. None when it has none.
    pub(super) fn cell_step(&mut self, id: CharacterId, map: u32, cell: i32, world: &mut World) -> Option<Reply> {
        let effects = world.presence.cell_actions.effects_at(map, cell, Trigger::Step);
        (!effects.is_empty()).then(|| self.run_cell_effects(id, effects, world))
    }

    /// `GA500<cell>;<skill>`: the rules of the cell for this skill. None when it has none (the use goes on as before), and
    /// none for a character in a fight or busy.
    pub(super) fn use_cell_action(&mut self, cell: CellId, skill: u32, world: &mut World) -> Option<Reply> {
        let (Some(id), Some((map, _))) = (self.selected, self.place) else {
            return None;
        };
        let effects = world.presence.cell_actions.effects_at(map, i32::from(cell.0), Trigger::Use(skill));
        let busy = self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || self.stable
            || self.collecting.is_some();
        (!effects.is_empty() && !busy).then(|| self.run_cell_effects(id, effects, world))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::test_support::*;

    /// Bow on the synthetic map, one step from a walkable neighbour; a second map to teleport to.
    fn setup() -> (Realm, Session, retro_game::grid::Grid, i32, i32, u32) {
        let (mut realm, grid, from) = walking();
        let map = realm.start.0;
        realm.maps = MapIndex::with(&[(map, "synthetic", "ab"), (1002, "synthetic", "")]);
        realm.maps.set_grid(map, grid.clone());
        let (_, target, _) = neighbours(&grid, from).into_iter().find(|n| n.2).unwrap();
        let s = enter(&mut realm);
        (realm, s, grid, from, target, map)
    }

    fn walk(realm: &mut Realm, s: &mut Session, grid: &retro_game::grid::Grid, from: i32, to: i32) -> Reply {
        let walk = realm.handle(s, &ClientMessage::RequestMove(walk_to(grid, from, to)).write());
        let [ServerMessage::Movement { action, .. }] = &walk.messages[..] else { panic!("{walk:?}") };
        realm.handle(s, &ClientMessage::ActionFinished(*action).write())
    }

    #[test]
    fn a_scripted_cell_pays_kamas_and_tells_when_a_walk_ends_on_it() {
        let (mut realm, mut s, grid, from, target, map) = setup();
        realm.presence.cell_actions.add(map, target, Trigger::Step, vec![Effect::Kamas(40), Effect::Info("01".into())]);
        let before = realm.characters.get(CharacterId(1)).unwrap().kamas;
        let reply = walk(&mut realm, &mut s, &grid, from, target);
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, before + 40);
        assert!(reply.messages.contains(&im_message("01", None)), "{reply:?}");
        assert!(reply.messages.iter().any(|m| matches!(m, ServerMessage::Info { code, .. } if code == "045")));
    }

    #[test]
    fn a_scripted_cell_can_teleport_to_another_map() {
        let (mut realm, mut s, grid, from, target, map) = setup();
        realm.presence.cell_actions.add(map, target, Trigger::Step, vec![Effect::Teleport { map: 1002, cell: 77 }]);
        let reply = walk(&mut realm, &mut s, &grid, from, target);
        assert!(matches!(reply.messages[0], ServerMessage::MapData { .. }), "{reply:?}");
        assert_eq!(s.place, Some((1002, 77)));
    }

    #[test]
    fn a_door_with_keys_lets_in_only_who_holds_them_and_takes_them() {
        let (mut realm, mut s, grid, from, target, map) = setup();
        realm.items = crate::ItemTable::parse("8342:21:1:1:1:1:\n8343:21:1:1:1:1:\n").unwrap();
        let door = vec![
            Effect::Needs(8342),
            Effect::Needs(8343),
            Effect::Take { model: 8342, count: 1 },
            Effect::Take { model: 8343, count: 1 },
            Effect::Teleport { map: 1002, cell: 77 },
        ];
        realm.presence.cell_actions.add(map, target, Trigger::Step, door);
        realm.inventories.give("Bow", 8342, 1, "");
        walk(&mut realm, &mut s, &grid, from, target);
        assert_eq!(s.place, Some((map, target)), "one key is not enough");
        assert_eq!(realm.inventories.of("Bow").iter().filter(|i| i.model == 8342).count(), 1, "nothing is taken");
        walk(&mut realm, &mut s, &grid, target, from);
        realm.inventories.give("Bow", 8343, 1, "");
        walk(&mut realm, &mut s, &grid, from, target);
        assert_eq!(s.place, Some((1002, 77)));
        assert!(realm.inventories.of("Bow").iter().all(|i| i.model != 8342 && i.model != 8343), "both keys are gone");
    }

    #[test]
    fn a_cell_without_rules_leaves_the_walk_as_it_was() {
        let (mut realm, mut s, grid, from, target, map) = setup();
        realm.presence.cell_actions.add(map, target + 1, Trigger::Step, vec![Effect::Kamas(40)]);
        let before = realm.characters.get(CharacterId(1)).unwrap().kamas;
        walk(&mut realm, &mut s, &grid, from, target);
        assert_eq!(realm.characters.get(CharacterId(1)).unwrap().kamas, before);
        assert_eq!(s.place, Some((map, target)));
    }

    #[test]
    fn a_lever_runs_its_effects_when_its_skill_is_used_and_only_that_skill() {
        let (mut realm, mut s, _grid, _from, target, map) = setup();
        realm.presence.cell_actions.add(map, 300, Trigger::Use(44), vec![Effect::Teleport { map: 1002, cell: 9 }]);
        assert!(realm.handle(&mut s, "GA500300;45").messages.is_empty(), "another skill");
        assert_eq!(s.place.map(|p| p.0), Some(map));
        let used = realm.handle(&mut s, "GA500300;44").messages;
        assert!(matches!(used[0], ServerMessage::MapData { .. }), "{used:?}");
        assert_eq!(s.place, Some((1002, 9)));
        let _ = target;
    }

    #[test]
    fn a_lever_does_nothing_while_the_character_is_at_the_bank() {
        let (mut realm, mut s, _grid, _from, _target, map) = setup();
        realm.presence.cell_actions.add(map, 300, Trigger::Use(44), vec![Effect::Kamas(5)]);
        s.bank = true;
        assert!(realm.handle(&mut s, "GA500300;44").messages.is_empty());
    }
}
