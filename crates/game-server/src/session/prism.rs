//! The prisms (spec 41 §35): `GA512` opens the menu of the prisms of the side of the character and `GA912` attacks the
//! prism of the map. The prism fight itself (the prism as a fighter, the defenders, taking the prism) is not ported: the
//! attack goes through every check of the game and then stops.

use super::*;
use crate::session::dialog::im_message;
use crate::session::zaap::trip_cost;

/// The dishonor from which the game refuses the menus of the prisms and the zaaps.
const DISHONOR_LIMIT: u32 = 3;

impl Session {
    /// The side of the character when it can use the prisms: alive, in the game, not in a fight and aligned.
    fn prism_side(&self, world: &World) -> Option<u8> {
        let c = self.selected.and_then(|id| world.characters.get(id))?;
        let busy = self.fight.is_some()
            || self.talk.is_some()
            || self.shop.is_some()
            || self.bank
            || self.craft.is_some()
            || self.stable
            || self.collecting.is_some()
            || self.link.is_some_and(|conn| world.presence.trades.busy(conn));
        (c.energy > 0 && !busy && c.standing.side != 0).then_some(c.standing.side)
    }

    /// `GA512`: `Wp<this map>|<map>;<cost>...` with one entry for each prism of the side (the cost is the trip by the
    /// coordinates of the zaaps, zero on the map itself). A neutral character or one in a fight gets nothing, and one with
    /// three dishonor or more gets `Im183`.
    pub(super) fn prism_menu(&self, world: &World) -> Reply {
        let (Some(side), Some((map, _))) = (self.prism_side(world), self.place) else {
            return Reply::default();
        };
        let dishonor = self.selected.and_then(|id| world.characters.get(id)).map_or(0, |c| c.standing.dishonor);
        if dishonor >= DISHONOR_LIMIT {
            return Reply { messages: vec![im_message("183", None)], close: false };
        }
        let here = world.zaaps.get(map).map_or((0, 0), |z| (z.x, z.y));
        let mut text = map.to_string();
        for prism in world.presence.conquest.prisms_of(side) {
            let there = world.zaaps.get(prism).map_or((0, 0), |z| (z.x, z.y));
            let cost = if prism == map { 0 } else { trip_cost(zaap_at(here), zaap_at(there)).max(0) };
            text.push_str(&format!("|{prism};{cost}"));
        }
        Reply { messages: vec![ServerMessage::PrismMenu(text)], close: false }
    }

    /// `GA912<subarea>`: attacks the prism of the subarea (stand-in: the pack has no prism numbers, so the prism is named
    /// by its subarea). The checks of the game: the character is alive, free and aligned, the prism stands on the map of
    /// the character, and it belongs to the other side. The fight does not start (not ported): the answer is nothing, and
    /// the return tells whether the attack would go on.
    pub(super) fn prism_attack(&self, subarea: u32, world: &World) -> Reply {
        let _ = self.prism_attack_allowed(subarea, world);
        Reply::default()
    }

    /// Whether `GA912<subarea>` passes the checks of the game.
    pub(super) fn prism_attack_allowed(&self, subarea: u32, world: &World) -> bool {
        let (Some(side), Some((map, _))) = (self.prism_side(world), self.place) else {
            return false;
        };
        let conquest = &world.presence.conquest;
        conquest.prism_map(subarea) == Some(map) && conquest.side_of(subarea) != side
    }
}

fn zaap_at((x, y): (i32, i32)) -> crate::zaaps::Zaap {
    crate::zaaps::Zaap { cell: 0, x, y, super_area: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::Standing;
    use crate::session::test_support::*;

    /// Bow in the game on map 10294 (area 45), aligned to side 1.
    fn bow(side: u8) -> (Realm, Session) {
        let mut realm = Realm::new("conta:Bow:2:0:7:-1:-1:-1\n");
        realm.maps = MapIndex::with(&[(10294, "synthetic", "ab"), (1002, "synthetic", "")]);
        realm.start = (10294, 200);
        let (tx, _rx) = std::sync::mpsc::channel();
        realm.presence.open(1, tx);
        let mut s = log_in_as(&mut realm, 1, 1);
        realm.handle(&mut s, "GI");
        realm.characters.get_mut(CharacterId(1)).unwrap().standing = Standing::joined(side);
        (realm, s)
    }

    #[test]
    fn the_prism_menu_lists_the_prisms_of_the_side_with_the_cost() {
        let (mut realm, mut s) = bow(1);
        realm.presence.conquest.hold(45, 45, 1, 10294);
        realm.presence.conquest.hold(46, 45, 1, 1002);
        realm.presence.conquest.hold(47, 45, 2, 777);
        let got = realm.handle(&mut s, "GA512").messages;
        assert_eq!(got, vec![ServerMessage::PrismMenu("10294|10294;0|1002;0".into())]);
    }

    #[test]
    fn the_prism_menu_is_refused_to_a_neutral_and_warns_a_dishonored_one() {
        let (mut realm, mut s) = bow(0);
        realm.presence.conquest.hold(45, 45, 1, 10294);
        assert!(realm.handle(&mut s, "GA512").messages.is_empty(), "neutral");
        let (mut realm, mut s) = bow(1);
        realm.characters.get_mut(CharacterId(1)).unwrap().standing.dishonor = 3;
        assert_eq!(realm.handle(&mut s, "GA512").messages, vec![im_message("183", None)]);
    }

    #[test]
    fn the_prism_attack_passes_for_the_prism_of_the_other_side_on_the_map() {
        let (mut realm, s) = bow(1);
        realm.presence.conquest.hold(45, 45, 2, 10294);
        let world = world_of(&mut realm);
        assert!(s.prism_attack_allowed(45, &world), "an enemy prism on this map");
    }

    #[test]
    fn the_prism_attack_is_refused_for_own_prism_other_map_neutral_and_unknown() {
        let (mut realm, mut s) = bow(1);
        realm.presence.conquest.hold(45, 45, 1, 10294);
        realm.presence.conquest.hold(46, 45, 2, 1002);
        {
            let world = world_of(&mut realm);
            assert!(!s.prism_attack_allowed(45, &world), "own side");
            assert!(!s.prism_attack_allowed(46, &world), "another map");
            assert!(!s.prism_attack_allowed(99, &world), "no such prism");
        }
        assert!(realm.handle(&mut s, "GA91245").messages.is_empty(), "the fight is not ported: nothing answers");
        let (mut realm, s) = bow(0);
        realm.presence.conquest.hold(45, 45, 2, 10294);
        let world = world_of(&mut realm);
        assert!(!s.prism_attack_allowed(45, &world), "neutral");
    }
}
